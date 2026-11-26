#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Code {
    pub size: usize,
    modules: Vec<bool>,
    mask: Option<u8>,
}

impl Code {
    pub fn dark(&self, x: usize, y: usize) -> bool {
        self.modules[y * self.size + x]
    }

    pub fn mask(&self) -> Option<u8> {
        self.mask
    }

    pub fn version(&self) -> usize {
        (self.size - 17) / 4
    }

    pub fn from_modules(size: usize, modules: Vec<bool>) -> Option<Code> {
        (size >= 21 && size <= 177 && size % 4 == 1 && modules.len() == size * size).then_some(Code { size, modules, mask: None })
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NotMade {
    TooLong,
    SelfCheck,
}

impl NotMade {
    pub fn name(self) -> &'static str {
        match self {
            NotMade::TooLong => R_TOO_LONG,
            NotMade::SelfCheck => R_SELF_CHECK,
        }
    }
}

pub const R_TOO_LONG: &str = "qr-too-long";
pub const R_SELF_CHECK: &str = "qr-self-check";

const ECC_PER_BLOCK: [usize; 41] = [0, 7, 10, 15, 20, 26, 18, 20, 24, 30, 18, 20, 24, 26, 30, 22, 24, 28, 30, 28, 28, 28, 28, 30, 30, 26, 28, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30];
const BLOCKS: [usize; 41] = [0, 1, 1, 1, 1, 1, 2, 2, 2, 2, 4, 4, 4, 4, 4, 6, 6, 6, 6, 7, 8, 8, 9, 9, 10, 12, 12, 12, 13, 14, 15, 16, 17, 18, 19, 19, 20, 21, 22, 24, 25];

fn raw_modules(ver: usize) -> usize {
    let mut r = (16 * ver + 128) * ver + 64;
    if ver >= 2 {
        let align = ver / 7 + 2;
        r -= (25 * align - 10) * align - 55;
        if ver >= 7 {
            r -= 36;
        }
    }
    r
}

fn data_codewords(ver: usize) -> usize {
    raw_modules(ver) / 8 - ECC_PER_BLOCK[ver] * BLOCKS[ver]
}

pub fn capacity(v: usize) -> usize {
    (data_codewords(v) * 8 - 4 - if v < 10 { 8 } else { 16 }) / 8
}

pub fn version_for(len: usize) -> Option<usize> {
    (1..=40).find(|v| capacity(*v) >= len)
}

fn codewords_of(data: &[u8], ver: usize) -> Vec<u8> {
    let mut bits: Vec<bool> = Vec::new();
    let push = |bits: &mut Vec<bool>, val: u32, n: usize| {
        for i in (0..n).rev() {
            bits.push((val >> i) & 1 == 1);
        }
    };
    push(&mut bits, 0b0100, 4);
    push(&mut bits, data.len() as u32, if ver < 10 { 8 } else { 16 });
    for b in data {
        push(&mut bits, u32::from(*b), 8);
    }
    let cap = data_codewords(ver) * 8;
    let term = (cap - bits.len()).min(4);
    push(&mut bits, 0, term);
    while bits.len() % 8 != 0 {
        bits.push(false);
    }
    let mut pad = [0xEC_u32, 0x11].iter().cycle();
    while bits.len() < cap {
        push(&mut bits, *pad.next().expect("循环不尽"), 8);
    }
    let codewords: Vec<u8> = bits.chunks(8).map(|c| c.iter().fold(0u8, |a, b| (a << 1) | u8::from(*b))).collect();
    interleave(ver, &codewords)
}

pub fn make(data: &[u8]) -> Result<Code, NotMade> {
    let ver = version_for(data.len()).ok_or(NotMade::TooLong)?;
    let all = codewords_of(data, ver);
    let code = (0..8u8).map(|mask| place(ver, &all, mask)).min_by_key(|c| (penalty(c), c.mask)).ok_or(NotMade::TooLong)?;
    checked(code, data)
}

pub fn make_with_mask(data: &[u8], mask: u8) -> Result<Code, NotMade> {
    let ver = version_for(data.len()).ok_or(NotMade::TooLong)?;
    checked(place(ver, &codewords_of(data, ver), mask % 8), data)
}

fn checked(code: Code, data: &[u8]) -> Result<Code, NotMade> {
    match decode_strict(&code) {
        Ok(back) if back == data => Ok(code),
        _ => Err(NotMade::SelfCheck),
    }
}

pub fn encode(data: &[u8]) -> Option<Code> {
    make(data).ok()
}

fn gf_mul(x: u8, y: u8) -> u8 {
    let mut z: u16 = 0;
    for i in (0..8).rev() {
        z = (z << 1) ^ ((z >> 7) * 0x11D);
        z ^= ((u16::from(y) >> i) & 1) * u16::from(x);
    }
    z as u8
}

fn rs_divisor(degree: usize) -> Vec<u8> {
    let mut r = vec![0u8; degree];
    r[degree - 1] = 1;
    let mut root: u8 = 1;
    for _ in 0..degree {
        for j in 0..degree {
            r[j] = gf_mul(r[j], root);
            if j + 1 < degree {
                r[j] ^= r[j + 1];
            }
        }
        root = gf_mul(root, 0x02);
    }
    r
}

fn rs_remainder(data: &[u8], div: &[u8]) -> Vec<u8> {
    let mut r = vec![0u8; div.len()];
    for b in data {
        let f = b ^ r[0];
        r.remove(0);
        r.push(0);
        for (x, y) in r.iter_mut().zip(div) {
            *x ^= gf_mul(*y, f);
        }
    }
    r
}

fn interleave(ver: usize, data: &[u8]) -> Vec<u8> {
    let blocks = BLOCKS[ver];
    let ecc = ECC_PER_BLOCK[ver];
    let raw = raw_modules(ver) / 8;
    let short = blocks - raw % blocks;
    let short_len = raw / blocks;
    let div = rs_divisor(ecc);
    let mut out_blocks: Vec<Vec<u8>> = Vec::new();
    let mut k = 0;
    for i in 0..blocks {
        let dlen = short_len - ecc + usize::from(i >= short);
        let d = &data[k..k + dlen];
        k += dlen;
        let mut b = d.to_vec();
        let e = rs_remainder(d, &div);
        if i < short {
            b.push(0);
        }
        b.extend(e);
        out_blocks.push(b);
    }
    let mut out = Vec::new();
    for i in 0..out_blocks[0].len() {
        for (j, b) in out_blocks.iter().enumerate() {
            if i != short_len - ecc || j >= short {
                out.push(b[i]);
            }
        }
    }
    out
}

fn alignment_positions(ver: usize) -> Vec<usize> {
    if ver == 1 {
        return Vec::new();
    }
    let n = ver / 7 + 2;
    let step = if ver == 32 { 26 } else { (ver * 4 + n * 2 + 1) / (n * 2 - 2) * 2 };
    let size = ver * 4 + 17;
    let mut r: Vec<usize> = (0..n - 1).map(|i| size - 7 - i * step).collect();
    r.push(6);
    r.reverse();
    r
}

fn skeleton(ver: usize) -> (Vec<bool>, Vec<bool>) {
    let size = ver * 4 + 17;
    let mut m = vec![false; size * size];
    let mut func = vec![false; size * size];
    let set = |m: &mut Vec<bool>, func: &mut Vec<bool>, x: usize, y: usize, dark: bool| {
        m[y * size + x] = dark;
        func[y * size + x] = true;
    };
    for i in 0..size {
        set(&mut m, &mut func, 6, i, i % 2 == 0);
        set(&mut m, &mut func, i, 6, i % 2 == 0);
    }
    for (cx, cy) in [(3usize, 3usize), (size - 4, 3), (3, size - 4)] {
        for dy in -4i32..=4 {
            for dx in -4i32..=4 {
                let (x, y) = (cx as i32 + dx, cy as i32 + dy);
                if x >= 0 && y >= 0 && (x as usize) < size && (y as usize) < size {
                    let d = dx.abs().max(dy.abs());
                    set(&mut m, &mut func, x as usize, y as usize, d != 2 && d != 4);
                }
            }
        }
    }
    let pos = alignment_positions(ver);
    for (i, &ax) in pos.iter().enumerate() {
        for (j, &ay) in pos.iter().enumerate() {
            let corner = (i == 0 && j == 0) || (i == 0 && j == pos.len() - 1) || (i == pos.len() - 1 && j == 0);
            if corner {
                continue;
            }
            for dy in -2i32..=2 {
                for dx in -2i32..=2 {
                    set(&mut m, &mut func, (ax as i32 + dx) as usize, (ay as i32 + dy) as usize, dx.abs().max(dy.abs()) != 1);
                }
            }
        }
    }
    draw_format(&mut m, &mut func, size, 0);
    if ver >= 7 {
        let bits = version_bits(ver);
        for i in 0..18 {
            let dark = (bits >> i) & 1 == 1;
            let (a, b) = (size - 11 + i % 3, i / 3);
            set(&mut m, &mut func, a, b, dark);
            set(&mut m, &mut func, b, a, dark);
        }
    }
    (m, func)
}

fn version_bits(ver: usize) -> u32 {
    let mut rem = ver as u32;
    for _ in 0..12 {
        rem = (rem << 1) ^ ((rem >> 11) * 0x1F25);
    }
    (ver as u32) << 12 | rem
}

fn data_order(size: usize, func: &[bool]) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut right = size as i32 - 1;
    while right >= 1 {
        if right == 6 {
            right = 5;
        }
        for vert in 0..size {
            for j in 0..2 {
                let x = (right - j) as usize;
                let upward = ((right + 1) & 2) == 0;
                let y = if upward { size - 1 - vert } else { vert };
                if !func[y * size + x] {
                    out.push((x, y));
                }
            }
        }
        right -= 2;
    }
    out
}

