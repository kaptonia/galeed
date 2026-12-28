use crate::cmd::{self, Misuse, Opts, Spec, Verb};
use crate::ledger;
use crate::logs;
use crate::keysource;
use crate::names as n;
use crate::seated;
use crate::net::Net;
use crate::v1::{self, Mint};
use galeed::body;
use galeed::cryptox::{self, Privkey};
use galeed::envelope;
use galeed::hexform;
use galeed::json::{self, Value};
use galeed_anchor::tx;
use galeed_chain::endpoints::Endpoints;
use galeed_roster as ro;
use galeed_scan::venue::{KEY_CHAIN_ID, KEY_CONTRACT, KEY_STANDARDS, KEY_VENUES};
use galeed_store::places;
use galeed_venue::{abi as vabi, deployment, read, write};
use std::cell::RefCell;
use std::ffi::OsStr;

pub(crate) fn run_auto(o: &Opts) -> Verb {
    venue_accept_auto(o)
}

pub(crate) fn run_pending(o: &Opts) -> Verb {
    anchor_pending(o)
}

const NET: [&str; 3] = [n::O_CHAIN, n::O_REPLAY, n::O_RECORD];

pub(crate) const RESOLVE: Spec = Spec { single: &[n::O_START_BLOCK, n::O_CONTRACT, n::O_CASE, n::O_SEAT, n::O_LOGS, n::O_DATA, NET[0], NET[1], NET[2], n::O_VAULT, n::O_PROXY], multi: &[n::O_DOC, n::O_RPC], dirs: &[], switches: &[] };
pub(crate) const JUDGE_DOC_PUBLISH: Spec = Spec { single: &[n::O_START_BLOCK, n::O_SENDS_OUT, n::O_DATA, n::O_LEDGER, n::O_ROOT, n::O_ENTRY, n::O_NAME, n::O_DOC_OUT, n::O_REGISTRY, n::O_CODE_HASH, n::O_KEY, n::O_VAULT, n::O_AS, NET[0], NET[1], NET[2], n::O_PROXY], multi: &[n::O_RPC], dirs: &[], switches: &[] };
pub(crate) const REGISTRY_DOC: Spec = Spec { single: &[n::O_ENTRY, n::O_ROOT, n::O_BASIS, n::O_ISSUED, n::O_NAME, n::O_OUT, n::O_CHECK, n::O_KEY, n::O_VAULT, n::O_AS], multi: &[], dirs: &[], switches: &[] };
pub(crate) const TERMS: Spec = Spec { single: &[n::O_HASH, n::O_FILE], multi: &[], dirs: &[], switches: &[] };
pub(crate) const CHECK: Spec = Spec { single: &[n::O_UNITS_TEXT, n::O_START_BLOCK, n::O_CONTRACT, n::O_CODE_HASH, n::O_REFERENCE, n::O_WHO, n::O_TOKEN, n::O_OUT, NET[0], NET[1], NET[2], n::O_PROXY], multi: &[n::O_RPC], dirs: &[], switches: &[n::O_UNITS_TEXT] };
pub(crate) const OUTCOME: Spec = Spec { single: &[n::O_START_BLOCK, n::O_CONTRACT, n::O_CASE, n::O_SEAT, n::O_RUNG, n::O_EXTRA, NET[0], NET[1], NET[2], n::O_PROXY], multi: &[n::O_RPC], dirs: &[], switches: &[] };
pub(crate) const DISCOVER: Spec = Spec { single: &[n::O_START_BLOCK, n::O_CODE_HASH, n::O_FROM_BLOCK, n::O_JUDGE, NET[0], NET[1], NET[2], n::O_PROXY], multi: &[n::O_RPC, n::O_AMANAH], dirs: &[], switches: &[] };
pub(crate) const AUTO: Spec = Spec { single: &[n::O_START_BLOCK, n::O_SENDS_OUT, n::O_KEY, n::O_VAULT, n::O_AS, n::O_DATA, NET[0], NET[1], NET[2], n::O_PROXY], multi: &[n::O_AMANAH, n::O_DOC, n::O_RPC], dirs: &[], switches: &[] };
pub(crate) const COMMIT: Spec = Spec { single: &[n::O_START_BLOCK, n::O_SENDS_OUT, n::O_CONTRACT, n::O_CASE, n::O_MANIFEST_HASH, n::O_KEY, n::O_VAULT, n::O_AS, n::O_AMANAH, NET[0], NET[1], NET[2], n::O_PROXY], multi: &[n::O_RPC], dirs: &[], switches: &[] };
pub(crate) const QUOTE: Spec = Spec { single: &[n::O_START_BLOCK, n::O_CONTRACT, n::O_VALUES, NET[0], NET[1], NET[2], n::O_PROXY], multi: &[n::O_RPC], dirs: &[], switches: &[] };
pub(crate) const EXPORT: Spec = Spec { single: &[n::O_START_BLOCK, n::O_ENTRY, n::O_DATA, n::O_LEDGER, n::O_ROOT, n::O_BASIS, n::O_REGISTRY, NET[0], NET[1], NET[2], n::O_VAULT, n::O_PROXY], multi: &[n::O_RPC, n::O_DOC], dirs: &[], switches: &[] };
pub(crate) const DISCLAIM: Spec = Spec { single: &[n::O_DATA, n::O_LEDGER, n::O_ROOT, n::O_KEY, n::O_VAULT, n::O_AS, n::O_NOTE_MD], multi: &[n::O_RESIGNATION], dirs: &[], switches: &[] };
pub(crate) const PENDING: Spec = Spec { single: &[n::O_START_BLOCK, n::O_SENDS_OUT, n::O_DATA, n::O_LEDGER, n::O_ROOT, n::O_KEY, n::O_VAULT, n::O_AS, n::O_REGISTRY, n::O_CODE_HASH, n::O_KIT_DIR, n::O_BASIS, NET[0], NET[1], NET[2], n::O_PROXY], multi: &[n::O_RPC, n::O_DOC], dirs: &[n::O_KIT_DIR], switches: &[] };

