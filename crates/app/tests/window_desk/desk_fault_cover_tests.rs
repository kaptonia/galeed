use super::*;

const NOT_REFUSALS: [(&str, &str); 12] = [
    ("roster-build", "动词名(名单构建),只进旗表与动词表,不作拒名"),
    ("roster-diff", "动词名,只进旗表与动词表"),
    ("roster-fetch", "动词名,只进旗表与动词表"),
    ("roster-verify", "动词名,只进旗表与动词表"),
    ("roster-publish", "动词名,只进旗表与动词表"),
    ("roster-retire", "动词名,只进旗表与动词表"),
    ("roster-resume", "动词名,只进旗表与动词表"),
    ("roster-succeed", "动词名,只进旗表与动词表"),
    ("roster-dues", "动词名,只进旗表与动词表"),
    ("roster-proposal-status", "动词名,只进旗表与动词表"),
    ("roster-proposal-execute", "动词名,只进旗表与动词表"),
    ("expires", "答里的键名(面板一行的到期),只由面板行读,不作拒名"),
];

const OWN_FACE: [(&str, &str); 0] = [];

const UNREACHED: [(&str, &str); 11] = [
    ("some-undone", "几个对象没办成而缘由不一时由命令行合成的总名(codes_own::undone 只被命令行各动词的答调用);窗上每一笔各说自己的那一名"),
    ("desktop", "命令行经门问桌面而桌面不答时由命令行自己答(cmd::Reason::Desktop);桌面不跑门的客户端,窗上不产生这一名"),
    ("on-desktop", "命令行对只许在桌面上做的动词答的理由;桌面上那一键自己做,窗上不产生这一名"),
    ("queued", "命令行经门锚定而桌面设为只入队列时由命令行答;窗上说的是锚定队列自己的那一句"),
    ("door-unread", "命令行经门而桌面读不成所递的请求时由命令行答;窗上说的是桌面自己的那一名"),
    ("in-flight", "命令行经门而桌面同一件事正在做时由命令行答;窗上说的是桌面自己的那一名"),
    ("outcome-lost", "命令行经门而桌面做了一半丢了结局时由命令行答;窗上说的是桌面自己的那一名"),
    ("rekeying", "命令行经门而桌面正在换保管库的钥时由命令行答;窗上说的是桌面自己的那一名"),
    ("desk-rule", "桌面经门答命令行时把本家记录或设置的拒包成这一名(token 即那一名);窗上说的是 token 那一名"),
    ("no-home", "命令行经门而桌面没开这一个家时由命令行答(门码 NO_HOME);窗上说的是桌面自己的那一名"),
    ("desk-locked", "命令行经门而桌面锁着等人解锁时由命令行答(门码 LOCKED);窗上是解锁页本身"),
];

fn r_literals(src: &str) -> Vec<String> {
    src.lines()
        .filter_map(|l| l.trim().strip_prefix("pub const R_"))
        .filter_map(|rest| rest.split_once(": &str = \"").map(|(_, v)| v))
        .filter_map(|v| v.split_once("\";").map(|(v, _)| v.to_string()))
        .collect()
}

fn arm_words(src: &str, func: &str) -> Vec<String> {
    let at = src.find(func).expect("the function is there");
    let body = &src[at..];
    let end = body.find("\n    }\n").unwrap_or(body.len());
    body[..end].split("=> \"").skip(1).filter_map(|x| x.split_once('"').map(|(w, _)| w.to_string())).collect()
}

fn said_by_the_outlet(name: &str) -> bool {
    crate::actions::refusal_key(name).is_some() || Key::of_said(name).is_some() || Known::of_name(name).is_some_and(|k| k.sentence() != Key::RefusalOther)
}

type Consts = std::collections::BTreeMap<String, Vec<(String, String)>>;

