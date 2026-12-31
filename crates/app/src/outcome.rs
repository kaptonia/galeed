use crate::publish::Line;
use crate::standards::role_words;
use galeed_venue::seat::Outcome;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask {
    Rungs { min: u64, max: u64 },
    Rung(u64),
    Advance,
}

pub const MAX_RUNGS: u64 = 64;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Read {
    pub roles: Vec<String>,
    pub rows: Vec<(Option<u64>, Result<Outcome, Miss>)>,
}

impl Read {
    pub fn at(&self, rung: Option<u64>) -> Option<&Result<Outcome, Miss>> {
        self.rows.iter().find(|(r, _)| *r == rung).map(|(_, o)| o)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Miss {
    Unread(String),
    NotAnswered(String),
}

impl Miss {
    fn of(e: galeed_venue::read::ReadError) -> Miss {
        let said = crate::publish::says_of(&e.face());
        match e {
            galeed_venue::read::ReadError::Unread { .. } => Miss::Unread(said),
            galeed_venue::read::ReadError::Shape { .. } | galeed_venue::read::ReadError::Refused { .. } => Miss::NotAnswered(said),
            galeed_venue::read::ReadError::Undeployed { .. } => Miss::NotAnswered(galeed_chain::logs::UNDEPLOYED.to_string()),
        }
    }

    pub fn reason(&self) -> &str {
        match self {
            Miss::Unread(w) | Miss::NotAnswered(w) => w,
        }
    }

    pub fn word(&self) -> &'static str {
        crate::lang::t(match self {
            Miss::Unread(_) => crate::lang::Key::OutcomeUnread,
            Miss::NotAnswered(_) => crate::lang::Key::OutcomeNotAnswered,
        })
    }
}

pub fn key(contract: &str, case_id: &str, seat: u64, ask: Ask) -> String {
    let what = match ask {
        Ask::Rungs { min, max } => format!("rungs:{min}-{max}"),
        Ask::Rung(r) => format!("rung:{r}"),
        Ask::Advance => "advance".to_string(),
    };
    format!("{}/{}/{seat}/{what}", contract.to_ascii_lowercase(), case_id.to_ascii_lowercase())
}

pub fn read_on(line: &Line, chain: u64, contract: &str, case_id: &str, seat: u64, ask: Ask) -> Result<Read, Miss> {
    let case: [u8; 32] = galeed::hexform::decode(case_id).and_then(|b| b.try_into().ok()).ok_or_else(|| Miss::NotAnswered(crate::publish::SHAPE.to_string()))?;
    let (net, eps) = line.open(chain).map_err(Miss::Unread)?;
    let said = Miss::of;
    let roles = galeed_venue::read::party_roles(&net.wire, &eps, chain, contract).map_err(said)?.value;
    let n = roles.len();
    let rung = |r: u64| (Some(r), galeed_venue::read::outcome_of(&net.wire, &eps, chain, contract, &case, seat, r, &[], n).map(|o| o.value).map_err(said));
    let rows = match ask {
        Ask::Rungs { min, max } => (min..=max.min(min.saturating_add(MAX_RUNGS - 1))).map(rung).collect(),
        Ask::Rung(r) => vec![rung(r)],
        Ask::Advance => vec![(None, galeed_venue::read::advance_of(&net.wire, &eps, chain, contract, &case, seat, n).map(|o| o.value).map_err(said))],
    };
    Ok(Read { roles, rows })
}

pub fn lines(roles: &[String], o: &Outcome, show: &dyn Fn(&crate::money::Raw) -> String) -> Vec<(String, String)> {
    use crate::lang::{fill1, fill2, t, Key};
    let raw = |h: &str| crate::money::Raw::of(h);
    let mut out = Vec::new();
    for (i, role) in roles.iter().enumerate() {
        let word = role_words(role);
        out.push((fill1(Key::OutcomeRoleGets, &word), o.shares.get(i).map_or_else(|| t(Key::SetNotRead).to_string(), |h| show(&raw(h)))));
        out.push((fill1(Key::OutcomeRoleBears, &word), o.ruling_fee_from.get(i).map_or_else(|| t(Key::SetNotRead).to_string(), |h| show(&raw(h)))));
    }
    out.push((t(Key::VerdictJudgeGets).to_string(), fill2(Key::VerdictJudgeGetsLine, &show(&raw(&o.standby_fee)), &show(&raw(&o.ruling_fee)))));
    out
}

pub fn heading(roles: &[String], o: &Outcome, stake: Option<u128>) -> Option<String> {
    use crate::lang::{fill1, t, Key};
    let shares: Vec<u128> = roles.iter().enumerate().map(|(i, _)| o.shares.get(i).and_then(|h| crate::money::Raw::of(h).value())).collect::<Option<_>>()?;
    let given = shares.iter().try_fold(0u128, |a, b| a.checked_add(*b))?;
    if given == 0 {
        return None;
    }
    let total = stake.map_or(given, |s| s.max(given));
    let getting: Vec<usize> = (0..shares.len()).filter(|i| shares[*i] != 0).collect();
    if let ([only], true) = (getting.as_slice(), given == total) {
        let word = roles[*only].as_str();
        return Some(match crate::standards::role(word).and_then(|r| r.takes_all) {
            Some(k) => t(k).to_string(),
            None => fill1(Key::OutcomeAllTo, &role_words(word)),
        });
    }
    let tenths = |n: u128| n.checked_mul(1000).map_or_else(|| n / (total / 1000).max(1), |m| m / total);
    Some(
        getting
            .iter()
            .map(|i| {
                let p = tenths(shares[*i]);
                let pct = if p % 10 == 0 { format!("{}%", p / 10) } else { format!("{}.{}%", p / 10, p % 10) };
                format!("{} {pct}", fill1(Key::OutcomeRoleGets, &role_words(&roles[*i])))
            })
            .collect::<Vec<_>>()
            .join(crate::verdict::LABEL_SEP),
    )
}

pub fn one_line(roles: &[String], o: &Outcome, show: &dyn Fn(&crate::money::Raw) -> String) -> String {
    lines(roles, o, show).into_iter().map(|(k, v)| format!("{k} {v}")).collect::<Vec<_>>().join(" · ")
}

pub fn want(s: &mut crate::state::Shell, ctx: Option<&dyn crate::work::Window>, contract: &str, case_id: &str, seat: u64, ask: Ask, again: bool) -> Option<Result<Read, Miss>> {
    let k = key(contract, case_id, seat, ask);
    if again {
        s.outcomes.retain(|(x, _)| *x != k);
    } else if let Some((_, got)) = s.outcomes.iter().find(|(x, _)| *x == k) {
        return Some(got.clone());
    }
    let Some(acct) = s.account() else { return Some(Err(Miss::Unread(galeed_cli::names::R_NO_KEY.to_string()))) };
    let w = crate::endpoints::read_line(&s.data, &acct, s.case_chain(case_id, contract));
    let (contract, case_id) = (contract.to_string(), case_id.to_string());
    let run = move || -> crate::work::Apply {
        let got = read_on(&Line::Wire(&w), w.chain_id, &contract, &case_id, seat, ask);
        Box::new(move |s: &mut crate::state::Shell| {
            s.outcomes.retain(|(x, _)| *x != k);
            s.outcomes.push((k, got));
        })
    };
    if again {
        crate::desk_action::read_again(s, ctx, crate::desk_task::Read::Outcome, run);
    } else {
        crate::desk_action::read(s, ctx, false, crate::desk_task::Read::Outcome, run);
    }
    None
}

pub fn ruled_rows(s: &mut crate::state::Shell, ctx: Option<&dyn crate::work::Window>, contract: &str, case_id: &str, seat: u64, rung: u64, token: &str) -> Vec<(String, String)> {
    use crate::lang::{t, Key};
    let got = want(s, ctx, contract, case_id, seat, Ask::Rung(rung), false);
    let coins = s.tokens_on(s.case_chain(case_id, contract));
    let money = |raw: &crate::money::Raw| crate::money::show(&coins, token, raw);
    match got {
        None => vec![(t(Key::RailVerdicts).to_string(), t(Key::OutcomeReading).to_string())],
        Some(Ok(read)) => match read.at(Some(rung)) {
            Some(Ok(o)) => lines(&read.roles, o, &money),
            Some(Err(Miss::Unread(_))) => vec![(t(Key::RailVerdicts).to_string(), t(Key::OutcomeUnread).to_string())],
            _ => vec![(t(Key::RailVerdicts).to_string(), "\u{2014}".to_string())],
        },
        Some(Err(Miss::Unread(_))) => vec![(t(Key::RailVerdicts).to_string(), t(Key::OutcomeUnread).to_string())],
        Some(Err(Miss::NotAnswered(_))) => vec![(t(Key::RailVerdicts).to_string(), "\u{2014}".to_string())],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROLE_BUYER: &str = "buyer";
    const ROLE_SELLER: &str = "seller";

    fn outcome() -> Outcome {
        Outcome { state: 2, shares: vec!["0x3".into(), "0x7".into()], ruling_fee_from: vec!["0x1".into(), "0x0".into()], standby_fee: "0x5".into(), ruling_fee: "0x1".into() }
    }

    #[test]
    fn an_outcome_reads_one_row_pair_per_role_and_the_judges_two_fees() {
        let show = |r: &crate::money::Raw| r.value().map_or_else(|| "?".to_string(), |v| v.to_string());
        let roles = vec![ROLE_BUYER.to_string(), "escrowagent".to_string()];
        let got = lines(&roles, &outcome(), &show);
        assert_eq!(got.len(), 5);
        assert!(got[0].0.contains(&role_words(ROLE_BUYER)) && got[0].1 == "3");
        assert!(got[2].0.contains("escrowagent") && got[2].1 == "7", "认不得的角色词照原词");
        assert_eq!(got[4].1, crate::lang::fill2(crate::lang::Key::VerdictJudgeGetsLine, "5", "1"));
        assert_eq!(key("0xAA", "0xBB", 1, Ask::Advance), "0xaa/0xbb/1/advance");
        assert_ne!(key("0xaa", "0xbb", 1, Ask::Rung(0)), key("0xaa", "0xbb", 1, Ask::Rungs { min: 0, max: 0 }));
    }

    #[test]
    fn a_chain_not_read_and_a_venue_giving_no_figure_are_two_words() {
        use galeed_venue::read::ReadError;
        let unread = Miss::of(ReadError::Unread { what: "outcomeOf", reading: "unreachable".into(), who: Vec::new() });
        let refused = Miss::of(ReadError::Refused { what: "outcomeOf", said: galeed_venue::read::REVERTED });
        let shape = Miss::of(ReadError::Shape { what: "outcomeOf" });
        assert!(matches!(unread, Miss::Unread(_)), "读不成归读不成");
        assert!(matches!(refused, Miss::NotAnswered(_)) && matches!(shape, Miss::NotAnswered(_)), "场所回退或答形不解归场所不答");
        assert_ne!(unread.word(), refused.word(), "两句不同");
        assert!(!unread.reason().is_empty() && !refused.reason().is_empty(), "各带拒名");
    }

    #[test]
    fn a_rung_heading_says_only_where_the_money_goes() {
        let _turn = crate::desk_port::bench::turn();
        use crate::lang::{fill1, Key};
        let roles = vec![ROLE_BUYER.to_string(), ROLE_SELLER.to_string()];
        let split = |b: &str, s: &str| Outcome { shares: vec![b.into(), s.into()], ..outcome() };
        crate::lang::set(crate::lang::Lang::Zh);
        assert_eq!(heading(&roles, &split("0x3e8", "0x0"), None).as_deref(), Some(crate::lang::t(Key::OutcomeAllRefundBuyer)), "全额归买家");
        assert_eq!(heading(&roles, &split("0", "1000"), None).as_deref(), Some(crate::lang::t(Key::OutcomeAllPaySeller)), "全额归卖家");
        let half = heading(&roles, &split("500", "500"), None).unwrap();
        assert!(half.matches("50%").count() == 2 && !half.contains("0x"), "两方各得一半,不带金额与地址:{half}");
        let third = heading(&roles, &split("1", "2"), None).unwrap();
        assert!(third.contains("33.3%") && third.contains("66.6%"), "{third}");
        let other = vec![ROLE_BUYER.to_string(), "escrowagent".to_string(), ROLE_SELLER.to_string()];
        let to_other = heading(&other, &Outcome { shares: vec!["0".into(), "9".into(), "0".into()], ..outcome() }, None).unwrap();
        assert_eq!(to_other, fill1(Key::OutcomeAllTo, "escrowagent"));
        let service = vec!["serving".to_string(), "paying".to_string()];
        assert_eq!(heading(&service, &split("9", "0"), None).as_deref(), Some("全额给服务方"), "victim: a judge who rules a service contract and reads its roles in the contract's own words");
        assert_eq!(heading(&service, &split("0", "9"), None).as_deref(), Some("全额给付款方"));
        let part = heading(&service, &split("4", "0"), Some(9)).unwrap();
        assert!(part.contains("44.4%") && !part.contains("全额"), "victim: a judge between two rungs, one giving half of what is claimed and one all of it, told of both that the provider gets it in full: {part}");
        assert_eq!(heading(&service, &split("9", "0"), Some(9)).as_deref(), Some("全额给服务方"));
        assert_eq!(heading(&roles, &split("0", "0"), None), None, "没有钱可分:行题只写阶");
        assert_eq!(heading(&roles, &Outcome { shares: vec!["7".into()], ..outcome() }, None), None, "份额读不全:行题只写阶");
    }
}