fn masked(mask: u8, x: usize, y: usize) -> bool {
    match mask {
        0 => (x + y) % 2 == 0,
        1 => y % 2 == 0,
        2 => x % 3 == 0,
        3 => (x + y) % 3 == 0,
        4 => (x / 3 + y / 2) % 2 == 0,
        5 => x * y % 2 + x * y % 3 == 0,
        6 => (x * y % 2 + x * y % 3) % 2 == 0,
        _ => ((x + y) % 2 + x * y % 3) % 2 == 0,
    }
}

fn place(ver: usize, codewords: &[u8], mask: u8) -> Code {
    let size = ver * 4 + 17;
    let (mut m, mut func) = skeleton(ver);
    for (i, (x, y)) in data_order(size, &func).into_iter().enumerate() {
        let bit = i < codewords.len() * 8 && (codewords[i >> 3] >> (7 - (i & 7))) & 1 == 1;
        m[y * size + x] = bit ^ masked(mask, x, y);
    }
    draw_format(&mut m, &mut func, size, mask);
    Code { size, modules: m, mask: Some(mask) }
}

fn draw_format(m: &mut [bool], func: &mut [bool], size: usize, mask: u8) {
    let bits = format_word((0b01u32 << 3) | u32::from(mask));
    let (one, two) = format_spots(size);
    for i in 0..15 {
        for (x, y) in [one[i], two[i]] {
            m[y * size + x] = (bits >> i) & 1 == 1;
            func[y * size + x] = true;
        }
    }
    m[(size - 8) * size + 8] = true;
    func[(size - 8) * size + 8] = true;
}

