use crate::cmd::{self, Misuse, Opts};
use crate::names;
use crate::net::Net;
use galeed::audit;
use galeed::hexform;
use galeed::json::Value;
use galeed_scan::scan;
use galeed_store::places;
use std::path::PathBuf;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pile {
    pub names: Vec<String>,
    pub entries: Vec<Vec<u8>>,
}

impl Pile {
    pub fn bytes(&self) -> usize {
        self.entries.iter().map(Vec::len).sum()
    }
}

pub fn root(o: &Opts) -> Result<String, Misuse> {
    Ok(cmd::text(o.req(names::O_ROOT)?)?.to_string())
}

pub fn account_root(data: &std::path::Path, addr: &str) -> String {
    galeed_store::identity::account_root(data, addr, |candidate| {
        (|| {
        let Some(dir) = places::ledger_dir(data, candidate) else { return false };
        let Ok(read) = galeed_store::local::survey(&dir) else { return false };
        let entries: Vec<Value> = read.items.iter().filter_map(|b| galeed::envelope::accept(b).ok().map(|e| e.value)).collect();
        audit::lineage_local(candidate, &entries).contains(addr)
        })() || galeed_store::identity::record_keys(data, candidate).iter().any(|k| k == addr)
    })
}

pub const HAND_OFF_KINDS: [galeed::tokens::EntryType; 2] = [galeed::tokens::EntryType::Succession, galeed::tokens::EntryType::Migration];

pub fn handed_keys(entries: &[Vec<u8>]) -> Vec<String> {
    let mut out: Vec<String> = entries.iter().filter_map(|b| galeed::entry::check(b).ok()).filter(|e| HAND_OFF_KINDS.contains(&e.kind)).map(|e| e.author.to_ascii_lowercase()).collect();
    out.sort();
    out.dedup();
    out
}

pub fn handed_off(dir: &std::path::Path, key: &str, ids: &[[u8; 32]]) -> bool {
    let Ok(p) = pile(&dir.to_path_buf()) else { return false };
    let own: Vec<[u8; 32]> = p.entries.iter().filter_map(|b| galeed::entry::check(b).ok()).filter(|e| HAND_OFF_KINDS.contains(&e.kind) && e.author.eq_ignore_ascii_case(key)).map(|e| e.id).collect();
    !own.is_empty() && ids.iter().any(|i| !own.contains(i))
}

pub fn retired_here(dir: &std::path::Path, key: &str) -> bool {
    handed_off(dir, key, &[[0u8; 32]])
}


pub fn binds_now(dir: &std::path::Path, root: &str, recipient: &str) -> bool {
    let Ok(p) = pile(&dir.to_path_buf()) else { return true };
    binds_among(&p.entries, &crate::vault_own::port().landed(dir, root).unwrap_or_default(), recipient)
}

pub fn binds_among(entries: &[Vec<u8>], landed: &std::collections::BTreeSet<String>, recipient: &str) -> bool {
    let mut binds: Vec<(u64, String, String)> = entries
        .iter()
        .filter_map(|b| {
            let e = galeed::entry::check(b).ok().filter(|e| e.kind == galeed::tokens::EntryType::Keybinding)?;
            let to = e.body.get(names::B_RECIPIENT).and_then(Value::as_str).unwrap_or_default().to_string();
            Some((e.seq, hexform::encode(&galeed::cryptox::sha256(b)), to))
        })
        .collect();
    binds.sort_by_key(|(seq, _, _)| *seq);
    let from = binds.iter().rposition(|(_, id, _)| landed.contains(&id.to_ascii_lowercase())).unwrap_or(0);
    binds[from..].iter().any(|(_, _, to)| to == recipient)
}

pub fn lineage_keys(dir: &std::path::Path, root: &str) -> Vec<String> {
    let entries: Vec<Value> = match pile(&dir.to_path_buf()) {
        Ok(p) => p.entries.iter().filter_map(|b| galeed::envelope::accept(b).ok().map(|e| e.value)).collect(),
        Err(_) => Vec::new(),
    };
    let mut keys: Vec<String> = audit::lineage_local(root, &entries).into_iter().collect();
    if !keys.iter().any(|k| k == root) {
        keys.insert(0, root.to_string());
    }
    keys
}

pub fn dir(o: &Opts, root: &str) -> Result<PathBuf, Misuse> {
    match (o.get(names::O_LEDGER), o.get(names::O_DATA)) {
        (Some(_), Some(_)) => Err(Misuse::flags(&[names::O_LEDGER, names::O_DATA], crate::out::Said::AtMostOne)),
        (Some(l), None) => cmd::path(l),
        (None, _) => places::ledger_dir(&cmd::path(o.req(names::O_DATA)?)?, root).ok_or_else(|| Misuse::flag(names::O_ROOT, no_place(root))),
    }
}

pub fn no_place(root: &str) -> crate::out::Said {
    let hex = root.strip_prefix("0x").filter(|h| h.len() == 40 && h.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)));
    if hex.is_some() {
        crate::out::Said::NoHousehold
    } else {
        crate::out::Said::NotRoot
    }
}

pub fn kits_dir(ledger_dir: &std::path::Path) -> Result<PathBuf, Misuse> {
    Ok(papers(ledger_dir)?.join(places::fixed::KITS))
}

pub fn papers(ledger_dir: &std::path::Path) -> Result<PathBuf, Misuse> {
    let identity = match ledger_dir.parent() {
        Some(p) if p.as_os_str().is_empty() => std::path::Path::new(names::CURRENT_DIR),
        Some(p) => p,
        None => return Err(Misuse::flags(&[names::O_DATA, names::O_LEDGER], crate::out::Said::NoParent)),
    };
    Ok(identity.join(places::PAPERS))
}