fn str_at<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k).and_then(Value::as_str)
}

fn int_at(v: &Value, k: &str) -> Option<u64> {
    match v.get(k) {
        Some(Value::Int(i)) => Some(*i),
        _ => None,
    }
}

fn arr_at<'a>(v: &'a Value, k: &str) -> &'a [Value] {
    match v.get(k) {
        Some(Value::Arr(a)) => a,
        _ => &[],
    }
}

pub(crate) fn ok_of(v: &Value) -> bool {
    matches!(v.get(n::K_OK), Some(Value::Bool(true)))
}

pub(crate) fn net_and_eps(o: &Opts) -> Result<(Net, Endpoints, u64), Misuse> {
    let chain = cmd::chain(&o)?;
    let net = Net::from(o)?;
    let eps = net.endpoints(&[chain])?;
    Ok((net, eps, chain))
}

fn amanah_files(o: &Opts) -> Result<Result<Vec<(Value, String, String)>, Value>, Misuse> {
    let read = o.many(n::O_AMANAH).iter().map(|a| Ok((a, cmd::read(a)?))).collect::<Result<Vec<_>, Misuse>>()?;
    let mut out = Vec::new();
    for (a, bytes) in read {
        match v1::amanah_entry(&bytes) {
            Ok((body, id)) => {
                let track = resolve::track_of(&body).to_string();
                out.push((body, id, track));
            }
            Err(refusal) => return Ok(Err(cmd::with(refusal, n::K_PATH, cmd::s(&a.to_string_lossy())))),
        }
    }
    Ok(Ok(out))
}

fn amanah_entry_file(a: &OsStr) -> Result<Result<(Value, String, Vec<u8>), Value>, Misuse> {
    let bytes = cmd::read(a)?;
    Ok(v1::amanah_entry(&bytes).map(|(b, id)| (b, id, bytes)))
}

pub(crate) fn writer(o: &Opts) -> Result<Result<(keysource::Held, String, std::path::PathBuf), Value>, Misuse> {
    v1::writer(o)
}

fn venue_key(o: &Opts) -> Result<Result<keysource::Held, Value>, Misuse> {
    keysource::signing(o, galeed::literals::SEAT_JUDGE)
}

fn keccak_hex(b: &[u8]) -> String {
    hexform::encode(&cryptox::keccak256(b))
}

fn lower(s: &str) -> String {
    s.to_ascii_lowercase()
}

pub use galeed_roster::{QuoteKeys, QUOTE_KEYS, QUOTE_KEYS_ANY, QUOTE_KEYS_TOKEN};

mod doc;
pub use doc::*;
mod resolve;
pub use resolve::*;
mod venue;
pub(crate) use venue::*;
pub use venue::{book_gate, coverage, declared_by, in_public_basis, terms_digest, terms_match, unrecognised, Covered};
mod seat;
pub use seat::*;
mod locked;
pub use locked::*;
mod auto;
use auto::*;
pub use auto::{accept_clock, cap_reached, cap_unreadable, lands_late, max_open, open_beside};
mod economy;
pub use economy::*;
mod records;
pub use records::*;
mod views;
pub use views::*;
mod declared;
pub use declared::*;

#[cfg(test)]
mod doc_tests {
    use super::*;

