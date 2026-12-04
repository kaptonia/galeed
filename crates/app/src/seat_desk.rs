use galeed::json::Value;

pub mod resign {
    pub const SUBJECT_REF: &str = "subjectRef";
    pub const AMANAH: &str = "amanah";
    pub const CATEGORY: &str = "category";
    pub const STATEMENT_MD: &str = "statement_md";
    pub const CLAUSE: &str = "clause";
    pub const VENUE_FORM: &str = "venueForm";
}

pub const VENUE_FORMS: [&str; 4] = ["refuse-offer", "refuse-draw", "before-dispute", "in-dispute"];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Resignation {
    pub case_id: String,
    pub seat: u64,
    pub chain_id: u64,
    pub contract: String,
    pub code_hash: String,
    pub amanah: String,
    pub category: String,
    pub statement_md: String,
    pub clause: String,
    pub venue_form: String,
}

pub fn missing(r: &Resignation) -> Vec<&'static str> {
    let mut out = Vec::new();
    if r.case_id.trim().is_empty() || !galeed::hexform::is_hex32(r.case_id.trim()) {
        out.push(MISS_SUBJECT);
    }
    if !galeed::hexform::is_hex32(r.amanah.trim()) {
        out.push(MISS_AMANAH);
    }
    out.extend(leaving_missing(&r.category, &r.statement_md, &r.clause));
    if !VENUE_FORMS.contains(&r.venue_form.as_str()) {
        out.push(MISS_VENUE_FORM);
    }
    out
}

pub fn leaving_missing(category: &str, statement_md: &str, clause: &str) -> Vec<&'static str> {
    let mut out = Vec::new();
    if category != galeed::body::CATEGORY_UNLAWFUL && category != galeed::body::CATEGORY_OTHER {
        out.push(MISS_CATEGORY);
    }
    if statement_md.trim().is_empty() {
        out.push(MISS_STATEMENT);
    }
    let wants_clause = category == galeed::body::CATEGORY_UNLAWFUL;
    if wants_clause != !clause.trim().is_empty() {
        out.push(MISS_CLAUSE);
    } else if wants_clause && !skeleton_cell(clause) {
        out.push(MISS_CLAUSE_CHARSET);
    }
    out
}

pub fn skeleton_cell(text: &str) -> bool {
    galeed::json::is_skeleton(text)
}



pub const MISS_SUBJECT: &str = "resign.miss.subject";
pub const MISS_AMANAH: &str = "resign.miss.amanah";
pub const MISS_CATEGORY: &str = "resign.miss.category";
pub const MISS_STATEMENT: &str = "resign.miss.statement";
pub const MISS_CLAUSE: &str = "resign.miss.clause";
pub const MISS_CLAUSE_CHARSET: &str = "resign.miss.clause-charset";
pub const MISS_VENUE_FORM: &str = "resign.miss.venue-form";

pub fn resignation_body(r: &Resignation) -> Value {
    let s = |x: &str| Value::Str(x.to_string());
    let mut m = vec![
        (resign::AMANAH.to_string(), s(&r.amanah)),
        (resign::CATEGORY.to_string(), s(&r.category)),
        (resign::STATEMENT_MD.to_string(), s(&r.statement_md)),
        (resign::SUBJECT_REF.to_string(), crate::verdict::subject_ref(r.chain_id, &r.contract, &r.code_hash, &r.case_id, r.seat)),
        (resign::VENUE_FORM.to_string(), s(&r.venue_form)),
    ];
    if r.category == galeed::body::CATEGORY_UNLAWFUL {
        m.push((resign::CLAUSE.to_string(), s(&r.clause)));
    }
    m.sort_by(|a, b| a.0.cmp(&b.0));
    Value::Obj(m)
}

pub fn venue_form_of(x: &crate::watch::Seat, track: &str) -> Option<&'static str> {
    if galeed_venue::seat::is_final(&x.state_name) {
        return None;
    }
    if declines(x) {
        let drawn = !track.is_empty() && track != galeed_cli::names::TRACK_PERSONAL;
        return Some(VENUE_FORMS[if drawn { 1 } else { 0 }]);
    }
    if !exitable(x) {
        return None;
    }
    Some(if x.disputed() { VENUE_FORMS[3] } else { VENUE_FORMS[2] })
}

