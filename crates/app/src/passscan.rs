use crate::desk_qr as qr;

const IMAGE_SUBTYPE: &str = "/Image";

pub const WHY_UNKNOWN_FILE: &str = "unknown-file";
pub const WHY_NO_CODE: &str = "no-code";

pub fn from_file(bytes: &[u8]) -> Result<Vec<u8>, &'static str> {
    if bytes.starts_with(b"%PDF") {
        return from_pdf(bytes);
    }
    from_image(bytes)
}

pub fn from_image(bytes: &[u8]) -> Result<Vec<u8>, &'static str> {
    let img = image::load_from_memory(bytes).map_err(|_| WHY_UNKNOWN_FILE)?;
    let area = u64::from(img.width()) * u64::from(img.height());
    let img = if area > MAX_PIXELS as u64 {
        let k = (MAX_PIXELS as f64 / area as f64).sqrt();
        img.thumbnail((f64::from(img.width()) * k) as u32, (f64::from(img.height()) * k) as u32)
    } else {
        img
    }
    .to_luma8();
    let (w, h) = (img.width() as usize, img.height() as usize);
    from_luma(w, h, img.as_raw())
}

fn better(a: &'static str, b: &'static str) -> &'static str {
    if a == WHY_NO_CODE || a == WHY_UNKNOWN_FILE {
        b
    } else {
        a
    }
}

pub fn from_pdf(bytes: &[u8]) -> Result<Vec<u8>, &'static str> {
    let streams = pdf_streams(bytes);
    let mut why = WHY_NO_CODE;
    for (dict, data) in streams.iter().filter(|(d, _)| d.contains(IMAGE_SUBTYPE)) {
        match pdf_image(dict, data).map(|(w, h, l)| from_luma(w, h, &l)) {
            Some(Ok(p)) => return Ok(p),
            Some(Err(e)) => why = better(why, e),
            None => {}
        }
    }
    match vector(&streams) {
        Ok(p) => Ok(p),
        Err(e) => Err(better(why, e)),
    }
}

fn vector(streams: &[(String, Vec<u8>)]) -> Result<Vec<u8>, &'static str> {
    let rects: Vec<(f64, f64, f64, f64)> = streams.iter().filter(|(d, _)| !d.contains(IMAGE_SUBTYPE)).flat_map(|(_, data)| filled_rects(data)).collect();
    from_rects(&rects)
}


