use galeed::cryptox::keccak256;
use galeed::hexform;
use galeed::json::{self, Value};
use galeed_anchor::abi as registry;
use galeed_payout::doc::{document_bytes, Body, Client, Issue, Referral, ReferralTo, Segment};
use galeed_read::wire::{obj, s};
use galeed_read::Session;
use galeed_roster as ro;

const CHAIN: u64 = 31_337;
const REGISTRY: &str = "0x00000000000000000000000000000000000000f1";
const BOOK: &str = "0x00000000000000000000000000000000000000f2";
const VENUE: &str = "0x00000000000000000000000000000000000000d1";
const ELSEWHERE: &str = "0x00000000000000000000000000000000000000d2";
const G1: &str = "0x00000000000000000000000000000000000000a1";
const G2: &str = "0x00000000000000000000000000000000000000a2";
const J1: &str = "0x00000000000000000000000000000000000000e1";
const J2: &str = "0x00000000000000000000000000000000000000e2";
const J3: &str = "0x00000000000000000000000000000000000000e3";
const J3_NOW: &str = "0x00000000000000000000000000000000000000e4";
const BROKER: &str = "0x00000000000000000000000000000000000000b1";
const CLIENT: &str = "0x00000000000000000000000000000000000000c1";
const PAYEE: &str = "0x00000000000000000000000000000000000000c9";
const BOOK_CODE: &str = include_str!("data/succession-book-runtime.hex");

#[derive(Default)]
struct Chain {
    logs: Vec<Value>,
    down: Option<&'static str>,
}

fn sig(name: &str) -> String {
    hexform::encode(&keccak256(name.as_bytes()))
}

fn word(address: &str) -> String {
    format!("0x{}{}", "0".repeat(24), &address[2..])
}

fn wrapped(document: &[u8]) -> String {
    let body = &hexform::encode(document)[2..];
    format!("0x{:064x}{:064x}{body}{}", 32, document.len(), "0".repeat((64 - body.len() % 64) % 64))
}

fn made(m: Vec<(&str, Value)>) -> Vec<u8> {
    json::canonical(&obj(m)).unwrap()
}

impl Chain {
    fn log(&mut self, at: u64, address: &str, topics: &[String], data: String) {
        let n = self.logs.len() as u64;
        self.logs.push(obj(vec![
            ("address", s(address)),
            ("blockNumber", s(&format!("0x{at:x}"))),
            ("data", s(&data)),
            ("logIndex", s(&format!("0x{n:x}"))),
            ("topics", Value::Arr(topics.iter().map(|t| s(t)).collect())),
            ("transactionHash", s(&format!("0x{:064x}", 7_000 + n))),
        ]));
    }

    fn publish(&mut self, at: u64, by: &str, document: &[u8]) -> String {
        let id = ro::Publication::of(by, at, 0, document).word;
        self.log(at, REGISTRY, &[sig(registry::PUBLISHED), word(by), id.clone()], wrapped(document));
        id
    }

    fn covenant(&mut self, at: u64, by: &str, text: &str, venue: &str) -> String {
        let quotes = obj(vec![(format!("{CHAIN}:{venue}").as_str(), s("1%"))]);
        self.publish(at, by, &made(vec![("chainId", Value::Int(CHAIN)), ("guild", s(by)), ("issued", Value::Int(1)), ("kind", s(ro::KIND_GUILDAMANAH)), ("quotes", quotes), ("text_md", s(text)), ("version", Value::Int(1))]));
        ro::text_word(text)
    }

    fn roster(&mut self, at: u64, by: &str, judges: &[&str]) {
        let judges = Value::Arr(judges.iter().map(|j| s(j)).collect());
        self.publish(at, by, &made(vec![("chainId", Value::Int(CHAIN)), ("guild", s(by)), ("issued", Value::Int(1)), ("judges", judges), ("kind", s(ro::KIND_ROSTER))]));
    }

    fn share(&mut self, at: u64, by: &str) -> String {
        let issue = Issue { guild: by.into(), issued: at };
        let referral = Referral { chain_id: CHAIN, broker: BROKER.into(), from: 0, until: 9_000_000_000, schedule: vec![Segment { bps: 1_000, days: None }], to: ReferralTo::Address(PAYEE.into()), replaces: None, note_md: None };
        let declaration = self.publish(at, by, &document_bytes(Some(&issue), &Body::Referral(referral)).unwrap());
        self.publish(at + 1, by, &document_bytes(Some(&issue), &Body::Client(Client { declaration, client: CLIENT.into(), until: None })).unwrap())
    }