fn format_word(data: u32) -> u32 {
    let mut rem = data;
    for _ in 0..10 {
        rem = (rem << 1) ^ ((rem >> 9) * 0x537);
    }
    ((data << 10) | rem) ^ 0x5412
}

fn format_spots(size: usize) -> ([(usize, usize); 15], [(usize, usize); 15]) {
    let mut one = [(0, 0); 15];
    let mut two = [(0, 0); 15];
    for i in 0..15 {
        one[i] = match i {
            0..=5 => (8, i),
            6 => (8, 7),
            7 => (8, 8),
            8 => (7, 8),
            _ => (14 - i, 8),
        };
        two[i] = if i < 8 { (size - 1 - i, 8) } else { (8, size - 15 + i) };
    }
    (one, two)
}

pub fn penalty(c: &Code) -> u32 {
    let n = c.size;
    let at = |x: usize, y: usize| c.dark(x, y);
    let mut p: u32 = 0;
    for horizontal in [true, false] {
        for a in 0..n {
            let cell = |b: usize| if horizontal { at(b, a) } else { at(a, b) };
            let mut run = 1usize;
            for b in 1..n {
                if cell(b) == cell(b - 1) {
                    run += 1;
                } else {
                    if run >= 5 {
                        p += 3 + (run - 5) as u32;
                    }
                    run = 1;
                }
            }
            if run >= 5 {
                p += 3 + (run - 5) as u32;
            }
            let line: Vec<bool> = std::iter::repeat_n(false, 4).chain((0..n).map(cell)).chain(std::iter::repeat_n(false, 4)).collect();
            let core = [true, false, true, true, true, false, true];
            for s in 0..=line.len() - 7 {
                if line[s..s + 7] != core {
                    continue;
                }
                let light_before = s >= 4 && line[s - 4..s].iter().all(|x| !x);
                let light_after = s + 11 <= line.len() && line[s + 7..s + 11].iter().all(|x| !x);
                if light_before || light_after {
                    p += 40;
                }
            }
        }
    }
    for y in 0..n - 1 {
        for x in 0..n - 1 {
            let c0 = at(x, y);
            if c0 == at(x + 1, y) && c0 == at(x, y + 1) && c0 == at(x + 1, y + 1) {
                p += 3;
            }
        }
    }
    let dark = c.modules.iter().filter(|d| **d).count();
    let total = n * n;
    let k = ((dark * 20).abs_diff(total * 10)).div_ceil(total).saturating_sub(1);
    p + (k as u32) * 10
}