fn pdf_streams(pdf: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut out = Vec::new();
    let mut at = 0usize;
    while let Some(k) = find(&pdf[at..], b"stream") {
        let kw = at + k;
        at = kw + 6;
        let before = String::from_utf8_lossy(&pdf[kw.saturating_sub(4096)..kw]).to_string();
        if !before.trim_end().ends_with(">>") {
            continue;
        }
        let dict = match before.rfind(" obj") {
            Some(i) => before[i..].to_string(),
            None => before,
        };
        let mut start = at;
        if pdf.get(start) == Some(&b'\r') {
            start += 1;
        }
        if pdf.get(start) == Some(&b'\n') {
            start += 1;
        }
        let Some(e) = find(&pdf[start..], b"endstream") else { break };
        let mut end = start + e;
        let length = dict_int(&dict, "/Length").map(|n| n as usize);
        if let Some(n) = length.filter(|n| start + n <= end) {
            end = start + n;
        }
        let raw = &pdf[start..end];
        at = start + e + 9;
        let data = if dict.contains("/FlateDecode") {
            match miniz_oxide::inflate::decompress_to_vec_zlib(raw) {
                Ok(d) => d,
                Err(_) => continue,
            }
        } else {
            raw.to_vec()
        };
        out.push((dict, data));
    }
    out
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

fn dict_int(dict: &str, key: &str) -> Option<u64> {
    let i = dict.find(key)? + key.len();
    let rest = dict[i..].trim_start();
    let num: String = rest.chars().take_while(char::is_ascii_digit).collect();
    let after = rest[num.len()..].trim_start();
    if after.starts_with("0 R") || num.is_empty() {
        return None;
    }
    num.parse().ok()
}

const MAX_PIXELS: usize = 1 << 26;

fn pixels(w: usize, h: usize) -> Option<usize> {
    w.checked_mul(h).filter(|n| *n <= MAX_PIXELS)
}

fn pdf_image(dict: &str, data: &[u8]) -> Option<(usize, usize, Vec<u8>)> {
    if dict.contains("/DCTDecode") {
        let img = image::load_from_memory_with_format(data, image::ImageFormat::Jpeg).ok()?.to_luma8();
        return Some((img.width() as usize, img.height() as usize, img.into_raw()));
    }
    let (w, h) = (dict_int(dict, "/Width")? as usize, dict_int(dict, "/Height")? as usize);
    let bpc = dict_int(dict, "/BitsPerComponent").unwrap_or(8) as usize;
    if w == 0 || h == 0 || !(bpc == 1 || bpc == 8) {
        return None;
    }
    let area = pixels(w, h)?;
    let comps = if dict.contains("/DeviceRGB") {
        3
    } else if dict.contains("/DeviceCMYK") {
        4
    } else if dict.contains("/DeviceGray") || bpc == 1 {
        1
    } else {
        let per = data.len() / area;
        if [1, 3, 4].contains(&per) { per } else { return None }
    };
    let row_bytes = (w * comps * bpc).div_ceil(8);
    let need = row_bytes.checked_mul(h)?;
    let predicted = dict_int(dict, "/Predictor").is_some_and(|p| p >= 10);
    let rows = if predicted { unpredict(data, row_bytes, (comps * bpc).div_ceil(8))? } else { data.to_vec() };
    if rows.len() < need {
        return None;
    }
    let mut luma = vec![0u8; area];
    for y in 0..h {
        let r = &rows[y * row_bytes..(y + 1) * row_bytes];
        for x in 0..w {
            luma[y * w + x] = if bpc == 1 {
                if (r[x / 8] >> (7 - x % 8)) & 1 == 1 { 255 } else { 0 }
            } else {
                match comps {
                    1 => r[x],
                    3 => ((u32::from(r[3 * x]) * 30 + u32::from(r[3 * x + 1]) * 59 + u32::from(r[3 * x + 2]) * 11) / 100) as u8,
                    _ => 255u8.saturating_sub(r[4 * x].max(r[4 * x + 1]).max(r[4 * x + 2]).saturating_add(r[4 * x + 3])),
                }
            };
        }
    }
    Some((w, h, luma))
}

fn unpredict(data: &[u8], row: usize, bpp: usize) -> Option<Vec<u8>> {
    let mut out: Vec<u8> = Vec::with_capacity(data.len());
    let mut prev = vec![0u8; row];
    for chunk in data.chunks(row + 1) {
        if chunk.len() < row + 1 {
            break;
        }
        let (f, line) = (chunk[0], &chunk[1..]);
        let mut cur = vec![0u8; row];
        for i in 0..row {
            let a = if i >= bpp { cur[i - bpp] } else { 0 };
            let b = prev[i];
            let c = if i >= bpp { prev[i - bpp] } else { 0 };
            cur[i] = line[i].wrapping_add(match f {
                0 => 0,
                1 => a,
                2 => b,
                3 => ((u16::from(a) + u16::from(b)) / 2) as u8,
                4 => {
                    let p = i16::from(a) + i16::from(b) - i16::from(c);
                    let (pa, pb, pc) = ((p - i16::from(a)).abs(), (p - i16::from(b)).abs(), (p - i16::from(c)).abs());
                    if pa <= pb && pa <= pc {
                        a
                    } else if pb <= pc {
                        b
                    } else {
                        c
                    }
                }
                _ => return None,
            });
        }
        out.extend_from_slice(&cur);
        prev = cur;
    }
    Some(out)
}

fn filled_rects(data: &[u8]) -> Vec<(f64, f64, f64, f64)> {
    let mut out = Vec::new();
    let mut nums: Vec<f64> = Vec::new();
    let mut pending: Vec<(f64, f64, f64, f64)> = Vec::new();
    let mut ctm = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
    let mut saved: Vec<[f64; 6]> = Vec::new();
    let text = String::from_utf8_lossy(data);
    let mut chars = text.chars().peekable();
    let mut tok = String::new();
    let flush = |tok: &mut String, nums: &mut Vec<f64>, pending: &mut Vec<(f64, f64, f64, f64)>, out: &mut Vec<(f64, f64, f64, f64)>, ctm: &mut [f64; 6], saved: &mut Vec<[f64; 6]>| {
        if tok.is_empty() {
            return;
        }
        if let Ok(n) = tok.parse::<f64>() {
            nums.push(n);
        } else {
            match tok.as_str() {
                "re" if nums.len() >= 4 => {
                    let k = nums.len();
                    let (x, y, w, h) = (nums[k - 4], nums[k - 3], nums[k - 2], nums[k - 1]);
                    let at = |px: f64, py: f64| (ctm[0] * px + ctm[2] * py + ctm[4], ctm[1] * px + ctm[3] * py + ctm[5]);
                    let (a, b) = (at(x, y), at(x + w, y + h));
                    pending.push((a.0.min(b.0), a.1.min(b.1), (a.0 - b.0).abs(), (a.1 - b.1).abs()));
                }
                "f" | "F" | "f*" | "B" | "B*" | "b" | "b*" => out.append(pending),
                "n" | "S" | "s" => pending.clear(),
                "cm" if nums.len() >= 6 => {
                    let k = nums.len();
                    let m = [nums[k - 6], nums[k - 5], nums[k - 4], nums[k - 3], nums[k - 2], nums[k - 1]];
                    *ctm = [
                        m[0] * ctm[0] + m[1] * ctm[2],
                        m[0] * ctm[1] + m[1] * ctm[3],
                        m[2] * ctm[0] + m[3] * ctm[2],
                        m[2] * ctm[1] + m[3] * ctm[3],
                        m[4] * ctm[0] + m[5] * ctm[2] + ctm[4],
                        m[4] * ctm[1] + m[5] * ctm[3] + ctm[5],
                    ];
                }
                "q" => saved.push(*ctm),
                "Q" => *ctm = saved.pop().unwrap_or([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]),
                _ => {}
            }
            nums.clear();
        }
        tok.clear();
    };
    while let Some(c) = chars.next() {
        match c {
            '(' => {
                flush(&mut tok, &mut nums, &mut pending, &mut out, &mut ctm, &mut saved);
                let mut depth = 1;
                while let Some(d) = chars.next() {
                    match d {
                        '\\' => {
                            chars.next();
                        }
                        '(' => depth += 1,
                        ')' => {
                            depth -= 1;
                            if depth == 0 {
                                break;
                            }
                        }
                        _ => {}
                    }
                }
                nums.clear();
            }
            '<' if chars.peek() != Some(&'<') => {
                flush(&mut tok, &mut nums, &mut pending, &mut out, &mut ctm, &mut saved);
                for d in chars.by_ref() {
                    if d == '>' {
                        break;
                    }
                }
                nums.clear();
            }
            c if c.is_whitespace() || "[]<>{}/".contains(c) => flush(&mut tok, &mut nums, &mut pending, &mut out, &mut ctm, &mut saved),
            c => tok.push(c),
        }
    }
    flush(&mut tok, &mut nums, &mut pending, &mut out, &mut ctm, &mut saved);
    out
}

fn from_rects(rects: &[(f64, f64, f64, f64)]) -> Result<Vec<u8>, &'static str> {
    let squares: Vec<&(f64, f64, f64, f64)> = rects.iter().filter(|r| r.2 > 0.0 && (r.2 - r.3).abs() <= 0.02 * r.2.max(r.3)).collect();
    if squares.len() < 3 * 49 {
        return Err(WHY_NO_CODE);
    }
    let mut sides: Vec<f64> = squares.iter().map(|r| r.2).collect();
    sides.sort_by(f64::total_cmp);
    let (mut best, mut best_n, mut i) = (0.0, 0usize, 0usize);
    while i < sides.len() {
        let j = sides[i..].iter().take_while(|s| **s <= sides[i] * 1.02).count();
        if j > best_n {
            best_n = j;
            best = sides[i + j / 2];
        }
        i += j;
    }
    let cells: Vec<&&(f64, f64, f64, f64)> = squares.iter().filter(|r| (r.2 - best).abs() <= 0.02 * best).collect();
    let min_x = cells.iter().map(|r| r.0).fold(f64::INFINITY, f64::min);
    let min_y = cells.iter().map(|r| r.1).fold(f64::INFINITY, f64::min);
    let max_x = cells.iter().map(|r| r.0 + r.2).fold(f64::NEG_INFINITY, f64::max);
    let max_y = cells.iter().map(|r| r.1 + r.3).fold(f64::NEG_INFINITY, f64::max);
    let est = ((max_x - min_x) / best).round() as usize;
    let size = snap(est);
    if size < 21 || size > 177 || ((max_y - min_y) / best).round() as usize != est {
        return Err(WHY_NO_CODE);
    }
    let cell = (max_x - min_x) / size as f64;
    let mut up = vec![false; size * size];
    for r in &cells {
        let (ix, iy) = (((r.0 - min_x) / cell).round() as usize, ((r.1 - min_y) / cell).round() as usize);
        if ix < size && iy < size {
            up[iy * size + ix] = true;
        }
    }
    let mut why = WHY_NO_CODE;
    let flips: [fn(usize, usize, usize) -> (usize, usize); 3] = [|s, x, y| (x, s - 1 - y), |_, x, y| (x, y), |s, x, y| (s - 1 - x, s - 1 - y)];
    for flip in flips {
        let mut m = vec![false; size * size];
        for iy in 0..size {
            for ix in 0..size {
                let (x, y) = flip(size, ix, iy);
                m[y * size + x] = up[iy * size + ix];
            }
        }
        match qr::Code::from_modules(size, m).ok_or(qr::WHY_SIZE).and_then(|c| qr::decode(&c)) {
            Ok(p) => return Ok(p),
            Err(e) => why = better(why, e),
        }
    }
    Err(why)
}

