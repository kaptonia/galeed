use crate::cmd::{self, Misuse, Opts, Spec, Verb};
use crate::keysource;
use crate::ledger;
use crate::names as n;
use crate::v6;
use crate::vault_own;
use crate::net::Net;
use galeed::audit;
use galeed::body;
use galeed::cryptox::{self, Privkey};
use galeed::envelope;
use galeed::hexform;
use galeed::json::{self, Value};
use galeed::kit;
use galeed::literals;
use galeed::sign;
use galeed_anchor::codehash;
use galeed_anchor::kitcap;
use galeed_anchor::tx;
use crate::bundle;
use galeed_store::identity;

use galeed_store::places;
use crate::ledger::Pile;
use std::ffi::OsString;
use std::path::Path;


const WRITER: [&str; 6] = [n::O_DATA, n::O_LEDGER, n::O_ROOT, n::O_KEY, n::O_VAULT, n::O_AS];

pub(crate) const INIT: Spec = Spec { single: &[n::O_DATA, n::O_KEY, n::O_VAULT, n::O_AS, n::O_STATEMENT, n::O_CHAIN, n::O_REGISTRY, n::O_FROM_BLOCK], multi: &[n::O_RPC], dirs: &[], switches: &[] };
pub(crate) const AMANAH: Spec = Spec { single: &[WRITER[0], WRITER[1], WRITER[2], WRITER[3], WRITER[4], WRITER[5], n::O_VERSION, n::O_TEXT, n::O_BENCH, n::O_TRACK, n::O_QUOTES, n::O_CHAIN, n::O_REPLAY, n::O_RECORD, n::O_PROXY], multi: &[n::O_VENUE, n::O_RPC], dirs: &[], switches: &[] };
pub(crate) const JUDGMENT: Spec = Spec { single: &[WRITER[0], WRITER[1], WRITER[2], WRITER[3], WRITER[4], WRITER[5], n::O_AMANAH, n::O_SUBJECT_CHAIN, n::O_SUBJECT_CONTRACT, n::O_SUBJECT_CODE_HASH, n::O_SUBJECT_ID, n::O_SEAT, n::O_VERDICT, n::O_RUNG, n::O_EXTRA_HASH, n::O_TERMS], multi: &[n::O_EVIDENCE, n::O_TX_REF], dirs: &[], switches: &[] };
pub(crate) const RESIGNATION: Spec = Spec { single: &[WRITER[0], WRITER[1], WRITER[2], WRITER[3], WRITER[4], WRITER[5], n::O_AMANAH, n::O_SUBJECT_CHAIN, n::O_SUBJECT_CONTRACT, n::O_SUBJECT_CODE_HASH, n::O_SUBJECT_ID, n::O_SEAT, n::O_CATEGORY, n::O_CLAUSE, n::O_STATEMENT], multi: &[], dirs: &[], switches: &[] };
pub(crate) const ANNOTATION: Spec = Spec { single: &[WRITER[0], WRITER[1], WRITER[2], WRITER[3], WRITER[4], WRITER[5], n::O_SUBJECT, n::O_NOTE_MD, n::O_HOME], multi: &[], dirs: &[], switches: &[] };
pub(crate) const SUCCESSION: Spec = Spec { single: &[WRITER[0], WRITER[1], WRITER[2], WRITER[3], WRITER[4], WRITER[5], n::O_TO, n::O_KIND, n::O_EFFECTIVE, n::O_NOW, n::O_STATEMENT, n::O_REGISTRY, n::O_CHAIN, n::O_START_BLOCK, n::O_REPLAY, n::O_RECORD, n::O_PROXY], multi: &[n::O_RPC], dirs: &[], switches: &[] };
pub(crate) const CLEAR_DELEGATION: Spec = Spec { single: &[n::O_START_BLOCK, n::O_SENDS_OUT, n::O_KEY, n::O_VAULT, n::O_AS, n::O_CHAIN, n::O_REPLAY, n::O_RECORD, n::O_PROXY], multi: &[n::O_RPC], dirs: &[], switches: &[] };
pub(crate) const KEYBINDING: Spec = Spec { single: &[WRITER[0], WRITER[1], WRITER[2], WRITER[3], WRITER[4], WRITER[5], n::O_RECIPIENT, n::O_RECIPIENT_FILE, n::O_EFFECTIVE, n::O_NOW], multi: &[], dirs: &[], switches: &[] };
pub(crate) const DISPATCH: Spec = Spec { single: &[WRITER[0], WRITER[1], WRITER[2], WRITER[3], WRITER[4], WRITER[5], n::O_BODY], multi: &[], dirs: &[], switches: &[] };
pub(crate) const ANCHOR: Spec = Spec { single: &[n::O_START_BLOCK, n::O_SENDS_OUT, n::O_KEY, n::O_VAULT, n::O_AS, n::O_CHAIN, n::O_REGISTRY, n::O_CODE_HASH, n::O_KIT_DIR, n::O_REPLAY, n::O_RECORD, n::O_DATA, n::O_LEDGER, n::O_ROOT, n::O_BASIS, n::O_HOME, n::O_PROXY], multi: &[n::O_RPC, n::O_ENTRY, n::O_DOC], dirs: &[n::O_KIT_DIR], switches: &[] };
pub(crate) const AUDIT: Spec = Spec { single: &[n::O_START_BLOCK, n::O_DATA, n::O_LEDGER, n::O_ROOT, n::O_BASIS, n::O_REGISTRY, n::O_CHAIN, n::O_AMANAH, n::O_INPUT_OUT, n::O_REPLAY, n::O_RECORD, n::O_VAULT, n::O_PROXY, n::O_KITS], multi: &[n::O_RPC, n::O_DOC], dirs: &[], switches: &[] };
pub(crate) const PROOFKIT: Spec = Spec { single: &[n::O_KIT], multi: &[], dirs: &[], switches: &[] };
pub(crate) const KIT_FETCH: Spec = Spec { single: &[n::O_START_BLOCK, n::O_CHAIN, n::O_TX, n::O_REGISTRY, n::O_KIT_DIR, n::O_REPLAY, n::O_RECORD, n::O_PROXY, n::O_DATA, n::O_LEDGER, n::O_ROOT, n::O_VAULT], multi: &[n::O_RPC, n::O_ENTRY], dirs: &[n::O_KIT_DIR], switches: &[] };
pub(crate) const SHOW: Spec = Spec { single: &[n::O_DATA, n::O_LEDGER, n::O_ROOT, n::O_VAULT], multi: &[], dirs: &[], switches: &[] };
pub(crate) const VERIFY: Spec = Spec { single: &[n::O_ENTRY], multi: &[], dirs: &[], switches: &[] };
pub(crate) const EXPORT: Spec = Spec { single: &[n::O_START_BLOCK, n::O_DATA, n::O_ROOT, n::O_OUT, n::O_BASIS, n::O_REGISTRY, n::O_CHAIN, n::O_REPLAY, n::O_RECORD, n::O_VAULT, n::O_PROXY], multi: &[n::O_RPC, n::O_DOC], dirs: &[n::O_OUT], switches: &[] };
pub(crate) const IMPORT: Spec = Spec { single: &[n::O_BUNDLE, n::O_DATA, n::O_ROOT, n::O_VAULT], multi: &[], dirs: &[], switches: &[] };

pub struct Mint<'a> {
    pub key: Privkey,
    pub root: String,
    pub dir: std::path::PathBuf,
    pub entry_type: &'a str,
    pub body: Value,
}

pub(crate) fn writer(o: &Opts) -> Result<Result<(keysource::Held, String, std::path::PathBuf), Value>, Misuse> {
    let held = match keysource::open(o, galeed::literals::SEAT_JUDGE)? {
        Ok(h) => h,
        Err(refusal) => return Ok(Err(refusal)),
    };
    if let Some(refusal) = held.deny_retired() {
        return Ok(Err(refusal));
    }
    let signer = held.address.clone();
    let root = match (o.get(n::O_ROOT), o.get(n::O_DATA)) {
        (Some(r), _) => cmd::text(r)?.to_string(),
        (None, Some(d)) => ledger::account_root(&cmd::path(d)?, &signer),
        (None, None) => signer,
    };
    let dir = ledger::dir(o, &root)?;
    if !held.from_vault && ledger::retired_here(&dir, &held.address) {
        return Ok(Err(cmd::refused(crate::codes::Reason::KeyRetired, vec![(n::K_ADDRESS, cmd::s(&held.address))])));
    }
    Ok(Ok((held, root, dir)))
}

fn mint_with(o: &Opts, entry_type: &str, body: Value) -> Verb {
    let (held, root, dir) = match writer(o)? {
        Ok(w) => w,
        Err(refusal) => return Ok(refusal),
    };
    Ok(mint(Mint { key: held.key, root, dir, entry_type, body }))
}

pub fn draft_entry(author: &[u8; 20], root: &str, dir: &std::path::Path, entry_type: &str, body: Value) -> Option<Vec<u8>> {
    let pile = ledger::pile(&dir.to_path_buf()).ok()?;
    let (seq, prev) = head(root, &pile).ok()?;
    let author = hexform::encode(author);
    envelope::assemble(&author, entry_type, seq, prev.as_deref(), body, |_| Ok::<String, ()>(format!("0x{}", "00".repeat(SIG_BYTES)))).ok()?.ok()
}

const SIG_BYTES: usize = 65;

pub const MINT_WAIT: std::time::Duration = std::time::Duration::from_secs(5);

pub struct Tried<'a>(pub Mint<'a>, pub &'a dyn Fn(&[u8]) -> Result<(), Value>);

pub type Landing<'w> = dyn FnMut(Mint<'_>, &dyn Fn(&[u8]) -> Result<(), Value>) -> Value + 'w;

pub trait Minting {
    fn minted(self, write: &mut Landing<'_>) -> Value;
}

fn untried(_: &[u8]) -> Result<(), Value> {
    Ok(())
}

impl Minting for Mint<'_> {
    fn minted(self, write: &mut Landing<'_>) -> Value {
        write(self, &untried)
    }
}

impl Minting for Tried<'_> {
    fn minted(self, write: &mut Landing<'_>) -> Value {
        write(self.0, self.1)
    }
}