pub struct Fetched {
    pub who: String,
    pub manifest: Vec<u8>,
    pub files: Vec<(String, Vec<u8>)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FetchError {
    Unreachable,
    Foreign,
}

pub const FETCH_FILES_MAX: usize = 200_000;
pub const FETCH_ALL_WAIT: std::time::Duration = std::time::Duration::from_secs(600);

pub fn fetch_bundle(pointer: &str, whose: &[String]) -> Result<Fetched, FetchError> {
    use crate::bundle;
    use galeed_store::places;
    let no = |_| FetchError::Unreachable;
    let url = galeed_chain::body::url_of(pointer).map_err(|_| FetchError::Unreachable)?;
    let base = url.path.trim_matches('/').to_string();
    let started = std::time::Instant::now();
    let get = |rel: &str| {
        let left = FETCH_ALL_WAIT.checked_sub(started.elapsed()).filter(|d| !d.is_zero()).ok_or(FetchError::Unreachable)?;
        let path = if base.is_empty() { format!("/{rel}") } else { format!("/{base}/{rel}") };
        galeed_chain::body::fetch(&galeed_chain::body::Target { path, ..url.clone() }, left).map_err(no)
    };
    let manifest = get(places::BUNDLE_MANIFEST)?;
    let v = galeed::json::read_open(&manifest).ok_or(FetchError::Unreachable)?;
    let said = v.get(bundle::KEY_IDENTITY).and_then(Value::as_str).map(|a| a.trim().to_ascii_lowercase()).ok_or(FetchError::Unreachable)?;
    let who = whose.iter().find(|a| **a == said).cloned().ok_or(FetchError::Foreign)?;
    let Some(Value::Arr(items)) = v.get(bundle::KEY_FILES) else { return Err(FetchError::Unreachable) };
    if items.len() > FETCH_FILES_MAX {
        return Err(FetchError::Unreachable);
    }
    let mut fetch_one = |rel: &str| -> Result<Vec<u8>, bundle::BundleError> {
        if started.elapsed() > FETCH_ALL_WAIT {
            return Err(bundle::BundleError::Missing(rel.to_string()));
        }
        get(rel).map_err(|_| bundle::BundleError::Missing(rel.to_string()))
    };
    let (files, _) = bundle::check_held(&manifest, &who, &mut fetch_one).map_err(|_| FetchError::Unreachable)?;
    Ok(Fetched { who, manifest, files })
}

pub fn ledger_files(files: &[(String, Vec<u8>)]) -> Vec<(String, Vec<u8>)> {
    files.iter().filter_map(|(rel, b)| rel.strip_prefix(galeed_store::places::LEDGER).and_then(|r| r.strip_prefix('/')).map(|r| (r.to_string(), b.clone()))).collect()
}

#[derive(Clone, Copy)]
pub enum At<'a> {
    Dir(&'a std::path::Path),
    Held(&'a [(String, Vec<u8>)]),
}

impl<'a> From<&'a std::path::Path> for At<'a> {
    fn from(p: &'a std::path::Path) -> At<'a> {
        At::Dir(p)
    }
}

impl<'a> From<&'a PathBuf> for At<'a> {
    fn from(p: &'a PathBuf) -> At<'a> {
        At::Dir(p.as_path())
    }
}

impl At<'_> {
    pub fn pile(&self) -> Result<Pile, Value> {
        match self {
            At::Dir(d) => pile(&d.to_path_buf()),
            At::Held(h) => pile_held(h),
        }
    }

}

pub fn pile(dir: &PathBuf) -> Result<Pile, Value> {
    let got = galeed_store::local::pile(dir).map_err(|t| t.face())?;
    if got.items.iter().any(|b| galeed_glue::sealed::is_sealed(b)) {
        return Err(galeed_store::Trouble::unreadable(dir.display().to_string(), galeed_store::local::LOCKED).face());
    }
    Ok(ordered(got.items))
}

pub fn pile_held(files: &[(String, Vec<u8>)]) -> Result<Pile, Value> {
    use galeed_store::layout::{classify, Kind};
    let mut items = Vec::new();
    let mut unaccounted = Vec::new();
    for (name, b) in files {
        match classify(name) {
            Kind::Entry if b.is_empty() => {}
            Kind::Entry => items.push(b.clone()),
            Kind::System | Kind::Tmp => {}
            Kind::Foreign => unaccounted.push(name.clone()),
        }
    }
    if !unaccounted.is_empty() {
        return Err(galeed_store::Trouble { names: unaccounted, ..galeed_store::Trouble::of(galeed_store::Code::Unaccounted) }.face());
    }
    Ok(ordered(items))
}

fn ordered(items: Vec<Vec<u8>>) -> Pile {
    let order = seq_order(&items);
    let (mut names, mut entries) = (Vec::with_capacity(order.len()), Vec::with_capacity(order.len()));
    for i in order {
        names.push(places::entry_file(&hexform::encode(&galeed::cryptox::sha256(&items[i]))).unwrap_or_default());
        entries.push(items[i].clone());
    }
    Pile { names, entries }
}

pub fn seq_order(entries: &[Vec<u8>]) -> Vec<usize> {
    let seq = |b: &[u8]| galeed::envelope::accept(b).ok().and_then(|e| match e.value.get(galeed::envelope::KEYS[3]) {
        Some(Value::Int(x)) => Some(*x),
        _ => None,
    });
    let mut keyed: Vec<(Option<u64>, usize)> = entries.iter().enumerate().map(|(i, b)| (seq(b), i)).collect();
    keyed.sort_by_key(|(s, i)| (s.is_none(), s.unwrap_or(0), *i));
    keyed.into_iter().map(|(_, i)| i).collect()
}

pub fn by_seq(pile: Vec<Vec<u8>>) -> Vec<Vec<u8>> {
    let order = seq_order(&pile);
    let mut slots: Vec<Option<Vec<u8>>> = pile.into_iter().map(Some).collect();
    order.into_iter().filter_map(|i| slots[i].take()).collect()
}

pub fn carried_ledger(value: &Value) -> Option<(Value, Vec<Vec<u8>>)> {
    let input = audit::read_input(value)?;
    let report = audit::audit(&input);
    let ids: std::collections::BTreeSet<String> = match report.get("anchored") {
        Some(Value::Arr(rows)) => rows.iter().filter_map(|r| r.get("entry_id").and_then(Value::as_str).map(str::to_string)).collect(),
        _ => std::collections::BTreeSet::new(),
    };
    let entries: Vec<Vec<u8>> = audit::carried(&input).into_iter().filter(|b| ids.contains(&hexform::encode(&galeed::cryptox::sha256(b)))).map(<[u8]>::to_vec).collect();
    Some((report, by_seq(entries)))
}

pub fn root_of(entries: &[Vec<u8>]) -> Option<String> {
    entries
        .iter()
        .filter_map(|b| galeed::envelope::accept(b).ok())
        .find(|e| e.value.get(galeed::envelope::KEYS[1]).and_then(Value::as_str) == Some(galeed::body::GENESIS))
        .and_then(|e| e.value.get(galeed::envelope::KEYS[2]).and_then(Value::as_str).map(str::to_ascii_lowercase))
}

pub fn family_of(entries: &[Vec<u8>]) -> Vec<String> {
    let Some(root) = root_of(entries) else { return Vec::new() };
    let values: Vec<Value> = entries.iter().filter_map(|b| galeed::envelope::accept(b).ok().map(|e| e.value)).collect();
    let mut family: Vec<String> = audit::lineage_local(&root, &values).into_iter().collect();
    if !family.contains(&root) {
        family.push(root);
    }
    family
}

pub fn of_member(entries: &[Vec<u8>], who: &str) -> Option<Vec<Vec<u8>>> {
    let want = who.trim().to_ascii_lowercase();
    if !hexform::is_hex20(&want) {
        return None;
    }
    let parsed: Vec<(Option<String>, Option<&Vec<u8>>, Value)> = entries
        .iter()
        .map(|b| match galeed::envelope::accept(b) {
            Ok(e) => (e.value.get(galeed::envelope::KEYS[2]).and_then(Value::as_str).map(str::to_ascii_lowercase), Some(b), e.value.clone()),
            Err(_) => (None, Some(b), Value::Null),
        })
        .collect();
    let values: Vec<Value> = parsed.iter().map(|(_, _, v)| v.clone()).collect();
    let root = root_of(entries)?;
    let mut family = audit::lineage_local(&root, &values);
    family.insert(root);
    if !family.contains(&want) {
        return Some(Vec::new());
    }
    Some(parsed.iter().filter(|(signer, _, _)| signer.as_ref().is_some_and(|a| family.contains(a))).filter_map(|(_, b, _)| b.map(|x| x.clone())).collect())
}


pub fn store_refused(face: Value) -> Value {
    cmd::refused(crate::codes::Reason::Store, vec![(names::K_DETAIL, face)])
}

pub fn empty_basis() -> Value {
    Value::Obj(vec![(names::I_CHAINS.to_string(), Value::Arr(vec![]))])
}

pub fn input_value(root: &str, anchors: Value, basis: Value) -> Value {
    Value::Obj(vec![(names::I_ANCHORS.to_string(), anchors), (names::I_BASIS.to_string(), basis), (names::I_ROOT.to_string(), cmd::s(root))])
}

pub fn draft(root: &str, pile: &Pile) -> galeed::draft::Draft {
    galeed::draft::walk(root, pile.entries.iter().map(Vec::as_slice))
}

pub enum Scanned {
    Input { value: Value, sourcing: &'static str, unread: Vec<Value>, silent: Vec<String> },
    Failed(Value),
}

pub fn scan_input(net: &Net, basis: &Value, root: &str) -> Result<Scanned, Misuse> {
    Ok(scan_input_stopped(net, basis, root)?.0)
}

pub fn scan_input_stopped(net: &Net, basis: &Value, root: &str) -> Result<(Scanned, Option<u64>), Misuse> {
    let record = net.record_for(root);
    let kits = KitFolders(net.kits_for(root));
    let out = scan_input_with(net, basis, root, record.as_deref().map(|r| r as &dyn galeed_scan::kept::Record), (!kits.0.is_empty()).then_some(&kits as &dyn galeed_scan::kits::Kits));
    if let Some(r) = record {
        r.save_said();
    }
    out
}

struct KitFolders(Vec<PathBuf>);

impl galeed_scan::kits::Kits for KitFolders {
    fn kit(&self, hash: &str) -> Option<Value> {
        self.0.iter().find_map(|d| galeed_store::local::read(&d.join(names::kit_file(hash))).ok().and_then(|b| galeed::json::read_open(&b)))
    }
}

fn scan_input_with(net: &Net, basis: &Value, root: &str, record: Option<&dyn galeed_scan::kept::Record>, kits: Option<&dyn galeed_scan::kits::Kits>) -> Result<(Scanned, Option<u64>), Misuse> {
    let Some(b) = galeed_scan::basis::read(basis) else {
        return Ok((Scanned::Failed(audit::no_label()), None));
    };
    if let Some(chain_id) = galeed_scan::scan::undeployed_window(&b) {
        return Ok((Scanned::Failed(galeed_scan::scan::ScanError::Undeployed { chain_id }.face()), Some(chain_id)));
    }
    let mut chains: Vec<u64> = b.windows.iter().map(|w| w.chain_id).collect();
    chains.sort_unstable();
    chains.dedup();
    let eps = net.endpoints(&chains)?;
    let pick = net.pick();
    let scanned = match &pick {
        Some(p) => scan::scan_picked(&net.wire, &eps, basis, record, kits, scan::Pick::Only(&**p)),
        None => scan::scan_from(&net.wire, &eps, basis, record, kits),
    };
    Ok(match scanned {
        Ok(sc) => {
            net.kits_gave(sc.kits);
            if pick.is_some() {
                net.left_untested(sc.candidates.clone());
            }
            let anchors = sc.fragment.get(names::I_ANCHORS).cloned().unwrap_or(Value::Arr(vec![]));
            let basis = sc.fragment.get(names::I_BASIS).cloned().unwrap_or(Value::Null);
            (Scanned::Input { value: input_value(root, anchors, basis), sourcing: sc.sourcing, unread: sc.unread.iter().map(galeed_chain::errors::ChainError::face).collect(), silent: sc.silent }, None)
        }
        Err(s) => (Scanned::Failed(s.error.face()), s.chain),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use galeed::cryptox::Privkey;

    #[test]
    fn both_ledger_flags_are_refused_by_name_whatever_the_row_says() {
        let opts = |args: &[&str]| {
            let a: Vec<std::ffi::OsString> = args.iter().map(std::ffi::OsString::from).collect();
            Opts::parse(&a, &crate::v1::ANCHOR).expect("flags of the anchor verb")
        };
        let root = "0x00000000000000000000000000000000000000aa";
        let both = dir(&opts(&["--ledger", "/l", "--data", "/d"]), root).err().expect("both is misuse");
        assert_eq!(both.said, crate::out::Said::AtMostOne);
        assert_eq!(both.subject.spelled(), "--ledger --data");
        if cfg!(unix) {
            if cfg!(unix) {
            assert_eq!(dir(&opts(&["--ledger", "/l"]), root).ok(), Some(PathBuf::from("/l")));
        }
        }
    }

    #[test]
    fn a_sealed_ledger_read_as_plain_is_refused_by_name() {
        let root = std::env::temp_dir().join(format!("galeed-sealed-plain-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let put = |dir: &PathBuf, bytes: &[u8]| {
            std::fs::create_dir_all(dir).unwrap();
            let name = places::entry_file(&hexform::encode(&galeed::cryptox::sha256(bytes))).unwrap();
            std::fs::write(dir.join(name), bytes).unwrap();
        };
        let plain = root.join("plain");
        put(&plain, b"{\"a\":1}");
        assert!(pile(&plain).is_ok(), "plain entries read");
        for (tag, magic) in [("v2", galeed_glue::sealed::MAGIC_V2)] {
            let dir = root.join(tag);
            put(&dir, b"{\"a\":1}");
            put(&dir, &[magic, b"sealed body".as_slice()].concat());
            let face = pile(&dir).expect_err("a sealed entry refuses the read");
            assert_eq!(face.get("code").and_then(Value::as_str), Some("E_UNREADABLE"), "{face:?}");
            assert_eq!(face.get("said").and_then(Value::as_str), Some(galeed_store::local::LOCKED), "{face:?}");
            assert_eq!(face.get("names"), Some(&Value::Arr(vec![Value::Str(dir.display().to_string())])), "{face:?}");
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_key_stays_bound_while_any_binding_from_the_last_one_on_chain_points_at_it() {
        let dir = std::env::temp_dir().join(format!("galeed-binds-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let led = dir.join("ledger");
        std::fs::create_dir_all(&led).unwrap();
        let k = [3u8; 32];
        let me = hexform::encode(&Privkey::from_bytes(&k).expect("一把钥").address());
        let r = |b: u8| galeed::cryptox::vault::receive_identity(&[b; galeed::cryptox::ENTROPY_LEN]).expect("a receiving identity").recipient();
        let (old, new) = (r(1), r(2));
        let mint = |t: &'static str, body: Value| {
            let got = crate::v1::mint(crate::v1::Mint { key: Privkey::from_bytes(&k).expect("一把钥"), root: me.clone(), dir: led.clone(), entry_type: t, body });
            assert_eq!(got.get(names::K_OK), Some(&Value::Bool(true)), "{}", galeed::json::canonical_text(&got));
        };
        mint(galeed::body::GENESIS, Value::Obj(vec![("statement_md".into(), Value::Str("本席就任。".into()))]));
        mint(galeed::body::KEYBINDING, crate::v1::keybinding_body(&old, 1_790_000_001).unwrap());
        mint(galeed::body::KEYBINDING, crate::v1::keybinding_body(&new, 1_790_000_002).unwrap());
        let all = pile(&led).expect("读得成").entries;
        let id_of = |to: &str| all.iter().find(|b| galeed::entry::check(b).ok().and_then(|e| e.body.get(names::B_RECIPIENT).and_then(Value::as_str).map(|x| x == to)).unwrap_or(false)).map(|b| hexform::encode(&galeed::cryptox::sha256(b))).unwrap();
        let landed = |ids: &[String]| ids.iter().cloned().collect::<std::collections::BTreeSet<String>>();
        assert!(binds_among(&all, &landed(&[id_of(&old)]), &old), "the binding on chain points at the old key, the new one not yet on chain: the old key is still sealed to");
        assert!(binds_among(&all, &landed(&[id_of(&old)]), &new), "the new binding may land: its key is held too");
        assert!(!binds_among(&all, &landed(&[id_of(&old), id_of(&new)]), &old), "the new binding on chain and settled: the old key is free");
        assert!(binds_among(&all, &landed(&[]), &old) && binds_among(&all, &landed(&[]), &new), "none known on chain: every binding counts");
        assert!(!binds_among(&all, &landed(&[]), &r(3)), "a key no binding points at");
        let locked = dir.join("locked");
        std::fs::create_dir_all(&locked).unwrap();
        let sealed = [galeed_glue::sealed::MAGIC_V2, b"sealed body".as_slice()].concat();
        std::fs::write(locked.join(places::entry_file(&hexform::encode(&galeed::cryptox::sha256(&sealed))).unwrap()), &sealed).unwrap();
        assert!(binds_now(&locked, &me, &r(3)), "a ledger that does not read: refused");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn only_this_members_own_entries_count() {
        let dir = std::env::temp_dir().join(format!("galeed-of-member-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let led = dir.join("ledger");
        std::fs::create_dir_all(&led).unwrap();
        let (mine, other) = ([1u8; 32], [2u8; 32]);
        let addr = |k: &[u8; 32]| hexform::encode(&Privkey::from_bytes(k).expect("一把钥").address());
        let (me, them) = (addr(&mine), addr(&other));
        let mint = |k: &[u8; 32], t: &'static str, body: Value| {
            let got = crate::v1::mint(crate::v1::Mint { key: Privkey::from_bytes(k).expect("一把钥"), root: me.clone(), dir: led.clone(), entry_type: t, body });
            assert_eq!(got.get(names::K_OK), Some(&Value::Bool(true)), "铸得成:{}", galeed::json::canonical_text(&got));
        };
        mint(&mine, galeed::body::GENESIS, Value::Obj(vec![("statement_md".into(), Value::Str("本席就任。".into()))]));
        mint(&other, galeed::body::ANNOTATION, Value::Obj(vec![("note_md".into(), Value::Str("别人写的一条。".into()))]));
        let all = pile(&led).expect("读得成").entries;
        assert_eq!(all.len(), 2, "盘上两条都在");
        let signer = |b: &Vec<u8>| galeed::envelope::accept(b).ok().and_then(|e| e.value.get(galeed::envelope::KEYS[2]).and_then(Value::as_str).map(str::to_string));
        let ours = of_member(&all, &me).expect("这一位成形、这本账立得起世系");
        assert_eq!(ours.len(), 1, "只算这一位签的那一条");
        assert_eq!(ours.first().and_then(signer), Some(me.clone()));
        assert_eq!(of_member(&all, &them), Some(Vec::new()), "这本账不是那一位的:一条也不算");
        assert_eq!(of_member(&all, ""), None, "没给这一位");
        assert_eq!(of_member(&all, "0xnope"), None, "不是一枚 hex20");
        assert_eq!(root_of(&all).as_deref(), Some(me.as_str()), "这本账是谁的:创世那一条的签者");
        assert_eq!(root_of(&[]), None, "没有创世那一条即说不出是谁的");
        assert_eq!(of_member(&[], &me), None, "立不起世系即答不出这一位名下的那几条");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_ledgers_record_runs_through_its_successions() {
        let dir = std::env::temp_dir().join(format!("galeed-family-of-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let led = dir.join("ledger");
        std::fs::create_dir_all(&led).unwrap();
        let (k1, k2, k3) = ([0x31u8; 32], [0x32u8; 32], [0x33u8; 32]);
        let addr = |k: &[u8; 32]| hexform::encode(&Privkey::from_bytes(k).expect("一把钥").address());
        let (a, b, c) = (addr(&k1), addr(&k2), addr(&k3));
        let mint = |k: &[u8; 32], t: &'static str, body: Value| {
            let got = crate::v1::mint(crate::v1::Mint { key: Privkey::from_bytes(k).expect("一把钥"), root: a.clone(), dir: led.clone(), entry_type: t, body });
            assert_eq!(got.get(names::K_OK), Some(&Value::Bool(true)), "铸得成:{}", galeed::json::canonical_text(&got));
        };
        mint(&k1, galeed::body::GENESIS, Value::Obj(vec![("statement_md".into(), Value::Str("本席就任。".into()))]));
        let succession = |to: &str, at: u64| Value::Obj(vec![("effective".into(), Value::Int(at)), ("kind".into(), Value::Str("keyrotation".into())), ("statement_md".into(), Value::Str("换钥。".into())), ("to".into(), Value::Str(to.to_string()))]);
        mint(&k1, galeed::body::SUCCESSION, succession(&b, 1_700_000_000));
        mint(&k2, galeed::body::SUCCESSION, succession(&c, 1_700_000_001));
        let mut family = family_of(&pile(&led).expect("读得成").entries);
        family.sort();
        let mut want = vec![a.clone(), b.clone(), c.clone()];
        want.sort();
        assert_eq!(family, want, "创世签者与两跳继任各钥");
        assert!(!family.contains(&addr(&[0x34u8; 32])), "没签继任的钥不在这一记录里");
        assert!(family_of(&[]).is_empty(), "没有创世即不名一条记录");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

pub fn work_lock_path(what: &std::path::Path) -> PathBuf {
    lock_path(what, Guarded::Room)
}

pub fn record_lock_path(what: &std::path::Path) -> PathBuf {
    lock_path(what, Guarded::Record)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Guarded {
    Room,
    Record,
}

fn lock_path(what: &std::path::Path, guarded: Guarded) -> PathBuf {
    let what = canonical_of(what);
    match galeed_store::local::root_of(&what) {
        Some(root) => {
            let key = hexform::encode(&galeed::cryptox::sha256(what.to_string_lossy().as_bytes()));
            root.join(WORK_LOCKS).join(work_lock_file(key.trim_start_matches("0x")))
        }
        None => {
            let name = |p: Option<&std::path::Path>| p.and_then(std::path::Path::file_name).map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            let parent = what.parent();
            match guarded {
                Guarded::Room => parent.unwrap_or(&what).join(format!(".{}{PLAIN_LOCK}", name(Some(&what)))),
                Guarded::Record => {
                    let above = parent.and_then(std::path::Path::parent).or(parent).unwrap_or(&what);
                    above.join(format!(".{}.{}{PLAIN_LOCK}", name(parent), name(Some(&what))))
                }
            }
        }
    }
}

pub const PLAIN_LOCK: &str = ".galeed-lock";

pub const WORK_LOCKS: &str = "locks";

pub const WORK_LOCK_EXT: &str = ".lock";

pub fn work_lock_file(key: &str) -> String {
    format!("{key}{WORK_LOCK_EXT}")
}

pub fn is_work_lock_file(name: &str) -> bool {
    name.strip_suffix(WORK_LOCK_EXT).is_some_and(|k| k.len() == 64 && k.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)))
}

pub fn canonical_of(what: &std::path::Path) -> PathBuf {
    let what = if what.is_absolute() { what.to_path_buf() } else { std::env::current_dir().map(|d| d.join(what)).unwrap_or_else(|_| what.to_path_buf()) };
    let mut rest: Vec<std::ffi::OsString> = Vec::new();
    let mut at = what.clone();
    loop {
        if let Ok(mut c) = std::fs::canonicalize(&at) {
            for r in rest.iter().rev() {
                c.push(r);
            }
            return c;
        }
        match (at.file_name().map(std::ffi::OsStr::to_os_string), at.parent().map(std::path::Path::to_path_buf)) {
            (Some(f), Some(up)) => {
                rest.push(f);
                at = up;
            }
            _ => return what,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unheld {
    Held(PathBuf),
    Unmade(PathBuf),
}

pub fn work_lock(what: &std::path::Path, within: Option<std::time::Duration>) -> Result<galeed_os::LockFile, Unheld> {
    let at = canonical_of(what);
    if galeed_store::local::root_of(&at).is_some() {
        return lock_at(work_lock_path(what), what, within);
    }
    match galeed_os::LockFile::open(galeed_os::Options::new().read(true), &at).ok().filter(|_| at.is_dir()) {
        Some(l) => wait_for(l, what, within, Unheld::Unmade(at.clone())),
        None => lock_at(galeed_store::layout::lock_beside(&at).ok_or_else(|| Unheld::Unmade(at.clone()))?, what, within),
    }
}

pub fn record_lock(what: &std::path::Path, within: Option<std::time::Duration>) -> Result<galeed_os::LockFile, Unheld> {
    lock_at(record_lock_path(what), what, within)
}

fn lock_at(at: PathBuf, what: &std::path::Path, within: Option<std::time::Duration>) -> Result<galeed_os::LockFile, Unheld> {
    let unmade = || Unheld::Unmade(at.clone());
    let dir = at.parent().ok_or_else(unmade)?;
    std::fs::create_dir_all(dir).map_err(|_| unmade())?;
    let l = galeed_os::LockFile::open(galeed_os::owner_only(galeed_os::Options::new().read(true).write(true).create(true)), &at).map_err(|_| unmade())?;
    wait_for(l, what, within, unmade())
}

fn wait_for(l: galeed_os::LockFile, what: &std::path::Path, within: Option<std::time::Duration>, unmade: Unheld) -> Result<galeed_os::LockFile, Unheld> {
    let Some(within) = within else { return if galeed_os::lock_wait(l.file()) { Ok(l) } else { Err(unmade) } };
    let until = std::time::Instant::now() + within;
    loop {
        if galeed_os::lock_now(l.file()) {
            return Ok(l);
        }
        if std::time::Instant::now() >= until {
            return Err(Unheld::Held(canonical_of(what)));
        }
        std::thread::sleep(WORK_LOCK_STEP);
    }
}

pub const WORK_LOCK_STEP: std::time::Duration = std::time::Duration::from_millis(50);

pub mod checked {
    use galeed::json::{self, Value};
    use std::cell::{Cell, RefCell};
    use std::collections::{BTreeMap, BTreeSet};
    use std::path::{Path, PathBuf};

    pub const FILE: &str = "checked.json";
    pub const SEAT_PREFIX: &str = "facts-";
    pub const FORMAT_VERSION: u64 = 1;
    pub const K_FORMAT: &str = "formatVersion";
    pub const K_FACTS: &str = "facts";

    enum Place {
        File(PathBuf),
        Bare(PathBuf),
        Sealed(PathBuf, String),
    }

    pub struct Checked {
        at: Option<Place>,
        facts: RefCell<BTreeMap<String, Value>>,
        grew: Cell<bool>,
        touched: RefCell<BTreeSet<String>>,
    }

    pub fn machine_path(machine: &Path) -> PathBuf {
        galeed_send::checked::Plain(machine.to_path_buf()).dir().join(FILE)
    }

    pub fn bare_machine() -> Option<PathBuf> {
        galeed_send::sent::machine().ok()
    }

    pub fn forget_in(machine: &Path) -> std::io::Result<bool> {
        let room = galeed_send::checked::Plain(machine.to_path_buf()).dir();
        let _held = galeed_send::checked::hold_at(&room, FILE);
        match std::fs::remove_file(machine_path(machine)) {
            Ok(()) => Ok(true),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
            Err(e) => Err(e),
        }
    }

    fn sealed_of(seat_dir: &Path) -> Option<(PathBuf, String)> {
        let machine = galeed_store::local::root_of(seat_dir)?;
        let rel = seat_dir.strip_prefix(&machine).ok()?;
        let parts: Vec<String> = rel.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
        (!parts.is_empty()).then(|| (machine, format!("{SEAT_PREFIX}{}.json", parts.join("-"))))
    }

    fn papers_file(data: &Path, addr: &str) -> Option<PathBuf> {
        galeed_store::places::papers_dir(data, addr).map(|p| p.join(FILE))
    }

    pub fn forget_seat(data: &Path, addr: &str) -> std::io::Result<bool> {
        let mut had = false;
        let gone = |p: &Path| -> std::io::Result<bool> {
            match std::fs::remove_file(p) {
                Ok(()) => Ok(true),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
                Err(e) => Err(e),
            }
        };
        if let Some(old) = papers_file(data, addr) {
            had |= gone(&old)?;
        }
        if let Some((machine, file)) = papers_file(data, addr).as_deref().and_then(Path::parent).and_then(Path::parent).and_then(sealed_of) {
            let room = machine.join(galeed_send::checked::DIR);
            let _held = galeed_send::checked::hold_at(&room, &file);
            had |= gone(&room.join(&file))?;
        }
        Ok(had)
    }

    impl Checked {
        pub fn open(data: &Path, addr: &str) -> Checked {
            let old = papers_file(data, addr);
            match old.as_deref().and_then(Path::parent).and_then(Path::parent).and_then(sealed_of) {
                Some((machine, file)) => Checked::sealed(machine, file, old),
                None => Checked::from_file(old),
            }
        }

        pub fn at_home(home: &Path) -> Checked {
            let old = home.join(galeed_store::places::PAPERS).join(FILE);
            match sealed_of(home) {
                Some((machine, file)) => Checked::sealed(machine, file, Some(old)),
                None => Checked::from_file(Some(old)),
            }
        }

        pub fn in_machine(machine: &Path) -> Checked {
            let facts = on_disk(&machine_path(machine));
            Checked { at: Some(Place::Bare(machine.to_path_buf())), facts: RefCell::new(facts), grew: Cell::new(false), touched: RefCell::new(BTreeSet::new()) }
        }

        fn from_file(at: Option<PathBuf>) -> Checked {
            let facts = at.as_deref().map(on_disk).unwrap_or_default();
            Checked { at: at.map(Place::File), facts: RefCell::new(facts), grew: Cell::new(false), touched: RefCell::new(BTreeSet::new()) }
        }

        fn sealed(machine: PathBuf, file: String, old: Option<PathBuf>) -> Checked {
            let mut facts = crate::vault_own::port().checked_read(&machine, &file).map(|b| facts_of(&b)).unwrap_or_default();
            let c = Checked { at: Some(Place::Sealed(machine, file)), facts: RefCell::new(BTreeMap::new()), grew: Cell::new(false), touched: RefCell::new(BTreeSet::new()) };
            if let Some(old) = old.filter(|p| galeed_store::local::is_file(p)) {
                let taken = on_disk(&old);
                for (k, v) in taken {
                    if !facts.contains_key(&k) {
                        facts.insert(k.clone(), v);
                        c.touched.borrow_mut().insert(k);
                    }
                }
                *c.facts.borrow_mut() = facts;
                c.grew.set(true);
                if c.save().is_ok() {
                    let _ = galeed_store::local::remove_file(&old);
                }
                return c;
            }
            *c.facts.borrow_mut() = facts;
            c
        }

        pub fn len(&self) -> usize {
            self.facts.borrow().len()
        }

        pub fn is_empty(&self) -> bool {
            self.facts.borrow().is_empty()
        }

        pub fn save(&self) -> Result<(), String> {
            let Some(at) = self.at.as_ref().filter(|_| self.grew.get()) else { return Ok(()) };
            let put = |mut disk: BTreeMap<String, Value>| -> Result<Vec<u8>, String> {
                let mine = self.facts.borrow();
                for k in self.touched.borrow().iter() {
                    if let Some(v) = mine.get(k) {
                        disk.insert(k.clone(), v.clone());
                    }
                }
                let v = Value::Obj(vec![(K_FACTS.to_string(), Value::Obj(disk.into_iter().collect())), (K_FORMAT.to_string(), Value::Int(FORMAT_VERSION))]);
                json::canonical(&v).map_err(|t| t.name().to_string())
            };
            use galeed_send::checked::Room as _;
            match at {
                Place::Bare(m) => {
                    let room = galeed_send::checked::Plain(m.clone());
                    let _held = room.hold(FILE);
                    room.put(FILE, &put(on_disk(&machine_path(m)))?).map_err(|t| format!("{t:?}"))?;
                }
                Place::Sealed(m, file) => {
                    let port = crate::vault_own::port();
                    let _held = galeed_send::checked::hold_at(&m.join(galeed_send::checked::DIR), file);
                    let disk = port.checked_read(m, file).map(|b| facts_of(&b)).unwrap_or_default();
                    port.checked_put(m, file, &put(disk)?)?;
                }
                Place::File(p) => {
                    let _held = super::record_lock(p, None).map_err(|u| format!("{u:?}"))?;
                    galeed_store::local::write(p, &put(on_disk(p))?).map_err(|e| e.to_string())?;
                }
            }
            self.grew.set(false);
            self.touched.borrow_mut().clear();
            Ok(())
        }

        pub fn save_said(&self) {
            if let Err(why) = self.save() {
                crate::out::tell(&unsaved_line(&why));
            }
        }

        pub fn put(&self, key: &str, fact: Value) {
            if self.facts.borrow_mut().insert(key.to_string(), fact.clone()).as_ref() != Some(&fact) {
                self.grew.set(true);
                self.touched.borrow_mut().insert(key.to_string());
            }
        }
    }

    fn facts_of(b: &[u8]) -> BTreeMap<String, Value> {
        json::read_open(b)
            .filter(|v| v.get(K_FORMAT) == Some(&Value::Int(FORMAT_VERSION)))
            .and_then(|v| match v.get(K_FACTS) {
                Some(Value::Obj(m)) => Some(m.iter().cloned().collect()),
                _ => None,
            })
            .unwrap_or_default()
    }

    pub fn unsaved_line(why: &str) -> String {
        format!("{}: {} ({why})", crate::names::BINARY, crate::out::Said::CheckedUnsaved.text())
    }

    fn on_disk(at: &Path) -> BTreeMap<String, Value> {
        Some(at)
            .filter(|p| galeed_store::local::is_file(p))
            .and_then(|p| galeed_store::local::read(p).ok())
            .and_then(|b| json::read_open(&b))
            .filter(|v| v.get(K_FORMAT) == Some(&Value::Int(FORMAT_VERSION)))
            .and_then(|v| match v.get(K_FACTS) {
                Some(Value::Obj(m)) => Some(m.iter().cloned().collect()),
                _ => None,
            })
            .unwrap_or_default()
    }

    impl galeed_scan::kept::Record for Checked {
        fn fact(&self, key: &str) -> Option<Value> {
            self.facts.borrow().get(key).cloned()
        }

        fn keep(&self, key: &str, fact: Value) {
            if self.facts.borrow_mut().insert(key.to_string(), fact).is_none() {
                self.grew.set(true);
                self.touched.borrow_mut().insert(key.to_string());
            }
        }
    }

    #[cfg(test)]
    mod t182_tests {
        use super::*;
        use galeed_scan::kept::Record as _;

        #[test]
        fn two_readings_at_once_keep_both_and_a_failed_save_is_said() {
            let dir = std::env::temp_dir().join(format!("gc-t145-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            let at = dir.join(FILE);
            let (a, b) = (Checked::from_file(Some(at.clone())), Checked::from_file(Some(at.clone())));
            a.keep("one", Value::Int(1));
            b.keep("two", Value::Int(2));
            a.save().expect("saved");
            b.save().expect("saved");
            let read = Checked::from_file(Some(at.clone()));
            assert_eq!((read.fact("one"), read.fact("two")), (Some(Value::Int(1)), Some(Value::Int(2))), "both readings' facts kept");
            let blocked = dir.join("a-file");
            std::fs::write(&blocked, b"x").unwrap();
            let c = Checked::from_file(Some(blocked.join(FILE)));
            c.keep("three", Value::Int(3));
            let why = c.save().expect_err("cannot be written");
            assert!(unsaved_line(&why).contains(crate::out::Said::CheckedUnsaved.text()), "said on stderr");
            let _ = std::fs::remove_dir_all(&dir);
        }
    }
}

#[cfg(test)]
#[cfg(unix)]
mod work_lock_tests {
    #[cfg(unix)]
    use super::*;

    #[test]
    #[cfg(unix)]
    fn a_folder_named_any_way_has_one_lock_and_it_lies_outside_it() {
        let root = std::env::temp_dir().join(format!("galeed-work-lock-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let data = root.join("data");
        let ledger = data.join("identities").join("abc").join("ledger");
        std::fs::create_dir_all(&ledger).unwrap();
        let link = root.join("link");
        std::os::unix::fs::symlink(&data, &link).unwrap();
        let ways = [ledger.clone(), link.join("identities/abc/ledger"), data.join("identities/./abc/../abc/ledger")];
        let locks: Vec<PathBuf> = ways.iter().map(|w| work_lock_path(w)).collect();
        assert!(locks.iter().all(|l| *l == locks[0]), "one lock however named: {locks:?}");
        assert_eq!(locks[0], canonical_of(&data).join("identities/abc/.ledger.galeed-lock"), "a plain ledger folder's lock beside it, in its parent");
        let record_lock = record_lock_path(&data.join("identities/abc/papers/checked.json"));
        assert_eq!(record_lock, canonical_of(&data).join("identities/abc/.papers.checked.json.galeed-lock"), "out of the papers room");
        assert!(!locks[0].starts_with(canonical_of(&ledger)), "never inside the folder it guards");
        let record = data.join("identities/abc/papers/checked.json");
        let before = record_lock_path(&record);
        std::fs::create_dir_all(record.parent().unwrap()).unwrap();
        std::fs::write(&record, b"{}").unwrap();
        assert_eq!(record_lock_path(&record), before, "named the same before and after the file is there");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    #[cfg(unix)]
    fn a_plain_ledger_is_locked_on_the_folder_itself_the_lock_the_stores_writers_take() {
        use std::os::unix::fs::PermissionsExt;
        let root = std::env::temp_dir().join(format!("galeed-work-lock-up-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let ledger = root.join("locked").join("held").join("ledger");
        std::fs::create_dir_all(&ledger).unwrap();
        std::fs::set_permissions(root.join("locked"), std::fs::Permissions::from_mode(0o555)).unwrap();
        let got = work_lock(&ledger, Some(std::time::Duration::from_millis(200)));
        assert!(got.is_ok(), "the folder itself is locked: {:?}", got.err());
        let other = galeed_store::ledger::LedgerDir::open(&ledger).unwrap();
        let held = std::fs::File::open(canonical_of(&ledger)).unwrap();
        assert!(!galeed_os::lock_now(&held), "the lock is the one the store's writers take on the folder itself, so a writer of the store waits for it");
        drop(got);
        assert!(other.hold().holds(), "and takes it once let go");
        std::fs::set_permissions(root.join("locked"), std::fs::Permissions::from_mode(0o755)).unwrap();
        assert!(std::fs::read_dir(root.join("locked/held")).unwrap().count() == 1, "nothing written beside the folder");
        let _ = std::fs::remove_dir_all(&root);
    }
}