fn snap(est: usize) -> usize {
    let k = (est.saturating_sub(17) as f64 / 4.0).round() as usize;
    k * 4 + 17
}

struct Bits {
    w: usize,
    h: usize,
    dark: Vec<bool>,
}

impl Bits {
    fn at(&self, x: i64, y: i64) -> bool {
        x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h && self.dark[y as usize * self.w + x as usize]
    }
}

fn adaptive(w: usize, h: usize, luma: &[u8]) -> Bits {
    let mut sum = vec![0u64; (w + 1) * (h + 1)];
    for y in 0..h {
        let mut row = 0u64;
        for x in 0..w {
            row += u64::from(luma[y * w + x]);
            sum[(y + 1) * (w + 1) + x + 1] = sum[y * (w + 1) + x + 1] + row;
        }
    }
    let r = (w.min(h) / 16).max(4);
    let mut dark = vec![false; w * h];
    for y in 0..h {
        let (y0, y1) = (y.saturating_sub(r), (y + r + 1).min(h));
        for x in 0..w {
            let (x0, x1) = (x.saturating_sub(r), (x + r + 1).min(w));
            let s = sum[y1 * (w + 1) + x1] + sum[y0 * (w + 1) + x0] - sum[y0 * (w + 1) + x1] - sum[y1 * (w + 1) + x0];
            let n = ((y1 - y0) * (x1 - x0)) as u64;
            dark[y * w + x] = (u64::from(luma[y * w + x]) + 8) * 100 * n <= s * 95;
        }
    }
    Bits { w, h, dark }
}