pub fn mint(t: impl Minting) -> Value {
    t.minted(&mut |m, trial| {
        if let Some(refusal) = crate::vault_own::port().pen(&m.dir, &m.root) {
            return refusal;
        }
        let _held = match ledger::work_lock(&m.dir, Some(MINT_WAIT)) {
            Ok(h) => h,
            Err(ledger::Unheld::Held(at)) => {
                crate::out::tell(&format!("{}: {}", n::BINARY, crate::out::Said::LedgerHeld.text()));
                return cmd::refused(crate::codes::Reason::HomeHeld, vec![(n::K_TOKEN, cmd::s("HOME_HELD")), (n::K_DETAIL, cmd::s(&at.display().to_string()))]);
            }
            Err(ledger::Unheld::Unmade(at)) => {
                let face = Value::Obj(vec![("code".to_string(), cmd::s("E_IO")), ("names".to_string(), Value::Arr(vec![cmd::s(&at.display().to_string())])), ("said".to_string(), cmd::s("the ledger's lock cannot be made there"))]);
                return ledger::store_refused(face);
            }
        };
        let pile = match ledger::pile(&m.dir) {
            Ok(p) => p,
            Err(face) => return ledger::store_refused(face),
        };
        if let Some(refused) = handed_here(&pile.entries) {
            return refused;
        }
        let (seq, prev) = match head(&m.root, &pile) {
            Ok(h) => h,
            Err(refusal) => return refusal,
        };
        let bad_member = galeed::body::first_bad(m.entry_type, &m.body);
        let rejected = |t: galeed::token::Token| {
            if let (galeed::token::Token::BodyField, Some(member)) = (t, bad_member) {
                cmd::say_body_refused(member);
            }
            cmd::refused_by(crate::codes::Reason::Entry, t.name(), vec![])
        };
        let author = hexform::encode(&m.key.address());
        let assembled = envelope::assemble(&author, m.entry_type, seq, prev.as_deref(), m.body, |unsigned| sign::sign_as(&m.key, unsigned, galeed::literals::SEAT_JUDGE, galeed::LAW).map(|s| hexform::encode(&s.sig)));
        let bytes = match assembled {
            Ok(Ok(b)) => b,
            Ok(Err(t)) => return rejected(t),
            Err(d) => return cmd::refused(crate::codes::Reason::Domain, vec![(n::K_TOKEN, cmd::s(&d.0))]),
        };
        if let Err(refusal) = stays_clean(&m.root, &pile, &bytes) {
            return refusal;
        }
        if let Err(refusal) = trial(&bytes) {
            return refusal;
        }
        let landed = land(&m.dir, &bytes);
        match landed {
            Landed::Rejected(t) => rejected(t),
            Landed::Store(e) => ledger::store_refused(e),
            Landed::Appended(id, how) => wrote(how, &hexform::encode(&bytes), &id, m.entry_type, &m.root, seq),
        }
    })
}

pub fn handed_here(items: &[Vec<u8>]) -> Option<Value> {
    let root = items.iter().filter_map(|b| galeed::entry::check(b).ok()).find(|e| e.seq == 0)?.id;
    let (machine, _) = galeed_os::machine::here().ok()?;
    galeed_seal::pens::may_write(&machine, &root).err().map(|t| crate::sealed::refused(&t).value)
}

pub fn wrote(how: &str, entry_hex: &str, entry_id: &str, entry_type: &str, root: &str, seq: u64) -> Value {
    cmd::obj(vec![
        (n::K_APPENDED, cmd::s(how)),
        (n::K_ENTRY, cmd::s(entry_hex)),
        (n::K_ENTRY_ID, cmd::s(entry_id)),
        (n::K_ENTRY_TYPE, cmd::s(entry_type)),
        (n::K_OK, Value::Bool(true)),
        (n::K_ROOT, cmd::s(root)),
        (n::K_SEQ, Value::Int(seq)),
    ])
}

