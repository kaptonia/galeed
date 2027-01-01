use crate::account::Signer;
use crate::roles::Role;
use galeed::json::Value;
use galeed_cli::names as n;
use std::path::{Path, PathBuf};

pub const R_TO_NOT_HELD: &str = "to-not-held";
pub const R_CERTIFICATE_UNWRITTEN: &str = "certificate-unwritten";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NewKey {
    Held(Signer),
    Request(Vec<u8>),
    Declared(Vec<u8>),
}

impl NewKey {
    pub fn address(&self) -> Option<String> {
        match self {
            NewKey::Held(s) => Some(s.key().to_string()),
            NewKey::Request(b) | NewKey::Declared(b) => galeed::json::read_open(b).and_then(|v| v.get(n::RD_TO).and_then(Value::as_str).map(str::to_ascii_lowercase)),
        }
    }
}

pub enum Ready {
    Key(galeed::cryptox::Privkey),
    Request(galeed_cli::succession::Request),
    Elsewhere(String),
}

impl Ready {
    pub fn taker(&self) -> galeed_cli::v4::Taker<'_> {
        match self {
            Ready::Key(k) => galeed_cli::v4::Taker::Key(k),
            Ready::Request(r) => galeed_cli::v4::Taker::Request(r),
            Ready::Elsewhere(to) => galeed_cli::v4::Taker::Elsewhere(to),
        }
    }

    pub fn to(&self) -> String {
        self.taker().to()
    }
}

pub fn ready(data: &Path, new: &NewKey, chain: u64) -> Result<Ready, String> {
    match new {
        NewKey::Held(s) => crate::publish::key_for(data, s, crate::publish::Effect::KeyOwn).map(Ready::Key).map_err(|r| {
            let said = r.name();
            if said == n::R_NO_KEY {
                R_TO_NOT_HELD.to_string()
            } else {
                said
            }
        }),
        NewKey::Request(b) | NewKey::Declared(b) => {
            let book = galeed_cli::chain::book_at(chain).and_then(|(a, _)| galeed::hexform::decode(&a)).and_then(|v| <[u8; 20]>::try_from(v.as_slice()).ok()).ok_or_else(|| n::R_BOOK_ABSENT.to_string())?;
            let r = galeed_cli::succession::read_request(b, chain, &book).map_err(str::to_string)?;
            Ok(if matches!(new, NewKey::Declared(_)) { Ready::Elsewhere(r.to) } else { Ready::Request(r) })
        }
    }
}

pub fn own_key(ids: &[galeed_cli::vault_own::Ident], seat: &str, address: &str) -> bool {
    ids.iter().any(|i| i.seat == seat && i.address.eq_ignore_ascii_case(address))
}


pub fn own(new: &NewKey, seat: &str) -> Result<(), Value> {
    let NewKey::Held(s) = new else { return Ok(()) };
    let port = galeed_cli::vault_own::port();
    if s.handed().is_some() || !port.is_open() {
        return Ok(());
    }
    let ids = port.identities()?;
    if own_key(&ids, seat, s.key()) {
        Ok(())
    } else {
        Err(galeed::answer::refused(crate::tenure::R_NOT_OWN, vec![]))
    }
}

pub fn landed(face: &Value) -> bool {
    face.get(n::K_LANDED) == Some(&Value::Bool(true))
}

pub fn landing_unread(face: &Value) -> Option<String> {
    face.get(n::K_LANDED).filter(|l| l.as_obj().is_some()).map(crate::publish::says_of)
}

pub fn stands(face: &Value) -> bool {
    face.get(n::K_OK) == Some(&Value::Bool(true))
}

pub fn declared(face: &Value) -> bool {
    face.get(n::K_LANDED).is_some() && !matches!(face.get(n::K_DECLARE).and_then(|d| d.get(n::K_OK)), Some(Value::Bool(false)))
}

pub fn certificate(face: &Value, chain: u64, out: Option<&Path>) -> Result<Option<Vec<u8>>, String> {
    if !declared(face) || landed(face) {
        return Ok(None);
    }
    let text = |k: &str| face.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
    let tx = face.get(n::K_DECLARE).and_then(|d| d.get(n::K_TX_HASH)).and_then(Value::as_str).unwrap_or_default().to_string();
    let bytes = galeed_cli::succession::certificate(&text(n::K_HOLDER), &text(n::RD_TO), chain, &tx).map_err(|t| t.name().to_string())?;
    if let Some(p) = out {
        galeed_store::local::write(p, &bytes).map_err(|e| crate::lang::with_detail(R_CERTIFICATE_UNWRITTEN, e.to_string()))?;
    }
    Ok(Some(bytes))
}

pub fn certificate_on_book(line: &crate::publish::Line, chain: u64, holder: &str, to: &str, out: &Path) -> Result<(), String> {
    let (net, eps) = line.open(chain)?;
    if galeed_cli::v4::declare_ready(&net, &eps, chain, holder, to).ok().flatten().as_deref() != Some(to) {
        return Ok(());
    }
    let bytes = galeed_cli::succession::certificate(holder, to, chain, "").map_err(|t| t.name().to_string())?;
    galeed_store::local::write(out, &bytes).map_err(|e| crate::lang::with_detail(R_CERTIFICATE_UNWRITTEN, e.to_string()))
}

pub fn move_of(v: &Value) -> Option<Value> {
    let is_move = |m: &Value| m.get(n::K_LANDED).is_some();
    [Some(v), v.get("move"), v.get(n::K_SENT), v.get(n::K_GATE), v.get(n::K_GATE).and_then(|g| g.get("move"))].into_iter().flatten().find(|m| is_move(m)).cloned()
}

pub fn leave_certificate(wire: &crate::publish::Wire, holder: &str, new: &NewKey, face: Option<&Value>, out: &Path) -> Result<(), String> {
    match face.and_then(move_of) {
        Some(mv) => certificate(&mv, wire.chain_id, Some(out)).map(|_| ()),
        None => match new.address() {
            Some(to) => certificate_on_book(&crate::publish::Line::Wire(wire), wire.chain_id, holder, &to, out),
            None => Ok(()),
        },
    }
}


pub fn successor(data: &Path, key: &str) -> Option<String> {
    let key = key.to_ascii_lowercase();
    let keys = record_of(data, &crate::account::root_of(data, &key));
    let at = keys.iter().position(|k| *k == key)?;
    keys.get(at + 1).cloned()
}


pub fn in_office(data: &Path, key: &str) -> String {
    let key = key.to_ascii_lowercase();
    let keys = record_of(data, &crate::account::root_of(data, &key));
    if keys.contains(&key) { keys.last().cloned().unwrap_or(key) } else { key }
}

pub fn seat_of_record(data: &Path, key: &str) -> Option<(String, String, Role)> {
    let key = key.to_ascii_lowercase();
    let household = crate::account::root_of(data, &key);
    if household == key || in_office(data, &key) != key {
        return None;
    }
    let at = crate::key::Address::parse(&household)?;
    let reg = crate::register::read().ok().flatten()?;
    reg.rows.iter().find_map(|r| Role::ALL.into_iter().find(|s| r.address(*s) == Some(at)).map(|s| (r.id.clone(), r.label.clone(), s)))
}

pub fn left_at(id: &str, seat: Role) -> Result<(), crate::fault::Fault> {
    match crate::register::view()?.find(id) {
        Some(r) if r.last_seat != Some(seat) => go_to_record(id, seat),
        _ => Ok(()),
    }
}

pub fn go_to_record(id: &str, seat: Role) -> Result<(), crate::fault::Fault> {
    crate::register::change_listed(|reg| {
        if let Some(r) = reg.rows.iter_mut().find(|r| r.id == id) {
            r.last_seat = Some(seat);
        }
        Ok(())
    })
    .map(|_| ())
}

pub fn retired_key(data: &Path, key: &str) -> Option<Option<String>> {
    successor(data, key)?;
    let office = in_office(data, key);
    Some(held_here(&office).then_some(office))
}

pub fn held_here(key: &str) -> bool {
    crate::key::Address::parse(key).is_some_and(|a| crate::keybox::present(&crate::places::key_slot(&a)).unwrap_or(false))
}

fn advance(from: &str, to: &str) -> Result<bool, String> {
    let (Some(old), Some(new)) = (crate::key::Address::parse(from), crate::key::Address::parse(to)) else { return Ok(false) };
    let held = held_here(to);
    crate::register::change_listed(|reg| {
        let Some((id, seat, generation)) = reg.rows.iter().find_map(|r| Role::ALL.into_iter().find(|s| r.current(*s) == Some(old)).map(|s| (r.id.clone(), s, r.office(s).map_or(0, |o| o.generation)))) else { return Ok(false) };
        let this_seat = reg.rows.iter().any(|r| r.address(seat) == Some(new) || r.current(seat) == Some(new));
        let moves = held && this_seat;
        if moves {
            crate::identity::put_office(reg, &id, seat, generation + 1, new)?;
        }
        Ok(true)
    })
    .map(|o| o.unwrap_or(false))
    .map_err(|f| crate::actions::Refusal::of(&f).name())
}