fn global(w: usize, h: usize, luma: &[u8]) -> Bits {
    let (lo, hi) = luma.iter().fold((255u8, 0u8), |(a, b), p| (a.min(*p), b.max(*p)));
    let mid = (u16::from(lo) + u16::from(hi)) / 2;
    Bits { w, h, dark: luma.iter().map(|p| u16::from(*p) < mid).collect() }
}

pub fn from_luma(w: usize, h: usize, luma: &[u8]) -> Result<Vec<u8>, &'static str> {
    if w < 21 || h < 21 || pixels(w, h).is_none_or(|n| luma.len() < n) {
        return Err(WHY_NO_CODE);
    }
    let mut why = WHY_NO_CODE;
    for bits in [adaptive(w, h, luma), global(w, h, luma)] {
        match decode_bits(&bits) {
            Ok(p) => return Ok(p),
            Err(e) => why = better(why, e),
        }
    }
    Err(why)
}

#[derive(Clone, Copy, Debug)]
struct Pt {
    x: f64,
    y: f64,
}

#[derive(Clone, Copy, Debug)]
struct Finder {
    at: Pt,
    module: f64,
    hits: usize,
}

fn ratio_ok(c: [f64; 5]) -> bool {
    let total: f64 = c.iter().sum();
    if total < 7.0 {
        return false;
    }
    let m = total / 7.0;
    let tol = m * 0.6;
    (c[0] - m).abs() < tol && (c[1] - m).abs() < tol && (c[2] - 3.0 * m).abs() < 3.0 * tol && (c[3] - m).abs() < tol && (c[4] - m).abs() < tol
}