enum Landed {
    Rejected(galeed::token::Token),
    Store(Value),
    Appended(String, &'static str),
}

fn appended(dir: &Path, id: &str, bytes: &[u8]) -> Landed {
    let Some(name) = places::entry_name(id) else { return Landed::Store(galeed_store::Trouble::named(galeed_store::Code::BadName, id).face()) };
    match galeed_store::local::append(dir, &name, bytes) {
        Ok(galeed_store::Stored::Written) => Landed::Appended(id.to_string(), n::A_WRITTEN),
        Ok(galeed_store::Stored::AlreadyThere) => Landed::Appended(id.to_string(), n::A_IDEMPOTENT),
        Err(e) => Landed::Store(e.face()),
    }
}

fn land(dir: &Path, bytes: &[u8]) -> Landed {
    match envelope::accept(bytes) {
        Ok(e) => appended(dir, &hexform::encode(&e.entry_id), bytes),
        Err(t) => Landed::Rejected(t),
    }
}


fn findings_refused(d: &galeed::draft::Draft) -> Value {
    cmd::refused(crate::codes::Reason::LedgerFindings, vec![(n::K_FINDINGS, Value::Arr(d.findings.clone()))])
}

fn head(root: &str, pile: &Pile) -> Result<(u64, Option<String>), Value> {
    let d = ledger::draft(root, pile);
    if !d.clean() {
        return Err(findings_refused(&d));
    }
    Ok((d.entries as u64, d.head.and_then(|(_, ids)| ids.into_iter().next())))
}


fn stays_clean(root: &str, pile: &Pile, bytes: &[u8]) -> Result<(), Value> {
    let mut after = pile.clone();
    after.entries.push(bytes.to_vec());
    let d = ledger::draft(root, &after);
    if d.clean() { Ok(()) } else { Err(findings_refused(&d)) }
}



fn rooted(dir: &std::path::Path) -> Option<Value> {
    let survey = match galeed_store::local::survey(dir) {
        Ok(x) => x,
        Err(t) if t.code == galeed_store::Code::Absent => return None,
        Err(t) => return Some(ledger::store_refused(t.face())),
    };
    if survey.items.is_empty() && survey.skipped.is_empty() {
        return None;
    }
    let found = Value::Int((survey.items.len() + survey.skipped.len()) as u64);
    let skipped: Vec<Value> = survey.skipped.iter().map(|x| cmd::s(&x.name)).collect();
    let mut roots: Vec<(String, String)> = survey.items.iter().filter_map(|b| galeed::entry::check(b).ok()).filter(|e| e.seq == 0).map(|e| (hexform::encode(&e.id), e.author)).collect();
    roots.sort();
    roots.dedup_by(|a, b| a.0 == b.0);
    Some(match roots.len() {
        1 => cmd::refused(crate::codes::Reason::AlreadyRooted, vec![(n::K_JUDGE, cmd::s(&roots[0].1)), (n::K_COUNT, found)]),
        0 => {
            let mut ms = vec![(n::K_COUNT, found)];
            if !skipped.is_empty() {
                ms.push((n::K_NAMES, Value::Arr(skipped)));
            }
            cmd::refused(crate::codes::Reason::NotEmpty, ms)
        }
        _ => cmd::refused(crate::codes::Reason::TipForked, vec![(n::K_COUNT, found)]),
    })
}

pub(crate) fn init(o: &Opts) -> Verb {
    let held = match keysource::open(o, galeed::literals::SEAT_JUDGE)? {
        Ok(h) => h,
        Err(refusal) => return Ok(refusal),
    };
    if let Some(refusal) = held.deny_retired() {
        return Ok(refusal);
    }
    let key = held.key;
    let data = cmd::path(o.req(n::O_DATA)?)?;
    let root = ledger::account_root(&data, &held.address);
    let statement = cmd::read_text(o.req(n::O_STATEMENT)?)?;
    let asked = match crate::app_own::genesis_asked(&data, &root, &held.address, o)? {
        Ok(a) => a,
        Err(refusal) => return Ok(refusal),
    };
    let bedding = match identity::bed(&data, &root) {
        Ok(b) => b,
        Err(e) => return Ok(cmd::refused(crate::codes::Reason::Identity, vec![(n::K_IDENTITY, e.face())])),
    };
    let dir = places::ledger_dir(&data, &root).ok_or_else(|| Misuse::flags(&[n::O_DATA, n::O_ROOT], ledger::no_place(&root)))?;
    if let Some(refusal) = rooted(&dir) {
        return Ok(cmd::with(refusal, n::K_IDENTITY, bedding.face()));
    }
    let body = Value::Obj(vec![(n::B_STATEMENT_MD.to_string(), Value::Str(statement))]);
    let out = cmd::with(mint(Mint { key, root, dir, entry_type: body::GENESIS, body }), n::K_IDENTITY, bedding.face());
    Ok(if asked.is_empty() { cmd::with(out, n::K_NOT_ASKED, cmd::s(n::NOT_ASKED_THEN)) } else { out })
}


pub(crate) fn amanah(o: &Opts) -> Verb {
    let version = cmd::int(o.req(n::O_VERSION)?)?;
    let text = cmd::read(o.req(n::O_TEXT)?)?;
    let text_md = String::from_utf8(text.clone()).map_err(|_| Misuse::flag(n::O_TEXT, crate::out::Said::NotUtf8))?;
    let venues: Vec<Value> = o.many(n::O_VENUE).iter().map(|v| cmd::read_json(v)).collect::<Result<_, _>>()?;
    if !crate::v3::venue_view_faults(&venues).is_empty() || !crate::v3::venue_decl_faults(&venues).is_empty() {
        return Err(Misuse::flag(n::O_VENUE, crate::out::Said::NotShape));
    }
    let bench = o.get(n::O_BENCH).map(|b| cmd::read_json(b)).transpose()?;
    let track = o.get(n::O_TRACK).map(|t| cmd::read_json(t).and_then(track_form)).transpose()?;
    let quotes = o.get(n::O_QUOTES).map(|q| cmd::read_json(q).and_then(quotes_form)).transpose()?;
    if !o.many(n::O_RPC).is_empty() {
        if let Some(refusal) = crate::v3::on_chain_faults(&Net::from(o)?, &venues, quotes.as_ref())? {
            return Ok(refusal);
        }
    }
    let body = amanah_body(version, text_md, &text, Tracked { venues, bench, track, quotes });
    mint_with(o, body::AMANAH, body)
}

fn track_form(v: Value) -> Result<Value, Misuse> {
    let strs = [n::T_KIND, n::T_POINTER].iter().all(|k| v.get(k).is_some_and(|x| x.as_str().is_some()));
    if v.as_obj().is_some() && strs {
        Ok(v)
    } else {
        Err(Misuse::flag(n::O_TRACK, crate::out::Said::NotShape))
    }
}

fn quotes_form(v: Value) -> Result<Value, Misuse> {
    match v.as_obj() {
        Some(m) if m.iter().all(|(_, x)| x.as_str().is_some()) => Ok(v),
        _ => Err(Misuse::flag(n::O_QUOTES, crate::out::Said::NotShape)),
    }
}

#[derive(Default)]
pub struct Tracked {
    pub venues: Vec<Value>,
    pub bench: Option<Value>,
    pub track: Option<Value>,
    pub quotes: Option<Value>,
}

fn tracked_tail(m: &mut Vec<(String, Value)>, t: Tracked) {
    if !t.venues.is_empty() {
        m.push((galeed_scan::venue::KEY_VENUES.to_string(), Value::Arr(t.venues)));
    }
    for (k, v) in [(n::B_BENCH, t.bench), (n::B_TRACK, t.track), (n::B_QUOTES, t.quotes)] {
        if let Some(v) = v {
            m.push((k.to_string(), v));
        }
    }
}

pub fn amanah_body(version: u64, text_md: String, text: &[u8], tracked: Tracked) -> Value {
    let mut m = vec![
        (n::B_TEXT_MD.to_string(), Value::Str(text_md)),
        (n::B_TEXT_SHA256.to_string(), Value::Str(hexform::encode(&cryptox::sha256(text)))),
        (n::B_VERSION.to_string(), Value::Int(version)),
    ];
    tracked_tail(&mut m, tracked);
    Value::Obj(m)
}


fn subject_ref(o: &Opts) -> Result<Value, Misuse> {
    Ok(Value::Obj(vec![
        (n::B_CHAIN_ID.to_string(), Value::Int(cmd::int(o.req(n::O_SUBJECT_CHAIN)?)?)),
        (n::B_CODE_HASH.to_string(), cmd::s(cmd::text(o.req(n::O_SUBJECT_CODE_HASH)?)?)),
        (n::B_CONTRACT.to_string(), cmd::s(cmd::text(o.req(n::O_SUBJECT_CONTRACT)?)?)),
        (n::B_ID.to_string(), cmd::s(cmd::text(o.req(n::O_SUBJECT_ID)?)?)),
        (n::B_KIND.to_string(), cmd::s(body::KIND_EVM)),
        (n::B_SEAT.to_string(), Value::Int(cmd::int(o.req(n::O_SEAT)?)?)),
    ]))
}

pub(crate) fn judgment(o: &Opts) -> Verb {
    let amanah = cmd::text(o.req(n::O_AMANAH)?)?.to_string();
    let subject = subject_ref(o)?;
    let verdict = cmd::read_text(o.req(n::O_VERDICT)?)?;
    let rung = cmd::int(o.req(n::O_RUNG)?)?;
    let extra = o.get(n::O_EXTRA_HASH).map(|e| cmd::text(e).map(str::to_string)).transpose()?;
    let mut evidence = Vec::new();
    for f in o.many(n::O_EVIDENCE) {
        match evidence_item(&cmd::read(f)?) {
            Ok(item) => evidence.push(item),
            Err(refusal) => return Ok(refusal),
        }
    }
    let tx_refs: Vec<Value> = o.many(n::O_TX_REF).iter().map(|t| cmd::text(t).map(cmd::s)).collect::<Result<_, _>>()?;
    let terms = o.get(n::O_TERMS).map(|t| cmd::text(t).map(cmd::s)).transpose()?;
    let mut m = vec![
        (n::B_AMANAH.to_string(), Value::Str(amanah)),
        (n::B_DECISION.to_string(), decision(rung, extra)),
        (n::B_SUBJECT_REF.to_string(), subject),
        (n::B_VERDICT_MD.to_string(), Value::Str(verdict)),
    ];
    if !evidence.is_empty() {
        m.push((n::B_EVIDENCE.to_string(), Value::Arr(evidence)));
    }
    if !tx_refs.is_empty() {
        m.push((n::B_TX_REFS.to_string(), Value::Arr(tx_refs)));
    }
    if let Some(t) = terms {
        m.push((n::B_TERMS.to_string(), t));
    }
    mint_with(o, body::JUDGMENT, Value::Obj(m))
}

pub(crate) fn decision(rung: u64, extra: Option<String>) -> Value {
    let mut m = vec![(n::B_RUNG.to_string(), Value::Int(rung))];
    if let Some(e) = extra {
        m.push((n::B_EXTRA_HASH.to_string(), Value::Str(e)));
    }
    Value::Obj(m)
}


pub(crate) fn evidence_item(manifest: &[u8]) -> Result<Value, Value> {
    match galeed_evidence::digest(manifest) {
        Ok(d) => Ok(Value::Obj(vec![(n::B_MANIFEST.to_string(), Value::Str(hexform::encode(&d))), (n::B_PRODUCED.to_string(), Value::Bool(true))])),
        Err(f) => Err(cmd::refused(crate::codes::Reason::Manifest, vec![(n::K_TOKEN, cmd::s(&f.name()))])),
    }
}


pub(crate) fn resignation(o: &Opts) -> Verb {
    let amanah = cmd::text(o.req(n::O_AMANAH)?)?.to_string();
    let subject = subject_ref(o)?;
    let category = cmd::text(o.req(n::O_CATEGORY)?)?.to_string();
    let clause = o.get(n::O_CLAUSE).map(|c| cmd::text(c).map(str::to_string)).transpose()?;
    let statement = cmd::read_text(o.req(n::O_STATEMENT)?)?;
    mint_with(o, body::RESIGNATION, resignation_body(amanah, subject, category, clause, statement))
}

pub(crate) fn resignation_body(amanah: String, subject: Value, category: String, clause: Option<String>, statement: String) -> Value {
    let mut m = vec![
        (n::B_AMANAH.to_string(), Value::Str(amanah)),
        (n::B_CATEGORY.to_string(), Value::Str(category)),
        (n::B_STATEMENT_MD.to_string(), Value::Str(statement)),
        (n::B_SUBJECT_REF.to_string(), subject),
    ];
    if let Some(c) = clause {
        m.push((n::B_CLAUSE.to_string(), Value::Str(c)));
    }
    Value::Obj(m)
}


pub(crate) fn annotation(o: &Opts) -> Verb {
    let note = cmd::read_text(o.req(n::O_NOTE_MD)?)?;
    let subject = o.get(n::O_SUBJECT).map(|s| cmd::text(s).map(str::to_string)).transpose()?;
    let (held, root, dir) = match writer(o)? {
        Ok(w) => w,
        Err(refusal) => return Ok(refusal),
    };
    let in_ledger = |id: &str| ledger::pile(&dir).map_or(true, |p| p.entries.iter().any(|b| hexform::encode(&galeed::entry::entry_id(b)) == id));
    let subject = match annotation_judged(&note, subject.as_deref(), in_ledger) {
        Ok(s) => s,
        Err(r) => {
            annotation_told(r);
            return Ok(cmd::refused_by(crate::codes::Reason::Entry, r.code(), subject.iter().map(|s| (n::K_DETAIL, cmd::s(s.trim()))).collect()));
        }
    };
    Ok(mint(Mint { key: held.key, root, dir, entry_type: body::ANNOTATION, body: annotation_body(note, subject) }))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnnotationRefused {
    NoteEmpty,
    SubjectShape,
    SubjectMissing,
}

impl AnnotationRefused {
    pub fn code(self) -> &'static str {
        match self {
            AnnotationRefused::NoteEmpty => "ENTRY_REFUSED",
            AnnotationRefused::SubjectShape => "CONTENT_SHAPE",
            AnnotationRefused::SubjectMissing => "SUBJECT_MISSING",
        }
    }
}

pub fn annotation_told(r: AnnotationRefused) {
    match r {
        AnnotationRefused::NoteEmpty => crate::out::tell(&crate::out::body_line(n::B_NOTE_MD, ("--note-md", "--note-md"))),
        AnnotationRefused::SubjectShape => crate::out::tell(&crate::out::body_line(n::B_SUBJECT, ("--subject", "--subject"))),
        AnnotationRefused::SubjectMissing => crate::out::tell(crate::out::Said::SubjectNotHeld.text()),
    }
}

pub fn annotation_judged(note: &str, subject: Option<&str>, in_ledger: impl FnOnce(&str) -> bool) -> Result<Option<String>, AnnotationRefused> {
    if note.trim().is_empty() {
        return Err(AnnotationRefused::NoteEmpty);
    }
    let Some(s) = subject.map(str::trim) else { return Ok(None) };
    if !subject_shaped(s) {
        return Err(AnnotationRefused::SubjectShape);
    }
    if !subject_held(s, in_ledger) {
        return Err(AnnotationRefused::SubjectMissing);
    }
    Ok(Some(s.to_string()))
}

fn subject_shaped(s: &str) -> bool {
    hexform::is_hex32(s)
}


fn subject_held(s: &str, in_ledger: impl FnOnce(&str) -> bool) -> bool {
    in_ledger(s)
}


pub fn plain_annotation(body: &Value) -> bool {
    body.as_obj().is_some_and(|m| m.iter().all(|(k, _)| k == n::B_SUBJECT || k == n::B_NOTE_MD))
}

pub fn annotation_body(note: String, subject: Option<String>) -> Value {
    let mut m = vec![(n::B_NOTE_MD.to_string(), Value::Str(note))];
    if let Some(s) = subject {
        m.push((n::B_SUBJECT.to_string(), Value::Str(s)));
    }
    Value::Obj(m)
}


fn effective(o: &Opts) -> Result<u64, Misuse> {
    cmd::moment(o, n::O_EFFECTIVE)
}


pub(crate) fn succession(o: &Opts) -> Verb {
    let to = cmd::text(o.req(n::O_TO)?)?.to_string();
    let body = Value::Obj(vec![
        (n::B_EFFECTIVE.to_string(), Value::Int(effective(o)?)),
        (n::B_KIND.to_string(), cmd::s(cmd::text(o.req(n::O_KIND)?)?)),
        (n::B_STATEMENT_MD.to_string(), Value::Str(cmd::read_text(o.req(n::O_STATEMENT)?)?)),
        (n::B_TO.to_string(), cmd::s(&to)),
    ]);
    let (held, root, dir) = match writer(o)? {
        Ok(w) => w,
        Err(refusal) => return Ok(refusal),
    };
    let data = o.get(n::O_DATA).map(|d| cmd::path(d)).transpose()?;
    let registry = o.get(n::O_REGISTRY).map(|r| cmd::address(r)).transpose()?;
    let net = match registry {
        Some(_) => Some((Net::from(o)?, cmd::chain(o)?)),
        None => None,
    };
    let chain = net.as_ref().zip(registry.as_deref()).map(|((n, c), r)| (n, *c, r));
    if let Some(stop) = crate::succession::to_check(&dir, &root, &held.address, &to, data.as_deref(), chain, None)? {
        return Ok(stop.face().clone());
    }
    Ok(mint(Mint { key: held.key, root, dir, entry_type: body::SUCCESSION, body }))
}

pub fn keybinding_body(recipient: &str, effective: u64) -> Result<Value, &'static str> {
    galeed_evidence::usable(recipient).map_err(galeed_evidence::Refused::name)?;
    Ok(Value::Obj(vec![(n::B_EFFECTIVE.to_string(), Value::Int(effective)), (n::B_RECIPIENT.to_string(), cmd::s(recipient))]))
}