pub fn house(household: &str, key: &str) -> Result<bool, String> {
    let (Some(h), Some(k)) = (crate::key::Address::parse(household), crate::key::Address::parse(key)) else { return Ok(false) };
    if h == k {
        return Ok(false);
    }
    let said = |f: crate::fault::Fault| crate::actions::Refusal::of(&f).name();
    let records = crate::desk_port::seat_records().map_err(said)?;
    let mut was_current = None;
    let made = crate::register::change_listed(|reg| {
        if reg.rows.iter().any(|r| Role::ALL.into_iter().any(|s| r.address(s) == Some(h))) {
            return Ok(None);
        }
        let Some((from, seat)) = reg.rows.iter().find_map(|r| Role::ALL.into_iter().find(|s| r.address(*s) == Some(k)).map(|s| (r.clone(), s))) else { return Ok(None) };
        let id = h.hex();
        let home = crate::home::identity_home(&id, seat)?.display().to_string();
        let at = |r: Role| if r == seat { home.clone() } else { crate::identity::UNSEATED.to_string() };
        let office = Some(crate::identity::Office { generation: 1, current: k.0, next: None, former: Vec::new() });
        let at_office = |r: Role| if r == seat { office.clone() } else { None };
        let row = crate::identity::Row {
            judge_home: at(Role::Judge),
            guild_home: at(Role::Guild),
            verifier_home: at(Role::Verifier),
            id: id.clone(),
            keys: crate::identity::Keys::One { seat, addr: h },
            reroot_of: None,
            judge_office: at_office(Role::Judge),
            guild_office: at_office(Role::Guild),
            verifier_office: at_office(Role::Verifier),
            backed_words: false,
            backed_file: false,
            backup_at: crate::identity::NO_BACKUP_AT.to_string(),
            label: from.label.clone(),
            last_seat: None,
            created: from.created.clone(),
            network: from.network.clone(),
            unread_network: from.unread_network.clone(),
        };
        was_current = Some(reg.current.clone());
        reg.rows.push(row);
        reg.current = Some((id, seat));
        Ok(Some((from.home(seat), PathBuf::from(home), seat)))
    })
    .map_err(said)?
    .flatten();
    let Some((was, home, seat)) = made else { return Ok(false) };
    let fresh = !home.exists();
    let given = (|| -> Result<(), String> {
        crate::home::lay(&home).map_err(said)?;
        if let Some(was) = &was {
            copy_home(was, &home)?;
        }
        crate::desk_port::taken_as(&h.hex(), seat.as_str()).map_err(said)?;
        if seat != Role::Judge {
            return crate::desk_port::open_unsigned(&h.hex()).map_err(said);
        }
        let laid = crate::home::Home::bare(home.clone());
        if crate::ledgerx::rooted(&laid) {
            return Ok(());
        }
        crate::restorex::mark(&laid).map_err(said)
    })();
    if let Err(why) = given {
        let id = h.hex();
        let current = was_current.flatten();
        let _ = crate::register::change_listed(|reg| {
            reg.rows.retain(|r| r.id != id);
            reg.current = current.clone();
            Ok(())
        });
        let _ = crate::desk_port::put_back_seat_records(&records);
        if fresh {
            let _ = std::fs::remove_dir_all(&home);
            if let Some(up) = home.parent() {
                let _ = std::fs::remove_dir(up);
            }
        }
        crate::account::forget();
        return Err(why);
    }
    crate::account::forget();
    Ok(true)
}

fn copy_home(from: &Path, to: &Path) -> Result<(), String> {
    use crate::local::Doc;
    let uncopied = |f: crate::fault::Fault| crate::lang::with_detail(R_HOUSE_UNCOPIED, f.tail().to_string());
    let mut files = Vec::new();
    crate::local::walk(from, "", &mut files);
    for (path, rel) in files {
        let Some(doc @ (Doc::Settings | Doc::Desk)) = crate::local::home_doc(&rel) else { continue };
        let Some(plain) = crate::local::read(&path, doc).map_err(uncopied)? else { continue };
        let at = to.join(&rel);
        let (Some(dir), Some(name)) = (at.parent(), at.file_name()) else { continue };
        galeed_store::local::create_dir_all(dir).map_err(|e| crate::lang::with_detail(R_HOUSE_UNCOPIED, e.to_string()))?;
        crate::local::put(dir, &name.to_string_lossy(), doc, &plain).map_err(uncopied)?;
    }
    Ok(())
}

pub const R_HOUSE_UNCOPIED: &str = "house-uncopied";

pub(crate) fn of_vault(key: &str) -> bool {
    let Some(a) = crate::key::Address::parse(key) else { return false };
    crate::register::read().ok().flatten().is_some_and(|reg| reg.rows.iter().any(|r| Role::ALL.into_iter().any(|s| r.address(s) == Some(a) || r.current(s) == Some(a))))
}

pub fn accede(data: &Path, who: &Signer, line: &crate::publish::Line, chain: u64, holder: &str) -> Value {
    if let Err(why) = one_record(data, who.key(), holder) {
        return galeed_cli::cmd::refused_by(galeed_cli::codes::Reason::SuccessionRefused, &why, vec![(n::RD_TO, galeed_cli::cmd::s(&who.key().to_ascii_lowercase()))]);
    }
    let key = match crate::publish::signing_key(data, who) {
        Ok(k) => k,
        Err(r) => return galeed::answer::refused(&r.name(), vec![]),
    };
    let (net, eps) = match line.open(chain) {
        Ok(x) => x,
        Err(e) => return galeed::answer::refused(&e, vec![]),
    };
    if let Err(why) = nothing_of_its_own(data, who.account(), line, chain, who.key()) {
        return galeed_cli::cmd::refused_by(galeed_cli::codes::Reason::SuccessionRefused, &why, vec![(n::RD_TO, galeed_cli::cmd::s(&who.key().to_ascii_lowercase()))]);
    }
    if let Ok(Some(cm)) = crate::company::mode_read(data, who.account()) {
        return company_accede(data, who.account(), &cm, &key, (&net, &eps), chain, holder);
    }
    let household = crate::account::root_of(data, holder);
    let mut face = galeed_cli::v4::move_record(&net, &eps, chain, holder, None, &galeed_cli::v4::Taker::Key(&key));
    if landed(&face) {
        galeed::marks::mark(galeed::marks::Feature::V3);
        let to = galeed::hexform::encode(&key.address());
        match settle_landed(data, &household, holder, &to) {
            Ok(retired) => face = galeed_cli::cmd::with(face, "retired", retired),
            Err(e) => return galeed_cli::cmd::with(face, galeed::answer::REFUSED, Value::Str(e)),
        }
        let resigned = crate::served::resign_landed(data, &household, &key, line);
        if !matches!(&resigned, Value::Arr(rows) if rows.is_empty()) {
            return galeed_cli::cmd::with(face, "resigned", resigned);
        }
    }
    face
}

pub fn settle_landed(data: &Path, household: &str, from: &str, to: &str) -> Result<Value, String> {
    let ours = of_vault(from);
    keep_moved(data, household, from, to)?;
    advance(from, to)?;
    crate::account::forget();
    Ok(if ours { Value::Bool(true) } else { Value::Null })
}


pub fn take_seat(data: &Path, keys: &[String]) -> Result<(), String> {
    let [root, .., holder, key] = keys else {
        return match keys {
            [holder, key] => take_from(data, holder, holder, key, keys),
            _ => Err(n::R_REQUEST_FORM.to_string()),
        };
    };
    take_from(data, root, holder, key, keys)
}

fn take_from(data: &Path, root: &str, holder: &str, key: &str, keys: &[String]) -> Result<(), String> {
    one_record(data, key, holder)?;
    let household = crate::account::root_of(data, root);
    settle_landed(data, &household, holder, key)?;
    galeed_store::identity::keep_record(data, &household, keys)?;
    crate::account::forget();
    Ok(())
}

pub fn request(data: &Path, who: &Signer, line: &crate::publish::Line, chain: u64, holder: &str, out: &Path) -> Result<Vec<u8>, String> {
    one_record(data, who.key(), holder)?;
    let key = crate::publish::signing_key(data, who).map_err(|r| r.name())?;
    nothing_of_its_own(data, who.account(), line, chain, who.key())?;
    let (net, eps) = line.open(chain)?;
    let bytes = galeed_cli::v4::request_signed(&net, &eps, chain, &key, holder).map_err(|f| crate::publish::says_of(&f))?;
    galeed_store::local::write(out, &bytes).map_err(|e| crate::lang::with_detail(R_CERTIFICATE_UNWRITTEN, e.to_string()))?;
    Ok(bytes)
}

pub fn keep_moved(data: &Path, household: &str, from: &str, to: &str) -> Result<(), String> {
    if galeed_store::local::seat_dir(data, household) == Some(None) {
        house(household, to)?;
    }
    let _turn = crate::kept::changing();
    let mut keys = galeed_store::identity::record_keys(data, household);
    for k in [household, from, to] {
        let k = k.to_ascii_lowercase();
        if !keys.contains(&k) {
            keys.push(k);
        }
    }
    galeed_store::identity::keep_record(data, household, &keys)?;
    crate::account::forget();
    Ok(())
}

pub fn of_record(data: &Path, household: &str, addr: &str) -> bool {
    addr.eq_ignore_ascii_case(household) || galeed_store::identity::record_keys(data, household).iter().any(|k| k.eq_ignore_ascii_case(addr))
}

pub const RAILS_ALIGNED: &str = "aligned";
pub const RAILS_WAITING: &str = "waiting";
pub const RAILS_CONFLICT: &str = "conflict";
pub const RAILS_NONE: &str = "none";

pub fn rails(entries: &[Vec<u8>], logs: &galeed_roster::Logs, key: &str) -> &'static str {
    let key = key.to_ascii_lowercase();
    let ledger_to = entries
        .iter()
        .filter_map(|b| galeed::entry::check(b).ok())
        .filter(|e| e.kind == galeed::tokens::EntryType::Succession && e.author.eq_ignore_ascii_case(&key))
        .max_by_key(|e| e.seq)
        .and_then(|e| e.body.get(n::B_TO).and_then(Value::as_str).map(str::to_ascii_lowercase));
    let book = galeed_roster::Book::of(logs);
    let current = book.current(&key);
    let book_to = (current != key).then(|| current.clone()).or_else(|| book.pending(&key).map(|d| d.to.clone()));
    match (ledger_to, book_to) {
        (None, None) => RAILS_NONE,
        (Some(l), Some(b)) if l == b => if current == l { RAILS_ALIGNED } else { RAILS_WAITING },
        (Some(_), Some(_)) => RAILS_CONFLICT,
        _ => RAILS_WAITING,
    }
}