fn cross(b: &Bits, px: f64, py: f64, dx: i64, dy: i64) -> Option<(f64, f64)> {
    let (x, y) = (px.floor() as i64, py.floor() as i64);
    if !b.at(x, y) {
        return None;
    }
    let limit = (b.w.max(b.h)) as i64;
    let walk = |sign: i64| -> [f64; 3] {
        let mut c = [0f64; 3];
        let mut k = 0i64;
        for (slot, want) in [(0usize, true), (1, false), (2, true)] {
            while k.abs() < limit && b.at(x + sign * k * dx, y + sign * k * dy) == want {
                c[slot] += 1.0;
                k += 1;
            }
        }
        c
    };
    let (back, fwd) = (walk(-1), walk(1));
    let center = back[0] + fwd[0] - 1.0;
    let c = [back[2], back[1], center, fwd[1], fwd[2]];
    if c.iter().any(|v| *v == 0.0) || !ratio_ok(c) {
        return None;
    }
    let base = if dx == 1 { x } else { y } as f64;
    let mid = base + (fwd[0] - back[0] + 1.0) / 2.0;
    Some((mid, c.iter().sum()))
}

fn finders(b: &Bits) -> Vec<Finder> {
    let mut out: Vec<Finder> = Vec::new();
    let step = (b.h / 800).max(1);
    for y in (0..b.h).step_by(step) {
        let mut runs: Vec<(usize, usize, bool)> = Vec::new();
        for x in 0..b.w {
            let d = b.dark[y * b.w + x];
            match runs.last_mut() {
                Some(r) if r.2 == d => r.1 += 1,
                _ => runs.push((x, 1, d)),
            }
        }
        for i in 0..runs.len().saturating_sub(4) {
            if !runs[i].2 {
                continue;
            }
            let c = [runs[i].1, runs[i + 1].1, runs[i + 2].1, runs[i + 3].1, runs[i + 4].1].map(|n| n as f64);
            if !ratio_ok(c) {
                continue;
            }
            let cx = runs[i + 2].0 as f64 + runs[i + 2].1 as f64 / 2.0;
            let Some((cy, vt)) = cross(b, cx, y as f64 + 0.5, 0, 1) else { continue };
            let Some((cx, ht)) = cross(b, cx, cy, 1, 0) else { continue };
            let module = (vt + ht) / 14.0;
            let at = Pt { x: cx, y: cy };
            match out.iter_mut().find(|f| (f.at.x - at.x).abs() < 1.5 * f.module.max(module) && (f.at.y - at.y).abs() < 1.5 * f.module.max(module)) {
                Some(f) => {
                    let n = f.hits as f64;
                    f.at = Pt { x: (f.at.x * n + at.x) / (n + 1.0), y: (f.at.y * n + at.y) / (n + 1.0) };
                    f.module = (f.module * n + module) / (n + 1.0);
                    f.hits += 1;
                }
                None => out.push(Finder { at, module, hits: 1 }),
            }
        }
    }
    out
}