pub const WHY_SIZE: &str = "size";
pub const WHY_FORMAT: &str = "format";
pub const WHY_LEVEL: &str = "level";
pub const WHY_VERSION: &str = "version";
pub const WHY_DAMAGED: &str = "damaged";
pub const WHY_MODE: &str = "mode";

pub fn decode(c: &Code) -> Result<Vec<u8>, &'static str> {
    decode_with(c, false)
}

pub fn decode_strict(c: &Code) -> Result<Vec<u8>, &'static str> {
    decode_with(c, true)
}

fn decode_with(c: &Code, strict: bool) -> Result<Vec<u8>, &'static str> {
    let size = c.size;
    if size < 21 || size > 177 || size % 4 != 1 {
        return Err(WHY_SIZE);
    }
    let ver = (size - 17) / 4;
    let (one, two) = format_spots(size);
    let read = |spots: &[(usize, usize); 15]| spots.iter().enumerate().fold(0u32, |a, (i, &(x, y))| a | (u32::from(c.dark(x, y)) << i));
    let (fa, fb) = (read(&one), read(&two));
    let mut best: Option<(u32, u32)> = None;
    for data in 0..32u32 {
        let w = format_word(data);
        let d = (w ^ fa).count_ones().min((w ^ fb).count_ones());
        if best.is_none_or(|(bd, _)| d < bd) {
            best = Some((d, data));
        }
    }
    let data = match best {
        Some((d, data)) if d <= 3 => data,
        _ => return Err(WHY_FORMAT),
    };
    if data >> 3 != 0b01 {
        return Err(WHY_LEVEL);
    }
    let mask = (data & 7) as u8;
    if ver >= 7 && version_read(c) != Some(ver) {
        return Err(WHY_VERSION);
    }
    let (_, func) = skeleton(ver);
    let raw = raw_modules(ver) / 8;
    let mut words = vec![0u8; raw];
    for (i, (x, y)) in data_order(size, &func).into_iter().enumerate().take(raw * 8) {
        if unmasked(c.dark(x, y), mask, x, y) {
            words[i >> 3] |= 0x80 >> (i & 7);
        }
    }
    let payload = deinterleave(ver, &words, strict)?;
    parse_bytes(ver, &payload)
}