pub const R_NO_IDENTITY: &str = "age-identity-unavailable";

pub fn recipient_given(o: &Opts) -> Result<Option<String>, Misuse> {
    match (o.get(n::O_RECIPIENT), o.get(n::O_RECIPIENT_FILE)) {
        (Some(_), Some(_)) => Err(Misuse::flags(&[n::O_RECIPIENT, n::O_RECIPIENT_FILE], crate::out::Said::AtMostOne)),
        (Some(r), None) => Ok(Some(cmd::text(r)?.trim().to_string())),
        (None, Some(f)) => Ok(Some(cmd::read_text(f)?.trim().to_string())),
        (None, None) => Ok(None),
    }
}

pub(crate) fn keybinding(o: &Opts) -> Verb {
    let given = recipient_given(o)?;
    let at = effective(o)?;
    let (held, root, dir) = match writer(o)? {
        Ok(w) => w,
        Err(refusal) => return Ok(refusal),
    };
    let recipient = match given {
        Some(r) => r,
        None => match vault_own::port().receiving(&held.address, true) {
            Ok(id) => id.recipient(),
            Err(_) => return Ok(cmd::refused_by(crate::codes::Reason::Entry, R_NO_IDENTITY, vec![])),
        },
    };
    let body = match keybinding_body(&recipient, at) {
        Ok(b) => b,
        Err(token) => return Ok(cmd::refused_by(crate::codes::Reason::Entry, token, vec![])),
    };
    Ok(mint(Mint { key: held.key, root, dir, entry_type: body::KEYBINDING, body }))
}

pub(crate) fn dispatch(o: &Opts) -> Verb {
    let body = cmd::read_json(o.req(n::O_BODY)?)?;
    mint_with(o, dispatch_type(), body)
}

pub fn dispatch_mint(key: Privkey, root: String, dir: std::path::PathBuf, body: Value) -> Value {
    mint(Mint { key, root, dir, entry_type: dispatch_type(), body })
}

fn dispatch_type() -> &'static str {
    galeed_papers::literals::DISPATCH
}


pub(crate) fn anchor_verb(o: &Opts) -> Verb {
    let held = match keysource::open(o, galeed::literals::SEAT_JUDGE)? {
        Ok(h) => h,
        Err(refusal) => return Ok(refusal),
    };
    if let Some(refusal) = held.deny_retired() {
        return Ok(refusal);
    }
    let (key, signer) = (held.key, held.address);
    let chain = cmd::chain(&o)?;
    let hashes: Vec<[u8; 32]> = o.many(n::O_ENTRY).iter().map(|h| cmd::word_bytes(h).map(|(_, b)| b)).collect::<Result<_, _>>()?;
    if hashes.is_empty() {
        return Err(Misuse::flag(n::O_ENTRY, crate::out::Said::Missing));
    }
    let (registry, want) = anchor_form(o.get(n::O_REGISTRY).map(|r| cmd::address_bytes(r).map(|(_, b)| b)).transpose()?, o.get(n::O_CODE_HASH).map(|c| cmd::word_bytes(c).map(|(_, b)| b)).transpose()?)?;
    let root = ledger::root(o)?;
    let dir = ledger::dir(o, &root)?;
    if ledger::handed_off(&dir, &signer, &hashes) {
        return Ok(cmd::refused(crate::codes::Reason::KeyRetired, vec![(n::K_ADDRESS, cmd::s(&signer))]));
    }
    let gate = match crate::exit::gate_verb_said(o, crate::exit::Verb::V1Anchor, &root, &dir)? {
        Ok(sourcing) => sourcing,
        Err(refusal) => return Ok(refusal),
    };
    let entries = match entries_for(&dir, &hashes) {
        Ok(e) => e,
        Err(refusal) => return Ok(refusal),
    };
    let net = Net::over(o, chain)?;
    let eps = net.endpoints(&[chain])?;
    anchor_send(&key, chain, &net, &eps, &registry, want, &entries, kit_dir_of(o, &dir)?.as_ref()).map(|answer| captured_all(crate::exit::says_sourcing(answer, gate)))
}

pub(crate) fn kit_dir_of(o: &Opts, dir: &std::path::Path) -> Result<Option<OsString>, Misuse> {
    match o.get(n::O_KIT_DIR) {
        Some(d) => Ok(Some(d.clone())),
        None => Ok(Some(OsString::from(ledger::kits_dir(dir)?))),
    }
}


pub fn entries_for(dir: &std::path::PathBuf, hashes: &[[u8; 32]]) -> Result<Vec<Vec<u8>>, Value> {
    let pile = ledger::pile(dir).map_err(ledger::store_refused)?;
    galeed_send::batch::entries_of(&pile.entries, hashes).map_err(|t| cmd::refused(crate::codes::Reason::Entry, vec![(n::K_HASH, cmd::s(&t.tail()))]))
}

pub(crate) fn anchor_form(registry: Option<[u8; 20]>, want: Option<[u8; 32]>) -> Result<([u8; 20], Option<[u8; 32]>), Misuse> {
    match (registry, want) {
        (Some(r), Some(w)) => Ok((r, Some(w))),
        _ => Err(Misuse::flags(&[n::O_REGISTRY, n::O_CODE_HASH], crate::out::Said::Together)),
    }
}


#[allow(clippy::too_many_arguments)]
pub fn anchor_send(
    key: &Privkey,
    chain: u64,
    net: &Net,
    eps: &galeed_chain::endpoints::Endpoints,
    registry: &[u8; 20],
    want: Option<[u8; 32]>,
    entries: &[Vec<u8>],
    kit_dir: Option<&OsString>,
) -> Verb {
    let mut weakest = galeed_chain::consensus::SOURCING_AGREED;
    let mut code_check = Value::Null;
    let hashes = galeed_chain::send::hashes_of(entries);
    ahead_of_anchor(net, eps, chain, registry, want.is_some(), &key.address(), &hashes);
    if let Some(want) = want {
        code_check = match cmd::registry_code(codehash::verify(&net.wire, eps, chain, registry, &want)) {
            Ok(face) => face,
            Err(refusal) => return Ok(refusal),
        };
    }
    if let Err(refusal) = net.key_gate(eps, chain, &key.address()) {
        return Ok(refusal);
    }
    if let Some(refusal) = held_on_chain(net, eps, chain, registry, &key.address(), &hashes) {
        return Ok(refusal);
    }
    let call = tx::Call::Anchor { registry: *registry, entries: entries.to_vec() };
    let (signed, block) = match net.send_call(eps, chain, key, &call, &mut weakest) {
        Ok((signed, receipt)) if crate::net::landed(Some(&receipt)).is_err() => return Ok(crate::net::receipt_face(&signed, &receipt)),
        Ok((signed, receipt)) => {
            let block = receipt.get("blockNumber").and_then(Value::as_str).and_then(|b| u64::from_str_radix(b.trim_start_matches("0x"), 16).ok());
            (signed, block)
        }
        Err(refusal) => return Ok(refusal),
    };
    let tx_hex = hexform::encode(&signed.tx_hash);
    let rows = capture_rows(net, eps, chain, &signed.tx_hash, registry, entries, kit_dir, &mut weakest)?;
    let mut m = vec![(n::K_ANCHORS, Value::Arr(rows)), (n::K_CODE_HASH, code_check), (n::K_OK, Value::Bool(true)), (n::K_SOURCING, cmd::s(weakest)), (n::K_TX_HASH, cmd::s(&tx_hex))];
    if let Some(b) = block {
        m.push((n::K_BLOCK, Value::Int(b)));
    }
    Ok(cmd::obj(m))
}

pub fn ahead_of_anchor(net: &Net, eps: &galeed_chain::endpoints::Endpoints, chain: u64, registry: &[u8; 20], code: bool, from: &[u8; 20], hashes: &[[u8; 32]]) {
    if galeed_chain::action::current().is_none() {
        return;
    }
    let Ok((head, _)) = galeed_chain::consensus::head_block(&net.wire, eps, chain) else { return };
    let mut shared: Vec<galeed_chain::proved::Ask> = vec![(galeed_chain::delegation::CODE_METHOD.to_string(), galeed_chain::delegation::code_params(from))];
    if code {
        shared.push(galeed_venue::deployment::code_ask(&hexform::encode(registry), head));
    }
    let list = held_nodes(net, eps, chain);
    let checks = !hashes.is_empty();
    let (registry, from, start) = (*registry, *from, galeed_chain::logs::read_floor(eps, chain, std::slice::from_ref(registry)));
    let _ = galeed_chain::endpoints::until_enough(
        net.wire.channels(eps.of(chain)),
        move |(_, mut ep)| {
            let mut asks: Vec<galeed_chain::rpc::Ask<'_>> = galeed_chain::proved::lent(&shared);
            if checks {
                if let Ok(h) = galeed_chain::send::head_of(ep.as_mut()) {
                    asks.extend(galeed_chain::send::held_among_asks(&*ep, chain, std::slice::from_ref(&registry), std::slice::from_ref(&from), start, h, &list));
                }
            }
            galeed_chain::ahead::ask_ahead(ep.as_mut(), &asks);
        },
        || (),
        galeed_chain::endpoints::every,
        |_| false,
    );
}

