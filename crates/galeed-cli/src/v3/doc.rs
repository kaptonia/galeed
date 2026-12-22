use super::*;

#[derive(Clone, Debug, Default)]
pub struct Card {
    pub name: Option<String>,
    pub home: Option<String>,
    pub note_md: Option<String>,
}

fn card_of(o: &Opts) -> Result<Card, Misuse> {
    let cell = |k: &str| o.get(k).map(|x| cmd::text(x).map(str::to_string)).transpose();
    Ok(Card { name: cell(n::O_NAME)?, ..Card::default() })
}

pub fn card_over(given: Card, now: Option<&Value>) -> Card {
    let cell = |k: &str| now.and_then(|d| d.get(k)).and_then(Value::as_str).map(str::to_string);
    Card { name: given.name.or_else(|| cell(ro::key::NAME)), home: given.home.or_else(|| cell(ro::key::HOME)), note_md: given.note_md.or_else(|| cell(ro::key::NOTE_MD)) }
}

pub fn judge_doc(judge: &str, issued: u64, entry_id: &str, root: &str, basis: Value, card: &Card) -> Result<Vec<u8>, galeed::token::Token> {
    let amanah = Value::Obj(vec![(ro::key::ENTRY_ID.to_string(), cmd::s(&lower(entry_id)))]);
    doc_bytes(judge, issued, amanah, root, basis, card)
}


fn doc_bytes(judge: &str, issued: u64, amanah: Value, root: &str, basis: Value, card: &Card) -> Result<Vec<u8>, galeed::token::Token> {
    let mut m = vec![
        (ro::key::AMANAH.to_string(), amanah),
        (ro::key::ISSUED.to_string(), Value::Int(issued)),
        (ro::key::JUDGE.to_string(), cmd::s(&lower(judge))),
        (ro::key::KIND.to_string(), cmd::s(ro::KIND_JUDGE)),
        (ro::key::LEDGER.to_string(), Value::Obj(vec![(ro::key::BASIS.to_string(), basis), (ro::key::ROOT.to_string(), cmd::s(&lower(root)))])),
    ];
    for (k, v) in [(ro::key::NAME, &card.name), (ro::key::HOME, &card.home), (ro::key::NOTE_MD, &card.note_md)] {
        if let Some(x) = v.as_ref().filter(|x| !x.trim().is_empty()) {
            m.push((k.to_string(), Value::Str(x.clone())));
        }
    }
    json::canonical(&Value::Obj(m))
}

pub fn doc_checks(doc: &[u8], sender: &str, entry_id: &str, lineage: &[String], carried: Option<bool>) -> Vec<(&'static str, Option<bool>)> {
    let read = match ro::decode(&ro::Publication::of(&lower(sender), 0, 0, doc)) {
        Ok(ro::Doc::Judge(d)) => Some(d),
        _ => None,
    };
    let senders: Vec<String> = read.as_ref().map(|d| arr_at(&d.basis, n::I_CHAINS).iter().flat_map(|w| arr_at(w, n::I_SENDERS).iter().filter_map(Value::as_str).map(lower).collect::<Vec<_>>()).collect()).unwrap_or_default();
    let mut keys: Vec<String> = lineage.iter().map(|k| lower(k)).collect();
    keys.extend(read.as_ref().map(|d| d.root.clone()));
    vec![
        (n::J_KIND, Some(read.is_some())),
        (n::J_JUDGE, Some(read.as_ref().is_some_and(|d| d.judge == lower(sender)))),
        (n::K_ENTRY, Some(read.as_ref().is_some_and(|d| d.entry_id == lower(entry_id)))),
        (n::K_LINEAGE, Some(read.is_some() && keys.iter().all(|k| senders.contains(k)))),
        (n::K_CARRIED, carried),
    ]
}


pub fn doc_lineage(dir: &std::path::Path, root: &str, signer: &str) -> Vec<String> {
    let named = ledger::pile(&dir.to_path_buf()).map(|p| ledger::family_of(&p.entries)).unwrap_or_default();
    let mut keys = if named.is_empty() { ledger::lineage_keys(dir, root) } else { named };
    if !keys.iter().any(|k| k.eq_ignore_ascii_case(signer)) {
        keys.push(lower(signer));
    }
    keys
}