fn unmasked(dark: bool, mask: u8, x: usize, y: usize) -> bool {
    dark ^ masked(mask, x, y)
}


fn version_read(c: &Code) -> Option<usize> {
    let size = c.size;
    let (mut a, mut b) = (0u32, 0u32);
    for i in 0..18 {
        let (p, q) = (size - 11 + i % 3, i / 3);
        a |= u32::from(c.dark(p, q)) << i;
        b |= u32::from(c.dark(q, p)) << i;
    }
    (7..=40).map(|v| (version_bits(v), v)).map(|(w, v)| ((w ^ a).count_ones().min((w ^ b).count_ones()), v)).filter(|(d, _)| *d <= 3).min().map(|(_, v)| v)
}

fn deinterleave(ver: usize, words: &[u8], strict: bool) -> Result<Vec<u8>, &'static str> {
    let blocks = BLOCKS[ver];
    let ecc = ECC_PER_BLOCK[ver];
    let raw = raw_modules(ver) / 8;
    let short = blocks - raw % blocks;
    let short_len = raw / blocks;
    let mut bs: Vec<Vec<u8>> = vec![Vec::new(); blocks];
    let mut k = 0;
    for i in 0..=short_len {
        for (j, b) in bs.iter_mut().enumerate() {
            if i == short_len - ecc && j < short {
                continue;
            }
            b.push(words[k]);
            k += 1;
        }
    }
    let mut out = Vec::new();
    for mut b in bs {
        if strict {
            rs_check(&b, ecc)?;
        } else {
            rs_correct(&mut b, ecc)?;
        }
        out.extend_from_slice(&b[..b.len() - ecc]);
    }
    Ok(out)
}

fn gf_tables() -> ([u8; 512], [u8; 256]) {
    let mut exp = [0u8; 512];
    let mut log = [0u8; 256];
    let mut x: u16 = 1;
    for i in 0..255 {
        exp[i] = x as u8;
        log[x as usize] = i as u8;
        x <<= 1;
        if x & 0x100 != 0 {
            x ^= 0x11D;
        }
    }
    for i in 255..512 {
        exp[i] = exp[i - 255];
    }
    (exp, log)
}

fn rs_check(block: &[u8], ecc: usize) -> Result<(), &'static str> {
    let (exp, log) = gf_tables();
    let mul = |a: u8, b: u8| if a == 0 || b == 0 { 0 } else { exp[log[a as usize] as usize + log[b as usize] as usize] };
    let clean = (0..ecc).all(|j| block.iter().fold(0u8, |acc, c| mul(acc, exp[j]) ^ c) == 0);
    if clean { Ok(()) } else { Err(WHY_DAMAGED) }
}