fn held_nodes(net: &Net, eps: &galeed_chain::endpoints::Endpoints, chain: u64) -> String {
    let places: Vec<String> = eps.of(chain).iter().map(|n| net.wire.place(n)).collect();
    galeed_chain::settled::nodes_of(places.iter().map(String::as_str))
}

pub fn anchors_ahead(net: &Net, eps: &galeed_chain::endpoints::Endpoints, chain: u64, registry: &[u8; 20], senders: &[[u8; 20]]) {
    if senders.len() < 2 || galeed_chain::action::current().is_none() {
        return;
    }
    let list = held_nodes(net, eps, chain);
    for name in eps.of(chain) {
        let mut node = net.wire.node(name);
        let Ok(head) = galeed_chain::send::head_of(&mut node) else { continue };
        let asks: Vec<galeed_chain::rpc::Ask<'static>> = senders.iter().flat_map(|from| galeed_chain::send::held_among_asks(&node, chain, std::slice::from_ref(registry), std::slice::from_ref(from), galeed_chain::logs::read_floor(eps, chain, std::slice::from_ref(registry)), head, &list)).collect();
        galeed_chain::ahead::ask_ahead(&mut node, &asks);
    }
}

fn held_on_chain(net: &Net, eps: &galeed_chain::endpoints::Endpoints, chain: u64, registry: &[u8; 20], from: &[u8; 20], hashes: &[[u8; 32]]) -> Option<Value> {
    match found_on_chain(net, eps, chain, registry, from, hashes) {
        Ok(None) => None,
        Ok(Some(found)) => {
            let first = found.first()?;
            let held: Vec<String> = found.iter().map(|f| hexform::encode(&f.hash)).collect();
            Some(crate::verbs::on_chain(&held, &hexform::encode(&first.tx), first.block).value)
        }
        Err(refusal) => Some(refusal),
    }
}

pub fn on_chain_of(net: &Net, eps: &galeed_chain::endpoints::Endpoints, chain: u64, registry: &[u8; 20], from: &[u8; 20], hashes: &[[u8; 32]]) -> Result<Vec<[u8; 32]>, Value> {
    Ok(found_on_chain(net, eps, chain, registry, from, hashes)?.unwrap_or_default().iter().map(|f| f.hash).collect())
}

pub fn anchors_found(net: &Net, eps: &galeed_chain::endpoints::Endpoints, chain: u64, registry: &[u8; 20], from: &[u8; 20], hashes: &[[u8; 32]]) -> Result<Vec<galeed_chain::send::OnChain>, Value> {
    Ok(found_on_chain(net, eps, chain, registry, from, hashes)?.unwrap_or_default())
}

fn found_on_chain(net: &Net, eps: &galeed_chain::endpoints::Endpoints, chain: u64, registry: &[u8; 20], from: &[u8; 20], hashes: &[[u8; 32]]) -> Result<Option<Vec<galeed_chain::send::OnChain>>, Value> {
    let names = eps.of(chain);
    if names.is_empty() {
        return Ok(None);
    }
    if hashes.is_empty() {
        return Ok(Some(Vec::new()));
    }
    let list = held_nodes(net, eps, chain);
    let ask = |name: &String| galeed_chain::send::held_among(&mut net.wire.node(name), chain, std::slice::from_ref(registry), std::slice::from_ref(from), from, hashes, galeed_chain::logs::read_floor(eps, chain, std::slice::from_ref(registry)), None, &list);
    let mut each: Vec<Result<galeed_chain::send::Held, galeed_chain::send::NotSaid>> = names.iter().map(ask).collect();
    galeed_chain::action::cut_and_ask(&mut each, |i, _| vec![net.wire.place(&names[i])], Result::is_ok, |a| a.as_ref().err().is_some_and(galeed_chain::send::NotSaid::cut), |idx, got| {
        let mut read = false;
        idx.iter()
            .map(|i| {
                if read {
                    return got[*i].clone();
                }
                let a = ask(&names[*i]);
                read = a.is_ok();
                a
            })
            .collect()
    });
    let mut found: Vec<galeed_chain::send::OnChain> = Vec::new();
    let mut heard = false;
    let mut met: Vec<String> = Vec::new();
    for (name, asked) in names.iter().zip(each) {
        match asked {
            Ok(got) => {
                heard = true;
                for x in got.found {
                    match found.iter_mut().find(|f| f.hash == x.hash) {
                        Some(f) if f.block <= x.block => {}
                        Some(f) => *f = x,
                        None => found.push(x),
                    }
                }
            }
            Err(e) => met.push(format!("{name}: {}", e.evidence())),
        }
    }
    if !heard {
        return Err(cmd::refused(crate::codes::Reason::Read, vec![(n::K_DETAIL, cmd::s(&met.join("; ")))]));
    }
    found.sort_by_key(|f| (f.block, f.hash));
    Ok(Some(found))
}


fn kit_kept(d: &OsString, h: &[u8; 32], kit: &Value) -> Result<(), Misuse> {
    let file = OsString::from(cmd::path(d)?.join(n::kit_file(&hexform::encode(h))));
    cmd::write(&file, &cmd::canon(kit)?)
}

fn kit_row(kit_dir: Option<&OsString>, h: &[u8; 32], kit: &Value) -> Value {
    match kit_dir.map(|d| kit_kept(d, h, kit)).transpose() {
        Ok(_) => cmd::obj(vec![(n::K_CAPTURED, Value::Bool(true)), (n::K_HASH, Value::Str(hexform::encode(h))), (n::K_JUDGMENT, kit::judgment_value(&kit::judge(kit)))]),
        Err(m) => cmd::obj(vec![(n::K_CAPTURED, Value::Bool(false)), (n::K_ERROR, cmd::refused(m.reason, vec![(n::K_DETAIL, cmd::s(&m.text()))])), (n::K_HASH, Value::Str(hexform::encode(h)))]),
    }
}

#[allow(clippy::too_many_arguments)]
fn capture_rows(net: &Net, eps: &galeed_chain::endpoints::Endpoints, chain: u64, tx_hash: &[u8; 32], registry: &[u8; 20], entries: &[Vec<u8>], kit_dir: Option<&OsString>, weakest: &mut &'static str) -> Result<Vec<Value>, Misuse> {
    let mut rows = Vec::new();
    let emitter = kitcap::Emitter { address: *registry, by_class: false };
    let borrowed: Vec<&[u8]> = entries.iter().map(Vec::as_slice).collect();
    let hashes = galeed_chain::send::hashes_of(entries);
    for (h, captured) in hashes.iter().zip(kitcap::capture_all(&net.wire, eps, chain, tx_hash, &emitter, &borrowed)) {
        let row = match captured {
            Ok(c) => {
                if c.sourcing != galeed_chain::consensus::SOURCING_AGREED {
                    *weakest = galeed_chain::consensus::SOURCING_SINGLE;
                }
                kit_row(kit_dir, h, &c.kit)
            }
            Err(e) => cmd::obj(vec![(n::K_CAPTURED, Value::Bool(false)), (n::K_ERROR, e.face()), (n::K_HASH, Value::Str(hexform::encode(h)))]),
        };
        rows.push(row);
    }
    Ok(rows)
}

pub(crate) fn kit_fetch(o: &Opts) -> Verb {
    let chain = cmd::chain(&o)?;
    let tx_hash = cmd::word_bytes(o.req(n::O_TX)?)?.1;
    let hashes: Vec<[u8; 32]> = o.many(n::O_ENTRY).iter().map(|h| cmd::word_bytes(h).map(|(_, b)| b)).collect::<Result<_, _>>()?;
    if hashes.is_empty() {
        return Err(Misuse::flag(n::O_ENTRY, crate::out::Said::Missing));
    }
    let registry = cmd::address_bytes(o.req(n::O_REGISTRY)?)?.1;
    let root = ledger::root(o)?;
    let dir = ledger::dir(o, &root)?;
    let net = Net::over(o, chain)?;
    let kit_dir = kit_dir_of(o, &dir)?;
    kit_fetch_at(&net, chain, &registry, &dir, &tx_hash, &hashes, kit_dir.as_ref()).map(captured_all)
}

pub fn captured_all(face: Value) -> Value {
    if face.get(n::K_OK) != Some(&Value::Bool(true)) {
        return face;
    }
    let rows_of = |v: Option<&Value>| match v.and_then(|a| a.get(n::K_ANCHORS)) {
        Some(Value::Arr(a)) => a.clone(),
        _ => Vec::new(),
    };
    let named = |e: Option<&Value>| e.and_then(|e| e.get(n::K_TOKEN).or_else(|| e.get(n::K_REASON))).and_then(Value::as_str).unwrap_or_default().to_string();
    let items: Vec<(String, Value)> = rows_of(Some(&face))
        .into_iter()
        .chain(rows_of(face.get(n::K_ANCHORED)))
        .filter(|r| r.get(n::K_CAPTURED) == Some(&Value::Bool(false)))
        .map(|r| (r.get(n::K_HASH).and_then(Value::as_str).unwrap_or_default().to_string(), cmd::refused(crate::codes::Reason::AnchorUncaptured, Some(named(r.get(n::K_ERROR))).filter(|d| !d.is_empty()).map(|d| (n::K_DETAIL, cmd::s(&d))).into_iter().collect())))
        .collect();
    crate::codes_own::undone(items, face)
}