pub fn moved_on(w: &crate::publish::Wire, key: &str) -> Option<String> {
    let (net, eps) = crate::publish::net_with_wire(w).ok()?;
    moved_on_net(&net, &eps, w.chain_id, key)
}

fn moved_on_net(net: &galeed_cli::net::Net, eps: &galeed_chain::endpoints::Endpoints, chain: u64, key: &str) -> Option<String> {
    let current = galeed_cli::v4::current_of(net, eps, chain, key).ok()?;
    (!current.eq_ignore_ascii_case(key)).then_some(current)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Office {
    Holds,
    Awaits(String),
    Retired(String),
}

pub fn office_on(w: &crate::publish::Wire, key: &str) -> Option<Office> {
    let (net, eps) = crate::publish::net_with_wire(w).ok()?;
    if let Some(to) = moved_on_net(&net, &eps, w.chain_id, key) {
        return Some(Office::Retired(to));
    }
    let pending = galeed_cli::v4::pending_of(&net, &eps, w.chain_id, key).ok()?;
    Some(pending.map_or(Office::Holds, Office::Awaits))
}

pub fn record_of(data: &Path, household: &str) -> Vec<String> {
    let mut keys = vec![household.to_ascii_lowercase()];
    for k in galeed_store::identity::record_keys(data, household) {
        if !keys.contains(&k) {
            keys.push(k);
        }
    }
    keys
}

pub fn sender_of(data: &Path, household: &str, tx: &str) -> Option<String> {
    record_of(data, household).into_iter().find(|k| galeed_cli::net::in_flight_at(data, k).iter().any(|(_, h)| h.eq_ignore_ascii_case(tx.trim())))
}

pub fn last_kept(data: &Path, household: &str) -> String {
    galeed_store::identity::record_keys(data, household).last().cloned().unwrap_or_else(|| household.to_ascii_lowercase())
}

pub fn own_current(data: &Path, household: &str, w: Option<&crate::publish::Wire>) -> galeed_papers::current::Current {
    let Some(w) = w else { return galeed_papers::current::Current::Unresolved };
    match crate::publish::net_with_wire(w) {
        Ok((net, eps)) => own_current_on(data, household, &net, &eps, w.chain_id),
        Err(_) => galeed_papers::current::Current::Unresolved,
    }
}


pub use galeed_cli::v4::Standing;

pub fn stands_in(w: &crate::publish::Wire, key: &str) -> Result<Standing, String> {
    let (net, eps) = crate::publish::net_with_wire(w)?;
    galeed_cli::v4::stands_in(&net, &eps, w.chain_id, key).map_err(|v| String::from_utf8_lossy(&galeed::json::canonical(&v).unwrap_or_default()).into_owned())
}

pub fn own_current_here(data: &Path, household: &str) -> galeed_papers::current::Current {
    own_current(data, household, crate::served::wire_of(data, household).ok().as_ref())
}

pub fn own_current_on(data: &Path, household: &str, net: &galeed_cli::net::Net, eps: &galeed_chain::endpoints::Endpoints, chain: u64) -> galeed_papers::current::Current {
    let last = last_kept(data, household);
    match galeed_cli::v4::current_of(net, eps, chain, &last) {
        Ok(current) => galeed_papers::current::Current::Key(current.to_ascii_lowercase()),
        Err(_) => galeed_papers::current::Current::Unresolved,
    }
}

fn company_accede(data: &Path, account: &str, cm: &crate::company::Setting, key: &galeed::cryptox::Privkey, (net, eps): (&galeed_cli::net::Net, &galeed_chain::endpoints::Endpoints), chain: u64, holder: &str) -> Value {
    if let Err(refusal) = galeed_cli::v4::accede_ready(net, eps, chain, holder, &cm.company) {
        return refusal;
    }
    let book = match galeed_cli::v4::book_for_send(net, eps, chain) {
        Ok(b) => b,
        Err(refusal) => return refusal,
    };
    let Some(holder_b) = galeed::hexform::decode(&holder.to_ascii_lowercase()).and_then(|b| <[u8; 20]>::try_from(b.as_slice()).ok()) else {
        return galeed::answer::refused(n::R_REQUEST_FORM, vec![]);
    };
    let c = galeed_cli::v4::Collect::new(Some(key));
    if let Err(m) = galeed_cli::v4::route_with(&galeed_cli::v4::Signer::Company(&c), net, eps, chain, &cm.company, galeed_anchor::tx::Call::Accede { book, holder: holder_b }) {
        return galeed::answer::refused(&m.text(), vec![]);
    }
    match galeed_cli::v4::company::gathered(&c.take()) {
        Ok(call) => crate::company::export(data, account, cm, Some(key), net, eps, chain, galeed_cli::v4::company::part_accede(call, holder, &cm.company), crate::company::Ask::Export, crate::deskcore::now()),
        Err(refusal) => refusal,
    }
}

pub fn read_paper(path: &str) -> Result<Vec<u8>, String> {
    galeed_store::local::read(Path::new(path)).map_err(|e| crate::lang::with_detail(n::R_REQUEST_FORM, e.to_string()))
}

pub fn certificate_at(dir: &Path, to: &str) -> PathBuf {
    dir.join(format!("declaration-{}.json", to.trim().to_ascii_lowercase()))
}

pub fn write_certificate(dir: &Path, holder: &str, to: &str, chain: u64) -> Result<std::path::PathBuf, String> {
    let at = certificate_at(dir, to);
    let bytes = galeed_cli::succession::certificate(holder, to, chain, "").map_err(|t| t.name().to_string())?;
    galeed_store::local::write(&at, &bytes).map_err(|e| crate::lang::with_detail(R_CERTIFICATE_UNWRITTEN, e.to_string()))?;
    Ok(at)
}

pub fn kept_book(data: &Path, household: &str, chain: u64) -> Option<std::path::PathBuf> {
    galeed_cli::v4::kept_book_path(data, household, chain)
}

pub fn successions_kept(data: &Path, household: &str, line: &crate::publish::Line, chain: u64, registry: &str, judges: &[crate::roster::Judge]) -> Result<galeed_roster::Logs, String> {
    let Some(kept) = kept_book(data, household, chain) else { return crate::tenure::successions_on(line, chain, registry, judges) };
    let (net, eps) = line.open(chain)?;
    let who: Vec<String> = judges.iter().map(|j| crate::amanah::canon_addr(&j.addr)).collect();
    let got = galeed_cli::v4::identity_logs_kept(&net, &eps, chain, &crate::amanah::canon_addr(registry), 0, &who, &kept).map(|(l, _)| l).map_err(|face| crate::roster::reason_of(&face));
    galeed::marks::mark(galeed::marks::Feature::G6);
    got
}

pub const SWEPT: &str = "swept.json";

fn swept_at(data: &Path, household: &str) -> Option<PathBuf> {
    galeed_store::places::seat_file(data, &household.to_ascii_lowercase(), SWEPT)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Settled {
    Sent { value: u128, to: String, tx: String },
    Short { held: u128, cost: u128 },
    Left { held: Option<u128> },
}

type KeptKey = (u64, String, String);

#[derive(Clone, Debug, PartialEq, Eq)]
struct Kept {
    of: KeptKey,
    settled: Settled,
    rest: u128,
    landed: bool,
}

const K_REST: &str = "rest";

fn settled_of(v: &Value) -> Option<Settled> {
    let int = |k: &str| v.get(k).and_then(Value::as_str).and_then(|s| s.parse::<u128>().ok());
    let text = |k: &str| v.get(k).and_then(Value::as_str).map(str::to_string);
    match v.get(n::K_SETTLED)?.as_str()? {
        x if x == n::K_SENT => Some(Settled::Sent { value: int(n::K_VALUE)?, to: text(n::K_PAYOUT)?, tx: text(n::K_TX_HASH)? }),
        x if x == n::K_SHORT => Some(Settled::Short { held: int(n::K_HAVE)?, cost: int(n::K_NEED)? }),
        x if x == SETTLED_LEFT => Some(Settled::Left { held: int(n::K_HAVE) }),
        _ => None,
    }
}

pub const SETTLED_LEFT: &str = "left";

fn read_swept(data: &Path, household: &str) -> Vec<Kept> {
    let Some(p) = swept_at(data, household) else { return Vec::new() };
    let Some(Value::Arr(rows)) = galeed_store::local::read(&p).ok().and_then(|b| galeed::json::read_open(&b)) else { return Vec::new() };
    rows.iter()
        .filter_map(|r| {
            let settled = settled_of(r)?;
            let told = r.get(K_REST).and_then(Value::as_str).and_then(|x| x.parse().ok());
            let rest = told.unwrap_or(if let Settled::Left { held: Some(h) } = &settled { *h } else { 0 });
            Some(Kept { of: (r.get(n::RD_CHAIN_ID)?.as_int()?, r.get(n::RD_FROM)?.as_str()?.to_string(), r.get(n::RD_TO)?.as_str()?.to_string()), settled, rest, landed: r.get(n::K_LANDED) != Some(&Value::Bool(false)) })
        })
        .collect()
}

fn kept_key(chain: u64, from: &str, to: &str) -> KeptKey {
    (chain, from.to_ascii_lowercase(), to.to_ascii_lowercase())
}

fn keep_settled(data: &Path, household: &str, new: Kept) -> Result<(), String> {
    let _turn = crate::kept::changing();
    let mut rows = read_swept(data, household);
    match rows.iter_mut().find(|r| r.of == new.of) {
        Some(_) if matches!(new.settled, Settled::Short { .. }) => return Ok(()),
        Some(r) => *r = new,
        None => rows.push(new),
    }
    let st = |x: &str| Value::Str(x.to_string());
    let v = Value::Arr(
        rows.into_iter()
            .map(|Kept { of: (c, f, t), settled, rest, landed }| {
                let Value::Obj(mut o) = settled_face(&settled) else { unreachable!("a settlement's face is an object") };
                o.extend([(n::RD_CHAIN_ID.to_string(), Value::Int(c)), (n::RD_FROM.to_string(), st(&f)), (n::RD_TO.to_string(), st(&t)), (K_REST.to_string(), st(&rest.to_string()))]);
                if !landed {
                    o.push((n::K_LANDED.to_string(), Value::Bool(false)));
                }
                o.sort_by(|a, b| a.0.cmp(&b.0));
                Value::Obj(o)
            })
            .collect(),
    );
    let p = swept_at(data, household).ok_or_else(|| R_SWEEP_UNKEPT.to_string())?;
    galeed_store::local::write(&p, &galeed::json::canon_bytes(&v)).map_err(|e| crate::lang::with_detail(R_SWEEP_UNKEPT, e.to_string()))
}

fn kept(data: &Path, household: &str, chain: u64, from: &str, to: &str) -> Option<Kept> {
    let key = kept_key(chain, from, to);
    read_swept(data, household).into_iter().find(|r| r.of == key)
}

pub fn settled_face(s: &Settled) -> Value {
    let st = |x: &str| Value::Str(x.to_string());
    let mut o = match s {
        Settled::Sent { value, to, tx } => vec![(n::K_SETTLED, st(n::K_SENT)), (n::K_VALUE, st(&value.to_string())), (n::K_PAYOUT, st(to)), (n::K_TX_HASH, st(tx))],
        Settled::Short { held, cost } => vec![(n::K_SETTLED, st(n::K_SHORT)), (n::K_HAVE, st(&held.to_string())), (n::K_NEED, st(&cost.to_string()))],
        Settled::Left { held } => std::iter::once((n::K_SETTLED, st(SETTLED_LEFT))).chain(held.map(|h| (n::K_HAVE, st(&h.to_string())))).collect(),
    };
    o.sort_by(|a, b| a.0.cmp(b.0));
    Value::Obj(o.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}

pub fn settled_on(s: &Settled, chain: u64) -> Value {
    match settled_face(s) {
        Value::Obj(mut o) => {
            o.push((n::RD_CHAIN_ID.to_string(), Value::Int(chain)));
            Value::Obj(o)
        }
        v => v,
    }
}

pub fn settled_said(doc: &[u8]) -> String {
    use crate::lang::{fill1, fill2, t, Key};
    let face = galeed::json::read_open(doc);
    let chain = face.as_ref().and_then(|f| f.get(n::RD_CHAIN_ID)).and_then(Value::as_int);
    let eth = |wei: u128| crate::own::gas_said(chain, &galeed_cli::units::figure(&wei.to_string(), Some(18), galeed_cli::units::Form::Full, &crate::money::words()));
    match face.as_ref().and_then(settled_of) {
        Some(Settled::Sent { value, .. }) => fill1(Key::SweepSent, &eth(value)),
        Some(Settled::Short { held, cost }) => fill2(Key::SweepShort, &eth(held), &eth(cost)),
        Some(Settled::Left { .. }) => t(Key::SweepLeft).to_string(),
        None => String::new(),
    }
}

pub const R_SWEEP_UNKEPT: &str = "sweep-unkept";
pub const K_SWEPT: &str = n::K_SWEPT;

pub fn swept_said(r: Result<Settled, String>) -> Value {
    match r {
        Ok(s) => settled_face(&s),
        Err(why) => galeed::answer::refused(&why, vec![]),
    }
}
pub const R_SWEEP_NOT_MOVED: &str = "sweep-not-moved";
pub const R_SWEEP_UNSETTLED: &str = "sweep-unsettled";
pub const R_SWEEP_IN_FLIGHT: &str = "sweep-in-flight";

fn address20(a: &str) -> Option<[u8; 20]> {
    galeed::hexform::decode(&a.trim().to_ascii_lowercase()).and_then(|b| <[u8; 20]>::try_from(b.as_slice()).ok())
}

pub fn sweep_on_move(data: &Path, household: &str, line: &crate::publish::Line, chain: u64, key: &galeed::cryptox::Privkey, to: &str) -> Result<Settled, String> {
    match kept(data, household, chain, &galeed::hexform::encode(&key.address()), to).filter(|k| k.landed) {
        Some(k) => Ok(k.settled),
        None => sweep(data, household, line, chain, key, to, to),
    }
}

pub fn sweep(data: &Path, household: &str, line: &crate::publish::Line, chain: u64, key: &galeed::cryptox::Privkey, to: &str, pay_to: &str) -> Result<Settled, String> {
    use galeed_cli::succession::Sweep;
    let from = galeed::hexform::encode(&key.address());
    let mut before = kept(data, household, chain, &from, to);
    let pay = address20(pay_to).ok_or_else(|| n::R_REQUEST_FORM.to_string())?;
    let (net, eps) = line.open(chain)?;
    let mut weakest = galeed_chain::consensus::SOURCING_AGREED;
    let says = |f: Value| crate::publish::says_of(&f);
    let read = |weakest: &mut &'static str| galeed_cli::succession::sweep_reading(&net, &eps, chain, &key.address(), &pay, weakest).map_err(says);
    let mut included = false;
    if let Some(Kept { settled: Settled::Sent { tx, .. }, landed: false, .. }) = &before {
        let sent = galeed_cli::net::sent_together(data, chain, &from, tx);
        if let [_, .., last] = sent.as_slice() {
            net.check_stuck(&eps, chain, &from, last);
        }
        included = match out_of(&net, &eps, chain, &sent)? {
            Out::Landed => true,
            Out::Nowhere => false,
            Out::Waits(tx) => match read(&mut weakest)? {
                Sweep::Send { fees, .. } if net.rest_stranded(&eps, chain, &key.address(), &tx, fees.data) => false,
                _ => return Err(crate::lang::with_detail(R_SWEEP_IN_FLIGHT, tx)),
            },
        };
        before = kept(data, household, chain, &from, to);
    }
    let cleared = galeed_cli::v1::clear_delegation_on(&net, &eps, chain, key);
    if cleared.get(n::K_OK) != Some(&Value::Bool(true)) {
        return Err(crate::lang::with_detail(&says(cleared), from.clone()));
    }
    let row = |settled: &Settled, rest: u128, landed: bool| Kept { of: kept_key(chain, &from, to), settled: settled.clone(), rest, landed };
    let reading = read(&mut weakest)?;
    if let Some(k) = before.filter(|k| matches!(k.settled, Settled::Sent { .. })) {
        if reading.held() <= k.rest || ((k.landed || included) && matches!(reading, Sweep::Short { .. })) {
            if !k.landed {
                keep_settled(data, household, row(&k.settled, k.rest, true))?;
            }
            return Ok(k.settled);
        }
    }
    let (settled, rest) = match reading {
        Sweep::Short { held, cost } => (Settled::Short { held, cost }, 0),
        Sweep::Unsettled { .. } => return Err(R_SWEEP_UNSETTLED.to_string()),
        Sweep::Send { value, fees, .. } => {
            let out = |r: &galeed_cli::net::Rested| Settled::Sent { value: r.value, to: galeed::hexform::encode(&pay), tx: r.tx.clone() };
            let mut handed = |r: &galeed_cli::net::Rested| drop(keep_settled(data, household, row(&out(r), r.kept_back, false)));
            let sent = galeed_cli::succession::sweep_send(&net, &eps, chain, key, &pay, value, fees, &mut weakest, &mut handed).map_err(says)?;
            (out(&sent), sent.kept_back)
        }
    };
    keep_settled(data, household, row(&settled, rest, true))?;
    Ok(settled)
}

pub fn follow(l: &galeed_cli::net::Landing<'_>) {
    let (Some(rest), Some((data, account))) = (l.rest, galeed_cli::net::acting_now()) else { return };
    let of_send = |r: &Kept| r.of.0 == l.chain && r.of.1.eq_ignore_ascii_case(l.sender) && matches!(&r.settled, Settled::Sent { tx, .. } if l.hashes.iter().any(|h| h.eq_ignore_ascii_case(tx)));
    let household = crate::account::root_of(&data, &account);
    for r in read_swept(&data, &household).into_iter().filter(of_send) {
        let Settled::Sent { to, .. } = r.settled else { continue };
        let settled = Settled::Sent { value: rest.value, to, tx: l.landed.to_ascii_lowercase() };
        let _ = keep_settled(&data, &household, Kept { settled, rest: rest.kept_back, landed: true, ..r });
    }
}

enum Out {
    Landed,
    Waits(String),
    Nowhere,
}

fn out_of(net: &galeed_cli::net::Net, eps: &galeed_chain::endpoints::Endpoints, chain: u64, sent: &[String]) -> Result<Out, String> {
    use galeed_chain::{send::Confirm, settle::{confirm, tx_seen, Seen}};
    if let (Confirm::Included { .. }, _) = confirm(&net.wire, eps, chain, sent, std::time::Duration::ZERO, &[], None) {
        return Ok(Out::Landed);
    }
    let seen: Vec<(&String, Seen)> = sent.iter().rev().map(|tx| (tx, tx_seen(&net.wire, eps, chain, tx))).collect();
    if let Some((tx, _)) = seen.iter().find(|(_, s)| *s == Seen::Held) {
        return Ok(Out::Waits((*tx).clone()));
    }
    if seen.iter().any(|(_, s)| *s == Seen::Unread) { Err(crate::publish::CHAIN_UNREAD.to_string()) } else { Ok(Out::Nowhere) }
}

pub fn sweep_leave(data: &Path, household: &str, line: &crate::publish::Line, chain: u64, from: &str, to: &str) -> Result<Settled, String> {
    let (net, eps) = line.open(chain)?;
    let held = galeed_chain::settle::balance_first(&net.wire, &eps, chain, from).map_err(|_| crate::publish::CHAIN_UNREAD.to_string())?;
    let settled = Settled::Left { held: Some(held) };
    keep_settled(data, household, Kept { of: kept_key(chain, from, to), settled: settled.clone(), rest: held, landed: true })?;
    Ok(settled)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ended {
    Stopped(crate::actions::Refusal),
    Moved,
}

pub fn ended(done: &crate::work::Done) -> Ended {
    use crate::work::{DeskWhat, Done, Outcome, SignedKind};
    let stopped = |why: &str| Ended::Stopped(crate::actions::Refusal::named(why.to_string()));
    match done {
        Done::Refused(r) => Ended::Stopped(r.clone()),
        Done::Broke(why) => stopped(why),
        Done::Ok(Outcome::Signed { what, step, doc, hash, .. }) => {
            let face = match what {
                SignedKind::RotateKey => galeed::json::read_open(doc),
                SignedKind::Succeed if step.ok => crate::roster::sent_of_line(hash).map(|x| x.face),
                _ => galeed::json::read_open(hash.as_bytes()),
            }
            .unwrap_or(Value::Null);
            if landed(&face) || crate::deskcore::company::asks_time(&face) {
                return Ended::Moved;
            }
            if let Some(says) = landing_unread(&face) {
                return stopped(&says);
            }
            if step.ok { Ended::Moved } else { stopped(&step.says) }
        }
        Done::Ok(Outcome::Desk(d)) => {
            let face = d.gate.clone().unwrap_or(Value::Null);
            if d.what != DeskWhat::Migrate || d.ok || landed(&face) || face.get("move").is_some_and(landed) { Ended::Moved } else { stopped(&d.says) }
        }
        Done::Ok(Outcome::Read(_)) => Ended::Moved,
    }
}

pub const R_NOT_BOUND: &str = "rotate.not-bound";
pub const R_STATUS_NOT_CARRIED: &str = "rotate.status-not-carried";
pub const R_LIST_NOT_REPUBLISHED: &str = "rotate.list-not-republished";
pub const R_GUILD_NOT_REPUBLISHED: &str = "rotate.guild-not-republished";

pub fn left_undone(face: &Value) -> Vec<crate::actions::Refusal> {
    let undone = |v: &Value| v.get(n::K_OK) == Some(&Value::Bool(false));
    let mut out: Vec<String> = Vec::new();
    let mut say = |name: &str, v: Option<&Value>| {
        if let Some(v) = v.filter(|v| undone(v)) {
            out.push(crate::lang::with_detail(name, v.get("says").and_then(Value::as_str).map_or_else(|| crate::publish::says_of(v), str::to_string)));
        }
    };
    if let Some(after) = face.get(crate::publish::K_AFTER) {
        let guild = after.get(crate::tenure::K_REPUBLISH).is_some();
        say(if guild { R_GUILD_NOT_REPUBLISHED } else { crate::publish::R_DOC_NOT_REPUBLISHED }, after.get(crate::publish::K_REPUBLISHED));
        say(R_NOT_BOUND, after.get("bound"));
        say(R_STATUS_NOT_CARRIED, after.get(n::K_STATUS));
        if let Some(why) = after.get("retired").filter(|v| undone(v)) {
            out.push(crate::publish::says_of(why));
        }
        if let Some(why) = after.get(n::K_STATUS).and_then(Value::as_str).filter(|w| *w != crate::publish::R_NEW_KEY_ELSEWHERE) {
            out.push(crate::lang::with_detail(R_STATUS_NOT_CARRIED, why));
        }
    } else {
        say(R_LIST_NOT_REPUBLISHED, face.get("again"));
    }
    if let Some(why) = [Some(face), face.get("move")].into_iter().flatten().find_map(|f| f.get(galeed::answer::REFUSED)).and_then(Value::as_str) {
        out.push(why.to_string());
    }
    if let Some(Value::Arr(rows)) = [Some(face), face.get("move")].into_iter().flatten().find_map(|f| f.get(K_CHAINS)) {
        out.extend(rows.iter().filter_map(|r| r.get("why").and_then(Value::as_str)).filter(|why| why.split(crate::lang::DETAIL_JOIN).next() == Some(n::R_FUNDS)).map(str::to_string));
    }
    out.into_iter().map(crate::actions::Refusal::named).collect()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Former {
    pub household: String,
    pub from: String,
    pub to: String,
    pub pay_to: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Due {
    pub of: Former,
    pub chain: u64,
    pub held: Result<u128, String>,
}

pub fn formers(data: &Path) -> Vec<Former> {
    let Some(reg) = crate::register::read().ok().flatten() else { return Vec::new() };
    let mut out: Vec<Former> = Vec::new();
    for r in &reg.rows {
        for s in Role::ALL {
            let Some(o) = r.office(s) else { continue };
            let keys = std::iter::once(r.address(s).map(|a| a.0)).flatten().chain(o.former.iter().copied()).chain(std::iter::once(o.current));
            for k in keys {
                let from = crate::key::Address(k).hex();
                if !held_here(&from) || out.iter().any(|d| d.from == from) {
                    continue;
                }
                let Some(to) = successor(data, &from) else { continue };
                out.push(Former { pay_to: in_office(data, &from), household: crate::account::root_of(data, &from), from, to });
            }
        }
    }
    out
}

fn worth_moving(w: &crate::publish::Wire, from: &[u8; 20], to: &[u8; 20]) -> Result<bool, String> {
    let (net, eps) = crate::publish::net_with_wire(w).map_err(|_| crate::publish::CHAIN_UNREAD.to_string())?;
    let mut weakest = galeed_chain::consensus::SOURCING_AGREED;
    match galeed_cli::succession::sweep_reading(&net, &eps, w.chain_id, from, to, &mut weakest) {
        Ok(reading) => Ok(!matches!(reading, galeed_cli::succession::Sweep::Short { .. })),
        Err(face) => match crate::roster::estimate_refused(&face) {
            crate::roster::ESTIMATE_REVERT => Ok(true),
            why => Err(why.to_string()),
        },
    }
}

pub fn due_on(data: &Path, w: &crate::publish::Wire, of: &Former) -> Option<Due> {
    let row = |held| Some(Due { of: of.clone(), chain: w.chain_id, held });
    let held = match crate::publish::gas_of(w, &of.from) {
        Ok(x) => x,
        Err(why) => return row(Err(why.to_string())),
    };
    if held <= kept(data, &of.household, w.chain_id, &of.from, &of.to).map_or(0, |k| k.rest) {
        return None;
    }
    match worth_moving(w, &address20(&of.from)?, &address20(&of.pay_to)?) {
        Ok(true) => row(Ok(held)),
        Ok(false) => None,
        Err(why) => row(Err(why)),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SweepFigures {
    Goes { value: u128, fee: u128 },
    Short { held: u128, fee: u128 },
}

pub fn sweep_figures(w: &crate::publish::Wire, from: &str, pay_to: &str) -> Result<SweepFigures, String> {
    use galeed_cli::succession::Sweep;
    let (Some(f), Some(to)) = (address20(from), address20(pay_to)) else { return Err(n::R_REQUEST_FORM.to_string()) };
    let (net, eps) = crate::publish::net_with_wire(w).map_err(|_| crate::publish::CHAIN_UNREAD.to_string())?;
    let mut weakest = galeed_chain::consensus::SOURCING_AGREED;
    match galeed_cli::succession::sweep_reading(&net, &eps, w.chain_id, &f, &to, &mut weakest).map_err(|f| crate::publish::says_of(&f))? {
        Sweep::Send { held, value, .. } => Ok(SweepFigures::Goes { value, fee: held - value }),
        Sweep::Short { held, cost } => Ok(SweepFigures::Short { held, fee: cost }),
        Sweep::Unsettled { .. } => Err(R_SWEEP_UNSETTLED.to_string()),
    }
}

pub fn former_of(data: &Path, w: &crate::publish::Wire, key: &str) -> Result<Former, String> {
    let key = key.to_ascii_lowercase();
    let household = crate::account::root_of(data, &key);
    if let Some(to) = successor(data, &key) {
        return Ok(Former { pay_to: in_office(data, &key), household, from: key, to });
    }
    let on_chain = crate::publish::net_with_wire(w)
        .map_err(|_| crate::publish::CHAIN_UNREAD.to_string())
        .and_then(|(net, eps)| galeed_cli::v4::current_of(&net, &eps, w.chain_id, &key).map_err(|f| crate::publish::says_of(&f)));
    if let Some(to) = on_chain.as_ref().ok().map(|to| to.to_ascii_lowercase()).filter(|to| *to != key) {
        return Ok(Former { pay_to: to.clone(), household, from: key, to });
    }
    let mut mine: Vec<Former> = formers(data).into_iter().filter(|x| x.household.eq_ignore_ascii_case(&household)).collect();
    if mine.len() > 1 {
        if let Some(d) = mine.iter().rev().find(|x| matches!(due_on(data, w, x), Some(Due { held: Ok(_), .. }))) {
            return Ok(d.clone());
        }
        if let Some(d) = mine.iter().rev().find(|x| kept(data, &household, w.chain_id, &x.from, &x.to).is_some_and(|k| matches!(k.settled, Settled::Sent { .. }))) {
            return Ok(d.clone());
        }
    }
    match (mine.pop(), on_chain) {
        (Some(d), _) => Ok(d),
        (None, Err(why)) => Err(why),
        (None, Ok(_)) => Err(R_SWEEP_NOT_MOVED.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_move_declared_on_the_book_is_declared_whatever_its_accession_did() {
        let face = |declare: Value, accede: Value| Value::Obj(vec![(n::K_ACCEDE.to_string(), accede), (n::K_DECLARE.to_string(), declare), (n::K_LANDED.to_string(), Value::Bool(false)), (n::K_OK.to_string(), Value::Bool(false))]);
        let said = |ok: bool| Value::Obj(vec![(n::K_OK.to_string(), Value::Bool(ok))]);
        assert!(declared(&face(said(true), said(false))), "declared, the accession failed");
        assert!(declared(&face(Value::Null, said(false))), "already pending for this key");
        assert!(!declared(&face(said(false), Value::Null)), "the declaration failed");
        assert!(!declared(&Value::Obj(vec![(n::K_OK.to_string(), Value::Bool(false))])), "refused before anything was sent");
    }

    #[test]
    fn the_two_rails_read_aligned_waiting_conflict_and_none() {
        let (x, y) = ("0x2222222222222222222222222222222222222222", "0x3333333333333333333333333333333333333333");
        let (key, succession) = crate::retire::signed_succession(0x31, x);
        let entries = vec![succession];
        let moved_to = |to: &str, accede: bool| {
            let mut l = galeed_roster::Logs::default();
            l.declarations.push(galeed_roster::Declaration { emitter: key.clone(), block_number: 5, log_index: 0, to: to.to_string() });
            if accede {
                l.accessions.push(galeed_roster::Accession { emitter: to.to_string(), block_number: 6, log_index: 0, holder: key.clone(), root: key.clone() });
            }
            l
        };
        assert_eq!(rails(&entries, &moved_to(x, true), &key), RAILS_ALIGNED, "both rails name x");
        assert_eq!(rails(&entries, &moved_to(x, false), &key), RAILS_WAITING, "the book has x pending only");
        assert_eq!(rails(&entries, &galeed_roster::Logs::default(), &key), RAILS_WAITING, "the ledger moved, the book not");
        assert_eq!(rails(&entries, &moved_to(y, true), &key), RAILS_CONFLICT, "the ledger names x, the book y");
        assert_eq!(rails(&[], &galeed_roster::Logs::default(), &key), RAILS_NONE, "neither rail moved");
        assert_eq!(rails(&[], &moved_to(y, true), &key), RAILS_WAITING, "the book moved, the ledger not");
    }
}

pub fn book_roots<const N: usize>(name: &str, keys: [crate::key::Address; N]) -> [Option<crate::key::Address>; N] {
    let Some(d) = crate::deploy::named(name) else { return [None; N] };
    let Some((book, _)) = galeed_cli::chain::book_at(d.chain_id) else { return [None; N] };
    let Ok((net, eps)) = crate::publish::net_with_wire(&crate::endpoints::Wire::of_nodes(d.chain_id, d.nodes)) else { return [None; N] };
    keys.map(|k| {
        let views = galeed_cli::v4::book_views(&net, &eps, d.chain_id, &book, &k.hex()).ok()?;
        crate::key::Address::parse(&views.root).filter(|r| *r != k)
    })
}

pub fn office_trouble(shell: &crate::shell::Shell) -> Option<crate::fault::Fault> {
    let reg = shell.identities.as_ref()?;
    let (row, seat) = crate::identity::now_row(reg)?;
    let current = row.current(seat)?;
    successor(&crate::actions::data_dir(), &current.hex()).map(|_| crate::fault::Fault::unknown(galeed_cli::names::R_KEY_RETIRED))
}

pub fn one_record(data: &Path, key: &str, holder: &str) -> Result<(), String> {
    let key = key.to_ascii_lowercase();
    let household = crate::account::root_of(data, holder);
    let served = record_of(data, &household).contains(&key) && !key.eq_ignore_ascii_case(holder);
    let of_own = galeed_cli::succession::opened_here(Some(data), &key) || galeed_store::identity::record_keys(data, &key).len() > 1;
    match galeed_cli::succession::to_refusal(&key, if served { std::slice::from_ref(&key) } else { &[] }, of_own) {
        Some(r) => Err(r.name().to_string()),
        None => Ok(()),
    }
}

fn published_there(net: &galeed_cli::net::Net, eps: &galeed_chain::endpoints::Endpoints, chain: u64, registry: &str, new: &str) -> Result<bool, String> {
    let registry = registry.trim().to_ascii_lowercase();
    if !galeed::hexform::is_hex20(&registry) || galeed_chain::nodes::undeployed(chain, &registry) {
        return Ok(false);
    }
    let new = new.to_ascii_lowercase();
    let (logs, _) = galeed_cli::v4::identity_logs(net, eps, chain, &registry, eps.start(chain), std::slice::from_ref(&new)).map_err(|f| crate::publish::says_of(&f))?;
    Ok(galeed_cli::v4::payout::publishes_payouts(&logs, &new))
}


fn published_said(chain: u64) -> String {
    crate::lang::with_detail(n::R_KEY_PUBLISHED, format!("{}={chain}", n::K_CHAIN))
}

pub fn nothing_of_its_own(data: &Path, account: &str, line: &crate::publish::Line, chain: u64, new: &str) -> Result<(), String> {
    let registry = match line {
        crate::publish::Line::Wire(w) if !w.registry.trim().is_empty() => w.registry.clone(),
        _ => crate::endpoints::registry_read(data, account)?.map(|(_, a)| a).unwrap_or_default(),
    };
    let (net, eps) = line.open(chain)?;
    if published_there(&net, &eps, chain, &registry, new)? {
        return Err(published_said(chain));
    }
    for c in crate::endpoints::home_chains(data, account).unwrap_or_default().into_iter().filter(|c| *c != chain) {
        let there = book_line(data, account, c).and_then(|(net, eps, w)| published_there(&net, &eps, c, &w.registry, new));
        if there == Ok(true) {
            return Err(published_said(c));
        }
    }
    Ok(())
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Earlier {
    pub key: String,
    pub entered: bool,
    pub holds: Vec<(String, String)>,
    pub unread: Vec<(What, String)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum What {
    Record,
    Balance(String),
}

impl Earlier {
    pub fn kept(&self) -> bool {
        self.entered || !self.holds.is_empty()
    }

    pub fn unread_record(&self) -> bool {
        self.unread.iter().any(|(what, _)| *what == What::Record)
    }
}

pub const NATIVE: &str = "";

pub fn earlier_there(data: &Path, account: &str, me: &str, w: &crate::publish::Wire) -> Vec<Earlier> {
    let keys: Vec<String> = record_of(data, &crate::account::root_of(data, account)).into_iter().filter(|k| !k.eq_ignore_ascii_case(me)).collect();
    if keys.is_empty() {
        return Vec::new();
    }
    let chain = w.chain_id;
    let opened = crate::publish::net_with_wire(w);
    let tokens = crate::tokens::coins_in(galeed_store::global::read(data).ok().as_ref(), chain);
    let line = || opened.as_ref().map_err(String::clone);
    let record = |key: &str| -> Result<bool, String> {
        let (net, eps) = line()?;
        let said = |f: Value| crate::publish::says_of(&f);
        let Some((book, _)) = galeed_cli::chain::book_at(chain) else { return Ok(false) };
        if !galeed_cli::v4::book_present(net, eps, chain, &book).map_err(said)? {
            return Ok(false);
        }
        let v = galeed_cli::v4::book_views(net, eps, chain, &book, key).map_err(said)?;
        Ok(v.entered || !v.current.eq_ignore_ascii_case(key) || v.pending.is_some())
    };
    let native = |key: &str| -> Result<String, String> {
        let (net, eps) = line()?;
        galeed_chain::settle::balance_first(&net.wire, eps, chain, key).map(|x| x.to_string()).map_err(|_| crate::publish::CHAIN_UNREAD.to_string())
    };
    let coin = |key: &str, token: &[u8; 20]| -> Result<String, String> {
        let (net, eps) = line()?;
        let who = address20(key).ok_or_else(|| n::R_REQUEST_FORM.to_string())?;
        galeed_venue::split::balance_of(&net.wire, eps, chain, token, &who).map(|h| h.value.to_string()).map_err(|e| crate::publish::read_failure(&e))
    };
    let one = |key: &String| {
        let balances = std::iter::once((NATIVE.to_string(), native(key))).chain(tokens.iter().filter_map(|t| address20(&t.address)).map(|t| (galeed::hexform::encode(&t), coin(key, &t))));
        gathered(key, record(key), balances)
    };
    keys.iter().map(one).filter(|e| e.kept() || !e.unread.is_empty()).collect()
}

fn gathered(key: &str, record: Result<bool, String>, balances: impl IntoIterator<Item = (String, Result<String, String>)>) -> Earlier {
    let mut out = Earlier { key: key.to_string(), ..Earlier::default() };
    match record {
        Ok(entered) => out.entered = entered,
        Err(why) => out.unread.push((What::Record, why)),
    }
    for (token, got) in balances {
        match got {
            Ok(held) if held == "0" => {}
            Ok(held) => out.holds.push((token, held)),
            Err(why) => out.unread.push((What::Balance(token), why)),
        }
    }
    out
}


pub const K_CHAINS: &str = "chains";
pub const K_OWED_ON: &str = "owedOn";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Carried {
    Landed,
    Owed(String),
    NoBook,
}

impl Carried {
    pub fn word(&self) -> &'static str {
        match self {
            Carried::Landed => "landed",
            Carried::Owed(_) => "owed",
            Carried::NoBook => "no-book",
        }
    }
}

pub const R_REQUEST_GAP: &str = "request-gap";
pub const GAP_OF: &str = ":to=";

fn request_gap(face: &Value) -> Option<String> {
    let detail = face.get(n::K_DETAIL).and_then(Value::as_str).filter(|d| crate::publish::gap_said(d).is_some())?;
    let to = face.get(n::RD_TO).and_then(Value::as_str)?;
    (galeed::answer::name_of(face).as_deref() == Some(galeed_cli::codes::Reason::NonceGap.as_str())).then(|| crate::lang::with_detail(R_REQUEST_GAP, format!("{detail}{GAP_OF}{to}")))
}

pub(crate) fn short_of(face: &Value) -> Option<String> {
    short_said(face, false)
}

fn short_said(face: &Value, old_key_pays: bool) -> Option<String> {
    if let Some(said) = request_gap(face) {
        return Some(said);
    }
    [(n::K_ACCEDE, n::RD_TO), (n::K_DECLARE, n::K_HOLDER)].into_iter().find_map(|(part, who)| {
        let said = face.get(part)?;
        let (need, have) = (said.get(n::K_NEED)?.as_str()?, said.get(n::K_HAVE)?.as_str()?);
        let chain = said.get(n::K_CHAIN).and_then(Value::as_int).map(|c| format!("{}={c}:", n::K_CHAIN)).unwrap_or_default();
        let next = match said.get(n::K_CHAIN).and_then(Value::as_int).filter(|_| old_key_pays && part == n::K_ACCEDE) {
            Some(c) => format!("{}={} --{} {c}:", n::K_NEXT, n::A_SUCCESSION_SWEEP, n::O_CHAIN),
            None => said.get(n::K_FUND_TO).and_then(Value::as_str).map(|x| format!("{}={x}:", n::K_FUND_TO)).unwrap_or_default(),
        };
        Some(crate::lang::with_detail(n::R_FUNDS, format!("{chain}{}={need}:{}={have}:{next}{}", n::K_NEED, n::K_HAVE, face.get(who)?.as_str()?)))
    })
}

fn moved_there(net: &galeed_cli::net::Net, eps: &galeed_chain::endpoints::Endpoints, chain: u64, holder: &str, from: Option<&galeed::cryptox::Privkey>, taker: &galeed_cli::v4::Taker<'_>) -> Carried {
    let face = galeed_cli::v4::move_record(net, eps, chain, holder, from, taker);
    let short = !landed(&face) && face.get(n::K_ACCEDE).is_some_and(|x| galeed::answer::name_of(x).is_some_and(|w| galeed_cli::codes::word_of_str(&w) == n::R_FUNDS));
    let old_key_pays = short && match (address20(holder), address20(&taker.to())) {
        (Some(old), Some(new)) => {
            let mut weakest = galeed_chain::consensus::SOURCING_AGREED;
            matches!(galeed_cli::succession::sweep_reading(net, eps, chain, &old, &new, &mut weakest), Ok(galeed_cli::succession::Sweep::Send { .. }))
        }
        _ => false,
    };
    carried_said(&face, old_key_pays)
}

pub fn carried_of(face: &Value) -> Carried {
    carried_said(face, false)
}

fn carried_said(face: &Value, old_key_pays: bool) -> Carried {
    if landed(face) {
        return Carried::Landed;
    }
    let why = short_said(face, old_key_pays).or_else(|| galeed::answer::name_of(face)).unwrap_or_else(|| crate::publish::says_of(face));
    if why == galeed_cli::names::R_BOOK_ABSENT {
        Carried::NoBook
    } else {
        Carried::Owed(why)
    }
}


pub fn carry_on(data: &Path, account: &str, first: u64, holder: &str, key: &galeed::cryptox::Privkey, taker: &galeed_cli::v4::Taker<'_>) -> Vec<(u64, Carried)> {
    let hand = Signer::held(data, key.bytes());
    let hands: Vec<&Signer> = hand.iter().collect();
    let set = crate::endpoints::home_chains(data, account).unwrap_or_default();
    let one = |chain: u64| -> Result<Carried, String> {
        let (net, eps, w) = book_line(data, account, chain)?;
        match up_to(data, account, &net, &eps, &w, holder, &hands)? {
            Carried::Landed if published_there(&net, &eps, chain, &w.registry, &taker.to())? => Ok(Carried::Owed(published_said(chain))),
            Carried::Landed => Ok(moved_there(&net, &eps, chain, holder, Some(key), taker)),
            stopped => Ok(stopped),
        }
    };
    set.into_iter().filter(|c| *c != first).map(|chain| (chain, one(chain).unwrap_or_else(Carried::Owed))).collect()
}

type BookLine = (galeed_cli::net::Net, galeed_chain::endpoints::Endpoints, crate::publish::Wire);

fn book_line(data: &Path, account: &str, chain: u64) -> Result<BookLine, String> {
    let w = crate::endpoints::press_line(data, account, chain, "")?;
    if w.endpoint.trim().is_empty() {
        return Err(crate::align::R_NO_NODE.to_string());
    }
    let (net, eps) = crate::publish::net_with_wire(&w)?;
    Ok((net, eps, w))
}

fn keys_on_book(data: &Path, account: &str) -> Vec<String> {
    match crate::company::mode_read(data, account) {
        Ok(None) => record_of(data, &crate::account::root_of(data, account)),
        _ => Vec::new(),
    }
}

pub fn left_on_book(data: &Path, account: &str, net: &galeed_cli::net::Net, eps: &galeed_chain::endpoints::Endpoints, w: &crate::publish::Wire) -> Result<Option<String>, String> {
    let keys = keys_on_book(data, account);
    left_among(data, account, net, eps, w, &keys)
}

fn left_among(data: &Path, account: &str, net: &galeed_cli::net::Net, eps: &galeed_chain::endpoints::Endpoints, w: &crate::publish::Wire, keys: &[String]) -> Result<Option<String>, String> {
    let Some((last, before)) = keys.split_last().filter(|(_, before)| !before.is_empty()) else { return Ok(None) };
    let chain = w.chain_id;
    let said = |face: Value| crate::publish::says_of(&face);
    let Some((book, _)) = galeed_cli::chain::book_at(chain) else { return Ok(None) };
    if !galeed_cli::v4::book_present(net, eps, chain, &book).map_err(said)? {
        return Ok(None);
    }
    let mut standing: Vec<String> = Vec::new();
    for k in before {
        let current = galeed_cli::v4::current_of(net, eps, chain, k).map_err(said)?.to_ascii_lowercase();
        if current == *last || !before.contains(&current) {
            return Ok(None);
        }
        if !standing.contains(&current) {
            standing.push(current);
        }
    }
    let noted = carry_of(data, account).filter(|c| c.owed.contains(&chain)).and_then(|c| keys.iter().position(|k| *k == c.from));
    let known = |k: &String| noted.is_some_and(|from| keys.iter().position(|x| x == k).is_some_and(|at| at >= from));
    if standing.first().is_some_and(known) {
        return Ok(standing.into_iter().next());
    }
    let (logs, _) = galeed_cli::v4::identity_docs(net, eps, chain, &w.registry.trim().to_ascii_lowercase(), 0, &standing).map_err(|face| crate::publish::says_of(&face))?;
    Ok(standing.into_iter().find(|k| known(k) || logs.publications.iter().any(|p| p.emitter.eq_ignore_ascii_case(k))))
}

fn in_hand(data: &Path, hands: &[&Signer], key: &str) -> Signer {
    hands.iter().find(|s| s.handed().is_some() && s.key().eq_ignore_ascii_case(key)).map_or_else(|| Signer::of(data, key), |s| (*s).clone())
}

fn up_to(data: &Path, account: &str, net: &galeed_cli::net::Net, eps: &galeed_chain::endpoints::Endpoints, w: &crate::publish::Wire, to: &str, hands: &[&Signer]) -> Result<Carried, String> {
    let mut keys = keys_on_book(data, account);
    if let Some(at) = keys.iter().position(|k| k.eq_ignore_ascii_case(to)) {
        keys.truncate(at + 1);
    }
    let Some(from) = left_among(data, account, net, eps, w, &keys)? else { return Ok(Carried::Landed) };
    let at = keys.iter().position(|k| *k == from).unwrap_or(0);
    let hops = keys[at..].windows(2);
    for hop in hops {
        let key = crate::publish::key_for(data, &in_hand(data, hands, &hop[0]), crate::publish::Effect::KeyOwn).map_err(|r| crate::lang::with_detail(&r.name(), &hop[0]))?;
        let taker = ready(data, &NewKey::Held(in_hand(data, hands, &hop[1])), w.chain_id).map_err(|why| crate::lang::with_detail(&why, &hop[1]))?;
        match moved_there(net, eps, w.chain_id, &hop[0], Some(&key), &taker.taker()) {
            Carried::Landed => {}
            stopped => return Ok(stopped),
        }
    }
    Ok(Carried::Landed)
}

pub fn catch_up(data: &Path, account: &str, chain: u64) -> Carried {
    catch_up_by(data, account, chain, &[])
}

fn catch_up_by(data: &Path, account: &str, chain: u64, hands: &[&Signer]) -> Carried {
    let last = last_kept(data, &crate::account::root_of(data, account));
    let got = book_line(data, account, chain).and_then(|(net, eps, w)| up_to(data, account, &net, &eps, &w, &last, hands));
    let carried = got.unwrap_or_else(Carried::Owed);
    if !matches!(carried, Carried::Owed(_)) {
        let _ = keep_reached(data, account, chain);
    }
    carried
}

pub fn join_carried(into: &mut Vec<(u64, Carried)>, more: Vec<(u64, Carried)>) {
    for (chain, got) in more {
        match into.iter_mut().find(|(c, _)| *c == chain) {
            None => into.push((chain, got)),
            Some(held) if !matches!(held.1, Carried::Owed(_)) && matches!(got, Carried::Owed(_)) => held.1 = got,
            Some(_) => {}
        }
    }
}

pub fn carried_face(face: Value, carried: &[(u64, Carried)]) -> Value {
    if carried.is_empty() {
        return face;
    }
    let rows: Vec<Value> = carried
        .iter()
        .map(|(c, x)| {
            let mut m = vec![("chain".to_string(), Value::Int(*c)), ("state".to_string(), Value::Str(x.word().to_string()))];
            if let Carried::Owed(why) = x {
                m.push(("why".to_string(), Value::Str(why.clone())));
            }
            Value::Obj(m)
        })
        .collect();
    let owed: Vec<Value> = carried.iter().filter(|(_, x)| matches!(x, Carried::Owed(_))).map(|(c, _)| Value::Int(*c)).collect();
    let face = galeed_cli::cmd::with(face, K_CHAINS, Value::Arr(rows));
    galeed_cli::cmd::with(face, K_OWED_ON, Value::Arr(owed))
}

pub fn owed_on_of(face: &Value) -> Vec<u64> {
    match face.get(K_OWED_ON) {
        Some(Value::Arr(a)) => a.iter().filter_map(|v| match v {
            Value::Int(c) => Some(*c),
            _ => None,
        }).collect(),
        _ => Vec::new(),
    }
}

pub fn owed_in(face: &Value) -> Vec<u64> {
    let here = owed_on_of(face);
    if !here.is_empty() {
        return here;
    }
    face.get("move").map(owed_on_of).unwrap_or_default()
}

pub const CARRY_FILE: &str = "carry-on.json";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Carry {
    pub from: String,
    pub to: String,
    pub owed: Vec<u64>,
}

pub(crate) fn carry_path(data: &Path, household: &str) -> Option<PathBuf> {
    crate::ledger::dirs(data, household).map(|(_, _, papers)| papers.join(CARRY_FILE))
}

pub fn keep_carry(data: &Path, household: &str, from: &str, to: &str, carried: &[(u64, Carried)]) -> Result<(), String> {
    let owed: Vec<u64> = carried.iter().filter(|(_, x)| matches!(x, Carried::Owed(_))).map(|(c, _)| *c).collect();
    let _turn = crate::kept::changing();
    let before = carry_of(data, household).filter(|c| c.to.eq_ignore_ascii_case(from) && c.owed.iter().any(|x| owed.contains(x)));
    keep_owed(data, household, before.as_ref().map_or(from, |c| c.from.as_str()), to, owed)
}

pub(crate) fn keep_reached(data: &Path, household: &str, chain: u64) -> Result<(), String> {
    let _turn = crate::kept::changing();
    let Some(c) = carry_of(data, household).filter(|c| c.owed.contains(&chain)) else { return Ok(()) };
    keep_owed(data, household, &c.from, &c.to, c.owed.into_iter().filter(|x| *x != chain).collect())
}

fn keep_owed(data: &Path, household: &str, from: &str, to: &str, owed: Vec<u64>) -> Result<(), String> {
    let at = carry_path(data, household).ok_or_else(|| crate::audit::NO_KEY.to_string())?;
    if owed.is_empty() {
        return match galeed_store::local::remove_file(&at) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
            _ => Ok(()),
        };
    }
    let v = Value::Obj(vec![
        ("from".to_string(), Value::Str(from.to_ascii_lowercase())),
        (K_OWED_ON.to_string(), Value::Arr(owed.into_iter().map(Value::Int).collect())),
        ("to".to_string(), Value::Str(to.to_ascii_lowercase())),
    ]);
    galeed_store::local::create_dir_all(at.parent().unwrap_or(&at)).map_err(|e| e.to_string())?;
    galeed_store::local::write(&at, &galeed::json::canon_bytes(&v)).map_err(|e| e.to_string())
}

pub fn carry_of(data: &Path, household: &str) -> Option<Carry> {
    let v = galeed::json::read_open(&galeed_store::local::read(&carry_path(data, household)?).ok()?)?;
    let text = |k: &str| v.get(k).and_then(Value::as_str).map(str::to_ascii_lowercase);
    Some(Carry { from: text("from")?, to: text("to")?, owed: owed_on_of(&v) })
}


pub fn carry_resume(data: &Path, who: &Signer, new: &NewKey) -> Option<Value> {
    let household = who.account().to_string();
    let to = new.address()?.to_ascii_lowercase();
    let keys = keys_on_book(data, &household);
    let from = keys.iter().rev().nth(1).filter(|_| keys.last() == Some(&to))?.clone();
    let owed = match carry_of(data, &household).filter(|c| c.to == to) {
        Some(c) => c.owed,
        None => crate::endpoints::home_chains(data, &household).unwrap_or_default().into_iter().filter(|c| !matches!(stands_apart(data, &household, *c), Ok(None))).collect(),
    };
    if owed.is_empty() && !who.key().eq_ignore_ascii_case(&to) {
        return None;
    }
    let carried: Vec<(u64, Carried)> = owed.into_iter().map(|chain| (chain, resumed(data, &household, chain, &from, who, new))).collect();
    let _ = keep_carry(data, &household, &from, &to, &carried);
    let face = Value::Obj(vec![
        (n::K_HOLDER.to_string(), Value::Str(from)),
        (n::K_LANDED.to_string(), Value::Bool(true)),
        (n::K_OK.to_string(), Value::Bool(true)),
        (n::RD_TO.to_string(), Value::Str(to)),
    ]);
    if carried.is_empty() {
        return Some(galeed_cli::cmd::with(face, K_OWED_ON, Value::Arr(Vec::new())));
    }
    Some(carried_face(face, &carried))
}

fn stands_apart(data: &Path, household: &str, chain: u64) -> Result<Option<String>, String> {
    let (net, eps, w) = book_line(data, household, chain)?;
    left_on_book(data, household, &net, &eps, &w)
}

fn resumed(data: &Path, household: &str, chain: u64, from: &str, who: &Signer, new: &NewKey) -> Carried {
    if let NewKey::Held(s) = new {
        return catch_up_by(data, household, chain, &[who, s]);
    }
    let last = || -> Result<Carried, String> {
        let (net, eps, w) = book_line(data, household, chain)?;
        match up_to(data, household, &net, &eps, &w, from, &[who])? {
            Carried::Landed => {}
            stopped => return Ok(stopped),
        }
        let taker = ready(data, new, chain)?;
        let key = crate::publish::key_for(data, &in_hand(data, &[who], from), crate::publish::Effect::KeyOwn).map_err(|r| r.name())?;
        Ok(moved_there(&net, &eps, chain, from, Some(&key), &taker.taker()))
    };
    last().unwrap_or_else(Carried::Owed)
}

#[cfg(test)]
mod carried_tests {
    use super::*;

    #[test]
    fn a_key_short_of_gas_on_the_network_left_behind_is_said_with_its_address_and_the_amount() {
        let _turn = crate::desk_port::bench::turn();
        let old = "0x00000000000000000000000000000000000000a1";
        let text = |x: &str| Value::Str(x.to_string());
        let short = galeed_cli::cmd::refused(galeed_cli::codes::Reason::Funds, vec![(n::K_HAVE, text("5")), (n::K_NEED, text("2000000000000000")), (n::K_FUND_TO, text("2400000000000000")), (n::K_CHAIN, Value::Int(10))]);
        let face = galeed_cli::cmd::obj(vec![(n::K_ACCEDE, Value::Null), (n::K_DECLARE, short), (n::K_HOLDER, text(old)), (n::K_LANDED, Value::Bool(false)), (n::K_OK, Value::Bool(false)), (n::RD_TO, text("0xb2"))]);
        let carried = vec![(10u64, carried_of(&face))];
        let said = left_undone(&carried_face(Value::Obj(Vec::new()), &carried));
        assert_eq!(said.len(), 1, "{carried:?}");
        crate::lang::set(crate::lang::Lang::Zh);
        let (sentence, words) = crate::deskcore::refusal_parts(&said[0]);
        let words = words.unwrap_or_default();
        assert!(sentence == crate::lang::t(crate::lang::Key::RefusalInsufficientFunds) && words.contains(old) && words.contains("0.002") && words.contains(&crate::lang::fill1(crate::lang::Key::RefusalDetailFundTo, "0.0024 ETH")), "victim: a judge told only that the change did not reach a network: {sentence} {words}");
    }

    #[test]
    fn a_chain_without_a_book_is_named_apart_and_is_never_owed() {
        let carried = vec![(10u64, Carried::Landed), (20, Carried::NoBook), (30, Carried::Owed("chain-unread".to_string()))];
        let face = carried_face(Value::Obj(Vec::new()), &carried);
        assert_eq!(owed_on_of(&face), vec![30], "带到的与没有簿的都不欠");
        let states: Vec<&str> = match face.get(K_CHAINS) {
            Some(Value::Arr(a)) => a.iter().filter_map(|r| r.get("state").and_then(Value::as_str)).collect(),
            _ => Vec::new(),
        };
        assert_eq!(states, vec!["landed", "no-book", "owed"]);
    }

    #[test]
    fn two_steps_followed_to_one_chain_answer_one_row_owed_if_either_step_owed() {
        let mut carried = vec![(10u64, Carried::Owed("align.no-gas".to_string())), (20, Carried::Landed)];
        join_carried(&mut carried, vec![(10, Carried::Landed), (20, Carried::Owed("align.no-node".to_string())), (30, Carried::Landed)]);
        assert_eq!(carried, vec![(10, Carried::Owed("align.no-gas".to_string())), (20, Carried::Owed("align.no-node".to_string())), (30, Carried::Landed)]);
        join_carried(&mut carried, vec![(20, Carried::Owed("align.not-sent".to_string()))]);
        assert_eq!(carried[1], (20, Carried::Owed("align.no-node".to_string())), "the first step owed keeps its why");
    }
}