fn rs_correct(block: &mut [u8], ecc: usize) -> Result<(), &'static str> {
    let (exp, log) = gf_tables();
    let mul = |a: u8, b: u8| if a == 0 || b == 0 { 0 } else { exp[log[a as usize] as usize + log[b as usize] as usize] };
    let div = |a: u8, b: u8| if a == 0 { 0 } else { exp[(log[a as usize] as usize + 255 - log[b as usize] as usize) % 255] };
    let eval_hi = |p: &[u8], x: u8| p.iter().fold(0u8, |acc, c| mul(acc, x) ^ c);
    let eval_lo = |p: &[u8], x: u8| p.iter().rev().fold(0u8, |acc, c| mul(acc, x) ^ c);
    let syn: Vec<u8> = (0..ecc).map(|j| eval_hi(block, exp[j])).collect();
    if syn.iter().all(|s| *s == 0) {
        return Ok(());
    }
    let mut lambda = vec![1u8];
    let mut prev = vec![1u8];
    let (mut l, mut m, mut bb) = (0usize, 1usize, 1u8);
    for n in 0..ecc {
        let mut d = syn[n];
        for i in 1..=l.min(lambda.len() - 1) {
            d ^= mul(lambda[i], syn[n - i]);
        }
        if d == 0 {
            m += 1;
            continue;
        }
        let coef = div(d, bb);
        let old = lambda.clone();
        if lambda.len() < prev.len() + m {
            lambda.resize(prev.len() + m, 0);
        }
        for (i, p) in prev.iter().enumerate() {
            lambda[i + m] ^= mul(coef, *p);
        }
        if 2 * l <= n {
            l = n + 1 - l;
            prev = old;
            bb = d;
            m = 1;
        } else {
            m += 1;
        }
    }
    while lambda.len() > 1 && lambda[lambda.len() - 1] == 0 {
        lambda.pop();
    }
    if l * 2 > ecc || lambda.len() - 1 != l {
        return Err(WHY_DAMAGED);
    }
    let mut omega = vec![0u8; ecc];
    for (i, s) in syn.iter().enumerate() {
        for (j, c) in lambda.iter().enumerate() {
            if i + j < ecc {
                omega[i + j] ^= mul(*s, *c);
            }
        }
    }
    let deriv: Vec<u8> = lambda.iter().enumerate().skip(1).map(|(i, c)| if i % 2 == 1 { *c } else { 0 }).collect();
    let n = block.len();
    let mut found = 0;
    for p in 0..n {
        let deg = n - 1 - p;
        let x = exp[deg % 255];
        let xinv = exp[(255 - deg % 255) % 255];
        if eval_lo(&lambda, xinv) != 0 {
            continue;
        }
        let den = eval_lo(&deriv, xinv);
        if den == 0 {
            return Err(WHY_DAMAGED);
        }
        block[p] ^= mul(x, div(eval_lo(&omega, xinv), den));
        found += 1;
    }
    if found != l || (0..ecc).any(|j| eval_hi(block, exp[j]) != 0) {
        return Err(WHY_DAMAGED);
    }
    Ok(())
}