pub fn kit_fetch_at(net: &Net, chain: u64, registry: &[u8; 20], dir: &std::path::PathBuf, tx_hash: &[u8; 32], hashes: &[[u8; 32]], kit_dir: Option<&std::ffi::OsString>) -> Verb {
    let entries = match entries_for(dir, hashes) {
        Ok(e) => e,
        Err(refusal) => return Ok(refusal),
    };
    let eps = net.endpoints(&[chain])?;
    let mut weakest = galeed_chain::consensus::SOURCING_AGREED;
    let rows = capture_rows(net, &eps, chain, tx_hash, registry, &entries, kit_dir, &mut weakest)?;
    Ok(cmd::obj(vec![
        (n::K_ANCHORS, Value::Arr(rows)),
        (n::K_OK, Value::Bool(true)),
        (n::K_SOURCING, cmd::s(weakest)),
        (n::K_TX_HASH, cmd::s(&hexform::encode(tx_hash))),
    ]))
}

pub(crate) fn amanah_entry(bytes: &[u8]) -> Result<(Value, String), Value> {
    let e = envelope::accept(bytes).map_err(|t| cmd::refused_by(crate::codes::Reason::Entry, t.name(), vec![]))?;
    match e.body_of_type(body::AMANAH) {
        Some(b) => Ok((b.clone(), hexform::encode(&e.entry_id))),
        None => Err(cmd::refused(crate::codes::Reason::NotAmanah, vec![(n::K_ENTRY_TYPE, e.value.get(envelope::KEYS[1]).cloned().unwrap_or(Value::Null))])),
    }
}


fn audit_reason(report: &Value) -> Option<crate::codes::Reason> {
    match report.get(n::K_LABEL).and_then(Value::as_str) {
        Some(label) => crate::codes::reason_of(&format!("E_{label}")),
        None => Some(crate::codes::Reason::NoLabel),
    }
}

pub(crate) fn audit_verb(o: &Opts) -> Verb {
    let root = ledger::root(o)?;
    let dir = if o.get(n::O_BASIS).is_some() { None } else { Some(ledger::dir(o, &root)?) };
    let amanah = o.get(n::O_AMANAH).map(|a| cmd::read(a)).transpose()?;
    let docs: Vec<Value> = o.many(n::O_DOC).iter().map(|d| cmd::read_json(d)).collect::<Result<_, _>>()?;
    let registry = o.get(n::O_REGISTRY).map(|r| cmd::address(r)).transpose()?;
    let chain = cmd::chain(o)?;
    let net = Net::over(o, chain)?;
    let amanah_body = match amanah.as_deref().map(amanah_entry) {
        None => None,
        Some(Ok((b, _))) => Some(b),
        Some(Err(refusal)) => return Ok(refusal),
    };
    let scanned = match (o.get(n::O_BASIS), &dir) {
        (Some(b), _) => ledger::scan_input(&net, &cmd::read_json(b)?, &root)?,
        (None, None) => return Err(Misuse::flags(&[n::O_DATA, n::O_LEDGER], crate::out::Said::OneOf)),
        (None, Some(dir)) => match seat_input(&net, dir, &root, chain, registry.as_deref(), &docs, amanah_body.as_ref())? {
            Ok(s) => s,
            Err(refusal) => return Ok(refusal),
        },
    };
    match scanned {
        ledger::Scanned::Failed(face) => Ok(cmd::refused(crate::codes::Reason::Scan, vec![(n::K_SCAN, face)])),
        ledger::Scanned::Input { value, sourcing, unread, .. } => {
            if let Some(out) = o.get(n::O_INPUT_OUT) {
                cmd::write(out, &cmd::canon(&value)?)?;
            }
            let report = audit::read_input(&value).map_or_else(audit::no_label, |i| audit::audit(&i));
            Ok(audit_face(&report, sourcing, unread))
        }
    }
}

pub fn seat_input(net: &Net, dir: &std::path::Path, root: &str, chain: u64, registry: Option<&str>, docs: &[Value], amanah: Option<&Value>) -> Result<Result<ledger::Scanned, Value>, Misuse> {
    let basis = match crate::basisgen::seat_basis(net, dir, root, chain, registry, docs, amanah)? {
        Ok(b) => b,
        Err(refusal) => return Ok(Err(refusal)),
    };
    Ok(Ok(ledger::scan_input(net, &basis, root)?))
}

pub fn audit_face(report: &Value, sourcing: &str, unread: Vec<Value>) -> Value {
    let face = cmd::obj(vec![(n::K_REPORT, report.clone()), (n::K_SOURCING, cmd::s(sourcing)), (n::K_UNREAD, Value::Arr(unread))]);
    match audit_reason(report) {
        None => face,
        Some(r) => cmd::refusing(face, r, None),
    }
}

pub(crate) fn proofkit(o: &Opts) -> Verb {
    let b = cmd::read(o.req(n::O_KIT)?)?;
    Ok(kit_judgment(&b))
}

fn kit_judgment(b: &[u8]) -> Value {
    let j = match json::read_open(b) {
        Some(v) => kit::judge(&v),
        None => kit::Judgment::Nothing(n::K_KIT_UNREADABLE),
    };
    kit::judgment_value(&j)
}


pub(crate) fn show(o: &Opts) -> Verb {
    let root = ledger::root(o)?;
    let dir = ledger::dir(o, &root)?;
    let pile = match ledger::pile(&dir) {
        Ok(p) => p,
        Err(face) => return Ok(ledger::store_refused(face)),
    };
    let rows: Vec<Value> = pile.entries.iter().map(|b| show_row(b)).collect();
    let findings = ledger::draft(&root, &pile).findings;
    Ok(cmd::obj(vec![(n::K_ENTRIES, Value::Arr(rows)), (n::K_FINDINGS, Value::Arr(findings)), (n::K_ROOT, cmd::s(&root))]))
}

fn show_row(b: &[u8]) -> Value {
    let [_, k_type, k_judge, k_seq, ..] = envelope::KEYS;
    match envelope::accept(b) {
        Ok(e) => cmd::obj(vec![
            (n::K_ENTRY_ID, Value::Str(hexform::encode(&e.entry_id))),
            (n::K_ENTRY_TYPE, e.value.get(k_type).cloned().unwrap_or(Value::Null)),
            (n::K_JUDGE, e.value.get(k_judge).cloned().unwrap_or(Value::Null)),
            (n::K_SEQ, e.value.get(k_seq).cloned().unwrap_or(Value::Null)),
        ]),
        Err(t) => cmd::obj(vec![(n::K_ENTRY_ID, Value::Str(hexform::encode(&cryptox::sha256(b)))), (n::K_TOKEN, cmd::s(t.name()))]),
    }
}


pub(crate) fn verify(o: &Opts) -> Verb {
    let b = cmd::read(o.req(n::O_ENTRY)?)?;
    Ok(verify_entry(&b))
}

fn verify_entry(b: &[u8]) -> Value {
    match envelope::accept(b) {
        Ok(e) => cmd::obj(vec![(n::K_ENTRY_ID, Value::Str(hexform::encode(&e.entry_id))), (n::K_OK, Value::Bool(true))]),
        Err(t) => cmd::refused_by(crate::codes::Reason::Entry, t.name(), vec![]),
    }
}


pub(crate) fn export(o: &Opts) -> Verb {
    let root = ledger::root(o)?;
    let data = cmd::path(o.req(n::O_DATA)?)?;
    let out = cmd::path(o.req(n::O_OUT)?)?;
    let gate = match crate::exit::gate_verb_said(o, crate::exit::Verb::V1Export, &root, &ledger::dir(o, &root)?)? {
        Ok(sourcing) => sourcing,
        Err(refusal) => return Ok(refusal),
    };
    Ok(match bundle::export(&data, &root, &out) {
        Ok(e) => crate::exit::says_sourcing(cmd::obj(vec![(n::K_EXPORTED, e.face()), (n::K_FILE, cmd::s(&out.to_string_lossy())), (n::K_OK, Value::Bool(true))]), gate),
        Err(e) => ledger::store_refused(e.face()),
    })
}

pub(crate) fn import(o: &Opts) -> Verb {
    let root = ledger::root(o)?;
    let src = cmd::path(o.req(n::O_BUNDLE)?)?;
    let data = cmd::path(o.req(n::O_DATA)?)?;
    Ok(import_bundle(&src, &data, &root))
}

fn import_bundle(src: &Path, data: &Path, root: &str) -> Value {
    match bundle::import(src, data, root) {
        Ok(i) => cmd::obj(vec![(n::K_IMPORTED, i.face()), (n::K_OK, Value::Bool(true))]),
        Err(e) => ledger::store_refused(e.face()),
    }
}


pub(crate) const KEY_NEW_SPEC: Spec = Spec { single: &[n::O_DATA, n::O_SEAT, n::O_MNEMONIC_OUT, n::O_LABEL, n::O_NOW, n::O_VAULT, n::O_CHAIN, n::O_REGISTRY, n::O_START_BLOCK, n::O_BOOK_ADDRESS], multi: &[n::O_RPC], dirs: &[], switches: &[] };
pub(crate) const KEY_IMPORT_SPEC: Spec = Spec { single: &[n::O_DATA, n::O_SEAT, n::O_MNEMONIC_FILE, n::O_KEYSTORE, n::O_KEYSTORE_PASSPHRASE_FILE, n::O_LABEL, n::O_NOW, n::O_VAULT, n::O_CHAIN, n::O_REGISTRY, n::O_START_BLOCK, n::O_BOOK_ADDRESS], multi: &[n::O_RPC], dirs: &[], switches: &[] };
pub(crate) const KEY_EXPORT_SPEC: Spec = Spec { single: &[n::O_DATA, n::O_ADDRESS, n::O_KEYSTORE_PASSPHRASE_FILE, n::O_OUT, n::O_HOME, n::O_VAULT], multi: &[], dirs: &[], switches: &[] };
pub(crate) const KEY_LIST_SPEC: Spec = Spec { single: &[n::O_DATA, n::O_SEAT, n::O_VAULT], multi: &[], dirs: &[], switches: &[] };
pub(crate) const KEY_DELETE_SPEC: Spec = Spec { single: &[n::O_DATA, n::O_ADDRESS, n::O_VAULT], multi: &[], dirs: &[], switches: &[] };


fn unlock(o: &Opts) -> Result<Result<std::path::PathBuf, Value>, Misuse> {
    let data = cmd::path(o.req(n::O_DATA)?)?;
    if keysource::opened(&data) {
        return Ok(Ok(data));
    }
    Ok(keysource::unlock(&data).map(|()| data))
}