fn dist(a: Pt, b: Pt) -> f64 {
    ((a.x - b.x).powi(2) + (a.y - b.y).powi(2)).sqrt()
}

fn triple(fs: &[Finder]) -> Option<(Finder, Finder, Finder)> {
    let mut c: Vec<Finder> = fs.iter().filter(|f| f.hits >= 2).copied().collect();
    if c.len() < 3 {
        c = fs.to_vec();
    }
    c.sort_by(|a, b| b.hits.cmp(&a.hits));
    c.truncate(12);
    let mut best: Option<(f64, (Finder, Finder, Finder))> = None;
    for i in 0..c.len() {
        for j in i + 1..c.len() {
            for k in j + 1..c.len() {
                let t = [c[i], c[j], c[k]];
                let ms: Vec<f64> = t.iter().map(|f| f.module).collect();
                let (mlo, mhi) = (ms.iter().copied().fold(f64::INFINITY, f64::min), ms.iter().copied().fold(0.0, f64::max));
                if mhi > 1.5 * mlo {
                    continue;
                }
                let d = [dist(t[1].at, t[2].at), dist(t[0].at, t[2].at), dist(t[0].at, t[1].at)];
                let corner = (0..3).max_by(|a, b| d[*a].total_cmp(&d[*b]))?;
                let (p, q) = ((corner + 1) % 3, (corner + 2) % 3);
                let (l1, l2, hyp) = (dist(t[corner].at, t[p].at), dist(t[corner].at, t[q].at), d[corner]);
                if l1.min(l2) < 14.0 * mlo {
                    continue;
                }
                let legs = l1.max(l2) / l1.min(l2);
                let pyth = (hyp * hyp - l1 * l1 - l2 * l2).abs() / (hyp * hyp);
                if legs > 1.3 || pyth > 0.2 {
                    continue;
                }
                let score = (legs - 1.0) + pyth + (mhi / mlo - 1.0);
                let (tl, a, b) = (t[corner], t[p], t[q]);
                let cross = (a.at.x - tl.at.x) * (b.at.y - tl.at.y) - (a.at.y - tl.at.y) * (b.at.x - tl.at.x);
                let (tr, bl) = if cross > 0.0 { (a, b) } else { (b, a) };
                if best.as_ref().is_none_or(|(s, _)| score < *s) {
                    best = Some((score, (tl, tr, bl)));
                }
            }
        }
    }
    best.map(|(_, t)| t)
}

enum Map {
    Affine { o: Pt, u: Pt, v: Pt, size: f64 },
    Persp([f64; 8]),
}

impl Map {
    fn at(&self, gx: f64, gy: f64) -> Pt {
        match self {
            Map::Affine { o, u, v, size } => {
                let (a, b) = ((gx - 3.5) / (size - 7.0), (gy - 3.5) / (size - 7.0));
                Pt { x: o.x + a * u.x + b * v.x, y: o.y + a * u.y + b * v.y }
            }
            Map::Persp(h) => {
                let d = h[6] * gx + h[7] * gy + 1.0;
                Pt { x: (h[0] * gx + h[1] * gy + h[2]) / d, y: (h[3] * gx + h[4] * gy + h[5]) / d }
            }
        }
    }
}

fn homography(src: [Pt; 4], dst: [Pt; 4]) -> Option<[f64; 8]> {
    let mut a = [[0f64; 9]; 8];
    for i in 0..4 {
        let (x, y, u, v) = (src[i].x, src[i].y, dst[i].x, dst[i].y);
        a[2 * i] = [x, y, 1.0, 0.0, 0.0, 0.0, -x * u, -y * u, u];
        a[2 * i + 1] = [0.0, 0.0, 0.0, x, y, 1.0, -x * v, -y * v, v];
    }
    for col in 0..8 {
        let piv = (col..8).max_by(|p, q| a[*p][col].abs().total_cmp(&a[*q][col].abs()))?;
        if a[piv][col].abs() < 1e-12 {
            return None;
        }
        a.swap(col, piv);
        for r in 0..8 {
            if r != col {
                let f = a[r][col] / a[col][col];
                for k in col..9 {
                    a[r][k] -= f * a[col][k];
                }
            }
        }
    }
    let mut h = [0f64; 8];
    for i in 0..8 {
        h[i] = a[i][8] / a[i][i];
    }
    Some(h)
}