pub fn declines(x: &crate::watch::Seat) -> bool {
    x.accepted == 0
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Status {
    pub open: bool,
    pub asked: bool,
    pub known: bool,
}

impl Status {
    pub fn sendable(&self) -> bool {
        self.asked
    }


    pub fn next(&self) -> bool {
        !self.open
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stampable {
    pub chain: u64,
    pub case_id: String,
    pub seat: u64,
    pub contract: String,
    pub to: String,
    pub self_harm: bool,
}

pub fn past_window(window_end: u64, chain_now: crate::chaintime::ChainNow) -> bool {
    galeed_venue::seat::past_window(window_end, chain_now.secs())
}

pub fn window_passed(x: &crate::watch::Seat, chain_now: crate::chaintime::ChainNow) -> bool {
    past_window(x.window_end, chain_now) && !galeed_venue::seat::is_final(&x.state_name)
}


pub fn groups(all: &[Stampable]) -> (Vec<Stampable>, Vec<Stampable>) {
    let batch: Vec<Stampable> = all.iter().filter(|s| !s.self_harm).cloned().collect();
    let alone: Vec<Stampable> = all.iter().filter(|s| s.self_harm).cloned().collect();
    (batch, alone)
}


pub fn exitable(seat: &crate::watch::Seat) -> bool {
    seat.accepted != 0 && galeed_venue::seat::IN_FLIGHT_STATES.contains(&seat.state_name.as_str())
}


pub fn exit_note(note_md: &str, entry_ids: &[String]) -> Value {
    let mut ids: Vec<String> = Vec::new();
    for id in entry_ids.iter().map(|x| x.trim().to_ascii_lowercase()).filter(|x| galeed::hexform::is_hex32(x)) {
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    let mut m = vec![("note_md".to_string(), Value::Str(note_md.to_string()))];
    if !ids.is_empty() {
        m.push((RESIGNATIONS.to_string(), Value::Arr(ids.into_iter().map(Value::Str).collect())));
    }
    m.sort_by(|a, b| a.0.cmp(&b.0));
    Value::Obj(m)
}


pub const RESIGNATIONS: &str = "resignations";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_seat_never_accepted_is_declined_on_either_track_and_only_it() {
        let open = crate::watch::Seat { state_name: galeed_venue::seat::STATES[0].to_string(), accepted: 0, ..crate::watch::Seat::default() };
        assert!(declines(&open));
        assert_eq!(venue_form_of(&open, galeed_cli::names::TRACK_PERSONAL), Some(VENUE_FORMS[0]));
        assert_eq!(venue_form_of(&open, "guild"), Some(VENUE_FORMS[1]));
        let taken = crate::watch::Seat { accepted: 1, ..open };
        assert!(!declines(&taken));
        assert!(!matches!(venue_form_of(&taken, "guild"), Some(f) if f == VENUE_FORMS[0] || f == VENUE_FORMS[1]));
    }

    fn h(seed: u8) -> String {
        format!("0x{}", std::iter::repeat(format!("{seed:02x}")).take(32).collect::<String>())
    }

    fn good() -> Resignation {
        Resignation {
            case_id: h(0xc1),
            seat: 0,
            chain_id: 31337,
            contract: "0x1111111111111111111111111111111111111111".into(),
            code_hash: h(0xcd),
            amanah: h(0xe1),
            category: galeed::body::CATEGORY_OTHER.to_string(),
            statement_md: "本席辞任。".into(),
            clause: String::new(),
            venue_form: VENUE_FORMS[2].to_string(),
        }
    }

    #[test]
    fn the_four_cells_are_required_and_the_clause_appears_exactly_with_its_category() {
        assert!(missing(&good()).is_empty());
        assert_eq!(missing(&Resignation { statement_md: "  ".into(), ..good() }), vec![MISS_STATEMENT]);
        assert_eq!(missing(&Resignation { amanah: "0xshort".into(), ..good() }), vec![MISS_AMANAH]);
        assert_eq!(missing(&Resignation { category: "别的".into(), ..good() }), vec![MISS_CATEGORY]);
        assert_eq!(missing(&Resignation { venue_form: "别的".into(), ..good() }), vec![MISS_VENUE_FORM]);
        assert_eq!(missing(&Resignation { category: galeed::body::CATEGORY_UNLAWFUL.into(), ..good() }), vec![MISS_CLAUSE]);
        assert_eq!(missing(&Resignation { clause: "Art. 3".into(), ..good() }), vec![MISS_CLAUSE]);
        assert_eq!(missing(&Resignation { category: galeed::body::CATEGORY_UNLAWFUL.into(), clause: "第五条".into(), ..good() }), vec![MISS_CLAUSE_CHARSET]);
        assert!(missing(&Resignation { category: galeed::body::CATEGORY_UNLAWFUL.into(), clause: "Art. 5".into(), ..good() }).is_empty());
        assert_eq!(missing(&Resignation { category: galeed::body::CATEGORY_UNLAWFUL.into(), clause: "\u{a0}Art. 5".into(), ..good() }), vec![MISS_CLAUSE_CHARSET]);
        let lawful = Resignation { category: galeed::body::CATEGORY_UNLAWFUL.into(), clause: "Art. 3".into(), ..good() };
        assert!(missing(&lawful).is_empty());
        assert!(resignation_body(&lawful).get(resign::CLAUSE).is_some());
        assert!(resignation_body(&good()).get(resign::CLAUSE).is_none(), "别的一式不写那一格");
        assert!(galeed::body::check(galeed::body::RESIGNATION, &resignation_body(&lawful)));
        assert!(galeed::body::check(galeed::body::RESIGNATION, &resignation_body(&good())));
    }

    #[test]
    fn stopping_and_reopening_both_ask_twice() {
        let open = Status { open: true, asked: false, known: true };
        assert!(!open.sendable(), "问过一次才发得出去");
        assert!(Status { asked: true, ..open }.sendable());
        assert!(!open.next(), "开着的时候发出去的是停接");
        assert!(Status { open: false, asked: true, known: true }.next(), "停着的时候发出去的是复业");
    }

    #[test]
    fn the_window_includes_its_last_second_and_the_self_harm_group_is_never_in_the_one_press() {
        assert!(!past_window(100, crate::chaintime::ChainNow::at(100)), "末秒还没过");
        assert!(past_window(100, crate::chaintime::ChainNow::at(101)));
        assert!(!past_window(0, crate::chaintime::ChainNow::at(10_000)), "窗口为零即不算过窗");
        let all = vec![
            Stampable { chain: 0, case_id: h(1), seat: 0, contract: "0xv".into(), to: galeed_venue::seat::STATES[5].into(), self_harm: false },
            Stampable { chain: 0, case_id: h(2), seat: 0, contract: "0xv".into(), to: galeed_venue::seat::STATES[4].into(), self_harm: true },
        ];
        let (batch, alone) = groups(&all);
        assert_eq!(batch.len(), 1);
        assert_eq!(alone.len(), 1);
        assert!(batch.iter().all(|s| !s.self_harm), "自伤组永不入一键");
    }

    #[test]
    fn the_exit_only_lists_seated_cases_and_the_note_dedupes_its_entry_ids() {
        let seated = crate::watch::Seat { accepted: 1, state_name: galeed_venue::seat::STATES[0].into(), ..crate::watch::Seat::default() };
        let offer = crate::watch::Seat { accepted: 0, state_name: galeed_venue::seat::STATES[0].into(), ..crate::watch::Seat::default() };
        let ruled = crate::watch::Seat { accepted: 1, state_name: galeed_venue::seat::STATES[2].into(), ..crate::watch::Seat::default() };
        assert!(exitable(&seated));
        assert!(!exitable(&offer), "要约席的拒绝在接单台");
        assert!(!exitable(&ruled), "终局席不在退出口上");
        let v = exit_note("三案同因退出。", &[h(1), h(1), "0xbad".into(), h(2)]);
        let Some(Value::Arr(ids)) = v.get(RESIGNATIONS) else { panic!("携 resignations") };
        assert_eq!(ids.len(), 2, "重复一枚与形不合一枚都不进");
        assert!(v.get("subject").is_none(), "§6.5 subject 留空");
        assert!(galeed::body::check(galeed::body::ANNOTATION, &v));
        assert!(exit_note("只是一句话。", &[]).get(RESIGNATIONS).is_none());
    }
}

pub const ERAVON_QUOTE_TYPE: &str = "(address token,uint16 premiumBps,address feeUnit,address feedToken,address feedUnit,uint32 maxStale,uint256 feeFixed,uint16 feeBps,uint256 feeMin,uint256 feeMax,uint256 amountCap,uint32 rulingWindow,uint32 offerWindow,uint8 lapseDefault,bool autoAccept)";

pub fn eravon_standard(quote_type: Option<&str>, parties: &[String]) -> bool {
    quote_type == Some(ERAVON_QUOTE_TYPE) && parties.len() == ERAVON_ROLES.len()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PartyRole {
    BuyerKey,
    SellerKey,
    SellerFund,
    BuyerPayout,
    SellerPayout,
}

pub const ERAVON_ROLES: [PartyRole; 5] = [PartyRole::BuyerKey, PartyRole::SellerKey, PartyRole::SellerFund, PartyRole::BuyerPayout, PartyRole::SellerPayout];

impl PartyRole {
    pub fn key(self) -> crate::lang::Key {
        use crate::lang::Key;
        match self {
            PartyRole::BuyerKey => Key::PartyBuyerKey,
            PartyRole::SellerKey => Key::PartySellerKey,
            PartyRole::SellerFund => Key::PartySellerFund,
            PartyRole::BuyerPayout => Key::PartyBuyerPayout,
            PartyRole::SellerPayout => Key::PartySellerPayout,
        }
    }
}

pub fn party_roles<'a>(quote_type: Option<&str>, parties: &'a [String]) -> Option<Vec<(PartyRole, &'a str)>> {
    eravon_standard(quote_type, parties).then(|| ERAVON_ROLES.iter().copied().zip(parties.iter().map(String::as_str)).collect())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Split {
    Refund { buyer: u128 },
    Redraw,
    RunsOn { buyer_if_disputed: u128 },
    Lapse { buyer: u128, seller: u128 },
    Venue,
}

pub const PHASE_FUNDED: u64 = 1;
pub const PHASE_CLAIMED: u64 = 2;

pub fn split_of(standard: bool, lapse: Option<&str>, amount: u128, form: &str, phase: Option<u64>) -> Split {
    let Some(bps) = lapse.and_then(|l| match l.trim() {
        "0" => Some(0u128),
        "1" => Some(5_000),
        "2" => Some(10_000),
        _ => None,
    }) else {
        return Split::Venue;
    };
    if !standard {
        return Split::Venue;
    }
    let buyer = amount / 10_000 * bps + amount % 10_000 * bps / 10_000;
    match form {
        f if f == VENUE_FORMS[0] => Split::Refund { buyer: amount },
        f if f == VENUE_FORMS[1] => Split::Redraw,
        f if f == VENUE_FORMS[2] => match phase {
            Some(PHASE_FUNDED) => Split::Refund { buyer: amount },
            Some(PHASE_CLAIMED) => Split::RunsOn { buyer_if_disputed: buyer },
            _ => Split::Venue,
        },
        f if f == VENUE_FORMS[3] => Split::Lapse { buyer, seller: amount - buyer },
        _ => Split::Venue,
    }
}

#[cfg(test)]
mod split_tests {
    use super::*;

    #[test]
    fn a_resignations_split_is_the_standards() {
        let p: Vec<String> = (1..=5).map(|i| format!("0x{i:040x}")).collect();
        assert!(eravon_standard(Some(ERAVON_QUOTE_TYPE), &p));
        assert!(!eravon_standard(Some(ERAVON_QUOTE_TYPE), &p[..2]), "两位当事人不是标准");
        assert!(!eravon_standard(Some("(uint256 fee)"), &p));
        assert!(!eravon_standard(None, &p), "类型串没读到不认");
        assert_eq!(split_of(true, Some("1"), 1_001, VENUE_FORMS[3], Some(3)), Split::Lapse { buyer: 500, seller: 501 }, "买家份额向下取整,余归卖家");
        assert_eq!(split_of(true, Some("2"), 1_000, VENUE_FORMS[3], None), Split::Lapse { buyer: 1_000, seller: 0 });
        assert_eq!(split_of(true, Some("0"), 1_000, VENUE_FORMS[3], None), Split::Lapse { buyer: 0, seller: 1_000 });
        assert_eq!(split_of(true, Some("1"), 1_000, VENUE_FORMS[2], Some(PHASE_FUNDED)), Split::Refund { buyer: 1_000 });
        assert_eq!(split_of(true, Some("1"), 1_000, VENUE_FORMS[2], Some(PHASE_CLAIMED)), Split::RunsOn { buyer_if_disputed: 500 });
        assert_eq!(split_of(true, Some("1"), 1_000, VENUE_FORMS[2], None), Split::Venue, "阶段读不到不说钱数");
        assert_eq!(split_of(true, Some("1"), 1_000, VENUE_FORMS[0], None), Split::Refund { buyer: 1_000 });
        assert_eq!(split_of(true, Some("1"), 1_000, VENUE_FORMS[1], None), Split::Redraw);
        assert_eq!(split_of(false, Some("1"), 1_000, VENUE_FORMS[3], None), Split::Venue, "别的场所照它自己的规则");
        assert_eq!(split_of(true, Some("7"), 1_000, VENUE_FORMS[3], None), Split::Venue, "辞任条款读不成不说钱数");
        assert_eq!(split_of(true, Some("1"), u128::MAX, VENUE_FORMS[3], None), Split::Lapse { buyer: u128::MAX / 10_000 * 5_000 + u128::MAX % 10_000 * 5_000 / 10_000, seller: u128::MAX - (u128::MAX / 10_000 * 5_000 + u128::MAX % 10_000 * 5_000 / 10_000) }, "大额不溢出");
    }
}