pub(crate) fn root_of(o: &Opts) -> Result<Option<vault_own::Root>, Misuse> {
    let address = |f: &'static str| -> Result<Option<[u8; 20]>, Misuse> {
        match o.get(f) {
            None => Ok(None),
            Some(v) => hexform::decode(&cmd::text(v)?.trim().to_ascii_lowercase()).and_then(|b| <[u8; 20]>::try_from(b.as_slice()).ok()).map(Some).ok_or_else(|| Misuse::flag(f, crate::out::Said::NotHex20)),
        }
    };
    let nodes: Vec<String> = o.many(n::O_RPC).iter().map(|u| cmd::text(u).map(|u| u.trim().to_string())).collect::<Result<_, _>>()?;
    let (registry, book) = (address(n::O_REGISTRY)?, address(n::O_BOOK_ADDRESS)?);
    let from_block = o.get(n::O_START_BLOCK).map(|b| cmd::int(b)).transpose()?;
    let Some(chain) = o.get(n::O_CHAIN).map(|c| cmd::int(c)).transpose()? else {
        if !nodes.is_empty() || registry.is_some() || book.is_some() || from_block.is_some() {
            return Err(Misuse::flag(n::O_CHAIN, crate::out::Said::Missing));
        }
        return Ok(None);
    };
    if nodes.is_empty() {
        return Err(Misuse::flag(n::O_RPC, crate::out::Said::Missing));
    }
    Ok(Some(vault_own::Root { chain, nodes, registry, from_block: from_block.unwrap_or(0), book }))
}

fn stored(r: Result<String, Value>, seat: &'static str) -> Value {
    match r {
        Err(refusal) => refusal,
        Ok(address) => cmd::obj(vec![(n::K_ADDRESS, cmd::s(&address)), (n::K_OK, Value::Bool(true)), (n::K_SEAT, cmd::s(seat)), (n::K_STORED, Value::Bool(true))]),
    }
}

fn words_kept(stored: Value, written: Result<(), Misuse>) -> Value {
    match written {
        Ok(()) => stored,
        Err(m) => cmd::with(cmd::refusing(stored, m.reason, None), n::K_DETAIL, cmd::s(&m.text())),
    }
}

pub(crate) fn key_new(o: &Opts) -> Verb {
    let seat = match v6::seat_of(o)? {
        Ok(s) => s,
        Err(refusal) => return Ok(refusal),
    };
    let out = o.req(n::O_MNEMONIC_OUT)?.clone();
    let root = root_of(o)?;
    if cmd::path(&out)?.exists() {
        return Err(Misuse::flag(n::O_MNEMONIC_OUT, crate::out::Said::Exists));
    }
    if let Err(refusal) = unlock(o)? {
        return Ok(refusal);
    }
    let (label, created) = (v6::label_of(o)?, v6::created_of(o)?);
    Ok(match cryptox::random_bytes(cryptox::ENTROPY_LEN) {
        Err(e) => cmd::no_randomness(&e),
        Ok(entropy) => {
            let entropy = vault_own::SecretBytes(entropy);
            match vault_own::port().words_of(&entropy.0) {
                None => cmd::refused(crate::codes::Reason::Random, vec![]),
                Some(mnemonic) => {
                    let made = match &root {
                        Some(r) => vault_own::port().add_words_on(&entropy.0, seat, &label, created, r),
                        None => vault_own::port().add_words(&entropy.0, seat, &label, created),
                    };
                    let answer = stored(made, seat);
                    if answer.get(n::K_OK) != Some(&Value::Bool(true)) {
                        return Ok(answer);
                    }
                    words_kept(answer, cmd::write_secret(&out, format!("{mnemonic}\n").as_bytes()))
                }
            }
        }
    })
}

pub(crate) fn key_import(o: &Opts) -> Verb {
    let seat = match v6::seat_of(o)? {
        Ok(s) => s,
        Err(refusal) => return Ok(refusal),
    };
    let root = root_of(o)?;
    let source = match o.get(n::O_MNEMONIC_FILE) {
        Some(m) => Ok(m.clone()),
        None => Err(cmd::read(o.req(n::O_KEYSTORE)?)?),
    };
    let file_pass = match &source {
        Err(_) => match keysource::passcode_of(o, n::O_KEYSTORE_PASSPHRASE_FILE)? {
            Ok(p) => Some(p),
            Err(refusal) => return Ok(refusal),
        },
        Ok(_) => None,
    };
    if let Err(refusal) = unlock(o)? {
        return Ok(refusal);
    }
    let (label, created) = (v6::label_of(o)?, v6::created_of(o)?);
    Ok(match source {
        Ok(m) => match v6::words_in(&m)? {
            Err(refusal) => refusal,
            Ok(entropy) => {
                let made = match &root {
                    Some(r) => vault_own::port().add_words_on(&entropy.0, seat, &label, created, r),
                    None => vault_own::port().add_words(&entropy.0, seat, &label, created),
                };
                cmd::with(stored(made, seat), n::K_SOURCE, cmd::s(n::SOURCE_MNEMONIC))
            }
        },
        Err(file) => match keysource::read_backup(&file, &file_pass.unwrap_or_default()) {
            Err(refusal) => refusal,
            Ok(b) => {
                let made = match &root {
                    Some(r) => vault_own::port().add_existing_on(&b.0 .0, seat, &label, created, r),
                    None => vault_own::port().add_existing(&b.0 .0, seat, &label, created),
                };
                cmd::with(stored(made, seat), n::K_SOURCE, cmd::s(n::SOURCE_KEYSTORE))
            }
        },
    })
}

pub fn landed_check(back: Option<&[u8]>, address: &str) -> Result<(), Vec<&'static str>> {
    let Some(bytes) = back else { return Err(vec!["unread"]) };
    let shape = cryptox::keystore_shape(bytes).map_err(|e| e.fields().to_vec())?;
    let mut bad = shape.bad;
    bad.extend(shape.over);
    if !bad.is_empty() {
        return Err(bad);
    }
    match shape.address {
        Some(a) if galeed::hexform::encode(&a) == address => Ok(()),
        _ => Err(vec!["address"]),
    }
}

pub(crate) fn key_export(o: &Opts) -> Verb {
    let address = cmd::address(o.req(n::O_ADDRESS)?)?;
    let out = o.req(n::O_OUT)?.clone();
    let file_pass = match keysource::passcode_of(o, n::O_KEYSTORE_PASSPHRASE_FILE)? {
        Ok(p) => p,
        Err(refusal) => return Ok(refusal),
    };
    if let Err(refusal) = unlock(o)? {
        return Ok(refusal);
    }
    let answer = (|| {
        let ids = vault_own::port().identities()?;
        let Some(id) = ids.into_iter().find(|i| i.address == address) else {
            return Err(cmd::refused(crate::codes::Reason::NoKey, vec![(n::K_ADDRESS, cmd::s(&address))]));
        };
        let file = vault_own::port().export_key(&id.address, &file_pass)?;
        Ok((id, file))
    })();
    Ok(match answer {
        Err(refusal) => refusal,
        Ok((id, file)) => {
            cmd::write_secret(&out, &file)?;
            let back = cmd::read(&out).ok();
            if let Err(why) = landed_check(back.as_deref(), &id.address) {
                return Ok(cmd::refused(crate::codes::Reason::BackupNotLanded, vec![(n::K_ADDRESS, cmd::s(&id.address)), (n::K_EXPORTED, Value::Bool(false)), (n::K_DETAIL, cmd::obj(vec![(n::K_FIELDS, Value::Arr(why.into_iter().map(cmd::s).collect()))]))]));
            }
            let at = cmd::path(&out)?;
            let at = std::fs::canonicalize(&at).unwrap_or(at);
            if let Err(refusal) = vault_own::port().key_backed_up(&id.address, &at) {
                return Ok(cmd::with(refusal, n::K_EXPORTED, Value::Bool(true)));
            }
            cmd::obj(vec![
                (n::K_ADDRESS, cmd::s(&id.address)),
                (n::K_EXPORTED, Value::Bool(true)),
                (n::K_OK, Value::Bool(true)),
                (n::K_SEAT, cmd::s(id.seat)),
            ])
        }
    })
}

pub(crate) fn key_list(o: &Opts) -> Verb {
    let only = match o.get(n::O_SEAT) {
        None => None,
        Some(_) => match v6::seat_of(o)? {
            Ok(s) => Some(s),
            Err(refusal) => return Ok(refusal),
        },
    };
    if let Err(refusal) = unlock(o)? {
        return Ok(refusal);
    }
    let v = match vault_own::port().identities() {
        Ok(v) => v,
        Err(refusal) => return Ok(refusal),
    };
    Ok(cmd::obj(vec![
        (
            n::K_KEYS,
            Value::Arr(
                v.iter()
                    .filter(|i| only.is_none_or(|s| i.seat == s))
                    .map(|i| {
                        cmd::obj(vec![
                            (n::K_ADDRESS, cmd::s(&i.address)),
                            (n::K_KIND, cmd::s(i.kind)),
                            (n::K_LABEL, cmd::s(&i.label)),
                            (n::K_PATH, literals::derivation_path(n::KEY_FAMILY, i.seat).map_or(Value::Null, Value::Str)),
                            (n::K_PRIMARY, Value::Bool(i.primary)),
                            (n::K_SEAT, cmd::s(i.seat)),
                            (n::K_KEY_RETIRED, Value::Bool(i.retired)),
                            (n::K_IDENTITY, cmd::s(&i.identity)),
                        ])
                    })
                    .collect(),
            ),
        ),
        (n::K_OK, Value::Bool(true)),
    ]))
}

fn bound_of(data: &std::path::Path, id: &vault_own::Ident) -> Option<Value> {
    if id.seat != galeed::literals::SEAT_JUDGE {
        return None;
    }
    let receiving = vault_own::port().receiving(&id.address, false).ok()?;
    let root = ledger::account_root(data, &id.address);
    let dir = places::ledger_dir(data, &root)?;
    ledger::binds_now(&dir, &root, &receiving.recipient()).then(|| cmd::refused(crate::codes::Reason::KeyBound, vec![(n::K_ADDRESS, cmd::s(&id.address))]))
}