fn alignment(b: &Bits, affine: &Map, size: usize, module: f64) -> Option<Pt> {
    let e = affine.at(size as f64 - 6.5, size as f64 - 6.5);
    let o = affine.at(0.0, 0.0);
    let ux = affine.at(1.0, 0.0);
    let vy = affine.at(0.0, 1.0);
    let (u, v) = (Pt { x: ux.x - o.x, y: ux.y - o.y }, Pt { x: vy.x - o.x, y: vy.y - o.y });
    let r = (4.0 * module).ceil() as i64;
    let mut best = (0usize, Vec::new());
    for dy in -r..=r {
        for dx in -r..=r {
            let c = Pt { x: e.x + dx as f64, y: e.y + dy as f64 };
            let mut score = 0;
            for j in -2i64..=2 {
                for i in -2i64..=2 {
                    let want = i.abs().max(j.abs()) != 1;
                    let p = Pt { x: c.x + i as f64 * u.x + j as f64 * v.x, y: c.y + i as f64 * u.y + j as f64 * v.y };
                    if b.at(p.x.floor() as i64, p.y.floor() as i64) == want {
                        score += 1;
                    }
                }
            }
            if score > best.0 {
                best = (score, vec![c]);
            } else if score == best.0 {
                best.1.push(c);
            }
        }
    }
    if best.0 < 24 || best.1.is_empty() {
        return None;
    }
    let n = best.1.len() as f64;
    Some(Pt { x: best.1.iter().map(|p| p.x).sum::<f64>() / n, y: best.1.iter().map(|p| p.y).sum::<f64>() / n })
}

fn maps_for(b: &Bits, (tl, tr, bl): (Finder, Finder, Finder), size: usize, module: f64) -> Vec<Map> {
    let affine = Map::Affine { o: tl.at, u: Pt { x: tr.at.x - tl.at.x, y: tr.at.y - tl.at.y }, v: Pt { x: bl.at.x - tl.at.x, y: bl.at.y - tl.at.y }, size: size as f64 };
    let mut maps = Vec::new();
    if size > 21 {
        if let Some(a) = alignment(b, &affine, size, module) {
            let s = size as f64;
            let src = [Pt { x: 3.5, y: 3.5 }, Pt { x: s - 3.5, y: 3.5 }, Pt { x: 3.5, y: s - 3.5 }, Pt { x: s - 6.5, y: s - 6.5 }];
            if let Some(h) = homography(src, [tl.at, tr.at, bl.at, a]) {
                maps.push(Map::Persp(h));
            }
        }
    }
    maps.push(affine);
    maps
}


fn sample(b: &Bits, map: &Map, size: usize) -> Option<qr::Code> {
    let mut m = vec![false; size * size];
    for y in 0..size {
        for x in 0..size {
            let p = map.at(x as f64 + 0.5, y as f64 + 0.5);
            m[y * size + x] = b.at(p.x.floor() as i64, p.y.floor() as i64);
        }
    }
    qr::Code::from_modules(size, m)
}

fn decode_bits(b: &Bits) -> Result<Vec<u8>, &'static str> {
    let fs = finders(b);
    let (tl, tr, bl) = triple(&fs).ok_or(WHY_NO_CODE)?;
    let module = (tl.module + tr.module + bl.module) / 3.0;
    let est = ((dist(tl.at, tr.at) + dist(tl.at, bl.at)) / 2.0 / module).round() as usize + 7;
    let first = snap(est);
    let mut why = WHY_NO_CODE;
    for size in [first, first + 4, first.saturating_sub(4)] {
        if !(21..=177).contains(&size) {
            continue;
        }
        for map in &maps_for(b, (tl, tr, bl), size, module) {
            match sample(b, map, size).ok_or(qr::WHY_SIZE).and_then(|c| qr::decode(&c)) {
                Ok(p) => return Ok(p),
                Err(e) => why = better(why, e),
            }
        }
    }
    Err(why)
}