    fn handed_on(&mut self, at: u64, from: &str, to: &str) {
        self.log(at, BOOK, &[sig(registry::BOOK_DECLARED), word(from), word(to)], "0x".into());
        self.log(at + 1, BOOK, &[sig(registry::BOOK_ACCEDED), word(from), word(to), word(from)], "0x".into());
    }

    fn seated(&mut self, at: u64, judge: &str) {
        self.log(at, VENUE, &[sig(galeed_venue::abi::SEATED), word(judge), format!("0x{}", "ca".repeat(32))], format!("0x{:064x}", 0));
    }

    fn answer(&self, r: &Value) -> Result<String, ()> {
        let text = |v: Option<&Value>| v.and_then(Value::as_str).unwrap_or_default().to_ascii_lowercase();
        let params = r.get("params").and_then(Value::as_arr).cloned().unwrap_or_default();
        Ok(match text(r.get("method")).as_str() {
            "eth_blocknumber" => "\"0x64\"".into(),
            "eth_getblockbynumber" => {
                let n = galeed_payout::reads::quantity(&text(params.first())).unwrap();
                format!(r#"{{"hash":"0x{n:064x}","number":"0x{n:x}","timestamp":"0x{:x}"}}"#, 1_700_000_000 + n * 12)
            }
            "eth_getcode" => match text(params.first()).as_str() {
                BOOK => format!("\"{}\"", BOOK_CODE.trim()),
                VENUE => "\"0x6001\"".into(),
                _ => "\"0x\"".into(),
            },
            "eth_getlogs" => {
                let topics = params[0].get("topics").and_then(Value::as_arr).cloned().unwrap_or_default();
                if self.down.is_some_and(|d| sig(d) == text(topics.first())) {
                    return Err(());
                }
                let fits = |l: &&Value| {
                    let own = l.get("topics").and_then(Value::as_arr).unwrap();
                    let at = params[0].get("address").is_none_or(|a| text(Some(a)) == text(l.get("address")));
                    at && topics.iter().enumerate().all(|(i, want)| match want {
                        Value::Null => true,
                        Value::Arr(any) => any.iter().any(|w| own.get(i).is_some_and(|x| text(Some(x)) == text(Some(w)))),
                        one => own.get(i).is_some_and(|x| text(Some(x)) == text(Some(one))),
                    })
                };
                json::canonical_text(&Value::Arr(self.logs.iter().filter(fits).cloned().collect()))
            }
            other => panic!("{other} is not asked of this chain"),
        })
    }

    fn check(&self, note: &str, covenant: Option<&str>, judges: Option<&[&str]>) -> Value {
        let table = obj(vec![("book", s(BOOK)), ("fromBlock", Value::Int(0)), ("registry", s(REGISTRY))]);
        let mut q = vec![("broker", s(BROKER)), ("chainId", Value::Int(CHAIN)), ("note", s(note)), ("parties", Value::Arr(vec![s(CLIENT)])), ("publisher", obj(vec![("address", s(G1)), ("role", s("guild"))])), ("table", table), ("venue", obj(vec![("contract", s(VENUE))]))];
        q.extend(covenant.map(|c| ("covenant", s(c))));
        q.extend(judges.map(|j| ("judges", Value::Arr(j.iter().map(|x| s(x)).collect()))));
        let mut open = Session::open("precheck", &obj(q)).expect("a question");
        let mut replies = Vec::new();
        for _ in 0..80 {
            let step = open.step(&Value::Arr(std::mem::take(&mut replies))).expect("a step");
            if step.get("kind").and_then(Value::as_str) == Some("done") {
                return step.get("report").cloned().unwrap();
            }
            for r in step.get("requests").and_then(Value::as_arr).into_iter().flatten() {
                let said = self.answer(r).map_or_else(|()| ("error", obj(vec![("kind", s("rpc")), ("text", s("no"))])), |x| ("result", s(&x)));
                replies.push(obj(vec![("id", r.get("id").cloned().unwrap()), said, ("source", s("http://one/"))]));
            }
        }
        panic!("no end")
    }
}

fn say(v: &Value) -> &str {
    v.get("say").and_then(Value::as_str).unwrap_or_default()
}

fn pass(v: &Value, item: &str) -> Option<bool> {
    let row = v.get("items").and_then(Value::as_arr)?.iter().find(|x| x.get("item").and_then(Value::as_str) == Some(item))?.clone();
    match row.get("pass") {
        Some(Value::Bool(b)) => Some(*b),
        _ => None,
    }
}

fn names(v: &Value, k: &str) -> Option<Vec<String>> {
    v.get(k)?.as_arr().map(|a| a.iter().map(|x| x.as_str().or_else(|| x.get("covenant")?.as_str()).unwrap_or_default().to_string()).collect())
}

fn ready() -> (Chain, String, String) {
    let mut c = Chain::default();
    let covenant = c.covenant(1, G1, "the rules", VENUE);
    c.roster(2, G1, &[J1]);
    let note = c.share(3, G1);
    (c, covenant, note)
}

fn without_found(v: &Value) -> Value {
    let Value::Obj(m) = v else { panic!() };
    Value::Obj(m.iter().filter(|(k, _)| !["covenants", "judges", "export"].contains(&k.as_str())).cloned().collect())
}

#[test]
fn a_guild_named_alone_is_checked_against_its_own_covenant_and_roster_as_if_both_had_been_given() {
    let (c, covenant, note) = ready();
    let given = c.check(&note, Some(&covenant), Some(&[J1]));
    assert_eq!(say(&given), "yes", "{given:?}");
    assert!(given.get("covenants").is_none() && given.get("judges").is_none() && !given.get("export").and_then(Value::as_str).unwrap().contains("covenants"), "both given: the answer keeps the form it had");
    let found = c.check(&note, None, None);
    assert_eq!((names(&found, "covenants"), names(&found, "judges")), (Some(vec![covenant.clone()]), Some(vec![J1.to_string()])), "{found:?}");
    assert_eq!(without_found(&found), without_found(&given), "victim: a broker told one thing when the library looks and another when they type");
    let one = &found.get("covenants").and_then(Value::as_arr).unwrap()[0];
    assert_eq!((one.get("items"), say(one)), (found.get("items"), "yes"));
    for (a, b) in [(Some(covenant.as_str()), None), (None, Some([J1].as_slice()))] {
        let half = c.check(&note, a, b);
        assert_eq!((names(&half, "covenants"), names(&half, "judges"), say(&half)), (Some(vec![covenant.clone()]), Some(vec![J1.to_string()]), "yes"));
    }
}

#[test]
fn no_covenant_that_names_the_venue_fails_that_item_and_is_not_a_reading_that_failed() {
    let mut c = Chain::default();
    c.covenant(1, G1, "the rules", ELSEWHERE);
    c.roster(2, G1, &[J1]);
    let note = c.share(3, G1);
    let r = c.check(&note, None, None);
    assert_eq!((names(&r, "covenants"), names(&r, "judges")), (Some(vec![]), Some(vec![J1.to_string()])), "{r:?}");
    assert_eq!((pass(&r, "venue-named"), pass(&r, "stable"), pass(&r, "no-earlier-note"), say(&r)), (Some(false), Some(true), Some(true), "no"), "the other items are still answered");
    assert_eq!(r.get("failures"), Some(&Value::Arr(vec![])));
}

#[test]
fn every_covenant_that_names_the_venue_is_checked_a_superseded_one_too_and_the_worst_is_the_answer() {
    let mut c = Chain::default();
    let shared = c.covenant(1, G1, "shared", VENUE);
    let first_only = c.covenant(2, G1, "first key only", VENUE);
    c.covenant(3, G2, "shared", VENUE);
    let note = c.share(4, G1);
    c.share(6, G2);
    c.handed_on(20, G1, G2);
    c.roster(30, G2, &[J1]);
    let r = c.check(&note, None, None);
    let each: Vec<(String, String)> = r.get("covenants").and_then(Value::as_arr).unwrap().iter().map(|x| (x.get("covenant").and_then(Value::as_str).unwrap().to_string(), say(x).to_string())).collect();
    assert_eq!(each, [(shared.clone(), "yes".to_string()), (first_only, "not-yet".to_string())], "victim: a broker told yes while the case can still be opened under the covenant only one key published: {r:?}");
    assert_eq!((say(&r), pass(&r, "stable"), pass(&r, "my-note")), ("not-yet", Some(false), Some(true)));
    assert_eq!(say(&c.check(&note, Some(&shared), None)), "yes", "the one named alone");
}

#[test]
fn each_judge_the_roster_lists_is_checked_under_the_key_now_in_office_and_one_that_fails_is_named() {
    let (mut c, _, note) = ready();
    c.roster(10, G1, &[J1, J2, J3]);
    c.handed_on(12, J3, J3_NOW);
    c.seated(20, J2);
    let r = c.check(&note, None, None);
    assert_eq!(names(&r, "judges"), Some(vec![J1.to_string(), J2.to_string(), J3_NOW.to_string()]), "the last roster, each at the key in office: {r:?}");
    let row = r.get("items").and_then(Value::as_arr).unwrap().iter().find(|x| x.get("item").and_then(Value::as_str) == Some("every-judge")).cloned().unwrap();
    assert_eq!((say(&r), pass(&r, "every-judge"), row.get("args").and_then(|a| a.get("judge")).and_then(Value::as_str)), ("not-yet", Some(false), Some(J2)));
    assert_eq!(say(&c.check(&note, None, Some(&[J1]))), "yes", "the given judge alone");
}

#[test]
fn a_guild_with_no_roster_in_force_has_nobody_to_check_and_never_passes() {
    let mut c = Chain::default();
    c.covenant(1, G1, "the rules", VENUE);
    let note = c.share(3, G1);
    let none = c.check(&note, None, None);
    c.roster(5, G1, &[J1]);
    assert_eq!(say(&c.check(&note, None, None)), "yes");
    c.log(6, REGISTRY, &[sig(registry::STATUS_CHANGED), word(G1)], format!("0x{:064x}", 0));
    let retired = c.check(&note, None, None);
    for r in [none, retired] {
        assert_eq!((names(&r, "judges"), say(&r), pass(&r, "every-judge")), (Some(vec![]), "no", Some(false)), "victim: a broker told yes by a check of nobody: {r:?}");
    }
}

#[test]
fn a_roster_or_a_covenant_that_was_not_read_is_said_to_be_unread_and_never_to_be_missing() {
    let (c, covenant, note) = ready();
    let mut broken = ready().0;
    broken.publish(9, G1, &made(vec![("chainId", Value::Int(CHAIN)), ("guild", s(G1)), ("kind", s(ro::KIND_ROSTER))]));
    let down = |of: &'static str| Chain { logs: c.logs.clone(), down: Some(of) };
    for (what, chain) in [("the last roster does not read", broken), ("its standing did not come back", down(registry::STATUS_CHANGED)), ("the documents did not come back", down(registry::PUBLISHED)), ("the keys did not come back", down(registry::BOOK_ACCEDED))] {
        let r = chain.check(&note, None, None);
        assert_eq!((say(&r), r.get("covenants"), r.get("judges")), ("unread", Some(&Value::Null), Some(&Value::Null)), "{what}: {r:?}");
        assert_eq!(r.get("failures").and_then(Value::as_arr).map(Vec::len), Some(1), "{what}");
    }
    assert_eq!(say(&down(registry::STATUS_CHANGED).check(&note, Some(&covenant), Some(&[J1]))), "yes", "what was given is not looked for");
}

#[test]
fn a_covenant_or_a_judge_given_out_of_form_opens_nothing() {
    let q = |covenant: Value, judges: Value| obj(vec![("broker", s(BROKER)), ("chainId", Value::Int(CHAIN)), ("covenant", covenant), ("judges", judges), ("note", s(&format!("0x{}", "11".repeat(32)))), ("parties", Value::Arr(vec![s(CLIENT)])), ("publisher", obj(vec![("address", s(G1)), ("role", s("guild"))])), ("table", obj(vec![("fromBlock", Value::Int(0)), ("registry", s(REGISTRY))])), ("venue", obj(vec![("contract", s(VENUE))]))]);
    assert!(Session::open("precheck", &q(Value::Null, Value::Null)).is_some());
    assert!(Session::open("precheck", &q(s("0x12"), Value::Null)).is_none() && Session::open("precheck", &q(Value::Null, Value::Arr(vec![]))).is_none(), "victim: a mistyped covenant taken for one left out");
}