pub(crate) fn key_delete(o: &Opts) -> Verb {
    let address = cmd::address(o.req(n::O_ADDRESS)?)?;
    let data = match unlock(o)? {
        Ok(d) => d,
        Err(refusal) => return Ok(refusal),
    };
    let v = match vault_own::port().identities() {
        Ok(v) => v,
        Err(refusal) => return Ok(refusal),
    };
    let Some(id) = v.into_iter().find(|i| i.address == address) else {
        return Ok(cmd::refused(crate::codes::Reason::NoKey, vec![(n::K_ADDRESS, cmd::s(&address))]));
    };
    if id.primary {
        return Ok(cmd::refused(crate::codes::Reason::PrimaryUndeletable, vec![(n::K_ADDRESS, cmd::s(&address))]));
    }
    if let Some(refusal) = bound_of(&data, &id) {
        return Ok(refusal);
    }
    Ok(match vault_own::port().remove(&address) {
        Err(refusal) => refusal,
        Ok((gone, left)) => cmd::obj(vec![
            (n::K_ADDRESS, cmd::s(&gone.address)),
            (n::K_DELETED, Value::Bool(left)),
            (n::K_KEY_KEPT, Value::Bool(!left)),
            (n::K_LEDGER_KEPT, Value::Bool(places::ledger_dir(&data, &gone.address).is_some_and(|d| galeed_store::local::is_dir(&d)))),
            (n::K_OK, Value::Bool(true)),
            (n::K_SEAT, cmd::s(gone.seat)),
        ]),
    })
}

pub(crate) fn clear_delegation(o: &Opts) -> Verb {
    let held = match keysource::open(o, literals::SEAT_JUDGE)? {
        Ok(h) => h,
        Err(refusal) => return Ok(refusal),
    };
    let chain = cmd::chain(&o)?;
    let net = Net::from(o)?;
    let eps = net.endpoints(&[chain])?;
    Ok(clear_delegation_on(&net, &eps, chain, &held.key))
}

pub fn clear_delegation_on(net: &Net, eps: &galeed_chain::endpoints::Endpoints, chain: u64, key: &galeed::cryptox::Privkey) -> Value {
    use galeed_chain::delegation::Refusal;
    let from = key.address();
    match net.key_code(eps, chain, &from) {
        Ok(()) => cmd::obj(vec![(n::K_CLEARED, Value::Bool(false)), (n::K_OK, Value::Bool(true))]),
        Err(Refusal::Delegated { to }) => {
            let mut weakest = galeed_chain::consensus::SOURCING_AGREED;
            match net.clearing_fees(eps, chain, key, &mut weakest).and_then(|fees| net.send_call_noted(eps, chain, key, &tx::Call::ClearDelegation, Some(crate::net::Priced { fees, rest: false }), &|_| Ok(()), &mut weakest)) {
                Ok((signed, receipt)) => cmd::with(cmd::with(crate::net::receipt_face(&signed, &receipt), n::K_CLEARED, Value::Bool(true)), n::K_DELEGATED_TO, cmd::s(&hexform::encode(&to))),
                Err(refusal) => refusal,
            }
        }
        Err(r @ Refusal::HasCode) => cmd::refused_by(crate::codes::Reason::SendRefused, r.name(), vec![(n::K_ERROR, cmd::s(&r.evidence()))]),
        Err(r) => cmd::refused_by(crate::codes::Reason::Read, r.name(), vec![(n::K_ERROR, cmd::s(&r.evidence()))]),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn an_annotation_is_judged_once_for_its_note_and_its_subject() {
        use super::{annotation_judged as judged, AnnotationRefused as R};
        let id = format!("0x{}", "ab".repeat(32));
        let held = |s: &str| s == id;
        assert_eq!(judged("  ", Some(&id), held), Err(R::NoteEmpty), "an empty note, first");
        assert_eq!(judged("n", None, held), Ok(None), "no subject: a note on the ledger");
        for bad in ["", "  ", "0xAB", &format!("0x{}", "AB".repeat(32))] {
            assert_eq!(judged("n", Some(bad), |_| panic!("{bad:?} looked up")), Err(R::SubjectShape), "{bad:?}");
        }
        assert_eq!(judged("n", Some(&format!("0x{}", "cd".repeat(32))), held), Err(R::SubjectMissing), "not in this ledger");
        assert_eq!(judged("n", Some(&format!(" {id} ")), held), Ok(Some(id.clone())), "held: as given");
        assert_eq!([R::NoteEmpty, R::SubjectShape, R::SubjectMissing].map(R::code), ["ENTRY_REFUSED", "CONTENT_SHAPE", "SUBJECT_MISSING"]);
    }

    #[test]
    fn an_absent_ledger_is_refused_by_the_store_name() {
        let dir = std::env::temp_dir().join(format!("gl-entries-for-{}", std::process::id())).join("absent");
        let face = super::entries_for(&dir, &[[0x11; 32]]).expect_err("nothing to carry");
        assert_eq!(face.get(crate::names::K_OK), Some(&galeed::json::Value::Bool(false)));
        assert!(face.get(crate::names::K_DETAIL).is_some(), "the store's face rides as detail: {face:?}");
    }
}

#[cfg(test)]
mod captured_tests {
    use super::*;
    use crate::codes::Exit;

    fn row(captured: bool) -> Value {
        cmd::obj(vec![(n::K_CAPTURED, Value::Bool(captured)), (n::K_HASH, cmd::s("0x01"))])
    }

    #[test]
    fn an_anchor_sent_with_a_proof_kit_not_captured_is_refused_as_uncaptured_and_keeps_its_rows() {
        let face = cmd::obj(vec![(n::K_ANCHORS, Value::Arr(vec![row(true), row(false)])), (n::K_OK, Value::Bool(true)), (n::K_TX_HASH, cmd::s("0xab"))]);
        let v = captured_all(face);
        assert_eq!(v.get(n::K_OK), Some(&Value::Bool(false)), "{v:?}");
        assert_eq!(v.get(n::K_REASON).and_then(Value::as_str), Some("E_ANCHOR_UNCAPTURED"), "{v:?}");
        assert_eq!(cmd::exit_of(&v), Exit::Partial, "{v:?}");
        assert_eq!(v.get(n::K_DETAIL), None, "one kit: its own reason, none given here: {v:?}");
        assert_eq!((v.get(n::K_TX_HASH), v.get(n::K_ANCHORS).map(|a| matches!(a, Value::Arr(r) if r.len() == 2))), (Some(&cmd::s("0xab")), Some(true)), "{v:?}");
    }

    #[test]
    fn a_queue_sent_with_a_proof_kit_not_captured_is_refused_as_uncaptured_and_one_all_captured_is_not() {
        let anchored = cmd::obj(vec![(n::K_ANCHORS, Value::Arr(vec![row(false)])), (n::K_OK, Value::Bool(true))]);
        let v = captured_all(cmd::obj(vec![(n::K_ANCHORED, anchored), (n::K_OK, Value::Bool(true)), (n::K_QUEUE, Value::Arr(vec![cmd::s("0x01")]))]));
        assert_eq!(v.get(n::K_REASON).and_then(Value::as_str), Some("E_ANCHOR_UNCAPTURED"), "{v:?}");
        assert_eq!(cmd::exit_of(&v), Exit::Partial, "{v:?}");
        assert_eq!(v.get(n::K_QUEUE), Some(&Value::Arr(vec![cmd::s("0x01")])), "{v:?}");
        let all = captured_all(cmd::obj(vec![(n::K_ANCHORS, Value::Arr(vec![row(true)])), (n::K_OK, Value::Bool(true))]));
        assert_eq!(all.get(n::K_OK), Some(&Value::Bool(true)), "{all:?}");
    }
}

#[cfg(test)]
mod kept_tests {
    use super::*;
    use crate::codes::Exit;

    #[test]
    fn an_anchor_landed_whose_proof_kit_was_not_written_answers_the_landing_and_names_the_kit_not_kept() {
        let at = std::env::temp_dir().join(format!("galeed-kit-not-a-dir-{}", std::process::id()));
        std::fs::write(&at, b"a file where the kit folder should be").expect("a file");
        let row = kit_row(Some(&OsString::from(&at)), &[0x01; 32], &cmd::obj(vec![]));
        assert_eq!(row.get(n::K_CAPTURED), Some(&Value::Bool(false)), "{row:?}");
        assert!(row.get(n::K_ERROR).and_then(|e| e.get(n::K_REASON)).is_some(), "{row:?}");
        let v = captured_all(cmd::obj(vec![(n::K_ANCHORS, Value::Arr(vec![row])), (n::K_OK, Value::Bool(true)), (n::K_TX_HASH, cmd::s("0xab"))]));
        assert_eq!(v.get(n::K_REASON).and_then(Value::as_str), Some("E_ANCHOR_UNCAPTURED"), "{v:?}");
        assert_eq!(cmd::exit_of(&v), Exit::Partial, "{v:?}");
        assert_eq!(v.get(n::K_TX_HASH), Some(&cmd::s("0xab")), "the landing stays in the answer: {v:?}");
        let _ = std::fs::remove_file(&at);
    }

    #[test]
    fn a_key_made_whose_words_file_was_not_written_says_the_key_is_stored_and_what_was_not_written() {
        let stored = cmd::obj(vec![(n::K_ADDRESS, cmd::s("0x0a")), (n::K_OK, Value::Bool(true)), (n::K_SEAT, cmd::s("judge")), (n::K_STORED, Value::Bool(true))]);
        let v = words_kept(stored.clone(), Err(Misuse::flag(n::O_MNEMONIC_OUT, crate::out::Said::Unwritable)));
        assert_eq!(v.get(n::K_OK), Some(&Value::Bool(false)), "{v:?}");
        assert_ne!(cmd::exit_of(&v), Exit::Affirmed, "{v:?}");
        assert!(v.get(n::K_REASON).and_then(Value::as_str).is_some(), "{v:?}");
        assert_eq!((v.get(n::K_ADDRESS), v.get(n::K_STORED)), (Some(&cmd::s("0x0a")), Some(&Value::Bool(true))), "victim: told nothing was made, makes a second key: {v:?}");
        assert!(v.get(n::K_DETAIL).and_then(Value::as_str).is_some_and(|d| !d.is_empty()), "{v:?}");
        assert_eq!(words_kept(stored.clone(), Ok(())), stored);
    }
}