pub fn doc_face(doc: &[u8], checks: &[(&'static str, Option<bool>)]) -> Value {
    let ok = checks.iter().all(|(_, c)| *c != Some(false));
    let face = cmd::obj(vec![
        (n::K_CHECKS, cmd::obj(checks.iter().map(|(k, c)| (*k, c.map_or(Value::Null, Value::Bool))).collect())),
        (n::K_OK, Value::Bool(ok)),
        (n::K_WORD, cmd::s(&keccak_hex(doc))),
    ]);
    match checks.iter().find(|(_, c)| *c == Some(false)) {
        Some((k, _)) => cmd::refused_as(face, &galeed::answer::first_failed(n::R_DOC_FAMILY, k)),
        None => face,
    }
}

pub fn guild_track_body(pointer: &str, version: u64, text_md: String, venues: Vec<Value>, quotes: Option<Value>, chain: u64, head: u64) -> Value {
    let venue_from = Value::Obj(vec![(chain.to_string(), Value::Int(head))]);
    let track = cmd::obj(vec![(n::T_KIND, cmd::s(n::TRACK_GUILD)), (n::T_POINTER, cmd::s(pointer))]);
    let text = text_md.clone().into_bytes();
    let tracked = v1::Tracked { venues, bench: Some(cmd::s(pointer)), track: Some(track), quotes };
    cmd::with(v1::amanah_body(version, text_md, &text, tracked), n::B_VENUE_FROM, venue_from)
}

pub fn venues_value(venues: &[ro::Venue]) -> Vec<Value> {
    venues
        .iter()
        .map(|v| Value::Obj(vec![(ro::key::CHAIN_ID.to_string(), Value::Int(v.chain_id)), (ro::key::CODE_HASH.to_string(), cmd::s(&v.code_hash)), (ro::key::CONTRACT.to_string(), cmd::s(&v.contract))]))
        .collect()
}

pub fn registry_confirmed(net: &Net, eps: &Endpoints, chain: u64, registry: &[u8; 20], want: &[u8; 32]) -> Option<Value> {
    cmd::registry_code(galeed_anchor::codehash::verify(&net.wire, eps, chain, registry, want)).err()
}


pub(crate) use crate::net::receipt_face;

pub(crate) fn registry_doc(o: &Opts) -> Verb {
    let entry = match amanah_entry_file(o.req(n::O_ENTRY)?)? {
        Ok(e) => e,
        Err(refusal) => return Ok(refusal),
    };
    let key = match venue_key(o)? {
        Ok(h) => h.key,
        Err(refusal) => return Ok(refusal),
    };
    let judge = hexform::encode(&key.address());
    let root = o.get(n::O_ROOT).map(|r| cmd::address(r)).transpose()?.unwrap_or_else(|| judge.clone());
    let at = cmd::path(o.req(n::O_ENTRY)?)?;
    let lineage = doc_lineage(at.parent().unwrap_or(std::path::Path::new(n::CURRENT_DIR)), &root, &judge);
    match o.get(n::O_CHECK) {
        Some(d) => {
            let doc = cmd::read(d)?;
            Ok(doc_face(&doc, &doc_checks(&doc, &judge, &entry.1, &lineage, None)))
        }
        None => {
            let basis = cmd::read_json(o.req(n::O_BASIS)?)?;
            let issued = cmd::int(o.req(n::O_ISSUED)?)?;
            let doc = match judge_doc(&judge, issued, &entry.1, &root, basis, &card_of(o)?) {
                Ok(d) => d,
                Err(t) => return Ok(cmd::refused_by(crate::codes::Reason::Entry, t.name(), vec![])),
            };
            let face = doc_face(&doc, &doc_checks(&doc, &judge, &entry.1, &lineage, None));
            if ok_of(&face) {
                if let Some(out) = o.get(n::O_OUT) {
                    cmd::write(out, &doc)?;
                }
            }
            Ok(face)
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tracked {
    pub entry_id: String,
    pub seq: u64,
    pub track: String,
}

fn amanahs(entries: &[Vec<u8>]) -> Vec<Tracked> {
    let mut out: Vec<Tracked> = entries
        .iter()
        .filter_map(|b| envelope::accept(b).ok())
        .filter_map(|e| {
            let body = e.body_of_type(body::AMANAH)?;
            Some(Tracked { entry_id: hexform::encode(&e.entry_id), seq: int_at(&e.value, envelope::KEYS[3]).unwrap_or(u64::MAX), track: track_of(body).to_string() })
        })
        .collect();
    out.sort_by_key(|t| t.seq);
    out
}

pub fn left_guilds<'a>(entries: impl Iterator<Item = &'a [u8]>) -> Vec<(String, u64)> {
    left_guilds_by(entries.filter_map(|b| {
        let v = json::read_open(b)?;
        let kind = v.get(envelope::KEYS[1]).and_then(Value::as_str)?.to_string();
        Some((int_at(&v, envelope::KEYS[3]).unwrap_or(0), kind, b))
    }))
}

pub fn left_guilds_by<'a>(rows: impl Iterator<Item = (u64, String, &'a [u8])>) -> Vec<(String, u64)> {
    let mut out: Vec<(String, u64)> = Vec::new();
    for (seq, kind, b) in rows {
        if kind != body::ANNOTATION {
            continue;
        }
        let Some(pointer) = json::read_open(b).and_then(|v| v.get(envelope::KEYS[5]).and_then(|b| b.get(crate::v7::B_LEFT_GUILD)).and_then(Value::as_str).map(str::to_string)) else { continue };
        match out.iter_mut().find(|(p, _)| *p == pointer) {
            Some(row) => row.1 = row.1.max(seq),
            None => out.push((pointer, seq)),
        }
    }
    out
}

pub fn still_followed(track: &str, seq: u64, left: &[(String, u64)]) -> bool {
    track == n::TRACK_PERSONAL || !left.iter().any(|(p, at)| p == track && *at > seq)
}

pub fn guild_copies(entries: &[Vec<u8>]) -> Vec<Tracked> {
    let left = left_guilds(entries.iter().map(Vec::as_slice));
    let mut out: Vec<Tracked> = Vec::new();
    for t in amanahs(entries).into_iter().filter(|t| t.track != n::TRACK_PERSONAL && still_followed(&t.track, t.seq, &left)) {
        match out.iter_mut().find(|o| o.track == t.track) {
            Some(o) if o.seq <= t.seq => *o = t,
            Some(_) => {}
            None => out.push(t),
        }
    }
    out
}

pub fn latest_personal(entries: &[Vec<u8>]) -> Option<String> {
    amanahs(entries).into_iter().filter(|t| t.track == n::TRACK_PERSONAL).max_by_key(|t| t.seq).map(|t| t.entry_id)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DocPick<'a> {
    Asked,
    Joined(&'a str),
    Kept(Option<&'a str>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NoDocEntry {
    Nothing,
    Several(Vec<Tracked>),
}

pub fn doc_entry(entries: &[Vec<u8>], pick: DocPick<'_>) -> Result<String, NoDocEntry> {
    if let Some(id) = latest_personal(entries) {
        return Ok(id);
    }
    let copies = guild_copies(entries);
    let of_track = |track: &str| copies.iter().find(|c| c.track == track).map(|c| c.entry_id.clone());
    let named = match pick {
        DocPick::Joined(pointer) => of_track(pointer),
        DocPick::Kept(Some(id)) => amanahs(entries).into_iter().find(|t| t.entry_id.eq_ignore_ascii_case(id)).and_then(|t| of_track(&t.track)),
        _ => None,
    };
    if let Some(id) = named {
        return Ok(id);
    }
    match (copies.len(), pick) {
        (0, _) => Err(NoDocEntry::Nothing),
        (1, _) => Ok(copies[0].entry_id.clone()),
        (_, DocPick::Asked) => Err(NoDocEntry::Several(copies)),
        _ => Ok(copies.iter().max_by_key(|c| c.seq).map(|c| c.entry_id.clone()).unwrap_or_default()),
    }
}


pub fn no_doc_entry(why: &NoDocEntry) -> Value {
    match why {
        NoDocEntry::Nothing => cmd::refused(crate::codes::Reason::NoDocVersion, vec![(n::K_TRACKS, Value::Arr(vec![cmd::s(n::TRACK_PERSONAL), cmd::s(n::TRACK_GUILD)]))]),
        NoDocEntry::Several(copies) => cmd::refused(
            crate::codes::Reason::DocEntryChoice,
            vec![(n::K_CHOICES, Value::Arr(copies.iter().map(|c| cmd::obj(vec![(n::K_ENTRY_ID, cmd::s(&c.entry_id)), (n::K_GUILD, cmd::s(&c.track))])).collect()))],
        ),
    }
}

pub fn no_doc_entry_said(why: &NoDocEntry) -> &'static str {
    match why {
        NoDocEntry::Nothing => n::R_NO_DOC_VERSION,
        NoDocEntry::Several(_) => n::R_DOC_ENTRY_CHOICE,
    }
}

pub(super) fn not_kept(sent: Value, why: &str) -> Value {
    cmd::with(cmd::refusing(cmd::with(sent, n::K_DOC_NOT_KEPT, cmd::s(why)), crate::codes::Reason::Store, None), n::K_DETAIL, cmd::s(why))
}

pub(crate) fn judge_doc_publish(o: &Opts) -> Verb {
    let held = match venue_key(o)? {
        Ok(h) => h,
        Err(refusal) => return Ok(refusal),
    };
    let judge = hexform::encode(&held.key.address());
    let root = match (o.get(n::O_ROOT), o.get(n::O_DATA)) {
        (Some(r), _) => cmd::address(r)?,
        (None, Some(d)) => ledger::account_root(&cmd::path(d)?, &judge),
        (None, None) => judge.clone(),
    };
    let dir = ledger::dir(o, &root)?;
    let want = cmd::word_bytes(o.req(n::O_CODE_HASH)?)?.1;
    let pile = match ledger::pile(&dir) {
        Ok(p) => p,
        Err(face) => return Ok(ledger::store_refused(face)),
    };
    let entry = match o.get(n::O_ENTRY) {
        Some(e) => cmd::word(e)?,
        None => match doc_entry(&pile.entries, DocPick::Asked) {
            Ok(id) => id,
            Err(why) => return Ok(no_doc_entry(&why)),
        },
    };
    let gate = match crate::exit::gate_verb_said(o, crate::exit::Verb::V3JudgeDocPublish, &root, &dir)? {
        Ok(sourcing) => sourcing,
        Err(refusal) => return Ok(refusal),
    };
    let (net, eps, chain) = net_and_eps(o)?;
    let reg: [u8; 20] = cmd::address_bytes(o.req(n::O_REGISTRY)?)?.1;
    let card = match crate::exit::registry_docs(&net, &eps, chain, &hexform::encode(&reg), std::slice::from_ref(&judge)) {
        Ok(now) => card_over(card_of(o)?, now.first()),
        Err(face) => return Ok(face),
    };
    let home = crate::net::acting_now().or_else(|| Some((cmd::path(o.get(n::O_DATA)?).ok()?, root.clone())));
    let wide = match home.as_ref().map(|(d, a)| crate::app_own::home_doc_basis(d, a, chain)) {
        Some(Some(Ok(w))) => Some(w),
        Some(Some(Err(face))) => return Ok(face),
        _ => None,
    };
    let (sent, doc) = doc_publish(&net, &eps, chain, &held.key, &dir, &root, &reg, &want, &entry, &card, wide.as_ref())?;
    let sent = crate::exit::says_sourcing(sent, gate);
    let Some(doc) = doc else { return Ok(sent) };
    let sent = match &home {
        Some((d, a)) if ok_of(&sent) => match crate::app_own::keep_doc(d, a, &entry, &doc) {
            Ok(()) => sent,
            Err(why) => not_kept(sent, &why),
        },
        _ => sent,
    };
    if let Some(out) = o.get(n::O_DOC_OUT) {
        cmd::write(out, &doc)?;
    }
    Ok(sent)
}

#[allow(clippy::too_many_arguments)]
pub fn doc_publish(net: &Net, eps: &Endpoints, chain: u64, key: &galeed::cryptox::Privkey, dir: &std::path::Path, root: &str, registry: &[u8; 20], want: &[u8; 32], entry: &str, card: &Card, wide: Option<&crate::app_own::Wide>) -> Result<(Value, Option<Vec<u8>>), Misuse> {
    let judge = hexform::encode(&key.address());
    let basis = match wide {
        Some(w) => w.basis.clone(),
        None => match crate::basisgen::seat_basis(net, dir, root, chain, Some(&hexform::encode(registry)), &[], None)? {
            Ok(b) => b,
            Err(refusal) => return Ok((refusal, None)),
        },
    };
    let over = match wide {
        Some(w) if !w.rows.is_empty() => Some(Net::of_rows(&w.rows)?),
        _ => None,
    };
    let carried = match ledger::scan_input(over.as_ref().unwrap_or(net), &basis, root)? {
        ledger::Scanned::Failed(face) => return Ok((cmd::refused(crate::codes::Reason::Scan, vec![(n::K_SCAN, face)]), None)),
        ledger::Scanned::Input { value, .. } => ledger::carried_ledger(&value).is_some_and(|(_, entries)| {
            entries.iter().filter_map(|b| envelope::accept(b).ok()).any(|e| hexform::encode(&e.entry_id) == entry && e.body_of_type(body::AMANAH).is_some())
        }),
    };
    let issued = match wide {
        Some(w) => w.issued,
        None => {
            let time = galeed_chain::chaintime::chain_time(&net.wire, eps, chain);
            let Some(issued) = time.seconds else { return Ok((cmd::refused(crate::codes::Reason::Read, vec![(n::K_ERROR, time.face())]), None)) };
            issued
        }
    };
    let doc = match judge_doc(&judge, issued, entry, root, basis, card) {
        Ok(d) => d,
        Err(t) => return Ok((cmd::refused_by(crate::codes::Reason::Entry, t.name(), vec![]), None)),
    };
    let checked = doc_face(&doc, &doc_checks(&doc, &judge, entry, &doc_lineage(dir, root, &judge), Some(carried)));
    if !ok_of(&checked) {
        return Ok((checked, None));
    }
    if let Some(refusal) = registry_confirmed(net, eps, chain, registry, want) {
        return Ok((refusal, None));
    }
    let mut weakest = galeed_chain::consensus::SOURCING_AGREED;
    let sent = match net.send_call(eps, chain, key, &tx::Call::Publish { registry: *registry, document: doc.clone() }, &mut weakest) {
        Ok((signed, receipt)) => receipt_face(&signed, &receipt),
        Err(refusal) => refusal,
    };
    Ok((cmd::with(cmd::with(sent, n::K_ENTRY_ID, cmd::s(entry)), n::K_WORD, cmd::s(&keccak_hex(&doc))), Some(doc)))
}

#[cfg(test)]
mod doc_entry_tests {
    use super::*;

    const POOL_A: &str = "galeed:guild:31337:0x00000000000000000000000000000000000000a1";
    const POOL_B: &str = "galeed:guild:31337:0x00000000000000000000000000000000000000b2";

    struct Book {
        dir: std::path::PathBuf,
        key: [u8; 32],
        root: String,
    }

    impl Book {
        fn new(tag: &str, seed: u8) -> Book {
            let dir = std::env::temp_dir().join(format!("galeed-doc-entry-{tag}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            let key = [seed; 32];
            let root = hexform::encode(&Privkey::from_bytes(&key).unwrap().address());
            let b = Book { dir, key, root };
            b.mint(body::GENESIS, json::read_open(br#"{"statement_md":"seat"}"#).unwrap());
            b
        }

        fn mint(&self, t: &str, body: Value) -> String {
            let got = v1::mint(v1::Mint { key: Privkey::from_bytes(&self.key).unwrap(), root: self.root.clone(), dir: self.dir.clone(), entry_type: t, body });
            assert_eq!(got.get(n::K_OK), Some(&Value::Bool(true)), "{}", json::canonical_text(&got));
            str_at(&got, n::K_ENTRY_ID).unwrap_or_default().to_string()
        }

        fn copy(&self, pointer: &str, version: u64) -> String {
            self.mint(body::AMANAH, guild_track_body(pointer, version, format!("行会约法 {version}"), Vec::new(), None, 31337, 7))
        }

        fn personal(&self) -> String {
            self.mint(body::AMANAH, json::read_open(r#"{"version":1,"text_md":"个人约法"}"#.as_bytes()).unwrap())
        }

        fn leave(&self, pointer: &str) {
            self.mint(body::ANNOTATION, crate::v7::leave_body("退会".into(), pointer));
        }

        fn entries(&self) -> Vec<Vec<u8>> {
            ledger::pile(&self.dir).expect("账本读得成").entries
        }
    }

    impl Drop for Book {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    #[test]
    fn one_rule_takes_the_personal_version_first_and_a_followed_guild_copy_otherwise() {
        let b = Book::new("one", 0x31);
        assert_eq!(doc_entry(&b.entries(), DocPick::Asked), Err(NoDocEntry::Nothing), "没有约法:具名无版本");
        let a1 = b.copy(POOL_A, 1);
        assert_eq!(doc_entry(&b.entries(), DocPick::Asked), Ok(a1.clone()), "只在行会轨:取未退会的抄本");
        let a2 = b.copy(POOL_A, 2);
        assert_eq!(doc_entry(&b.entries(), DocPick::Asked), Ok(a2.clone()), "同一行会取最新的抄本");
        let b1 = b.copy(POOL_B, 1);
        match doc_entry(&b.entries(), DocPick::Asked) {
            Err(NoDocEntry::Several(c)) => assert_eq!(c.iter().map(|x| x.entry_id.clone()).collect::<Vec<_>>(), vec![a2.clone(), b1.clone()], "手发:列出各条与各自的行会"),
            other => panic!("两个行会时手发要具名 --entry:{other:?}"),
        }
        assert_eq!(doc_entry(&b.entries(), DocPick::Joined(POOL_A)), Ok(a2.clone()), "入会取刚入的");
        assert_eq!(doc_entry(&b.entries(), DocPick::Kept(Some(&a1))), Ok(a2.clone()), "现有文书所指的那个行会,取它的最新抄本");
        assert_eq!(doc_entry(&b.entries(), DocPick::Kept(None)), Ok(b1.clone()), "没有文书:取最近入的");
        b.leave(POOL_B);
        assert_eq!(doc_entry(&b.entries(), DocPick::Asked), Ok(a2.clone()), "退了会的抄本不取");
        let p = b.personal();
        for pick in [DocPick::Asked, DocPick::Joined(POOL_A), DocPick::Kept(Some(&a2)), DocPick::Kept(None)] {
            assert_eq!(doc_entry(&b.entries(), pick), Ok(p.clone()), "有个人轨版本即取个人轨:{pick:?}");
        }
    }

    #[test]
    fn the_refusal_names_the_missing_track_and_the_choices() {
        let none = no_doc_entry(&NoDocEntry::Nothing);
        assert_eq!(str_at(&none, n::K_REASON), Some("E_NO_DOC_VERSION"));
        assert_eq!(json::canonical_text(none.get(n::K_TRACKS).unwrap()), format!(r#"["{}","{}"]"#, n::TRACK_PERSONAL, n::TRACK_GUILD));
        let two = no_doc_entry(&NoDocEntry::Several(vec![Tracked { entry_id: "0xe1".into(), seq: 1, track: POOL_A.into() }]));
        assert_eq!(str_at(&two, n::K_REASON), Some("E_DOC_ENTRY_CHOICE"));
        assert_eq!(json::canonical_text(two.get(n::K_CHOICES).unwrap()), format!(r#"[{{"entry_id":"0xe1","guild":"{POOL_A}"}}]"#));
    }

    #[test]
    fn a_member_holding_only_a_guild_copy_is_not_refused_for_want_of_a_personal_version() {
        let b = Book::new("verb", 0x32);
        b.copy(POOL_A, 1);
        let key_file = b.dir.with_extension("key");
        std::fs::write(&key_file, hexform::encode(&b.key)).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&key_file, std::fs::Permissions::from_mode(0o600)).unwrap();
        }
        let args: Vec<std::ffi::OsString> = [
            "--key-file", key_file.to_str().unwrap(), "--ledger", b.dir.to_str().unwrap(), "--root", &b.root,
            "--code-hash", &format!("0x{}", "11".repeat(32)), "--registry", "0x00000000000000000000000000000000000000f5",
            "--rpc", "http://127.0.0.1:9/", "--chain", "31337",
        ]
        .iter()
        .map(std::ffi::OsString::from)
        .collect();
        let o = Opts::parse(&args, &super::super::JUDGE_DOC_PUBLISH).expect("flags of judge-doc-publish");
        let got = judge_doc_publish(&o).map_or_else(|m| format!("misuse {:?}", m.reason), |v| json::canonical_text(&v));
        let _ = std::fs::remove_file(&key_file);
        assert!(!got.contains("E_NOT_AMANAH") && !got.contains("E_NO_DOC_VERSION"), "只在行会轨的成员不带 --entry 也有可发的约法:{got}");
    }
}

#[cfg(test)]
mod not_kept_tests {
    use super::*;
    use crate::codes::Exit;

    #[test]
    fn a_doc_registered_on_chain_but_not_kept_at_home_is_refused_by_the_store_and_keeps_the_send() {
        let sent = cmd::obj(vec![(n::K_OK, Value::Bool(true)), (n::K_TX_HASH, cmd::s("0xab"))]);
        let v = not_kept(sent, "disk full");
        assert_eq!(v.get(n::K_OK), Some(&Value::Bool(false)), "{v:?}");
        assert_eq!(v.get(n::K_REASON).and_then(Value::as_str), Some("E_STORE"), "{v:?}");
        assert_eq!(cmd::exit_of(&v), Exit::Denied, "{v:?}");
        assert_eq!((v.get(n::K_DETAIL), v.get(n::K_DOC_NOT_KEPT), v.get(n::K_TX_HASH)), (Some(&cmd::s("disk full")), Some(&cmd::s("disk full")), Some(&cmd::s("0xab"))), "{v:?}");
    }
}
