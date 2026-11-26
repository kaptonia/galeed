use super::referral::{Client, Dues, Issued, Placed, Terms};
use super::*;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SeatFacts {
    pub chain: u64,
    pub contract: String,
    pub case_id: String,
    pub seat: u64,
    pub judge: String,
    pub parties: Vec<String>,
    pub block: u64,
    pub at: Option<u64>,
    pub venue: Result<bool, String>,
    pub track: Track,
    pub credited: u128,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Track {
    Named,
    Guild(String),
    Unmatched,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub versions: Vec<Placed<Terms>>,
    pub replaced_at: Vec<Option<(u64, u64)>>,
}

impl Line {
    pub fn root(&self) -> &str {
        &self.versions[0].id
    }
    pub fn latest(&self) -> &Placed<Terms> {
        self.versions.last().expect("a line has a version")
    }
    pub fn index_of(&self, id: &str) -> Option<usize> {
        self.versions.iter().position(|v| v.id.eq_ignore_ascii_case(id))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hit {
    pub line: Line,
    pub under: usize,
    pub in_force: usize,
    pub note: Placed<Client>,
}

impl Hit {
    pub fn as_declared(&self, payout: &str) -> bool {
        self.line.versions[self.in_force..].iter().any(|v| v.item.payout.eq_ignore_ascii_case(payout))
    }
    pub fn terms(&self) -> &Terms {
        &self.line.versions[self.in_force].item
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Cover {
    Out,
    By(Box<Hit>),
    Dues(Box<Placed<Dues>>),
    Undetermined(String),
}

pub const WHY_UNREAD: &str = "unread";
pub const WHY_UNPLACED: &str = "unplaced";
pub const WHY_SEATED_AT: &str = "seated-at-unread";
pub const WHY_EARLIER_SEAT: &str = "earlier-seat";

fn pos<T>(p: &Placed<T>) -> (u64, u64) {
    (p.block, p.order)
}

pub fn lines(issued: &Issued) -> Vec<Line> {
    let mut decls: Vec<&Placed<Terms>> = issued.declarations.iter().collect();
    decls.sort_by_key(|d| pos(d));
    let mut taken: std::collections::BTreeMap<String, String> = std::collections::BTreeMap::new();
    let mut replacers: Vec<String> = Vec::new();
    for d in &decls {
        let Some(r) = d.item.replaces.as_ref() else { continue };
        let Some(old) = decls.iter().find(|o| o.id.eq_ignore_ascii_case(r)) else { continue };
        if old.block == 0 || d.block == 0 || pos(old) >= pos(d) || taken.contains_key(&old.id) {
            continue;
        }
        taken.insert(old.id.clone(), d.id.clone());
        replacers.push(d.id.clone());
    }
    let mut out = Vec::new();
    for d in &decls {
        if replacers.contains(&d.id) || d.item.replaces.is_some() {
            continue;
        }
        let mut versions = vec![(*d).clone()];
        let mut replaced_at = Vec::new();
        while let Some(next) = taken.get(&versions.last().unwrap().id) {
            let n = decls.iter().find(|x| &x.id == next).expect("a replacer is a declaration");
            replaced_at.push(Some(pos(n)));
            versions.push((*n).clone());
        }
        replaced_at.push(None);
        out.push(Line { versions, replaced_at });
    }
    out
}

pub fn line_of<'a>(lines: &'a [Line], id: &str) -> Option<(&'a Line, usize)> {
    lines.iter().find_map(|l| l.index_of(id).map(|i| (l, i)))
}

pub fn cover(seat: &SeatFacts, issued: &Result<Issued, String>) -> Cover {
    match &seat.venue {
        Ok(false) => return Cover::Out,
        Err(why) => return Cover::Undetermined(why.clone()),
        Ok(true) => {}
    }
    if seat.track == Track::Unmatched {
        return Cover::Out;
    }
    if seat.block == 0 {
        return Cover::Undetermined(WHY_SEATED_AT.to_string());
    }
    let issued = match issued {
        Ok(i) => i,
        Err(why) => return Cover::Undetermined(why.clone()),
    };
    let lines = lines(issued);
    let party = |c: &str| party_of(seat, c);
    let mut best: Option<Hit> = None;
    let mut doubt: Option<&'static str> = None;
    let mut notes: Vec<&Placed<Client>> = issued.clients.iter().filter(|n| party(&n.item.client)).collect();
    notes.sort_by_key(|n| pos(n));
    for n in notes {
        let Some((line, under)) = line_of(&lines, &n.item.declaration) else {
            if unplaced_link(issued, &n.item.declaration) {
                doubt.get_or_insert(WHY_UNPLACED);
            }
            continue;
        };
        if issued.declarations.iter().any(|d| d.block == 0 && d.item.replaces.as_ref().is_some_and(|r| line.index_of(r).is_some())) {
            doubt.get_or_insert(WHY_UNPLACED);
            continue;
        }
        let v = &line.versions[under];
        if v.item.chain_id != seat.chain {
            continue;
        }
        if n.block == 0 || v.block == 0 {
            doubt.get_or_insert(WHY_UNPLACED);
            continue;
        }
        if line.replaced_at[under].is_some_and(|r| r < pos(n)) {
            continue;
        }
        let Some(at) = n.at else {
            doubt.get_or_insert(WHY_UNPLACED);
            continue;
        };
        if at < v.item.from || at > v.item.until {
            continue;
        }
        if n.block >= seat.block {
            continue;
        }
        let Some(seated) = seat.at else {
            doubt.get_or_insert(WHY_SEATED_AT);
            continue;
        };
        if seated > n.item.until {
            continue;
        }
        if best.as_ref().is_some_and(|b| pos(&b.note) <= pos(n)) {
            continue;
        }
        let in_force = line.versions.iter().rposition(|x| x.block != 0 && x.block < seat.block).unwrap_or(0).max(under);
        best = Some(Hit { line: line.clone(), under, in_force, note: n.clone() });
    }
    match (best, doubt) {
        (_, Some(why)) => Cover::Undetermined(why.to_string()),
        (Some(h), None) => Cover::By(Box::new(h)),
        (None, None) if matches!(seat.track, Track::Guild(_)) => dues_cover(seat, issued),
        (None, None) => Cover::Out,
    }
}

fn unplaced_link(issued: &Issued, id: &str) -> bool {
    let of = |x: &str| issued.declarations.iter().find(|d| d.id.eq_ignore_ascii_case(x));
    of(id).is_some_and(|d| d.block == 0 || d.item.replaces.as_deref().and_then(of).is_some_and(|o| o.block == 0))
}

fn party_of(seat: &SeatFacts, client: &str) -> bool {
    seat.parties.iter().any(|p| p.eq_ignore_ascii_case(client))
}


fn registered_as_declared(hit: &Hit, payout: &str) -> bool {
    hit.as_declared(payout)
}


pub fn dues_current(issued: &Issued, before: Option<u64>) -> Result<Option<&Placed<Result<Dues, &'static str>>>, &'static str> {
    if issued.dues.iter().any(|d| d.block == 0) {
        return Err(WHY_UNPLACED);
    }
    Ok(issued.dues.iter().filter(|d| before.is_none_or(|b| d.block < b)).max_by_key(|d| pos(d)))
}



fn dues_cover(seat: &SeatFacts, issued: &Issued) -> Cover {
    let current = match dues_current(issued, Some(seat.block)) {
        Ok(c) => c,
        Err(why) => return Cover::Undetermined(why.to_string()),
    };
    let Some(Placed { item: Ok(d), id, block, order, at, tx }) = current else { return Cover::Out };
    if d.chain_id != seat.chain {
        return Cover::Out;
    }
    let Some(seated) = seat.at else { return Cover::Undetermined(WHY_SEATED_AT.to_string()) };
    if seated < d.from || seated > d.until {
        return Cover::Out;
    }
    Cover::Dues(Box::new(Placed { item: d.clone(), id: id.clone(), block: *block, order: *order, at: *at, tx: tx.clone() }))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    OutOfScope,
    Pending,
    Declared,
    Broken,
    NotAsDeclared,
    Undetermined(String),
}

impl Verdict {
    pub fn word(&self) -> &'static str {
        match self {
            Verdict::OutOfScope => "out-of-scope",
            Verdict::Pending => "pending",
            Verdict::Declared => "registered-as-declared",
            Verdict::Broken => "broken",
            Verdict::NotAsDeclared => "not-as-declared",
            Verdict::Undetermined(_) => "undetermined",
        }
    }
}

pub const WORST_FIRST: [&str; 6] = ["broken", "not-as-declared", "undetermined", "pending", "registered-as-declared", "out-of-scope"];

pub fn worst<'a>(words: impl IntoIterator<Item = &'a str>) -> &'static str {
    words.into_iter().filter_map(|w| WORST_FIRST.iter().position(|x| *x == w)).min().map_or(Verdict::OutOfScope.word(), |i| WORST_FIRST[i])
}

pub fn verdict(seat: &SeatFacts, cover: &Cover, registered: Result<&str, &str>, other_seats: &[u64]) -> Verdict {
    let hit = match cover {
        Cover::Out => return Verdict::OutOfScope,
        Cover::Undetermined(w) => return Verdict::Undetermined(w.clone()),
        Cover::Dues(d) => return dues_verdict(d, registered, other_seats),
        Cover::By(h) => h,
    };
    if other_seats.iter().any(|b| *b < hit.note.block) {
        return Verdict::Undetermined(WHY_EARLIER_SEAT.to_string());
    }
    let _ = seat;
    let payout = match registered {
        Ok(p) => p,
        Err(why) => return Verdict::Undetermined(why.to_string()),
    };
    if crate::v3::already_registered(payout) {
        if registered_as_declared(hit, payout) {
            Verdict::Declared
        } else {
            Verdict::Broken
        }
    } else {
        Verdict::Pending
    }
}


fn dues_verdict(d: &Placed<Dues>, registered: Result<&str, &str>, other_seats: &[u64]) -> Verdict {
    if other_seats.iter().any(|b| *b < d.block) {
        return Verdict::Undetermined(WHY_EARLIER_SEAT.to_string());
    }
    match registered {
        Err(why) => Verdict::Undetermined(why.to_string()),
        Ok(p) if !crate::v3::already_registered(p) => Verdict::Pending,
        Ok(p) if p.eq_ignore_ascii_case(&d.item.payout) => Verdict::Declared,
        Ok(_) => Verdict::NotAsDeclared,
    }
}

pub fn due(cover: &Cover, credited: u128) -> Option<u128> {
    match cover {
        Cover::By(h) => Some(broker_due(h, credited)),
        Cover::Dues(d) => Some(crate::v7::bps_of(credited, d.item.bps)),
        _ => None,
    }
}

pub fn broker_due(hit: &Hit, credited: u128) -> u128 {
    crate::v7::bps_of(credited, hit.terms().bps)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    Own,
    Declared { level: u8, hit: Box<Hit> },
    Dues(Box<Placed<Dues>>),
    Undetermined(String),
    Mixed,
}

impl Target {
    pub fn payout(&self) -> Option<&str> {
        match self {
            Target::Declared { hit, .. } => Some(&hit.line.latest().item.payout),
            Target::Dues(d) => Some(&d.item.payout),
            _ => None,
        }
    }
}

pub fn target(seats: &[(SeatFacts, Cover)]) -> Target {
    let mut out: Option<Target> = None;
    for (s, c) in seats {
        let one = match c {
            Cover::Undetermined(w) => return Target::Undetermined(w.clone()),
            Cover::Out => Target::Own,
            Cover::By(h) => Target::Declared { level: if matches!(s.track, Track::Guild(_)) { 1 } else { 3 }, hit: h.clone() },
            Cover::Dues(d) => Target::Dues(d.clone()),
        };
        out = match out {
            None => Some(one),
            Some(prev) => {
                let same = match (&prev, &one) {
                    (Target::Own, Target::Own) => true,
                    (Target::Declared { hit: a, .. }, Target::Declared { hit: b, .. }) => a.line.root() == b.line.root(),
                    (Target::Dues(a), Target::Dues(b)) => a.id == b.id,
                    _ => false,
                };
                if !same {
                    return Target::Mixed;
                }
                Some(prev)
            }
        };
    }
    out.unwrap_or(Target::Own)
}

pub fn accepts(declared: &Value, chain: u64, contract: &str, code_hash: &str) -> bool {
    let arr = |k: &str| match declared.get(k) {
        Some(Value::Arr(a)) => a.clone(),
        _ => Vec::new(),
    };
    let on = |e: &Value| e.get(galeed_scan::venue::KEY_CHAIN_ID).and_then(Value::as_int) == Some(chain);
    let code = |e: &Value| e.get(n::S_CODE_HASH).and_then(Value::as_str).map(str::to_ascii_lowercase);
    let by_address = arr(galeed_scan::venue::KEY_VENUES).iter().any(|e| on(e) && e.get(galeed_scan::venue::KEY_CONTRACT).and_then(Value::as_str).is_some_and(|c| c.eq_ignore_ascii_case(contract)) && code(e).is_none_or(|h| h.eq_ignore_ascii_case(code_hash)));
    let by_code = arr(galeed_scan::venue::KEY_STANDARDS).iter().any(|e| on(e) && code(e).is_some_and(|h| h.eq_ignore_ascii_case(code_hash)));
    let by_chain = arr(n::I_CHAINS).iter().any(on);
    by_address || by_code || by_chain
}

#[cfg(test)]
mod tests {
    use super::*;

    const CHAIN: u64 = 31337;
    const CLIENT: &str = "0x00000000000000000000000000000000000000c1";
    const OTHER: &str = "0x00000000000000000000000000000000000000c2";
    const PAY: &str = "0x00000000000000000000000000000000000000a1";
    const PAY2: &str = "0x00000000000000000000000000000000000000a2";

    fn id(n: u8) -> String {
        format!("0x{}", format!("{n:02x}").repeat(32))
    }

    fn decl(n: u8, block: u64, from: u64, until: u64, payout: &str, replaces: Option<u8>) -> Placed<Terms> {
        Placed {
            item: Terms { chain_id: CHAIN, broker: "0x00000000000000000000000000000000000000b1".into(), bps: 1000, from, until, client_days: 30, payout: payout.into(), replaces: replaces.map(id), consent_tx: replaces.map(|_| id(0xee)) },
            id: id(n),
            block,
            order: 0,
            at: Some(block * 10),
            tx: None,
        }
    }

    fn note(n: u8, under: u8, block: u64, at: u64, client: &str, until: u64) -> Placed<Client> {
        Placed { item: Client { declaration: id(under), client: client.into(), until }, id: id(n), block, order: 1, at: Some(at), tx: None }
    }

    fn seat(block: u64, at: u64, parties: &[&str]) -> SeatFacts {
        SeatFacts { chain: CHAIN, contract: "0x00000000000000000000000000000000000000d1".into(), case_id: id(0x99), seat: 0, judge: "0x00000000000000000000000000000000000000e1".into(), parties: parties.iter().map(|p| p.to_string()).collect(), block, at: Some(at), venue: Ok(true), track: Track::Named, credited: 1000 }
    }

    fn issued(d: Vec<Placed<Terms>>, c: Vec<Placed<Client>>) -> Result<Issued, String> {
        Ok(Issued { declarations: d, clients: c, ..Issued::default() })
    }

    #[test]
    fn the_client_at_each_of_five_positions_is_a_party() {
        let others = ["0x00000000000000000000000000000000000000f1", "0x00000000000000000000000000000000000000f2", "0x00000000000000000000000000000000000000f3", "0x00000000000000000000000000000000000000f4", "0x00000000000000000000000000000000000000f5"];
        let i = issued(vec![decl(1, 10, 0, 1000, PAY, None)], vec![note(2, 1, 20, 200, CLIENT, 900)]);
        for k in 0..5 {
            let mut five = others;
            five[k] = CLIENT;
            assert!(matches!(cover(&seat(30, 300, &five), &i), Cover::By(_)), "第 {k} 位");
        }
        assert_eq!(cover(&seat(30, 300, &others), &i), Cover::Out, "五位都不是客户");
    }

    #[test]
    fn an_unplaced_link_of_a_replacement_line_is_not_determined() {
        let old = decl(1, 10, 0, 1000, PAY, None);
        let n = note(3, 1, 20, 200, CLIENT, 900);
        let unplaced_new = Placed { block: 0, at: None, ..decl(2, 0, 0, 1000, PAY2, Some(1)) };
        assert_eq!(cover(&seat(30, 300, &[CLIENT]), &issued(vec![old.clone(), unplaced_new], vec![n.clone()])), Cover::Undetermined(WHY_UNPLACED.to_string()));
        let unplaced_old = Placed { block: 0, at: None, ..old.clone() };
        let n2 = note(4, 2, 25, 250, CLIENT, 900);
        assert_eq!(cover(&seat(30, 300, &[CLIENT]), &issued(vec![unplaced_old, decl(2, 15, 0, 1000, PAY2, Some(1))], vec![n2])), Cover::Undetermined(WHY_UNPLACED.to_string()));
        let replaced_twice = issued(vec![old.clone(), decl(2, 15, 0, 1000, PAY2, Some(1)), decl(5, 16, 0, 1000, PAY2, Some(1))], vec![note(6, 5, 20, 200, CLIENT, 900)]);
        assert_eq!(cover(&seat(30, 300, &[CLIENT]), &replaced_twice), Cover::Out, "第二次更换不是声明,其下的注记不算(不是判不出)");
    }

    #[test]
    fn a_seat_whose_block_did_not_read_is_not_determined() {
        let i = issued(vec![decl(1, 10, 0, 1000, PAY, None)], vec![note(2, 1, 20, 200, CLIENT, 900)]);
        assert!(matches!(cover(&seat(30, 300, &[CLIENT]), &i), Cover::By(_)));
        assert_eq!(cover(&seat(0, 300, &[CLIENT]), &i), Cover::Undetermined(WHY_SEATED_AT.to_string()));
        assert_eq!(cover(&seat(0, 300, &[OTHER]), &i), Cover::Undetermined(WHY_SEATED_AT.to_string()), "不命中客户也判不出:位置不明");
        let out = SeatFacts { venue: Ok(false), ..seat(0, 300, &[CLIENT]) };
        assert_eq!(cover(&out, &i), Cover::Out, "场所不承接的照旧不在范围(规则一不用位置)");
    }

    #[test]
    fn a_deployments_verdict_is_its_worst_seats() {
        assert_eq!(worst(["registered-as-declared", "broken"]), "broken");
        assert_eq!(worst(["broken", "registered-as-declared"]), "broken");
        assert_eq!(worst(["pending", "undetermined"]), "undetermined");
        assert_eq!(worst(["registered-as-declared", "pending"]), "pending");
        assert_eq!(worst([]), "out-of-scope");
        for w in [Verdict::OutOfScope, Verdict::Pending, Verdict::Declared, Verdict::Broken, Verdict::Undetermined(String::new())] {
            assert!(WORST_FIRST.contains(&w.word()), "每一结论都在次序表里");
        }
    }

    #[test]
    fn each_rule_has_its_counterexample() {
        let base = issued(vec![decl(1, 10, 0, 1000, PAY, None)], vec![note(2, 1, 20, 200, CLIENT, 900)]);
        assert!(matches!(cover(&seat(30, 300, &[CLIENT]), &base), Cover::By(_)));
        let mut s = seat(30, 300, &[CLIENT]);
        s.venue = Ok(false);
        assert_eq!(cover(&s, &base), Cover::Out, "rule 1");
        assert_eq!(cover(&seat(30, 300, &[CLIENT]), &issued(vec![], vec![])), Cover::Out, "rule 2: another issuer's declarations are not handed in");
        assert_eq!(cover(&seat(30, 300, &[CLIENT]), &issued(vec![decl(1, 10, 0, 100, PAY, None)], vec![note(2, 1, 20, 200, CLIENT, 900)])), Cover::Out, "rule 3");
        assert_eq!(cover(&seat(20, 300, &[CLIENT]), &base), Cover::Out, "rule 4: same block is not before");
        assert_eq!(cover(&seat(30, 901, &[CLIENT]), &base), Cover::Out, "rule 5");
        assert_eq!(cover(&seat(30, 300, &[OTHER]), &base), Cover::Out, "rule 6");
        let mut other = seat(30, 300, &[CLIENT]);
        other.chain = 1;
        assert_eq!(cover(&other, &base), Cover::Out, "rule 7");
    }

    #[test]
    fn the_earliest_note_counts() {
        let i = issued(vec![decl(1, 10, 0, 1000, PAY, None), decl(3, 11, 0, 1000, PAY2, None)], vec![note(5, 3, 22, 220, CLIENT, 900), note(4, 1, 21, 210, CLIENT, 900)]);
        match cover(&seat(30, 300, &[CLIENT]), &i) {
            Cover::By(h) => assert_eq!(h.line.root(), id(1)),
            c => panic!("{c:?}"),
        }
    }

    #[test]
    fn what_did_not_read_is_never_out_of_scope() {
        assert_eq!(cover(&seat(30, 300, &[CLIENT]), &Err("chain-read".into())), Cover::Undetermined("chain-read".into()));
        let mut unplaced = note(2, 1, 0, 0, CLIENT, 900);
        unplaced.at = None;
        assert_eq!(cover(&seat(30, 300, &[CLIENT]), &issued(vec![decl(1, 10, 0, 1000, PAY, None)], vec![unplaced])), Cover::Undetermined(WHY_UNPLACED.into()));
        let mut s = seat(30, 300, &[CLIENT]);
        s.at = None;
        assert_eq!(cover(&s, &issued(vec![decl(1, 10, 0, 1000, PAY, None)], vec![note(2, 1, 20, 200, CLIENT, 900)])), Cover::Undetermined(WHY_SEATED_AT.into()));
        let mut v = seat(30, 300, &[CLIENT]);
        v.venue = Err("venue-read".into());
        assert_eq!(cover(&v, &Ok(Issued::default())), Cover::Undetermined("venue-read".into()));
    }

    #[test]
    fn five_verdicts() {
        let i = issued(vec![decl(1, 10, 0, 1000, PAY, None)], vec![note(2, 1, 20, 200, CLIENT, 900)]);
        let s = seat(30, 300, &[CLIENT]);
        let c = cover(&s, &i);
        assert_eq!(verdict(&s, &Cover::Out, Ok(""), &[]), Verdict::OutOfScope);
        assert_eq!(verdict(&s, &c, Ok("0x0000000000000000000000000000000000000000"), &[]), Verdict::Pending);
        assert_eq!(verdict(&s, &c, Ok(PAY), &[]), Verdict::Declared);
        assert_eq!(verdict(&s, &c, Ok(PAY2), &[]), Verdict::Broken);
        assert_eq!(verdict(&s, &c, Err("chain-read"), &[]), Verdict::Undetermined("chain-read".into()));
        assert_eq!(verdict(&s, &c, Ok(PAY), &[15]), Verdict::Undetermined(WHY_EARLIER_SEAT.into()));
    }

    #[test]
    fn a_replacement_line() {
        let d1 = decl(1, 10, 0, 1000, PAY, None);
        let d2 = decl(2, 40, 0, 1000, PAY2, Some(1));
        let mut d3 = decl(3, 41, 0, 1000, "0x00000000000000000000000000000000000000a3", Some(1));
        d3.order = 5;
        let i = issued(vec![d1, d2, d3], vec![note(9, 1, 20, 200, CLIENT, 900)]);
        let ls = lines(i.as_ref().unwrap());
        assert_eq!(ls.len(), 1, "the second replacement of one version stands as nothing");
        assert_eq!(ls[0].latest().id, id(2));
        let after = seat(50, 500, &[CLIENT]);
        match cover(&after, &i) {
            Cover::By(h) => {
                assert_eq!(h.terms().payout, PAY2);
                assert!(!h.as_declared(PAY), "after the replacement the old address is not as declared");
            }
            c => panic!("{c:?}"),
        }
        let before = seat(30, 300, &[CLIENT]);
        match cover(&before, &i) {
            Cover::By(h) => {
                assert!(h.as_declared(PAY) && h.as_declared(PAY2));
                assert_eq!(target(&[(before.clone(), Cover::By(h.clone()))]).payout(), Some(PAY2), "registration goes to the latest version");
            }
            c => panic!("{c:?}"),
        }
        let late = issued(vec![decl(1, 10, 0, 1000, PAY, None), decl(2, 40, 0, 1000, PAY2, Some(1))], vec![note(9, 1, 45, 450, CLIENT, 900)]);
        assert_eq!(cover(&seat(50, 500, &[CLIENT]), &late), Cover::Out, "a note under a replaced version, added after it, is no note");
    }

    fn dues(n: u8, block: u64, from: u64, until: u64, payout: &str, bps: u64) -> Placed<Result<Dues, &'static str>> {
        Placed { item: Ok(Dues { chain_id: CHAIN, payout: payout.into(), bps, from, until }), id: id(n), block, order: 0, at: Some(block * 10), tx: None }
    }

    fn pool(block: u64, at: u64, parties: &[&str]) -> SeatFacts {
        SeatFacts { track: Track::Guild("0x00000000000000000000000000000000000000f1".into()), ..seat(block, at, parties) }
    }

    #[test]
    fn the_dues_rule() {
        let five = issued(vec![], vec![]).map(|mut i| {
            i.dues = vec![dues(1, 10, 0, 1000, PAY, 500)];
            i
        });
        assert!(matches!(cover(&pool(30, 300, &[OTHER]), &five), Cover::Dues(d) if d.item.bps == 500));
        assert_eq!(cover(&seat(30, 300, &[OTHER]), &five), Cover::Out, "具名轨不受会费");
        let later = five.clone().map(|mut i| {
            i.dues.push(dues(2, 40, 0, 1000, PAY2, 800));
            i
        });
        assert!(matches!(cover(&pool(30, 300, &[OTHER]), &later), Cover::Dues(d) if d.item.payout == PAY), "已入席的照入席时那一条");
        assert!(matches!(cover(&pool(50, 500, &[OTHER]), &later), Cover::Dues(d) if d.item.payout == PAY2), "后发的盖前发的");
        let stopped = five.clone().map(|mut i| {
            i.dues.push(dues(2, 40, 400, 401, PAY, 500));
            i
        });
        assert_eq!(cover(&pool(50, 500, &[OTHER]), &stopped), Cover::Out, "停用之后入席的不回落到前一条");
        let bad = five.clone().map(|mut i| {
            i.dues.push(Placed { item: Err("duesBps"), id: id(3), block: 40, order: 0, at: Some(400), tx: None });
            i
        });
        assert_eq!(cover(&pool(50, 500, &[OTHER]), &bad), Cover::Out, "现行的那一条读不出,不覆盖、不回落");
        let both = issued(vec![decl(7, 10, 0, 1000, PAY2, None)], vec![note(8, 7, 20, 200, CLIENT, 900)]).map(|mut i| {
            i.dues = vec![dues(1, 5, 0, 1000, PAY, 500)];
            i
        });
        assert!(matches!(cover(&pool(30, 300, &[CLIENT]), &both), Cover::By(_)), "中间人声明优先");
        assert!(matches!(cover(&pool(30, 300, &[OTHER]), &both), Cover::Dues(_)));
        let mut other = pool(30, 300, &[OTHER]);
        other.chain = 1;
        assert_eq!(cover(&other, &five), Cover::Out, "跨链");
        let mut unread = pool(30, 300, &[OTHER]);
        unread.at = None;
        assert_eq!(cover(&unread, &five), Cover::Undetermined(WHY_SEATED_AT.into()));
        let c = cover(&pool(30, 300, &[OTHER]), &five);
        let s = pool(30, 300, &[OTHER]);
        assert_eq!(verdict(&s, &c, Ok(PAY), &[]), Verdict::Declared);
        assert_eq!(verdict(&s, &c, Ok(PAY2), &[]), Verdict::NotAsDeclared);
        assert_eq!(verdict(&s, &c, Ok("0x0000000000000000000000000000000000000000"), &[]), Verdict::Pending);
        assert_eq!(verdict(&s, &c, Ok(PAY), &[5]), Verdict::Undetermined(WHY_EARLIER_SEAT.into()));
        assert_eq!(due(&c, 1000), Some(50));
        assert!(matches!(target(&[(s.clone(), c.clone())]), Target::Dues(_)));
        assert_eq!(target(&[(s.clone(), c)]).payout(), Some(PAY), "第 2 级登记到会费声明的地址");
        assert_eq!(worst(["registered-as-declared", "not-as-declared"]), "not-as-declared");
        assert_eq!(worst(["not-as-declared", "broken"]), "broken");
    }

    #[test]
    fn the_order_of_registration() {
        let i = issued(vec![decl(1, 10, 0, 1000, PAY, None)], vec![note(2, 1, 20, 200, CLIENT, 900)]);
        let named = seat(30, 300, &[CLIENT]);
        let mut pool = seat(31, 310, &[CLIENT]);
        pool.track = Track::Guild("0x00000000000000000000000000000000000000f1".into());
        let none = seat(32, 320, &[OTHER]);
        assert_eq!(target(&[(none.clone(), cover(&none, &i))]), Target::Own);
        assert!(matches!(target(&[(named.clone(), cover(&named, &i))]), Target::Declared { level: 3, .. }));
        assert!(matches!(target(&[(pool.clone(), cover(&pool, &i))]), Target::Declared { level: 1, .. }));
        assert_eq!(target(&[(named.clone(), cover(&named, &i)), (none.clone(), cover(&none, &i))]), Target::Mixed);
        assert_eq!(target(&[(named.clone(), Cover::Undetermined("x".into()))]), Target::Undetermined("x".into()));
    }
}