pub fn render_frame(code: &qr::Code, scale: usize, turn_deg: f64) -> (usize, usize, Vec<u8>) {
    let side = (code.size + 8) * scale;
    let diag = ((side * side * 2) as f64).sqrt().ceil() as usize + 2;
    let (w, h) = (diag, diag);
    let (cx, cy) = (w as f64 / 2.0, h as f64 / 2.0);
    let (s, c) = turn_deg.to_radians().sin_cos();
    let mut out = vec![255u8; w * h];
    for y in 0..h {
        for x in 0..w {
            let (dx, dy) = (x as f64 + 0.5 - cx, y as f64 + 0.5 - cy);
            let (u, v) = (c * dx + s * dy + side as f64 / 2.0, -s * dx + c * dy + side as f64 / 2.0);
            if u < 0.0 || v < 0.0 {
                continue;
            }
            let (gx, gy) = ((u / scale as f64) as usize, (v / scale as f64) as usize);
            if gx >= 4 && gy >= 4 && gx < code.size + 4 && gy < code.size + 4 && code.dark(gx - 4, gy - 4) {
                out[y * w + x] = 20;
            }
        }
    }
    (w, h, out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn payload(n: usize) -> Vec<u8> {
        let mut v = b"galeed-pass:".to_vec();
        v.extend((0..n).map(|i| b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_"[i * 7 % 64]));
        v
    }

    #[test]
    fn a_straight_frame_reads_back() {
        for n in [10usize, 300] {
            let p = payload(n);
            let code = qr::encode(&p).unwrap();
            let (w, h, l) = render_frame(&code, 4, 0.0);
            assert_eq!(from_luma(w, h, &l).unwrap(), p, "n={n}");
        }
    }

    #[test]
    fn a_turned_frame_reads_back() {
        let p = payload(200);
        let code = qr::encode(&p).unwrap();
        let (w, h, l) = render_frame(&code, 5, 17.0);
        assert_eq!(from_luma(w, h, &l).unwrap(), p);
    }

    #[test]
    fn a_blank_frame_names_no_code() {
        assert_eq!(from_luma(200, 200, &vec![255u8; 200 * 200]), Err(WHY_NO_CODE));
    }

    #[test]
    fn frame_sizes_from_the_file_cannot_wrap() {
        let dict = "<< /Width 8589934592 /Height 2147483648 /BitsPerComponent 8 /ColorSpace /DeviceGray >>";
        assert_eq!(pdf_image(dict, &[0u8; 64]), None);
        assert_eq!(from_luma(usize::MAX, 2, &[0u8; 64]), Err(WHY_NO_CODE));
    }

    #[test]
    fn a_png_reads_back() {
        let p = payload(120);
        let code = qr::encode(&p).unwrap();
        let (w, h, l) = render_frame(&code, 3, 0.0);
        let img = image::GrayImage::from_raw(w as u32, h as u32, l).unwrap();
        let mut png = Vec::new();
        img.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
        assert_eq!(from_file(&png).unwrap(), p);
    }

    #[test]
    fn the_vector_code_in_our_pdf_reads_back() {
        let p = payload(900);
        let code = qr::encode(&p).unwrap();
        let mut page = crate::pdf::Page::new(595.0, 842.0);
        let cell = 3.1;
        for y in 0..code.size {
            for x in 0..code.size {
                if code.dark(x, y) {
                    page.rect(40.0 + x as f32 * cell, 200.0 + (code.size - 1 - y) as f32 * cell, cell, cell);
                }
            }
        }
        page.text(40.0, 100.0, 11.0, "(1 2 3 4 re f) 验证人");
        let pdf = crate::pdf::write(&[page]);
        assert_eq!(from_file(&pdf).unwrap(), p);
    }

    #[test]
    fn neither_pdf_nor_image_is_named() {
        assert_eq!(from_file(b"hello"), Err(WHY_UNKNOWN_FILE));
    }
}