fn sources(dir: &std::path::Path, out: &mut Vec<(String, String)>) {
    for e in std::fs::read_dir(dir).expect("the sources").flatten() {
        let p = e.path();
        if p.is_dir() {
            sources(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            let stem = match p.file_stem().and_then(|x| x.to_str()) {
                Some("mod") => p.parent().and_then(|x| x.file_name()).and_then(|x| x.to_str()).unwrap_or_default().to_string(),
                stem => stem.unwrap_or_default().to_string(),
            };
            out.push((stem, std::fs::read_to_string(&p).expect("read")));
        }
    }
}

fn consts_of(files: &[(String, String)]) -> Consts {
    let mut out = Consts::new();
    for (stem, src) in files {
        for l in src.lines() {
            let l = l.trim();
            let Some(rest) = l.strip_prefix("pub const ").or_else(|| l.strip_prefix("pub(crate) const ")).or_else(|| l.strip_prefix("const ")) else { continue };
            if let Some((name, v)) = rest.split_once(": &str = \"").and_then(|(n, v)| Some((n, v.split_once("\";")?.0))) {
                out.entry(name.to_string()).or_default().push((stem.clone(), v.to_string()));
            }
        }
    }
    out
}

const REFUSING: [&str; 8] = ["Refusal::named(", "refused(", "rule(", "Err(", "bad(", "nowhere(", "fail(", "return Some("];

fn given_as_refusals(files: &[(String, String)], consts: &Consts) -> Vec<String> {
    let mut out = Vec::new();
    for (stem, src) in files {
        let src = src.split("\nmod tests {").next().unwrap_or_default();
        for r in REFUSING {
            for after in src.split(r).skip(1) {
                let after = ["&", "crate::lang::with_detail(", "with_detail("].iter().fold(after, |a, p| a.strip_prefix(p).unwrap_or(a));
                let path: String = after.chars().take_while(|c| c.is_alphanumeric() || *c == '_' || *c == ':').collect();
                let mut parts = path.rsplit("::");
                let (Some(name), module) = (parts.next(), parts.next()) else { continue };
                if name.len() < 3 || name.chars().any(|c| c.is_ascii_lowercase()) {
                    continue;
                }
                let module = match module {
                    Some("n") => "names",
                    Some(m) => m,
                    None => stem.as_str(),
                };
                let Some(all) = consts.get(name) else { continue };
                let here: Vec<&(String, String)> = all.iter().filter(|(m, _)| m == module).collect();
                let here = if here.is_empty() { all.iter().collect() } else { here };
                out.extend(here.into_iter().map(|(_, v)| v.clone()));
            }
        }
    }
    out.retain(|v| !v.is_empty() && v.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '.'));
    out.sort();
    out.dedup();
    out
}

#[test]
fn every_name_the_desk_refuses_by_has_its_sentence_whatever_its_constant_is_called() {
    let crates = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("the crates").to_path_buf();
    let (mut app, mut below) = (Vec::new(), Vec::new());
    sources(&crates.join("app/src"), &mut app);
    for c in ["galeed-cli", "galeed-venue", "galeed-chain", "galeed-papers", "galeed-glue", "galeed-roster", "galeed-casepost"] {
        sources(&crates.join(c).join("src"), &mut below);
    }
    let consts = consts_of(&[app.clone(), below].concat());
    let names = given_as_refusals(&app, &consts);
    assert!(names.len() > 200 && names.contains(&galeed_cli::names::D_PAST_WINDOW.to_string()), "the reading of the sources: {}", names.len());
    let own_table = |n: &str| ["door.why:", "quality.carried:"].iter().any(|t| crate::lang_own::FAMILIES.iter().find(|(p, _, _)| p == t).expect("a page's own table").1.iter().any(|(x, _)| *x == n));
    let missing: Vec<&String> = names.iter().filter(|n| !said_by_the_outlet(n) && !own_table(n) && !NOT_REFUSALS.iter().chain(UNREACHED.iter()).chain(OWN_FACE.iter()).any(|(r, _)| r == n)).collect();
    assert!(missing.is_empty(), "victim: whoever is refused by one of these and shown an unknown cause: {} {missing:?}", names.len());
}