fn parse_bytes(ver: usize, data: &[u8]) -> Result<Vec<u8>, &'static str> {
    let total = data.len() * 8;
    let mut pos = 0usize;
    let take = |pos: &mut usize, n: usize| -> Option<u32> {
        if *pos + n > total {
            return None;
        }
        let mut v = 0u32;
        for _ in 0..n {
            v = (v << 1) | u32::from((data[*pos >> 3] >> (7 - (*pos & 7))) & 1);
            *pos += 1;
        }
        Some(v)
    };
    let mut out = Vec::new();
    loop {
        match take(&mut pos, 4) {
            None | Some(0) => return Ok(out),
            Some(0b0100) => {
                let n = take(&mut pos, if ver < 10 { 8 } else { 16 }).ok_or(WHY_MODE)? as usize;
                for _ in 0..n {
                    out.push(take(&mut pos, 8).ok_or(WHY_MODE)? as u8);
                }
            }
            Some(_) => return Err(WHY_MODE),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capacities_follow_the_standard_table() {
        assert_eq!(capacity(1), 17);
        assert_eq!(capacity(10), 271);
        assert_eq!(capacity(40), 2953);
        assert!(make(&vec![b'a'; 2953]).is_ok());
        assert_eq!(make(&vec![b'a'; 2954]), Err(NotMade::TooLong));
    }

    #[test]
    fn every_version_reads_back_at_both_its_ends() {
        for v in 1..=40 {
            let lo = if v == 1 { 0 } else { capacity(v - 1) + 1 };
            for n in [lo, capacity(v)] {
                let bytes: Vec<u8> = (0..n).map(|i| (i * 7 + v) as u8).collect();
                let code = make(&bytes).unwrap_or_else(|e| panic!("v{v} n{n}: {e:?}"));
                assert_eq!((code.version(), code.size), (v, 17 + 4 * v), "n{n}");
                assert_eq!(decode_strict(&code), Ok(bytes), "v{v} n{n}");
            }
        }
    }

    #[test]
    fn the_mask_taken_scores_lowest_and_every_mask_reads_back() {
        for payload in [b"galeed-pass:A".to_vec(), vec![0u8; 200], (0..=255u8).collect::<Vec<u8>>()] {
            let chosen = make(&payload).expect("made");
            let scores: Vec<u32> = (0..8).map(|k| penalty(&make_with_mask(&payload, k).expect("reads back"))).collect();
            let best = (0..8u8).min_by_key(|k| (scores[*k as usize], *k)).expect("eight");
            assert_eq!(chosen.mask(), Some(best), "{scores:?}");
            for k in 0..8u8 {
                assert_eq!(decode_strict(&make_with_mask(&payload, k).expect("made")), Ok(payload.clone()), "mask {k}");
            }
        }
    }

    #[test]
    fn the_penalty_is_the_standards_four_rules() {
        let grid = |f: &dyn Fn(usize, usize) -> bool| Code::from_modules(21, (0..21 * 21).map(|i| f(i % 21, i / 21)).collect()).unwrap();
        assert_eq!(penalty(&grid(&|_, _| false)), 798 + 1200 + 90);
        assert_eq!(penalty(&grid(&|x, y| (x + y) % 2 == 0)), 0);
        let core = [true, false, true, true, true, false, true];
        let one = grid(&|x, y| y == 10 && (4..11).contains(&x) && core[x - 4]);
        assert_eq!(penalty(&one), 772 + 1152 + 40 + 90);
    }

    #[test]
    fn one_module_off_is_caught_by_the_strict_reading() {
        let d: Vec<u8> = (0..120).map(|i| (i * 11) as u8).collect();
        let c = make(&d).unwrap();
        let (_, func) = skeleton(c.version());
        let (x, y) = data_order(c.size, &func)[5];
        let mut m = c.modules.clone();
        m[y * c.size + x] ^= true;
        let bad = Code::from_modules(c.size, m).unwrap();
        assert_eq!(decode_strict(&bad), Err(WHY_DAMAGED));
        assert_eq!(decode(&bad), Ok(d.clone()), "纠错读者照读得回");
        assert_eq!(checked(bad, &d), Err(NotMade::SelfCheck), "严读不过即不交出");
    }

    #[test]
    fn a_known_small_code_has_its_finders() {
        let c = encode(b"galeed").unwrap();
        assert_eq!(c.size, 21);
        for (x, y) in [(0, 0), (6, 0), (0, 6), (14, 0), (0, 14)] {
            assert!(c.dark(x, y), "定位图形那一角");
        }
    }

    #[test]
    fn what_is_encoded_decodes_back_across_versions() {
        for n in [0usize, 1, 17, 18, 100, 271, 272, 600, 1500, 2953] {
            let d: Vec<u8> = (0..n).map(|i| (i * 31 + 7) as u8).collect();
            let c = encode(&d).unwrap();
            assert_eq!(decode(&c).unwrap(), d, "n={n}");
        }
    }

    #[test]
    fn damaged_modules_within_the_budget_are_corrected() {
        let d: Vec<u8> = (0..400).map(|i| (i * 13) as u8).collect();
        let c = encode(&d).unwrap();
        let (_, func) = skeleton((c.size - 17) / 4);
        let spots = data_order(c.size, &func);
        let mut m = c.modules.clone();
        for k in [0usize, 1, 2, 3, 900, 2500] {
            let (x, y) = spots[k];
            m[y * c.size + x] ^= true;
        }
        let bad = Code::from_modules(c.size, m).unwrap();
        assert_eq!(decode(&bad).unwrap(), d);
    }

    #[test]
    fn a_wiped_code_is_named_not_guessed() {
        let c = encode(b"galeed pass").unwrap();
        let blank = Code::from_modules(c.size, vec![false; c.size * c.size]).unwrap();
        assert_eq!(decode(&blank), Err(WHY_FORMAT));
        assert!(Code::from_modules(22, vec![false; 22 * 22]).is_none());
    }
}