    #[test]
    fn the_judge_document_is_the_registry_laws_table_and_its_publish_cells_fail_one_by_one() {
        let (judge, root, other) = ("0x1111111111111111111111111111111111111111", "0x2222222222222222222222222222222222222222", "0x3333333333333333333333333333333333333333");
        let entry = format!("0x{}", "ee".repeat(32));
        let basis = |senders: &[&str]| {
            let s: Vec<String> = senders.iter().map(|x| format!("\"{x}\"")).collect();
            json::read_open(format!(r#"{{"chains":[{{"chainId":1,"fromBlock":0,"toBlock":9,"registries":["{other}"],"senders":[{}]}}]}}"#, s.join(",")).as_bytes()).unwrap()
        };
        let card = Card { name: Some("本席".into()), ..Card::default() };
        let doc = judge_doc(judge, 7, &entry, root, basis(&[judge, root]), &card).expect("写得出");
        let read = match ro::decode(&ro::Publication::of(judge, 0, 0, &doc)) {
            Ok(ro::Doc::Judge(d)) => d,
            other => panic!("读成判官文档:{other:?}"),
        };
        assert_eq!((read.judge.as_str(), read.issued, read.entry_id.as_str(), read.root.as_str()), (judge, 7, entry.as_str(), root));
        assert!(read.unknown_fields.is_empty(), "表外一员也不带:{:?}", read.unknown_fields);
        let lineage = [root.to_string(), judge.to_string()];
        let cells = |d: &[u8], sender: &str, e: &str| doc_checks(d, sender, e, &lineage, None);
        assert!(cells(&doc, judge, &entry).iter().all(|(_, c)| *c != Some(false)), "四格皆过");
        let fails = |c: Vec<(&'static str, Option<bool>)>| c.into_iter().filter(|(_, x)| *x == Some(false)).map(|(k, _)| k).collect::<Vec<_>>();
        assert_eq!(fails(cells(&doc, other, &entry)), vec![n::J_JUDGE], "发送者不是文档的 judge");
        assert_eq!(fails(cells(&doc, judge, &format!("0x{}", "ab".repeat(32)))), vec![n::K_ENTRY], "所提供的不是这一条");
        let short = judge_doc(judge, 7, &entry, root, basis(&[judge]), &card).unwrap();
        assert_eq!(fails(cells(&short, judge, &entry)), vec![n::K_LINEAGE], "基准漏了根");
        assert_eq!(fails(cells(b"{}", judge, &entry)), vec![n::J_KIND, n::J_JUDGE, n::K_ENTRY, n::K_LINEAGE], "读不成判官文档");
        assert_eq!(doc_face(&doc, &cells(&doc, judge, &entry)).get(n::K_WORD).and_then(Value::as_str), Some(keccak_hex(&doc).as_str()), "答 word,不答 amanahHash");
    }
}

#[cfg(test)]
mod card_tests {
    use super::*;

    #[test]
    fn a_card_published_again_keeps_the_cells_not_given() {
        let now = json::read_open(br#"{"home":"https://seat.example","name":"Seat A","note_md":"Write to the seat."}"#).unwrap();
        let given = Card { name: Some("Seat B".into()), ..Card::default() };
        let c = card_over(given.clone(), Some(&now));
        assert_eq!((c.name.as_deref(), c.home.as_deref(), c.note_md.as_deref()), (Some("Seat B"), Some("https://seat.example"), Some("Write to the seat.")));
        let c = card_over(given, None);
        assert_eq!((c.name.as_deref(), c.home, c.note_md), (Some("Seat B"), None, None));
    }
}

#[cfg(test)]
mod declare_tests {
    use super::*;

    #[test]
    fn a_guild_track_declares_its_covenants_venues_and_every_quote_key_form() {
        let (a, b, h) = ("0x1111111111111111111111111111111111111111", "0x2222222222222222222222222222222222222222", format!("0x{}", "33".repeat(32)));
        let guild = json::read_open(
            format!(r#"{{"quotes":{{"5":"0x","1:{a}":"0x01","1:{h}":"0x02","01":"0x03"}},"text_md":"x","venues":[{{"chainId":1,"codeHash":"{h}","contract":"{b}"}}]}}"#).as_bytes(),
        )
        .unwrap();
        let personal = json::read_open(br#"{"chains":[{"chainId":9}],"text_md":"y"}"#).unwrap();
        let d = declared_by([(&guild, "galeed:guild:1:0x4444444444444444444444444444444444444444"), (&personal, n::TRACK_PERSONAL)]);
        let ids = |k: &str| arr_at(&d, k).iter().map(|e| (int_at(e, KEY_CHAIN_ID).unwrap(), str_at(e, KEY_CONTRACT).or(str_at(e, n::S_CODE_HASH)).unwrap_or("").to_string())).collect::<Vec<_>>();
        assert_eq!(ids(n::I_CHAINS), vec![(5, String::new())], "裸键一枚成链项;前导零的读不成;本席体的同名员不算");
        assert_eq!(ids(KEY_VENUES), vec![(1, b.to_string()), (1, a.to_string())], "判法 venues 与地址键");
        assert_eq!(ids(KEY_STANDARDS), vec![(1, h.clone())], "码键");
        assert_eq!(arr_at(&d, KEY_VENUES)[0].get(n::S_CODE_HASH).and_then(Value::as_str), Some(h.as_str()), "判法 venues 的码随项钉住");
    }
}