#[test]
fn every_named_refusal_below_is_said_or_registered_as_not_reaching_the_window() {
    let mut names = r_literals(include_str!("../../../galeed-cli/src/names.rs"));
    names.extend(r_literals(include_str!("../../../galeed-cli/src/v4/panel.rs")).into_iter().filter(|n| n.starts_with("draw-")));
    names.extend(include_str!("../../../galeed-cli/src/v4/panel.rs").lines().filter_map(|l| l.trim().strip_prefix("pub const DRAW_")).filter_map(|r| r.split_once(": &str = \"")).filter_map(|(_, v)| v.split_once("\";").map(|(v, _)| v.to_string())));
    names.extend(arm_words(include_str!("../../../galeed-chain/src/delegation.rs"), "pub fn name(&self)"));
    names.extend(arm_words(&std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../vendor/zikaron-crates/crates/zikaron-anchor/src/scan.rs")).expect("the snapshot's log scan"), "pub fn code(&self)"));
    names.extend(galeed_chain::body::URL_REFUSALS.iter().map(|s| s.to_string()));
    names.push(galeed_chain::logs::UNDEPLOYED.to_string());
    names.push(galeed_chain::tasks::IN_FLIGHT.to_string());
    names.sort();
    names.dedup();
    assert!(names.len() > 140, "源里读得到的名太少,读法坏了:{}", names.len());
    let wrappers: Vec<&str> = crate::window::desk::WRAPPERS.to_vec();
    let mut missing = Vec::new();
    for n in &names {
        let registered = NOT_REFUSALS.iter().chain(UNREACHED.iter()).any(|(r, _)| r == n);
        if !said_by_the_outlet(n) && !registered {
            missing.push(n.clone());
        }
        assert!(!(said_by_the_outlet(n) && registered), "{n} 既有话又登记为到不了窗");
    }
    assert!(missing.is_empty(), "下层具名拒在句表无行,也没登记为到不了窗:{missing:?}");
    for w in wrappers {
        assert!(said_by_the_outlet(w), "包着下层名的 {w} 自己也要有一句(下层名无句时说它)");
    }
    for (n, why) in NOT_REFUSALS.iter().chain(UNREACHED.iter()) {
        assert!(names.contains(&n.to_string()), "登记的 {n} 已不在下层源里(过期)");
        assert!(!why.is_empty());
    }
}

#[test]
fn the_one_outlet_says_every_part_in_words() {
    use crate::actions::Refusal;
    use crate::window::desk::{refusal_parts, refusal_sentence, said};
    let (_turn, _) = crate::desk_port::bench::empty();
    crate::lang::set(crate::lang::Lang::Zh);
    assert_eq!(said(galeed_cli::names::R_READ), t(Key::RefusalChainRead), "名片一格读不到");
    assert_eq!(said("no-such-name-anywhere"), t(Key::RefusalOther));
    assert_eq!(refusal_sentence(&Refusal::named("key-delegated:0x1234".into())), "这把钥带着委托,先清除委托再发:0x1234");
    let funds = format!("{}:have=0:need=756930812867801:chain=1", galeed_cli::names::R_FUNDS);
    let (head, detail) = refusal_parts(&Refusal::named(funds));
    assert_eq!(head, t(Key::RefusalInsufficientFunds));
    assert_eq!(detail.as_deref(), Some("现有 0 ETH;需要 0.000757 ETH"), "need、have 按 ETH 说,chain=1 不上主面");
    let wrapped = format!("{}:1:{}", galeed_cli::names::R_SUCCESSION_REFUSED, galeed_cli::names::R_OWED_ANCHORS);
    assert_eq!(refusal_sentence(&Refusal::named(wrapped.clone())), "尚有 1 条未上链,先上链再换");
    assert_eq!(crate::window::desk_shell::next_step(&Refusal::named(wrapped)), Known::of_name(galeed_cli::names::R_OWED_ANCHORS).map(|k| t(k.next().key())).unwrap(), "下一步随所带的那一名");
    for u in [galeed_cli::exit::Unread::NoLabel, galeed_cli::exit::Unread::NoBasis] {
        assert!(Key::of_exit_unread(u.name()).is_some(), "{} 有句", u.name());
    }
}

#[test]
fn a_moved_roster_draft_is_stepped_to_read_again() {
    use crate::actions::Refusal;
    let (_turn, _) = crate::desk_port::bench::empty();
    crate::lang::set(crate::lang::Lang::Zh);
    let r = Refusal::named(crate::roster::R_DRAFT_MOVED.to_string());
    assert_eq!(crate::window::desk::refusal_parts(&r).0, t(Key::RefusalRosterDraftMoved));
    assert_eq!(crate::window::desk_shell::next_step(&r), t(Key::FaultNextReread), "重读,不去设置里找");
}
