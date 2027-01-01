use galeed::json::Value;
use galeed_cli::cmd::{self, Misuse, Opts, Verb};
use galeed_cli::codes::Reason;
use galeed_cli::names as n;
use std::path::PathBuf;

pub const R_NO_NODES: &str = crate::endpoints::R_NO_NODES;
pub const R_BOOK_UNREAD: &str = "notified-unread";
pub const R_CLASHES: &str = galeed_cli::bundle::R_CLASHES;
pub const R_NO_COMPLAINT: &str = "complaint-none";
pub const R_NOT_ENGAGED: &str = "engagement-none";
pub const R_BROKE: &str = "job-broke";
pub const R_NOT_A_STEP: &str = "not-a-step";
pub const R_NO_DRAFT: &str = "roster-draft-none";
pub const R_LEDGER_UNREAD: &str = "ledger-unread";
pub const K_JUDGE_DOC: &str = "judgeDoc";

pub struct Verbs;

impl galeed_cli::app_own::Port for Verbs {
    fn run(&self, verb: &'static str, o: &Opts) -> Verb {
        home_by_default(o);
        let _ = galeed_cli::v4::reader_chains_take();
        let _tape = galeed_cli::net::tape_call_of(o)?;
        let got = run(verb, o);
        with_reader_chains(got, galeed_cli::v4::reader_chains_take())
    }

    fn family_row(&self, verb: &str) -> Option<Vec<&'static str>> {
        crate::door::verbs().into_iter().find(|(v, _)| *v == verb).map(|(_, f)| f)
    }

    fn is_local(&self, verb: &str) -> bool {
        crate::cli_family::VERBS.contains(&verb)
    }

    fn home_doc_basis(&self, data: &std::path::Path, account: &str, chain: u64) -> Option<Result<galeed_cli::app_own::Wide, Value>> {
        let chains = crate::endpoints::home_chains(data, account).unwrap_or_default();
        crate::publish::home_doc_basis(data, account, chain).map(|got| got.map_err(|why| cmd::refused(galeed_cli::codes::Reason::NoBasis, vec![(n::K_CHAINS, Value::Arr(chains.iter().map(|c| Value::Int(*c)).collect())), (n::K_WHY, cmd::s(&why))])))
    }

    fn keep_doc(&self, data: &std::path::Path, account: &str, entry_id: &str, doc: &[u8]) -> Result<(), String> {
        crate::amanah::keep_doc(data, account, entry_id, doc)
    }

    fn genesis_asked(&self, data: &std::path::Path, home: &str, key: &str, o: &cmd::Opts) -> Result<Result<Vec<u64>, Value>, Misuse> {
        use galeed_cli::out::Said;
        let called = match o.get(n::O_CHAIN) {
            None => None,
            Some(c) => {
                let chain = cmd::int(c)?;
                let nodes = o.many(n::O_RPC).iter().map(|u| cmd::text(u).ok().and_then(|u| crate::chainx::Endpoint::parse(&format!("{chain}={u}"))).ok_or_else(|| Misuse::flag(n::O_RPC, Said::EndpointAddress))).collect::<Result<Vec<_>, _>>()?;
                let registry = o.get(n::O_REGISTRY).map(|r| cmd::text(r).ok().and_then(crate::key::Address::parse).map(|a| galeed::hexform::encode(&a.0)).ok_or_else(|| Misuse::flag(n::O_REGISTRY, Said::NotHex20))).transpose()?;
                let from_block = o.get(n::O_FROM_BLOCK).map(|b| cmd::int(b)).transpose()?;
                Some(crate::own::Called { chain, nodes, registry, from_block })
            }
        };
        if called.is_none() {
            if let Some(f) = [n::O_RPC, n::O_REGISTRY, n::O_FROM_BLOCK].into_iter().find(|f| o.get(f).is_some() || !o.many(f).is_empty()) {
                return Err(Misuse::flag(f, Said::OnlyWith));
            }
        }
        Ok(match crate::own::genesis_asked(data, home, key, called) {
            crate::own::Genesis::Asked(a) => Ok(a),
            crate::own::Genesis::Refused(v) => Err(v),
            crate::own::Genesis::Unset(u) => {
                let flag = match u {
                    crate::own::Unset::Nodes => n::O_RPC,
                    crate::own::Unset::Registry => n::O_REGISTRY,
                    crate::own::Unset::FromBlock => n::O_FROM_BLOCK,
                };
                return Err(Misuse::flag(flag, Said::Missing));
            }
        })
    }
}

pub fn with_reader_chains(got: Verb, read_on: Option<galeed_cli::v4::ReaderChains>) -> Verb {
    match (got, read_on) {
        (Ok(Value::Obj(mut m)), Some(rc)) => {
            m.retain(|(k, _)| k != n::K_READER_CHAINS);
            m.push((n::K_READER_CHAINS.to_string(), rc.face()));
            m.sort_by(|a, b| a.0.cmp(&b.0));
            Ok(Value::Obj(m))
        }
        (got, _) => got,
    }
}

pub(crate) fn home_by_default(o: &Opts) {
    let data = o.get(n::O_DATA).and_then(|a| cmd::path(a).ok());
    crate::endpoints::read_by_default(data.as_deref(), galeed_cli::keysource::acting(o).as_deref());
}

fn data(o: &Opts) -> Result<PathBuf, Misuse> {
    cmd::path(o.req(n::O_DATA)?)
}

fn text(o: &Opts, name: &'static str) -> Result<String, Misuse> {
    Ok(cmd::text(o.req(name)?)?.to_string())
}

fn text_or(o: &Opts, name: &'static str) -> Result<String, Misuse> {
    o.get(name).map(|v| cmd::text(v).map(str::to_string)).transpose().map(Option::unwrap_or_default)
}

fn address(o: &Opts, name: &'static str) -> Result<String, Misuse> {
    cmd::address(o.req(name)?)
}

fn holder_of(o: &Opts, d: &std::path::Path, signer: &crate::account::Signer) -> Result<String, Misuse> {
    match o.get(n::O_HOLDER) {
        Some(h) => cmd::address(h),
        None if crate::publish::record_keys_here(d, signer.account()).len() > 1 => Err(Misuse::flag(n::O_HOLDER, galeed_cli::out::Said::Missing)),
        None => Ok(String::new()),
    }
}

fn int(o: &Opts, name: &'static str) -> Result<u64, Misuse> {
    cmd::int(o.req(name)?)
}

fn file(o: &Opts, name: &'static str) -> Result<Vec<u8>, Misuse> {
    cmd::read(o.req(name)?)
}

fn place(o: &Opts, name: &'static str) -> Result<PathBuf, Misuse> {
    cmd::path(o.req(name)?)
}

fn place_opt(o: &Opts, name: &'static str) -> Result<Option<PathBuf>, Misuse> {
    o.get(name).map(|a| cmd::path(a)).transpose()
}

pub const PATH_FLAGS: [&str; 5] = [n::O_DATA, n::O_DIR, n::O_OUT, n::O_BUILD, n::O_RECEIPT];

fn drawn_beside(head: &mut Option<crate::panel::Draws>, all: &mut Vec<crate::panel::DrawRow>, chain: u64, st: crate::panel::Draws, rows: Vec<crate::panel::DrawRow>) {
    if let Some(why) = st.said.as_deref().filter(|_| crate::panel::rows_unsaid(&rows).is_empty()) {
        all.push(crate::panel::DrawRow { case: String::new(), why: Some(crate::lang::with_detail(why, chain)), sent: None });
    }
    all.extend(rows);
    match head {
        None => *head = Some(crate::panel::Draws { said: None, ..st }),
        Some(h) => {
            h.cases.extend(st.cases);
            h.unread.extend(st.unread);
            h.last = h.last.take().or(st.last);
        }
    }
}

fn draw_answer(st: &crate::panel::Draws, rows: &[crate::panel::DrawRow]) -> Verb {
    use crate::panel::draw_key as k;
    let face = st.face();
    let member = |m: &'static str| face.get(m).cloned().unwrap_or(Value::Null);
    let members = vec![
        (k::WATCHING, Value::Int(st.cases.len() as u64)),
        (k::ROWS, Value::Arr(rows.iter().map(crate::panel::DrawRow::face).collect())),
        (k::LAST, member(k::LAST)),
        (k::UNREAD, member(k::UNREAD)),
    ];
    let mut items: Vec<(String, Value)> = crate::panel::rows_unsaid(rows).into_iter().map(|(case, why)| (case, ruled(&why))).collect();
    if items.is_empty() {
        items.extend(st.said.clone().map(|why| (k::SAID.to_string(), ruled(&why))));
    }
    Ok(galeed_cli::codes_own::undone(items, done(members)?))
}

fn root(o: &Opts, d: &std::path::Path) -> Result<String, Misuse> {
    Ok(crate::account::root_of(d, &given_root(o)?))
}

fn given_root(o: &Opts) -> Result<String, Misuse> {
    address(o, n::O_ROOT)
}

fn household(o: &Opts, d: &std::path::Path, name: &'static str) -> Result<String, Misuse> {
    Ok(crate::account::root_of(d, &address(o, name)?))
}

fn now() -> u64 {
    crate::deskcore::now()
}

fn desk(d: &std::path::Path, key: &str) -> Result<crate::state::Shell, Verb> {
    let held = galeed_cli::vault_own::port().identities().ok().and_then(|ids| ids.into_iter().find(|i| i.address.eq_ignore_ascii_case(key)));
    let Some(id) = held else { return Err(rule(galeed_cli::names::R_NO_KEY)) };
    let mut s = crate::state::Shell::new(d.to_path_buf());
    s.reader.inline = true;
    s.seat = id.seat;
    s.pinned = true;
    s.work_as(key);
    Ok(s)
}

fn desk_for(d: &std::path::Path, signer: &crate::account::Signer) -> Result<crate::state::Shell, Verb> {
    if signer.handed().is_none() {
        return desk(d, signer.key());
    }
    let mut s = crate::state::Shell::new(d.to_path_buf());
    s.reader.inline = true;
    s.seat = crate::roles::Role::Judge.as_str();
    s.pinned = true;
    s.work_as(signer.key());
    Ok(s)
}

fn signer_of(o: &Opts, d: &std::path::Path) -> Result<crate::account::Signer, Misuse> {
    match (o.get(n::O_KEY), o.get(n::O_VAULT)) {
        (Some(_), Some(_)) => Err(Misuse::flags(&[n::O_KEY, n::O_VAULT], galeed_cli::out::Said::OneOf)),
        (Some(k), None) => crate::account::Signer::held(d, &cmd::key_bytes(k)?).ok_or_else(|| Misuse::flag(n::O_KEY, galeed_cli::out::Said::NotShape)),
        (None, _) => Ok(crate::account::Signer::of(d, &address(o, n::O_AS)?)),
    }
}

fn acting(o: &Opts, d: &std::path::Path) -> Option<String> {
    if o.get(n::O_KEY).is_some() || o.get(n::O_AS).is_some() {
        if let Ok(signer) = signer_of(o, d) {
            return Some(signer.account().to_string());
        }
    }
    [n::O_ROOT, n::O_GUILD, n::O_VERIFIER].into_iter().filter(|f| o.get(f).is_some()).find_map(|f| household(o, d, f).ok())
}

fn desk_as(o: &Opts, d: &std::path::Path) -> Result<crate::state::Shell, Verb> {
    let signer = signer_of(o, d).map_err(Err)?;
    desk_for(d, &signer)
}

fn said(s: &crate::state::Shell) -> Value {
    s.refusal.as_ref().map_or(Value::Null, |r| cmd::s(&r.name()))
}

fn duty_face(r: &crate::duty::Row) -> Value {
    cmd::obj(vec![
        (n::K_COUNT, Value::Int(r.count)),
        (n::K_DETAIL, s(&r.detail)),
        ("due", r.due.map_or(Value::Null, Value::Int)),
        ("item", s(r.item.name())),
        ("key", s(&r.key)),
        ("source", s(&r.source.to_string())),
        ("subject", s(&r.subject)),
    ])
}

fn profile_face(p: &crate::quality::Profile) -> Value {
    cmd::obj(vec![("listed", s(&p.listed)), ("final", s(&p.final_addr())), (n::K_CHAIN_NOW, p.now.map_or(Value::Null, Value::Int)), (n::K_SEATS, Value::Int(p.seats.len() as u64)), ("unqueried", Value::Int(p.unqueried as u64)), (n::K_SAYS, p.says.as_deref().map_or(Value::Null, s)), (n::K_UNREAD_ON, crate::publish::covered::unread_face(&p.off))])
}

fn committed_face(c: &crate::verdict::Committed) -> Value {
    cmd::obj(vec![(n::K_CHAIN, Value::Int(c.chain)), (n::K_CASE, s(&c.case_id)), (n::K_CONTRACT, s(&c.at)), (n::K_MANIFEST, s(&c.manifest)), (n::K_BY, s(&c.by)), (n::K_BLOCK, Value::Int(c.block))])
}

fn wire(d: &std::path::Path, account: &str) -> Result<crate::publish::Wire, Verb> {
    crate::endpoints::account_line(d, account, &crate::endpoints::Named::default()).map_err(rule)
}

fn resumes(verb: &str) -> bool {
    verb == n::R_RESUME_VERB
}


fn line_of(o: &Opts, d: &std::path::Path, account: &str) -> Result<crate::publish::Wire, Verb> {
    let named = named_of(o)?;
    let said = o.get(n::O_CHAIN).and_then(|v| v.to_str()).and_then(|c| c.trim().parse::<u64>().ok());
    if let Some(c) = said {
        let set = crate::endpoints::home_chains(d, account).unwrap_or_default();
        if set.first() != Some(&c) && set.contains(&c) {
            let w = crate::endpoints::press_line(d, account, c, "").map_err(rule)?;
            if !named.rpcs.is_empty() {
                return Ok(w.with_tape(named.rpcs.join(crate::endpoints::SEP), named.start, named.tape));
            }
            if w.endpoint.trim().is_empty() {
                return Err(rule(crate::lang::with_detail(crate::endpoints::R_NO_NODES, c)));
            }
            return Ok(w);
        }
    }
    crate::endpoints::account_line(d, account, &named).map_err(rule)
}

fn tx_chain(d: &std::path::Path, account: &str, tx: &str) -> Option<u64> {
    galeed_cli::net::in_flight_of(d, &crate::moves::record_of(d, account)).into_iter().find(|(_, h)| h.eq_ignore_ascii_case(tx.trim())).map(|(c, _)| c)
}

fn line_on(o: &Opts, d: &std::path::Path, account: &str, hint: Option<u64>) -> Result<crate::publish::Wire, Verb> {
    if let (Some(c), None) = (hint, o.get(n::O_CHAIN)) {
        let set = crate::endpoints::home_chains(d, account).unwrap_or_default();
        if set.first() != Some(&c) && set.contains(&c) {
            return crate::endpoints::press_line(d, account, c, "").map_err(rule);
        }
    }
    line_of(o, d, account)
}

fn named_of(o: &Opts) -> Result<crate::endpoints::Named, Verb> {
    let rpcs: Vec<String> = o.many(n::O_RPC).iter().map(|v| cmd::text(v).map(str::to_string)).collect::<Result<_, _>>().map_err(Err)?;
    let flags: &[&str] = if rpcs.is_empty() { &[n::O_SENDS_OUT] } else { &[n::O_REPLAY, n::O_RECORD, n::O_SENDS_OUT] };
    let tape: Vec<(String, String)> = flags.iter().filter_map(|f| o.get(f).map(|v| (f.to_string(), v.to_string_lossy().into_owned()))).collect();
    let start = if rpcs.is_empty() { None } else { o.get(n::O_START_BLOCK).map(|a| cmd::int(a)).transpose().map_err(Err)? };
    Ok(crate::endpoints::Named { rpcs, start, tape })
}

fn said_line(o: &Opts, pointer_flag: &'static str, account: Option<(&std::path::Path, &str)>) -> Result<crate::publish::Wire, Verb> {
    let found = match galeed_cli::verbs_own::said_chain(o.get(n::O_CHAIN).and_then(|v| v.to_str()), o.get(pointer_flag).and_then(|v| v.to_str())) {
        Err(()) => return Err(rule(R_NETWORK_FIXED)),
        Ok(Some(c)) => Some(c),
        Ok(None) => account.and_then(|(d, a)| crate::endpoints::home_chain(d, a)),
    };
    let Some(chain) = chain_taken(found) else { return Err(rule(galeed_cli::chain::R_CHAIN_UNSET)) };
    if o.get(n::O_CHAIN).is_some() {
        cmd::chain(o).map_err(Err)?;
    }
    if !galeed_cli::chain::admits(chain, &account.and_then(|(d, a)| crate::endpoints::home_chains(d, a)).unwrap_or_default()) {
        return Err(Err(galeed_cli::cmd::Misuse::new(galeed_cli::codes::Reason::OtherChain, galeed_cli::out::Subject::flag(pointer_flag), galeed_cli::out::Said::ChainNotListed)));
    }
    let mut w = node_line_on(o, chain)?;
    w.registry = address(o, n::O_REGISTRY).map_err(Err)?;
    Ok(w)
}

fn node_line(o: &Opts) -> Result<crate::publish::Wire, Verb> {
    let chain = cmd::chain(o).map_err(Err)?;
    node_line_on(o, chain)
}

fn node_line_on(o: &Opts, chain: u64) -> Result<crate::publish::Wire, Verb> {
    let rpcs: Vec<String> = o.many(n::O_RPC).iter().map(|v| cmd::text(v).map(str::to_string)).collect::<Result<_, _>>().map_err(Err)?;
    let start = o.get(n::O_START_BLOCK).map(|a| cmd::int(a)).transpose().map_err(Err)?;
    let tape: Vec<(String, String)> = [n::O_REPLAY, n::O_RECORD].into_iter().filter_map(|f| o.get(f).map(|v| (f.to_string(), v.to_string_lossy().into_owned()))).collect();
    Ok(crate::endpoints::unset(chain).with_tape(rpcs.join(crate::endpoints::SEP), start, tape))
}

fn span_of(o: &Opts) -> Result<(Option<u64>, Option<u64>), Misuse> {
    Ok((o.get(n::O_FROM).map(|a| cmd::int(a)).transpose()?, o.get(n::O_TO).map(|a| cmd::int(a)).transpose()?))
}

fn note_md(o: &Opts) -> Result<String, Misuse> {
    match o.get(n::O_NOTE_MD) {
        Some(p) => String::from_utf8(cmd::read(p)?).map_err(|_| Misuse::flag(n::O_NOTE_MD, galeed_cli::out::Said::NotUtf8)),
        None => Ok(String::new()),
    }
}

fn opt_int(o: &Opts, f: &'static str) -> Result<Option<u64>, Misuse> {
    o.get(f).map(|a| cmd::int(a)).transpose()
}

fn split_on(o: &Opts) -> Result<bool, Misuse> {
    use galeed_cli::out::Said;
    match (o.get(n::O_SPLIT), o.get(n::O_PAYOUT)) {
        (Some(_), None) if o.on(n::O_SPLIT)? => Ok(true),
        (Some(_), None) => Err(Misuse::flag(n::O_SPLIT, Said::NotShape)),
        (None, Some(_)) => Ok(false),
        _ => Err(Misuse::flags(&[n::O_SPLIT, n::O_PAYOUT], Said::OneOf)),
    }
}

fn segments(o: &Opts) -> Result<Vec<galeed_payout::doc::Segment>, Misuse> {
    let bad = || Misuse::flag(n::O_SEGMENT, galeed_cli::out::Said::NotShape);
    let whole = |v: &str| v.trim().parse::<u64>().map_err(|_| bad());
    let rows = o.many(n::O_SEGMENT).iter().map(|e| {
        let e = cmd::text(e)?;
        Ok(match e.split_once('=') {
            Some((bps, days)) => galeed_payout::doc::Segment { bps: whole(bps)?, days: Some(whole(days)?) },
            None => galeed_payout::doc::Segment { bps: whole(e)?, days: None },
        })
    });
    let rows: Vec<_> = rows.collect::<Result<_, Misuse>>()?;
    if rows.is_empty() { Err(Misuse::flag(n::O_SEGMENT, galeed_cli::out::Said::Missing)) } else { Ok(rows) }
}

fn guild_share(o: &Opts, split: bool) -> Result<Option<(String, Option<u64>)>, Misuse> {
    use galeed_cli::out::Said;
    const PAIR: [&str; 2] = [n::O_GUILD_BPS, n::O_GUILD_PAYEE];
    match (o.get(n::O_GUILD_PAYEE), opt_int(o, n::O_GUILD_BPS)?) {
        (None, None) => Ok(None),
        (Some(_), Some(_)) if !split => Err(Misuse::flags(&PAIR, Said::OnlyWith)),
        (Some(p), Some(bps)) => Ok(Some((cmd::text(p)?.to_string(), Some(bps)))),
        _ => Err(Misuse::flags(&PAIR, Said::Together)),
    }
}

fn declaration_ask(o: &Opts, guild: bool) -> Result<crate::publish::referral::DeclarationAsk, Misuse> {
    let split = split_on(o)?;
    Ok(crate::publish::referral::DeclarationAsk {
        broker: text(o, n::O_BROKER)?,
        schedule: segments(o)?,
        payout: text_or(o, n::O_PAYOUT)?,
        split,
        guild_share: if guild { guild_share(o, split)? } else { None },
        from: opt_int(o, n::O_FROM)?,
        until: opt_int(o, n::O_UNTIL)?,
        note_md: note_md(o)?,
        replaces: o.get(n::O_REPLACES).map(|v| cmd::text(v).map(str::to_string)).transpose()?,
        strict: false,
    })
}

#[cfg(test)]
pub(crate) fn declared_by_line(verb: &str, words: &[&str]) -> crate::publish::referral::DeclarationAsk {
    let (spec, _) = galeed_cli::rows_own::row(verb).expect("its row");
    let o = Opts::parse(&words.iter().map(std::ffi::OsString::from).collect::<Vec<_>>(), spec).ok().expect("its flags");
    declaration_ask(&o, verb == n::V_REFERRAL_PUBLISH).ok().expect("a declaration")
}

fn dues_ask(o: &Opts) -> Result<crate::publish::referral::DuesAsk, Misuse> {
    use galeed_cli::out::Said;
    let stop = match o.get(n::O_STOP) {
        None => false,
        Some(_) if o.on(n::O_STOP)? => true,
        Some(_) => return Err(Misuse::flag(n::O_STOP, Said::NotShape)),
    };
    if stop {
        return Ok(crate::publish::referral::DuesAsk { stop, ..Default::default() });
    }
    let split = split_on(o)?;
    let payout = match (split, o.get(n::O_GUILD_PAYEE)) {
        (true, Some(p)) => cmd::text(p)?.to_string(),
        (true, None) => return Err(Misuse::flag(n::O_GUILD_PAYEE, Said::Missing)),
        (false, Some(_)) => return Err(Misuse::flag(n::O_GUILD_PAYEE, Said::OnlyWith)),
        (false, None) => text(o, n::O_PAYOUT)?,
    };
    Ok(crate::publish::referral::DuesAsk { payout, split, dues_bps: opt_int(o, n::O_DUES_BPS)?, from: opt_int(o, n::O_FROM)?, until: opt_int(o, n::O_UNTIL)?, note_md: note_md(o)?, stop, strict: false })
}

fn client_ask(o: &Opts) -> Result<crate::publish::referral::ClientAsk, Misuse> {
    Ok(crate::publish::referral::ClientAsk { declaration: text(o, n::O_DECLARATION)?, client: text(o, n::O_CLIENT)?, until: o.get(n::O_UNTIL).map(|a| cmd::int(a)).transpose()? })
}

fn reading_line(o: &Opts, account: Option<(&std::path::Path, &str)>) -> Result<crate::publish::Wire, Verb> {
    match account {
        Some((d, a)) => line_of(o, d, a),
        None => {
            let mut w = node_line(o)?;
            w.registry = match o.get(n::O_REGISTRY) {
                Some(r) => cmd::address(r).map_err(Err)?,
                None => galeed_cli::chain::REGISTRY.to_ascii_lowercase(),
            };
            Ok(w)
        }
    }
}

fn bare_reading(verb: &'static str, o: &Opts) -> Verb {
    let found = match galeed_cli::verbs_own::said_chain(o.get(n::O_CHAIN).and_then(|v| v.to_str()), o.get(n::O_ISSUER).and_then(|v| v.to_str())) {
        Err(()) => return rule(R_NETWORK_FIXED),
        Ok(c) => c,
    };
    let Some(chain) = chain_taken(found) else { return rule(galeed_cli::chain::R_CHAIN_UNSET) };
    if o.get(n::O_CHAIN).is_some() {
        cmd::chain(o)?;
    }
    if !galeed_cli::chain::admits(chain, &[]) {
        return Err(galeed_cli::cmd::Misuse::new(galeed_cli::codes::Reason::OtherChain, galeed_cli::out::Subject::flag(n::O_ISSUER), galeed_cli::out::Said::ChainNotListed));
    }
    let mut w = match node_line_on(o, chain) {
        Ok(w) => w,
        Err(answer) => return answer,
    };
    w.registry = match o.get(n::O_REGISTRY) {
        Some(r) => cmd::address(r)?,
        None => galeed_cli::chain::REGISTRY.to_ascii_lowercase(),
    };
    referral_reading(verb, o, &w, None)
}

fn referral_reading(verb: &'static str, o: &Opts, w: &crate::publish::Wire, me: Option<(&std::path::Path, &str)>) -> Verb {
    use crate::publish::referral as rr;
    let home = me.filter(|_| o.get(n::O_CHAIN).is_none());
    let w = &match (home, o.get(n::O_ISSUER)) {
        (Some((d, a)), Some(i)) => crate::publish::guild_wire(d, a, cmd::text(i)?.trim(), w),
        _ => w.clone(),
    };
    if let (Some((d, a)), None, n::V_REFERRAL_LIST | n::V_DUES_LIST) = (home, o.get(n::O_ISSUER), verb) {
        let declaration = match verb {
            n::V_REFERRAL_LIST => o.get(n::O_DECLARATION).map(|v| cmd::text(v).map(str::to_string)).transpose()?,
            _ => None,
        };
        let got = crate::deskcore::referral::faces_over(d, a, w, |i, now, all| if verb == n::V_DUES_LIST { rr::dues_listing(i, now) } else { rr::listing_across(i, now, declaration.as_deref(), all) });
        return answer(got, |m| m);
    }
    let (net, eps) = match rr::registry_net(w) {
        Ok(x) => x,
        Err(e) => return rule(e),
    };
    let chain = w.chain_id;
    match verb {
        n::V_PAYOUT_VERIFY => {
            let issuer = text(o, n::O_ISSUER)?;
            let contract = text(o, n::O_CONTRACT)?;
            let case = o.get(n::O_CASE).map(|c| cmd::text(c).map(str::to_string)).transpose()?;
            let seat = o.get(n::O_SEAT).map(|a| cmd::int(a)).transpose()?;
            let said = |v: &Value| [n::K_VERDICT, n::K_SEATS, n::K_ASKED, n::K_APART, n::K_UNREAD].into_iter().filter_map(|k| v.get(k).map(|x| (k, x.clone()))).collect();
            let got = match home {
                Some(_) => crate::publish::payout::verify_over(home, w, &issuer, &contract, case.as_deref(), seat),
                None => crate::publish::payout::verify(me, &net, &eps, chain, &w.registry, &issuer, &contract, case.as_deref(), seat),
            };
            answer(got, |v| said(&v))
        }
        n::V_REFERRAL_LIST => {
            let t = galeed_chain::chaintime::chain_time(&net.wire, &eps, chain);
            let Some(now) = t.seconds else { return rule(crate::publish::reading_failure(&t.reading)) };
            let issued = match (o.get(n::O_ISSUER), me) {
                (Some(i), _) => rr::issuer_of(me, &net, &eps, chain, &w.registry, cmd::text(i)?).map(|(_, i)| i),
                (None, Some((d, a))) => rr::own_or_guild(d, a, &net, &eps, chain, &w.registry),
                (None, None) => return Err(Misuse::flag(n::O_ISSUER, galeed_cli::out::Said::Missing)),
            };
            let declaration = o.get(n::O_DECLARATION).map(|v| cmd::text(v).map(str::to_string)).transpose()?;
            answer(issued, |i| rr::listing(&i, now, declaration.as_deref()))
        }
        n::V_DUES_LIST => {
            let t = galeed_chain::chaintime::chain_time(&net.wire, &eps, chain);
            let Some(now) = t.seconds else { return rule(crate::publish::reading_failure(&t.reading)) };
            let issued = match (o.get(n::O_ISSUER), me) {
                (Some(i), _) => rr::issuer_of(me, &net, &eps, chain, &w.registry, cmd::text(i)?).map(|(_, i)| i),
                (None, Some((d, a))) => rr::own_or_guild(d, a, &net, &eps, chain, &w.registry),
                (None, None) => return Err(Misuse::flag(n::O_ISSUER, galeed_cli::out::Said::Missing)),
            };
            answer(issued, |i| rr::dues_listing(&i, now))
        }
        _ => {
            let Some((d, a)) = me else { return Err(Misuse::flag(n::O_DATA, galeed_cli::out::Said::Missing)) };
            let got = match rr::is_judge(d, a) {
                true => match desk_as(o, d) {
                    Ok(mut sh) => crate::publish::covered::cases_of(&mut sh, w),
                    Err(r) => return r,
                },
                false => crate::publish::covered::guild_cases(d, a, w),
            };
            answer(got, |c| c.face())
        }
    }
}

fn whole_table(wire: &galeed_chain::nodes::Nodes, names: &[String]) -> Vec<(String, galeed_chain::consensus::Served)> {
    use galeed_chain::consensus::{chain_ids_for, line_of, Served};
    let first = chain_ids_for(wire, names, None);
    let mut waited = false;
    for (name, _) in first.iter().filter(|(_, s)| *s == Served::Pending) {
        if let (Some(line), Some((_, mut ep))) = (line_of(&wire.place(name)), wire.channels(std::slice::from_ref(name)).into_iter().next()) {
            let _ = line.waited(ep.as_mut());
            waited = true;
        }
    }
    if waited {
        chain_ids_for(wire, names, None)
    } else {
        first
    }
}

fn node_answers(w: &crate::publish::Wire, aliases: &[String], served: &[(String, galeed_chain::consensus::Served)], aside: &[String]) -> Value {
    use galeed_chain::consensus::Served;
    let urls: Vec<&str> = w.endpoint.split(crate::endpoints::SEP).map(str::trim).filter(|x| !x.is_empty()).collect();
    Value::Arr(
        aliases
            .iter()
            .enumerate()
            .map(|(i, alias)| {
                let node = urls.get(i).map_or_else(|| alias.clone(), |u| galeed_net::sayable(u));
                let answer = served.iter().find(|(n, _)| n == alias).map(|(_, a)| a.clone()).unwrap_or(Served::Pending);
                let pending = || s(&galeed_chain::errors::ChainError::of(&node, galeed_chain::judge::Missing::Trouble(galeed_chain::consensus::chain_pending())).said().1);
                let (chain, compared, said) = match answer {
                    Served::Said(c) if c == w.chain_id && aside.contains(alias) => (Value::Int(c), false, pending()),
                    Served::Said(c) if c == w.chain_id => (Value::Int(c), true, Value::Null),
                    Served::Said(c) => (Value::Int(c), false, s(&galeed_chain::errors::ChainError::of(&node, galeed_chain::judge::Missing::Trouble(galeed_chain::consensus::wrong_chain(w.chain_id, c))).said().1)),
                    Served::Silent(t) => (Value::Null, false, s(&galeed_chain::errors::ChainError::of(&node, galeed_chain::judge::Missing::Trouble(t)).said().1)),
                    Served::Pending => (Value::Null, false, pending()),
                };
                cmd::obj(vec![(n::K_ENDPOINT, s(&node)), (n::K_CHAIN, chain), (n::K_COMPARED, Value::Bool(compared)), (n::K_SAID, said)])
            })
            .collect(),
    )
}

fn with_member(v: Value, key: &str, member: Value) -> Value {
    match v {
        Value::Obj(mut m) => {
            m.push((key.to_string(), member));
            Value::Obj(m)
        }
        other => other,
    }
}

fn done(mut members: Vec<(&str, Value)>) -> Verb {
    members.push((n::K_OK, Value::Bool(true)));
    Ok(cmd::obj(members))
}

fn unqueried(sh: &crate::state::Shell) -> Option<Verb> {
    let left = sh.cases_unqueried.saturating_sub(sh.cases_unqueried_off);
    (left > 0).then(|| rule(crate::lang::with_detail(crate::desk_fault::Name::ChainUnreadable.as_str(), left)))
}

fn unread_chains(sh: &crate::state::Shell) -> (&'static str, Value) {
    (n::K_UNREAD_ON, crate::publish::covered::unread_face(&sh.chains_unread.iter().map(|(c, _, why)| (*c, why.clone())).collect::<Vec<_>>()))
}

const CURRENT_IS: &str = "current=";

fn rule(said: impl AsRef<str>) -> Verb {
    let said = said.as_ref();
    let (name, detail) = match said.split_once(crate::lang::DETAIL_JOIN) {
        Some((head, tail)) => (head, Some(tail).filter(|t| !t.is_empty())),
        None => (said, None),
    };
    let network = crate::desk_fault::Fault::of(name.to_string()).is_network() || name == galeed_casepost::post::E_UNSENT;
    let mut more = detail.map(|d| vec![(n::K_DETAIL, cmd::s(d))]).unwrap_or_default();
    let reason = if network {
        Reason::Read
    } else if name == n::R_ALREADY_SUCCEEDED {
        let current = detail.into_iter().flat_map(|d| d.split(crate::lang::DETAIL_JOIN)).find_map(|part| part.strip_prefix(CURRENT_IS));
        more.extend(current.map(|c| (n::K_CURRENT, cmd::s(c))));
        Reason::AlreadySucceeded
    } else if name == n::R_KEY_RETIRED {
        more = detail.map(|a| vec![(n::K_ADDRESS, cmd::s(a))]).unwrap_or_default();
        Reason::KeyRetired
    } else if name == n::R_NONCE_GAP || name == crate::moves::R_REQUEST_GAP {
        let (gap, to) = detail.and_then(|d| d.split_once(crate::moves::GAP_OF)).map_or((detail, None), |(gap, to)| (Some(gap), Some(to)));
        let more = [(n::K_DETAIL, gap), (n::RD_TO, to)].into_iter().filter_map(|(k, v)| Some((k, cmd::s(v?)))).collect();
        return Ok(cmd::refused(Reason::NonceGap, more));
    } else {
        Reason::DeskRule
    };
    Ok(cmd::refused_by(reason, name, more))
}

fn figured(got: Result<crate::publish::referral::Figures, String>) -> Verb {
    figured_with(got, |_| Vec::new())
}

fn figured_with(got: Result<crate::publish::referral::Figures, String>, more: impl FnOnce(&crate::publish::referral::Figures) -> Vec<(&'static str, Value)>) -> Verb {
    answer(got, |f| [vec![(n::K_SENT, Value::Int(f.sends as u64)), (n::K_GAS, s(&f.wei.to_string())), (n::K_FELL_BACK, Value::Bool(f.fell_back)), (n::K_EARLIER, Value::Int(f.earlier as u64))], more(&f)].concat())
}

fn acceptance_set(set: &[(String, bool)]) -> Vec<(&'static str, Value)> {
    if set.is_empty() {
        return Vec::new();
    }
    vec![(n::K_ACCEPTANCE_SET, Value::Arr(set.iter().map(|(quote, on)| cmd::obj(vec![(n::K_AUTO_ACCEPT, Value::Bool(*on)), (n::K_QUOTE_KEY, s(quote))])).collect()))]
}

fn answer<T>(got: Result<T, String>, facts: impl FnOnce(T) -> Vec<(&'static str, Value)>) -> Verb {
    match got {
        Ok(x) => done(facts(x)),
        Err(e) => rule(e),
    }
}

fn s(x: &str) -> Value {
    cmd::s(x)
}

fn book_face(w: &(String, String)) -> Value {
    cmd::obj(vec![(n::K_ADDRESS, Value::Str(w.0.clone())), (n::K_LABEL, Value::Str(w.1.clone()))])
}

fn none<T>(_: T) -> Vec<(&'static str, Value)> {
    Vec::new()
}

fn job(j: crate::work::Job) -> Verb {
    Ok(face(&crate::work::run(j)))
}

pub fn face(got: &crate::work::Done) -> Value {
    finished(crate::publish::referral::chains_face(match got {
        crate::work::Done::Ok(crate::work::Outcome::Signed { followed, .. }) if !followed.is_empty() => crate::moves::carried_face(face_of(got), followed),
        _ => face_of(got),
    }))
}

fn align_next(v: Value) -> Value {
    if crate::moves::owed_on_of(&v).is_empty() {
        return v;
    }
    galeed_cli::out::tell(crate::lang::t(crate::lang::Key::PublishAlignNext));
    cmd::with(v, n::K_NEXT, s(&format!("{} --{} on", n::A_CHAIN_ALIGN, n::O_FIX)))
}

pub fn finished(v: Value) -> Value {
    if v.get(n::K_OK) != Some(&Value::Bool(true)) {
        return v;
    }
    let mut items = Vec::new();
    unfinished(&v, n::K_OK, &mut items);
    galeed_cli::codes_own::undone(items, v)
}

fn unfinished(v: &Value, at: &str, items: &mut Vec<(String, Value)>) {
    let Value::Obj(m) = v else { return };
    if let Some(why) = v.get(galeed::answer::REFUSED).and_then(Value::as_str) {
        items.push((at.to_string(), ruled(why)));
    }
    chains_left(v, items);
    if v.get(n::K_LANDED) == Some(&Value::Bool(false)) && v.get(n::K_ACCEDE).and_then(|a| a.get(n::K_OK)) == Some(&Value::Bool(true)) {
        items.push((n::K_ACCEDE.to_string(), cmd::refused(Reason::Receipt, vec![])));
    }
    for (k, x) in m {
        match x {
            Value::Obj(_) if x.get(n::K_OK) == Some(&Value::Bool(false)) => items.push((k.clone(), ruled(&undone_why(x)))),
            Value::Obj(_) => unfinished(x, k, items),
            _ => {}
        }
    }
}

fn undone_why(x: &Value) -> String {
    let named = [n::K_TOKEN, n::K_REASON].iter().any(|k| x.get(k).is_some());
    let told = [n::K_WHY, n::K_SAYS].iter().find_map(|k| x.get(k).and_then(Value::as_str).filter(|w| !w.is_empty()));
    match told {
        Some(why) if !named => why.to_string(),
        _ => crate::publish::says_of(x),
    }
}

fn aligned_left(gate: &Value) -> Vec<(String, Value)> {
    let rows = |k: &str| match gate.get(k) {
        Some(Value::Arr(a)) => a.clone(),
        _ => Vec::new(),
    };
    let what = |r: &Value| format!("{}/{}", r.get("chain").and_then(Value::as_int).unwrap_or(0), r.get("item").and_then(Value::as_str).unwrap_or_default());
    let why = |r: &Value| r.get("why").and_then(Value::as_str).filter(|w| !w.is_empty()).unwrap_or(crate::align::R_LEFT).to_string();
    let failed: Vec<(String, Value)> = rows("sent").iter().filter(|r| r.get(n::K_OK) == Some(&Value::Bool(false))).map(|r| (what(r), ruled(&why(r)))).collect();
    if !failed.is_empty() {
        return failed;
    }
    rows("rows").iter().filter(|r| r.get("state").and_then(Value::as_str) != Some(crate::align::Have::In.word())).map(|r| (what(r), ruled(&why(r)))).collect()
}

fn chains_left(v: &Value, items: &mut Vec<(String, Value)>) {
    let chain = |r: &Value| match r.get("chain").or_else(|| r.get(n::K_CHAIN)) {
        Some(Value::Int(c)) => c.to_string(),
        _ => String::new(),
    };
    let why = |r: &Value| r.get("why").and_then(Value::as_str).filter(|w| !w.is_empty()).unwrap_or(crate::align::R_LEFT).to_string();
    match (v.get(crate::moves::K_CHAINS), v.get(crate::moves::K_OWED_ON)) {
        (Some(Value::Arr(rows)), _) => items.extend(rows.iter().filter(|r| matches!(r.get("state").and_then(Value::as_str), Some("owed" | "absent"))).map(|r| (chain(r), ruled(&why(r))))),
        (_, Some(Value::Arr(owed))) => items.extend(owed.iter().map(|r| match r {
            Value::Int(c) => (c.to_string(), ruled(crate::align::R_LEFT)),
            other => (chain(other), ruled(&why(other))),
        })),
        _ => {}
    }
}

fn short(v: Value, said: &str) -> Value {
    kept_in(v, rule(said).unwrap_or_else(|m| cmd::refused(m.reason, vec![])))
}

fn kept_in(v: Value, refusal: Value) -> Value {
    let Value::Obj(mut out) = refusal else { return refusal };
    if let Value::Obj(m) = v {
        for (k, x) in m {
            if !out.iter().any(|(o, _)| *o == k) {
                out.push((k, x));
            }
        }
    }
    Value::Obj(out)
}

fn saved(v: Value) -> Value {
    if v.get(n::K_OK) != Some(&Value::Bool(true)) {
        return v;
    }
    let items: Vec<(String, Value)> = match v.get(n::K_ROWS) {
        Some(Value::Arr(rows)) => rows
            .iter()
            .filter(|r| r.get(n::K_OK) == Some(&Value::Bool(false)))
            .map(|r| {
                let token = r.get(n::K_TOKEN).and_then(Value::as_str).unwrap_or_default();
                let said = match r.get(n::K_DETAIL).and_then(Value::as_str).filter(|d| !d.is_empty()) {
                    Some(d) => crate::lang::with_detail(token, d),
                    None => token.to_string(),
                };
                (r.get("manifest").and_then(Value::as_str).unwrap_or_default().to_string(), ruled(&said))
            })
            .collect(),
        _ => Vec::new(),
    };
    galeed_cli::codes_own::undone(items, v)
}

fn paid_rows(rows: Vec<Value>) -> Verb {
    let items: Vec<(String, Value)> = rows
        .iter()
        .filter(|r| r.get(n::K_OK) == Some(&Value::Bool(false)) && r.get(n::K_SKIPPED) != Some(&Value::Bool(true)) && !matches!(r.get(n::K_TOKEN).and_then(Value::as_str), Some(t) if t == crate::publish::R_NOTHING_CLAIMABLE || t == n::D_ALREADY_REGISTERED))
        .map(|r| (r.get(n::K_CONTRACT).and_then(Value::as_str).unwrap_or_default().to_string(), ruled(&crate::publish::says_of(r))))
        .collect();
    Ok(galeed_cli::codes_own::undone(items, done(vec![(n::K_ROWS, Value::Arr(rows))])?))
}

fn filled_answer(got: Result<(usize, Vec<(u64, usize)>), String>) -> Verb {
    let (filled, on) = match got {
        Ok(x) => x,
        Err(e) => return rule(e),
    };
    let left = |u: usize| crate::lang::with_detail(crate::desk_fault::Name::ChainUnreadable.as_str(), &u.to_string());
    let v = done(vec![(n::K_FILLED, Value::Int(filled as u64)), (n::K_UNREAD_ON, crate::publish::covered::unread_face(&on.iter().map(|(c, u)| (*c, left(*u))).collect::<Vec<_>>()))])?;
    Ok(match on.iter().map(|(_, u)| u).sum::<usize>() {
        0 => v,
        u => short(v, &left(u)),
    })
}

fn kits_answer(m: Vec<(&str, Value)>, owed: usize, detail: Option<&str>) -> Verb {
    let v = done(m)?;
    Ok(match detail {
        Some(why) if owed > 0 => short(v, why),
        _ => v,
    })
}

fn warned(doc: &[u8]) -> Vec<(&'static str, Value)> {
    let words: Vec<String> = match galeed::json::read_open(doc) {
        Some(Value::Arr(a)) => a.iter().filter_map(Value::as_str).map(str::to_string).collect(),
        _ => Vec::new(),
    };
    let behind = words.iter().find_map(|w| w.strip_prefix(n::D_VERSION_UNPLACED)?.strip_prefix(':'));
    let names = words.iter().map(|w| if w.starts_with(n::D_VERSION_UNPLACED) { s(n::D_VERSION_UNPLACED) } else { s(w) }).collect();
    let mut m = vec![(n::K_WARNINGS, Value::Arr(names))];
    if let Some(guild) = behind {
        m.extend([(n::K_NEXT, s(n::V_GUILD_JOIN)), (n::K_GUILD, s(guild))]);
    }
    m
}

fn face_of(got: &crate::work::Done) -> Value {
    let said = |v: Verb| v.unwrap_or_else(|m| cmd::refused(m.reason, vec![]));
    said(match got {
        crate::work::Done::Ok(crate::work::Outcome::Signed { what: crate::work::SignedKind::RuleSeat, step, hash, doc, .. }) if step.ok => {
            let mut m = vec![(n::K_ENTRY_ID, s(&step.entry_id)), (n::K_HASH, s(hash)), (n::K_SAYS, s(&step.says))];
            m.extend(warned(doc));
            if let Some(left) = crate::publish::rule_left(&step.says) {
                let tx = step.says.split_once(" · ").map_or("", |(tx, _)| tx);
                m.extend([(galeed::answer::REFUSED, s(left)), (n::K_LANDED, Value::Bool(true)), (n::K_TX_HASH, s(tx))]);
                if left.starts_with(crate::publish::KIT_NOT_KEPT) {
                    m.retain(|(k, _)| *k != n::K_NEXT);
                    m.push((n::K_NEXT, s(n::NEXT_RERUN)));
                }
            }
            done(m)
        }
        crate::work::Done::Ok(crate::work::Outcome::Signed { what: crate::work::SignedKind::ResignSeat, step, hash, doc, .. }) if step.ok => {
            done([vec![(n::K_ENTRY_ID, s(&step.entry_id)), (n::K_HASH, s(hash)), (n::K_SAYS, s(&step.says))], if doc.is_empty() { Vec::new() } else { warned(doc) }].concat())
        }
        crate::work::Done::Ok(crate::work::Outcome::Signed { what: crate::work::SignedKind::RotateKey | crate::work::SignedKind::Accede, step, hash, doc, .. }) if step.ok => {
            done(vec![(n::K_ENTRY_ID, s(&step.entry_id)), (n::K_HASH, s(hash)), (K_MOVE, galeed::json::read_open(doc).unwrap_or(Value::Null)), (n::K_SAYS, s(&step.says))])
        }
        crate::work::Done::Ok(crate::work::Outcome::Signed { what: crate::work::SignedKind::EthSend, step, hash, doc, .. }) if step.ok && crate::ethsend::earlier_in(doc) => {
            done(vec![(crate::ethsend::K_EARLIER, Value::Bool(true)), (n::K_ENTRY_ID, s(&step.entry_id)), (n::K_HASH, s(hash)), (n::K_SAYS, s(&step.says))])
        }
        crate::work::Done::Ok(crate::work::Outcome::Signed { what: crate::work::SignedKind::Sweep, step, hash, doc, .. }) if step.ok => {
            done(vec![(n::K_HASH, s(hash)), (n::K_SWEPT, galeed::json::read_open(doc).unwrap_or(Value::Null)), (n::K_SAYS, s(&step.says))])
        }
        crate::work::Done::Ok(crate::work::Outcome::Signed { what: crate::work::SignedKind::ReferralDeclare | crate::work::SignedKind::ReferralClient | crate::work::SignedKind::ReferralPublish | crate::work::SignedKind::ReferralClientPublish | crate::work::SignedKind::DuesPublish, step, hash, doc, .. }) if step.ok => {
            let facts: Vec<(String, Value)> = match galeed::json::read_open(doc) {
                Some(Value::Obj(m)) => m,
                _ => Vec::new(),
            };
            let mut m: Vec<(&str, Value)> = vec![(n::K_ENTRY_ID, s(&step.entry_id)), (n::K_HASH, s(hash)), (n::K_SAYS, s(&step.says))];
            m.extend(facts.iter().filter(|(k, _)| k != n::K_WORD).map(|(k, v)| (k.as_str(), v.clone())));
            done(m)
        }
        crate::work::Done::Ok(crate::work::Outcome::Signed { what: crate::work::SignedKind::JoinGuild(_), step, hash, doc, .. }) if step.ok && !doc.is_empty() => {
            done(vec![(n::K_ENTRY_ID, s(&step.entry_id)), (n::K_HASH, s(hash)), (n::K_SAYS, s(&step.says)), (K_JUDGE_DOC, galeed::json::read_open(doc).unwrap_or(Value::Null))])
        }
        crate::work::Done::Ok(crate::work::Outcome::Signed { what: crate::work::SignedKind::Withdraw, step, hash, doc, .. }) if step.ok && !doc.is_empty() => {
            done(vec![(n::K_ENTRY_ID, s(&step.entry_id)), (n::K_HASH, s(hash)), (n::K_SAYS, s(&step.says))].into_iter().chain([n::K_DECLARED, n::K_EARLIER, crate::publish::settling::K_PAID, crate::publish::settling::K_SETTLED].into_iter().filter_map(|k| Some((k, galeed::json::read_open(doc)?.get(k)?.clone())))).collect())
        }
        crate::work::Done::Ok(crate::work::Outcome::Signed { what: crate::work::SignedKind::SplitRelease, step, hash, doc, .. }) if step.ok => {
            let rows = galeed::json::read_open(doc).and_then(|d| d.get(n::K_ROWS).cloned()).unwrap_or(Value::Null);
            done(vec![(n::K_HASH, s(hash)), (n::K_ROWS, rows), (n::K_SAYS, s(&step.says))])
        }
        crate::work::Done::Ok(crate::work::Outcome::Signed { what: crate::work::SignedKind::OpenSealed, step, hash, doc, .. }) if !doc.is_empty() => {
            let rows = galeed::json::read_open(doc).unwrap_or(Value::Null);
            if step.ok {
                done(vec![(n::K_ENTRY_ID, s(&step.entry_id)), (n::K_HASH, s(hash)), (n::K_SAYS, s(&step.says)), (n::K_ROWS, rows)])
            } else {
                rule(&step.says).map(|v| cmd::with(v, n::K_ROWS, rows))
            }
        }
        crate::work::Done::Ok(crate::work::Outcome::Signed { step, hash, .. }) if step.ok => match crate::roster::sent_of_line(hash) {
            Some(sent) => done(vec![(n::K_ENTRY_ID, s(&step.entry_id)), (n::K_HASH, s(&sent_hash(&sent.face))), (n::K_SENT, sent.face.clone()), (crate::roster::key::CALLS, sent.calls.as_deref().map_or(Value::Null, s)), (n::K_SAYS, s(&step.says))]),
            None => done(vec![(n::K_ENTRY_ID, s(&step.entry_id)), (n::K_HASH, s(hash)), (n::K_SAYS, s(&step.says))]),
        },
        crate::work::Done::Ok(crate::work::Outcome::Signed { step, .. }) if !step.entry_id.is_empty() => rule(&step.says).map(|v| cmd::with(v, n::K_ENTRY_ID, s(&step.entry_id))),
        crate::work::Done::Ok(crate::work::Outcome::Signed { step, .. }) => rule(&step.says),
        crate::work::Done::Ok(crate::work::Outcome::Desk(dd)) if dd.ok => {
            let files = Value::Arr(dd.files.iter().map(|f| s(&f.display().to_string())).collect());
            done(vec![(n::K_SAYS, s(&dd.says)), (n::K_GATE, dd.gate.clone().unwrap_or(Value::Null)), (n::K_FILES, files)])
        }
        crate::work::Done::Ok(crate::work::Outcome::Desk(dd)) if matches!(dd.what, crate::work::DeskWhat::Align) && dd.gate.as_ref().is_some_and(|g| !aligned_left(g).is_empty()) => {
            let gate = dd.gate.clone().unwrap_or(Value::Null);
            Ok(galeed_cli::codes_own::undone(aligned_left(&gate), cmd::obj(vec![(n::K_OK, Value::Bool(false)), (n::K_GATE, gate.clone())])))
        }
        crate::work::Done::Ok(crate::work::Outcome::Desk(dd)) if dd.gate.is_some() || matches!(dd.what, crate::work::DeskWhat::Align | crate::work::DeskWhat::Carry) => rule(&dd.says).map(|v| cmd::with(v, n::K_GATE, dd.gate.clone().unwrap_or(Value::Null))),
        crate::work::Done::Ok(crate::work::Outcome::Desk(dd)) => rule(&dd.says),
        crate::work::Done::Ok(crate::work::Outcome::Read(_)) => rule(R_NOT_A_STEP),
        crate::work::Done::Refused(r) => rule(r.name()),
        crate::work::Done::Broke(why) => rule(crate::lang::with_detail(R_BROKE, why)),
    })
}

fn check_only(o: &Opts) -> Result<bool, Misuse> {
    o.on(n::O_CHECK_ONLY)
}


pub const K_FEE_FALLBACK: &str = "feeFallback";

pub const K_MOVE: &str = "move";


fn new_key(o: &Opts, d: &std::path::Path) -> Result<crate::moves::NewKey, Misuse> {
    match (o.get(n::O_TO), o.get(n::O_TO_KEY_FILE), o.get(n::O_REQUEST)) {
        (Some(_), None, None) => Ok(crate::moves::NewKey::Held(crate::account::Signer::of(d, &address(o, n::O_TO)?))),
        (None, Some(k), None) => crate::account::Signer::held(d, &cmd::key_bytes(k)?).map(crate::moves::NewKey::Held).ok_or_else(|| Misuse::flag(n::O_TO_KEY_FILE, galeed_cli::out::Said::NotShape)),
        (None, None, Some(r)) if o.get(n::O_OUT).is_some() => Ok(crate::moves::NewKey::Declared(cmd::read(r)?)),
        (None, None, Some(r)) => Ok(crate::moves::NewKey::Request(cmd::read(r)?)),
        _ => Err(Misuse::flags(&[n::O_TO, n::O_TO_KEY_FILE, n::O_REQUEST], galeed_cli::out::Said::OneOf)),
    }
}

fn out_of(o: &Opts) -> Result<Option<std::path::PathBuf>, Misuse> {
    o.get(n::O_OUT).map(|a| cmd::path(a)).transpose()
}

fn sent_hash(face: &Value) -> String {
    let at = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).map(str::to_string);
    at(face, n::K_TX_HASH)
        .or_else(|| face.get(n::K_SENT).and_then(|x| at(x, n::K_TX_HASH)))
        .or_else(|| at(face, n::K_PROPOSAL_HASH))
        .unwrap_or_default()
}

pub fn endpoints_asked(o: &Opts, chain_of: impl FnOnce(&str) -> u64) -> Result<(String, Value), Misuse> {
    let nodes: Vec<String> = o.many(n::O_RPC).iter().map(|v| cmd::text(v).map(str::to_string)).collect::<Result<_, _>>()?;
    let start = o.get(n::O_START_BLOCK).map(|v| cmd::int(v)).transpose()?;
    let root = given_root(o)?;
    if nodes.iter().any(|u| !u.trim().is_empty()) == o.on(n::O_CLEAR)? {
        return Err(Misuse::flags(&[n::O_RPC, n::O_CLEAR], galeed_cli::out::Said::OneOf));
    }
    let chain = chain_of(&root);
    Ok((root, crate::endpoints::table(chain, &nodes, start)))
}

pub(crate) fn endpoints_chain(o: &Opts, home: Option<u64>) -> Result<Option<u64>, Misuse> {
    match o.get(n::O_CHAIN) {
        Some(c) if home.is_none() => cmd::int(c).map(Some),
        Some(_) => cmd::chain(o).map(Some),
        None => Ok(home),
    }
}

fn said_or_named(o: &Opts, d: &std::path::Path, me: &str) -> Result<Result<u64, Value>, Misuse> {
    let account = crate::account::root_of(d, me);
    let found = endpoints_chain(o, crate::endpoints::home_chain(d, &account))?;
    Ok(chain_taken(found).ok_or_else(|| ruled(galeed_cli::chain::R_CHAIN_UNSET)))
}

pub(crate) fn chain_taken(found: Option<u64>) -> Option<u64> {
    found
}




fn account_now(d: &std::path::Path) -> Option<String> {
    crate::register::view().ok().and_then(|v| crate::identity::now_row(&v)).and_then(|(row, seat)| row.current(seat)).map(|a| crate::account::root_of(d, &a.hex()))
}

pub fn given_of(o: &Opts) -> Result<crate::align::Given, Misuse> {
    let split = |flag: &'static str| -> Result<Vec<(String, String)>, Misuse> {
        o.many(flag)
            .iter()
            .map(|e| match cmd::text(e)?.split_once('=') {
                Some((a, b)) if !a.trim().is_empty() && !b.trim().is_empty() => Ok((a.trim().to_ascii_lowercase(), b.trim().to_ascii_lowercase())),
                _ => Err(Misuse::flag(flag, galeed_cli::out::Said::NotShape)),
            })
            .collect()
    };
    let from_blocks = split(n::O_STANDARD_FROM_BLOCK)?
        .into_iter()
        .map(|(code, block)| block.parse::<u64>().ok().and_then(crate::align::FromBlock::of).map(|b| (code, b)).ok_or_else(|| Misuse::flag(n::O_STANDARD_FROM_BLOCK, galeed_cli::out::Said::NotShape)))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(crate::align::Given { from_blocks, venues: split(n::O_VENUE_ADDRESS)?, tokens: split(n::O_TOKEN_ADDRESS)? })
}

fn token_chain(o: &Opts, d: &std::path::Path) -> Result<Result<u64, Value>, Misuse> {
    let account = account_now(d);
    if o.get(n::O_CHAIN).is_some() {
        let home = account.as_deref().and_then(|a| crate::endpoints::home_chains(d, a)).unwrap_or_default();
        let said = cmd::chain_in(o, &home)?;
        return Ok(Ok(chain_taken(Some(said)).unwrap_or(said)));
    }
    Ok(crate::tokens::chain_of(d, account.as_deref()).map_err(|r| ruled(&r)))
}

fn say_chain(o: &Opts, d: &std::path::Path, me: &str, chain: u64) -> Result<Result<Option<crate::endpoints::Kept>, Value>, Misuse> {
    let account = crate::account::root_of(d, me);
    if o.get(n::O_CHAIN).is_none() || crate::endpoints::home_chain(d, &account).is_some() {
        return Ok(Ok(None));
    }
    if o.many(n::O_RPC).is_empty() {
        return Ok(Err(ruled(galeed_cli::chain::R_CHAIN_UNSET)));
    }
    let (_, section) = endpoints_asked(o, |_| chain)?;
    let kept = match crate::endpoints::keep(d, &account) {
        Ok(k) => k,
        Err(why) => return Ok(Err(cmd::with(ruled(crate::endpoints::OTHER_CHAIN), n::K_DETAIL, s(&why)))),
    };
    if let Err(why) = crate::endpoints::write(d, &account, &section) {
        return Ok(Err(cmd::with(ruled(crate::endpoints::OTHER_CHAIN), n::K_DETAIL, s(&why))));
    }
    Ok(Ok(Some(kept)))
}

pub fn handed(got: Result<crate::archive::Head, crate::actions::Refusal>, out: &std::path::Path) -> Verb {
    let id = galeed_cli::handoff::read_file(out).map(|(_, note)| note.id.hex()).unwrap_or_default();
    answer(got.map_err(|r| r.name()), |h| vec![(n::K_ENTRIES, Value::Int(h.entries as u64)), (n::K_HANDOFF, s(&id)), (n::K_PATH, s(&out.display().to_string()))])
}

pub fn received(got: Result<crate::archive::Received, crate::actions::Refusal>) -> Verb {
    answer(got.map_err(|r| r.name()), |r| vec![(n::K_ENTRIES, Value::Int(r.entries as u64)), (n::K_MACHINE, s(&r.machine))])
}

fn left_after(d: &std::path::Path, who: &str) -> Option<crate::restorex::State> {
    crate::pen::standing_after(d, who).unwrap_or(Some(crate::restorex::State::Unfetched))
}

fn taken(d: &std::path::Path, got: Result<crate::archive::Received, crate::actions::Refusal>) -> Verb {
    let left = got.as_ref().ok().and_then(|r| left_after(d, &r.account));
    received(got).map(|a| crate::cli_build::told_over(a, left.as_ref()))
}

pub fn ruled(name: &str) -> Value {
    rule(name).unwrap_or_else(|m| cmd::refused(m.reason, vec![]))
}

pub const R_NETWORK_FIXED: &str = galeed_cli::chain::R_NETWORK_FIXED;

pub const CHAIN_VERBS: [&str; 5] = [n::A_CHAIN_LIST, n::A_CHAIN_TEST, n::A_CHAIN_ADD, n::A_CHAIN_REMOVE, n::A_CHAIN_ALIGN];

pub fn network_fixed(verb: &str, o: &Opts, home: Option<u64>, set: &[u64], kept: &[galeed_seal::ground::Chain]) -> Result<Option<Value>, Misuse> {
    use galeed_cli::chain;
    if CHAIN_VERBS.contains(&verb) {
        return Ok(None);
    }
    let text = |f: &'static str| o.get(f).map(|v| cmd::text(v).map(str::trim)).transpose();
    let named_chain = galeed_cli::verbs_own::said_chain(text(n::O_CHAIN)?, text(n::O_ISSUER)?.or(text(n::O_GUILD)?)).ok().flatten();
    let judged_by_the_home = crate::cli_family::VERBS.contains(&verb);
    if let Some(c) = named_chain.filter(|c| !judged_by_the_home && set.len() > 1 && !set.contains(c)) {
        return Ok(Some(ruled(&crate::lang::with_detail(crate::align::R_NOT_ADDED, c))));
    }
    if !chain::FIXED {
        return Ok(None);
    }
    let row = named_chain.filter(|c| set.contains(c)).or(home).or(named_chain).unwrap_or(chain::first().id);
    if home.is_none() && chain::row(row).is_none() && matches!(verb, n::A_REGISTRY_SAVE | n::A_ENDPOINTS_SET) {
        return root_checked(o, row);
    }
    let elsewhere = |c: u64| chain::row(c).is_none() || home.is_some_and(|h| h != c);
    let other = named_chain.is_some_and(|c| !judged_by_the_home && home.is_some_and(|h| h != c) && !set.contains(&c))
        || chain::other_network_kept(row, text(n::O_REGISTRY)?, text(n::O_START_BLOCK)?, kept)?
        || match verb {
            n::A_NETWORK_CHOOSE => text(n::O_NAME)?.is_some_and(|name| crate::deploy::named(name).map_or(true, |d| elsewhere(d.chain_id))),
            n::A_AUDIT_BASIS => named_chain.is_some_and(|c| !set.contains(&c) && elsewhere(c)),
            _ => false,
        };
    Ok(other.then(|| ruled(R_NETWORK_FIXED)))
}

fn book_given(o: &Opts, chain: u64) -> Result<Option<[u8; 20]>, Misuse> {
    if galeed::literals::succession_book(chain).is_some() {
        return Ok(None);
    }
    let typed = o.get(n::O_BOOK_ADDRESS).map(|b| cmd::text(b).map(str::to_string)).transpose()?;
    let at = typed.unwrap_or_else(|| crate::own::prefilled(crate::own::Contract::Book, Some(chain)));
    crate::key::Address::parse(&at).map(|a| Some(a.0)).ok_or_else(|| Misuse::flag(n::O_BOOK_ADDRESS, galeed_cli::out::Said::NotHex20))
}

fn root_checked(o: &Opts, chain: u64) -> Result<Option<Value>, Misuse> {
    let nodes: Vec<String> = o.many(n::O_RPC).iter().map(|u| cmd::text(u).map(|u| u.trim().to_string())).collect::<Result<_, _>>()?;
    if nodes.is_empty() {
        return Ok(None);
    }
    let registry = o.get(n::O_REGISTRY).map(|r| cmd::text(r).and_then(|r| crate::key::Address::parse(r).map(|a| a.0).ok_or_else(|| Misuse::flag(n::O_REGISTRY, galeed_cli::out::Said::NotHex20)))).transpose()?;
    let book = book_given(o, chain)?;
    let from_block = o.get(n::O_START_BLOCK).map(|b| cmd::int(b)).transpose()?.unwrap_or(0);
    let root = galeed_cli::vault_own::Root { chain, nodes, registry, from_block, book };
    Ok(crate::own::root_checked(&root).err().map(|f| crate::cli_family::fault_answer(&f)))
}

pub const PRESSES: &[&str] = &[n::A_SUCCESSION_ACCEDE, n::A_SUCCESSION_REQUEST, n::A_SUCCESSION_SWEEP, n::A_AMANAH_STATUS, n::A_EXIT_NOTE, n::A_COMPLAINT_ANCHOR, n::A_SEAT_REPORT_SEND, n::A_PAPERS_ABANDON, n::A_PAPERS_REPORT_COMMIT, n::A_PAPERS_SERVICE_MIGRATE, n::V_VENUE_ACCEPT, n::V_VENUE_ADVANCE, n::V_VENUE_PAYOUT, n::V_VENUE_WITHDRAW, n::V_SPLIT_RELEASE, n::V_VENUE_RESIGN, n::V_VENUE_RULE, n::V_JUDGE_SUCCEED, n::V_RESEND, n::V_GUILD_JOIN, n::V_GUILD_LEAVE, n::R_PUBLISH_VERB, n::R_RETIRE_VERB, n::R_RESUME_VERB, n::R_SUCCEED_VERB, n::P_ENGAGE_VERB, n::R_PROPOSAL_EXECUTE_VERB, n::P_SERVICE_PUBLISH, n::A_OPEN_SEALED, n::V_COVENANT_PUBLISH, n::V_GUILD_CARD_PUBLISH, n::P_PASS_SIGN, n::A_PAPERS_REPORT_PACK, n::P_REFUSAL_SIGN, n::V_REFERRAL_DECLARE, n::V_REFERRAL_PUBLISH, n::V_REFERRAL_CLIENT_ADD, n::V_DUES_DECLARE, n::A_CHAIN_ADD, n::A_CHAIN_ALIGN, n::A_CHAIN_BRIDGE, n::A_CHAIN_BRIDGE_NEXT, n::A_WALLET_SEND];

pub fn presses(verb: &str) -> bool {
    PRESSES.contains(&verb)
}

pub const RUNS: &[&str] = &[n::V_AMANAH_PUBLISH];

pub const KERNEL_RUNS: &[&str] = &[n::V_JUDGE_DOC_PUBLISH, n::V_CLEAR_DELEGATION, n::A_PANEL_DRAW, n::V_ROUTER_DEPLOY];

pub const R_NO_STUDIO_DRAFT: &str = "studio.no-draft";

fn ask_of(o: &Opts) -> Result<crate::company::Ask, Misuse> {
    match o.get(n::O_ASK).map(|a| cmd::text(a)).transpose()? {
        None | Some("export") => Ok(crate::company::Ask::Export),
        Some("anyway") => Ok(crate::company::Ask::ExportAnyway),
        Some("draft") => Ok(crate::company::Ask::Draft),
        Some(_) => Err(Misuse::flag(n::O_ASK, galeed_cli::out::Said::OneOf)),
    }
}

pub enum Press {
    Sign(crate::work::Signing),
    Desk(crate::work::DeskJob),
}

fn built(a: &std::ffi::OsString) -> Result<Value, Verb> {
    let build = cmd::read_json(a).map_err(Err)?;
    let bytes = build.get(n::K_DOC_BYTES).and_then(Value::as_str).map(galeed::hexform::decode_form).filter(|b| !b.is_empty());
    bytes.and_then(|b| galeed::json::read_open(&b)).ok_or_else(|| Err(Misuse::flag(n::O_BUILD, galeed_cli::out::Said::NotShape)))
}

pub fn press(verb: &str, o: &Opts) -> Result<Press, Verb> {
    use crate::work::{DeskJob, Signing};
    let d = data(o).map_err(Err)?;
    let signer = signer_of(o, &d).map_err(Err)?;
    let line = || {
        crate::publish::key_gate(&signer).map_err(|r| rule(r.name()))?;
        line_of(o, &d, signer.account())
    };
    let note_line = |note: &str| {
        crate::publish::key_gate(&signer).map_err(|r| rule(r.name()))?;
        let hint = crate::inbox::find(&d, signer.account(), note).ok().and_then(|x| crate::reports::case_on_chain(&x)).map(|(c, _, _)| c);
        line_on(o, &d, signer.account(), hint)
    };
    let carrying = crate::moves::carry_of(&d, signer.account()).is_some_and(|c| c.from.eq_ignore_ascii_case(signer.key()));
    let carry_line = || if carrying { line_of(o, &d, signer.account()) } else { line() };
    let rekey_priced = |role: crate::roles::Role, new: &crate::moves::NewKey, wire: crate::publish::Wire, statement: usize| -> Verb {
        let Some(to) = new.address() else { return rule(n::R_REQUEST_FORM) };
        let taker = crate::keycost::Taker::of(new, false);
        let ask = crate::keycost::Ask { data: d.clone(), account: signer.account().to_string(), role, wire, from: signer.key().to_string(), to: to.clone(), taker, statement, republishes: role != crate::roles::Role::Guild };
        match crate::keycost::read(&ask) {
            Ok(rows) => done(vec![(n::K_GATE, cmd::obj(vec![(n::K_CHAINS, Value::Arr(rows.iter().map(crate::keycost::OnChain::face).collect())), (n::O_FROM, s(signer.key())), (n::O_TO, s(&to))]))]),
            Err(why) => rule(why),
        }
    };
    let m = |r: Result<String, Misuse>| r.map_err(Err);
    let on = |f: &'static str| o.on(f).map_err(Err);
    let at = || o.get(n::O_NOW).map(|a| cmd::int(a)).transpose().map(|t| t.unwrap_or_else(now)).map_err(Err);
    Ok(match verb {
        n::P_PASS_SIGN => {
            let note = o.req(n::O_NOTE).and_then(|a| cmd::read(a)).map_err(Err)?;
            let hash = galeed::hexform::encode(&galeed_papers::doc::doc_id(&note));
            let orders: Vec<String> = o.many(n::O_ORDER).iter().map(|x| cmd::text(x).map(str::to_string)).collect::<Result<_, _>>().map_err(Err)?;
            if orders.len() > 2 {
                return Err(Err(Misuse::flag(n::O_ORDER, galeed_cli::out::Said::NotShape)));
            }
            let (from, to) = (int(o, n::O_FROM).map_err(Err)?, int(o, n::O_TO).map_err(Err)?);
            let order = orders.first().cloned().unwrap_or_default();
            let second = orders.get(1).map(|o2| (from, to, o2.clone()));
            let dir = place_opt(o, n::O_DIR).map_err(Err)?;
            let out = galeed_cli::papers::pass_outs(o, 1 + usize::from(second.is_some())).map_err(Err)?;
            Press::Desk(DeskJob::PassIssue { note: hash, from, to, order, second, dir, zone: crate::when::zone(), out })
        }
        n::P_REFUSAL_SIGN => {
            if o.get(n::O_CURRENT).is_some() {
                return Err(Err(Misuse::flags(&[n::O_DATA, n::O_CURRENT], galeed_cli::out::Said::AtMostOne)));
            }
            let hash = |f: &'static str| o.req(f).and_then(|a| cmd::read(a)).map(|b| galeed::hexform::encode(&galeed_papers::doc::doc_id(&b))).map_err(Err);
            let (note, pass) = (hash(n::O_NOTE)?, hash(n::O_PASS)?);
            let at = cmd::moment(o, n::O_AT).map_err(Err)?;
            let place = match o.get(n::O_PLACE) {
                Some(a) => m(cmd::read_text(a))?,
                None => String::new(),
            };
            let order = m(o.get(n::O_ORDER).map(|x| cmd::text(x).map(str::to_string)).transpose().map(Option::unwrap_or_default))?;
            let photos = o.many(n::O_PHOTO).iter().map(|p| cmd::text(p).map(str::to_string)).collect::<Result<Vec<_>, _>>().map_err(Err)?;
            let out = o.get(n::O_OUT).map(|a| cmd::path(a)).transpose().map_err(Err)?;
            Press::Desk(DeskJob::Refusal { note, pass, at, place, order, photos, out })
        }
        n::A_PAPERS_REPORT_PACK => {
            let draft = match o.get(n::O_FILE) {
                Some(_) if o.get(n::O_BODY).is_some() || o.get(n::O_TEXT).is_some() => return Err(Err(Misuse::flags(&[n::O_BODY, n::O_FILE], galeed_cli::out::Said::AtMostOne))),
                Some(_) => {
                    let file = place(o, n::O_FILE).map_err(Err)?;
                    crate::reports::draft_of_file(&file).ok_or_else(|| rule(crate::reports::R_NO_BODY))?
                }
                None => {
                    let body = place(o, n::O_BODY).map_err(Err)?;
                    let note_md = match o.get(n::O_TEXT) {
                        Some(a) => m(cmd::read_text(a))?,
                        None => String::new(),
                    };
                    crate::reports::Draft { body, note_md, items: Vec::new(), recipient: None }
                }
            };
            let recipient = galeed_cli::v1::recipient_given(o).map_err(Err)?;
            let draft = crate::reports::Draft { recipient: recipient.or(draft.recipient), ..draft };
            let kit = match (o.get(n::O_KIT), place_opt(o, n::O_KIT_DIR).map_err(Err)?) {
                (Some(_), Some(_)) => return Err(Err(Misuse::flags(&[n::O_KIT, n::O_KIT_DIR], galeed_cli::out::Said::AtMostOne))),
                (Some(k), None) => crate::reports::Kit::Listed(m(cmd::text(k).map(str::to_string))?),
                (None, Some(dir)) => crate::reports::Kit::Dir(dir),
                (None, None) => crate::reports::Kit::None,
            };
            let zikaron = crate::zikaron::settings_dir(&d, signer.account());
            let dir = place_opt(o, n::O_DIR).map_err(Err)?;
            let note = m(text(o, n::O_NOTE))?;
            let wire = Some(note_line(&note)?);
            if check_only(o).map_err(Err)? {
                Press::Desk(DeskJob::ReportGate { note, draft, kit, zikaron, now: at()?, wire })
            } else {
                Press::Desk(DeskJob::ReportSign { note, draft, kit, zikaron, now: at()?, dir, wire })
            }
        }
        n::A_AMANAH_STATUS => Press::Sign(Signing::SetStatus { wire: line()?, open: on(n::O_OPEN)? }),
        n::A_CHAIN_ADD => {
            let c = crate::cli_family::chain_cells(o).map_err(Err)?;
            let at_cell = |i: usize| c.get(i).cloned().unwrap_or_default();
            let k = crate::chainpages::CONTRACTS;
            let (name, chain, from_block, nodes, log_indexes, registry, book) = (at_cell(crate::chainpages::NAME), at_cell(crate::chainpages::CHAIN), at_cell(crate::chainpages::FROM), at_cell(crate::chainpages::NODES), at_cell(crate::chainpages::INDEXES), at_cell(k), at_cell(k + 1));
            let cells = crate::action::Cells { name: &name, chain: &chain, from_block: &from_block, nodes: &nodes, rest: "", log_indexes: &log_indexes, registry: &registry, revocations: "", book: &book };
            let record = crate::action::record_of(&cells).map_err(|f| Ok(crate::cli_family::fault_answer(&f)))?;
            let role = crate::align::Seat::here(&d, signer.key()).role;
            Press::Desk(DeskJob::Carry { role, record, at: at()?, given: Some(given_of(o).map_err(Err)?).filter(|g| !g.is_empty()), legs: None, find: crate::own::finds_start(&from_block) })
        }
        n::A_CHAIN_ALIGN => {
            let seat = crate::align::Seat::here(&d, signer.key());
            let only = o.get(n::O_CHAIN).map(|a| cmd::int(a)).transpose().map_err(Err)?;
            if let Some(c) = only.filter(|c| !seat.set().contains(c)) {
                return Err(rule(crate::lang::with_detail(crate::align::R_NOT_ADDED, c)));
            }
            if o.get(n::O_HOME_RULINGS).is_some() {
                let home = crate::endpoints::family_home(&d, &seat.account).ok_or_else(|| rule(crate::align::R_NO_HOME.to_string()))?;
                if seat.role != crate::roles::Role::Judge {
                    return Err(rule(n::R_SEAT.to_string()));
                }
                crate::placing::turn_rulings_on_home(&home, on(n::O_HOME_RULINGS)?).map_err(|f| Ok(crate::cli_family::fault_answer(&f)))?;
            }
            if !on(n::O_FIX)? {
                let set = seat.set();
                let chains: Vec<u64> = set.into_iter().filter(|c| only.is_none_or(|o| o == *c)).collect();
                let shown = crate::align::check_on(&seat, &chains, &[]);
                crate::owed::checked(&seat.data, &seat.account, &shown);
                return Err(done(vec![(n::K_GATE, shown.face())]));
            }
            Press::Desk(DeskJob::AlignFix { role: seat.role, only, entry: None, at: at()? })
        }
        n::A_CHAIN_BRIDGE => {
            let amount = crate::bridge::Amount::of(&m(text(o, n::O_AMOUNT))?).map_err(rule)?;
            let wire = line()?;
            let to = o.get(n::O_TO_CHAIN).map(|a| cmd::int(a)).transpose().map_err(Err)?;
            if let Some(to) = to {
                let home = crate::endpoints::home_chains(&d, signer.account()).unwrap_or_default();
                let back = galeed_ethbridge::table::withdraw_lane(wire.chain_id, to).is_some();
                if !back {
                    if let Err(g) = crate::bridge::lane_to(&home, wire.chain_id, Some(to)) {
                        return Err(rule(g.refusal().unwrap_or_else(|| crate::lang::with_detail(crate::bridge::R_NO_LANE, to))));
                    }
                }
            }
            if on(n::O_ESTIMATE)? {
                let tried = crate::bridge::trial(&d, signer.account(), signer.key(), &wire, amount, to).map_err(rule)?;
                return Err(done(vec![(n::K_GATE, cmd::obj(tried.face()))]));
            }
            Press::Sign(Signing::Bridge { wire, amount, to, now: at()? })
        }
        n::A_WALLET_SEND => {
            let amount = if on(n::O_ALL)? { crate::bridge::Amount::All } else { crate::bridge::wei_of(&m(text(o, n::O_AMOUNT))?).map(crate::bridge::Amount::Wei).map_err(rule)? };
            let wire = line()?;
            let to = crate::ethsend::address(&m(text(o, n::O_TO))?, signer.key()).map_err(rule)?;
            if on(n::O_ESTIMATE)? {
                let tried = crate::ethsend::trial(signer.key(), &wire, &to, amount).map_err(rule)?;
                return Err(done(vec![(n::K_GATE, cmd::obj(tried.face()))]));
            }
            let again = o.get(n::O_TO_AGAIN).map(|a| cmd::text(a).map(str::to_string)).transpose().map_err(Err)?;
            let known = again.is_none() && crate::ethsend::known(&d, signer.account(), &to);
            crate::ethsend::twice(&to, again.as_deref(), known).map_err(rule)?;
            Press::Sign(Signing::EthSend { wire, to, amount })
        }
        n::A_CHAIN_BRIDGE_NEXT => {
            let id = m(text(o, n::O_ID))?;
            crate::publish::key_gate(&signer).map_err(|r| rule(r.name()))?;
            if on(n::O_ESTIMATE)? {
                let tried = crate::bridge::next_trial(&d, signer.account(), signer.key(), &id, at()?).map_err(rule)?;
                return Err(done(vec![(n::K_GATE, cmd::obj(tried.face()))]));
            }
            Press::Sign(Signing::BridgeNext { id, claims: false, now: at()? })
        }
        n::A_EXIT_NOTE => Press::Sign(Signing::ExitNote { body: o.req(n::O_FILE).and_then(|a| cmd::read_json(a)).map_err(Err)? }),
        n::A_COMPLAINT_ANCHOR => Press::Sign(Signing::ComplaintAnchor { wire: line()?, id: m(text(o, n::O_ID))? }),
        n::A_SEAT_REPORT_SEND => Press::Sign(Signing::ReportSend { wire: line()?, file: m(text(o, n::O_FILE))? }),
        n::A_PAPERS_ABANDON => Press::Desk(DeskJob::Abandon { note: m(text(o, n::O_NOTE))?, reason: m(text(o, n::O_REASON))?, now: at()? }),
        n::A_PAPERS_REPORT_COMMIT => {
            let note = m(text(o, n::O_NOTE))?;
            let wire = note_line(&note)?;
            Press::Desk(DeskJob::ReportCommit { note, wire })
        }
        n::A_PAPERS_SERVICE_MIGRATE if on(n::O_ESTIMATE)? => return Err(rekey_priced(crate::roles::Role::Verifier, &new_key(o, &d).map_err(Err)?, carry_line()?, 0)),
        n::A_PAPERS_SERVICE_MIGRATE => Press::Desk(DeskJob::ServiceMigrate { wire: carry_line()?, to: new_key(o, &d).map_err(Err)?, at: at()?, out: out_of(o).map_err(Err)?, steps: None }),
        n::A_SUCCESSION_ACCEDE => {
            let holder = match (o.get(n::O_HOLDER), o.get(n::O_DECLARATION)) {
                (Some(_), None) => m(address(o, n::O_HOLDER))?,
                (None, Some(f)) => galeed_cli::succession::read_certificate(&cmd::read(f).map_err(Err)?, line()?.chain_id).map(|(h, _)| h).map_err(|r| rule(r))?,
                _ => return Err(Err(Misuse::flags(&[n::O_HOLDER, n::O_DECLARATION], galeed_cli::out::Said::OneOf))),
            };
            Press::Sign(Signing::Accede { wire: line()?, holder })
        }
        n::A_SUCCESSION_SWEEP => {
            let wire = line_of(o, &d, signer.account())?;
            let crate::moves::Former { from, to, pay_to, .. } = crate::moves::former_of(&d, &wire, signer.key()).map_err(rule)?;
            let pay_to = match o.get(n::O_PAYOUT) {
                Some(_) => m(address(o, n::O_PAYOUT))?,
                None => pay_to,
            };
            Press::Sign(Signing::Sweep { wire, from, to, pay_to, leave: on(n::O_LEAVE)? })
        }
        n::A_SUCCESSION_REQUEST => {
            let out = o.req(n::O_OUT).and_then(|a| cmd::path(a)).map_err(Err)?;
            let holder = m(address(o, n::O_HOLDER))?;
            Press::Sign(Signing::Request { wire: line()?, holder, out })
        }
        n::V_REFERRAL_DECLARE if on(n::O_ESTIMATE)? => return Err(figured(crate::publish::referral::judge_figures(&d, &signer, &line()?, &crate::publish::referral::Draft::Declaration(declaration_ask(o, false).map_err(Err)?)))),
        n::V_REFERRAL_PUBLISH if on(n::O_ESTIMATE)? => return Err(figured(crate::publish::referral::guild_figures(&d, &signer.account().to_string(), &line()?, &crate::publish::referral::Draft::Declaration(declaration_ask(o, true).map_err(Err)?)))),
        n::V_DUES_DECLARE if on(n::O_ESTIMATE)? => return Err(figured(crate::publish::referral::guild_figures(&d, &signer.account().to_string(), &line()?, &crate::publish::referral::Draft::Dues(dues_ask(o).map_err(Err)?)))),
        n::V_REFERRAL_DECLARE => Press::Sign(Signing::ReferralDeclare { wire: line()?, ask: Box::new(declaration_ask(o, false).map_err(Err)?) }),
        n::V_REFERRAL_PUBLISH => Press::Sign(Signing::ReferralPublish { wire: line()?, ask: Box::new(declaration_ask(o, true).map_err(Err)?) }),
        n::V_DUES_DECLARE => Press::Sign(Signing::DuesPublish { wire: line()?, ask: Box::new(dues_ask(o).map_err(Err)?) }),
        n::V_REFERRAL_CLIENT_ADD if on(n::O_ESTIMATE)? => {
            let ask = client_ask(o).map_err(Err)?;
            let judge = crate::publish::referral::is_judge(&d, signer.account());
            let seat = crate::align::Seat::of(&d, signer.key(), if judge { crate::roles::Role::Judge } else { crate::roles::Role::Guild });
            let (first, draft) = (line()?, crate::publish::referral::Draft::Client(ask.clone()));
            let at = match crate::align::begin(&seat, first.chain_id, &draft) {
                Ok(Some(b)) => {
                    let on = if b.chain == first.chain_id { Some(first) } else { seat.line(b.chain) };
                    let Some(on) = on else { return Err(rule(crate::endpoints::R_NO_NODES)) };
                    let declaration = b.declaration.unwrap_or_else(|| ask.declaration.clone());
                    (on, crate::publish::referral::Draft::Client(crate::publish::referral::ClientAsk { declaration, ..ask }))
                }
                Ok(None) => (first, draft),
                Err(why) => return Err(rule(&why)),
            };
            let got = if judge { crate::publish::referral::judge_figures(&d, &signer, &at.0, &at.1) } else { crate::publish::referral::guild_figures(&d, signer.account(), &at.0, &at.1) };
            return Err(figured_with(got, |f| vec![(n::K_EARLIER_NOTES, crate::publish::referral::earlier_face(&f.notes))]));
        }
        n::V_REFERRAL_CLIENT_ADD => {
            Press::Sign(crate::publish::referral::client_signing(&d, signer.account(), line()?, client_ask(o).map_err(Err)?))
        }
        n::V_VENUE_PAYOUT => Press::Sign(Signing::SetPayout { wire: line()?, contract: m(address(o, n::O_CONTRACT))?, payout: m(address(o, n::O_PAYOUT))?, holder: m(holder_of(o, &d, &signer))? }),
        n::V_SPLIT_RELEASE if on(n::O_ESTIMATE)? => return Err(answer(crate::publish::settling::ahead(&line()?, signer.key(), &m(address(o, n::O_SPLIT))?, &m(address(o, n::O_TOKEN))?), |a| a.face())),
        n::V_SPLIT_RELEASE => Press::Sign(Signing::SplitRelease { wire: line()?, split: m(address(o, n::O_SPLIT))?, token: m(address(o, n::O_TOKEN))? }),
        n::V_VENUE_WITHDRAW => Press::Sign(Signing::Withdraw { wire: line()?, contract: m(address(o, n::O_CONTRACT))?, token: m(address(o, n::O_TOKEN))?, holder: m(holder_of(o, &d, &signer))? }),
        n::V_VENUE_RESIGN => {
            let leaving = crate::publish::Leaving {
                category: m(text(o, n::O_CATEGORY))?,
                clause: m(text_or(o, n::O_CLAUSE))?,
                statement_md: m(o.req(n::O_STATEMENT).and_then(|a| cmd::read_text(a)))?,
            };
            Press::Sign(Signing::ResignSeat { wire: line()?, contract: m(address(o, n::O_CONTRACT))?, case_id: m(o.req(n::O_CASE).and_then(|a| cmd::word(a)))?, seat: int(o, n::O_SEAT).map_err(Err)?, leaving })
        }
        n::V_VENUE_RULE => {
            let ruling = crate::publish::Ruling {
                rung: int(o, n::O_RUNG).map_err(Err)?,
                verdict_md: m(o.req(n::O_VERDICT).and_then(|a| cmd::read_text(a)))?,
                settled: false,
                extra: o.get(n::O_EXTRA).map(|a| cmd::read(a)).transpose().map_err(Err)?.unwrap_or_default(),
                at: at()?,
            };
            Press::Sign(Signing::RuleSeat { wire: line()?, contract: m(address(o, n::O_CONTRACT))?, case_id: m(o.req(n::O_CASE).and_then(|a| cmd::word(a)))?, seat: int(o, n::O_SEAT).map_err(Err)?, ruling })
        }
        n::V_JUDGE_SUCCEED if on(n::O_ESTIMATE)? => {
            let statement = m(o.req(n::O_STATEMENT).and_then(|a| cmd::read_text(a)))?;
            return Err(rekey_priced(crate::roles::Role::Judge, &new_key(o, &d).map_err(Err)?, carry_line()?, statement.len()));
        }
        n::V_JUDGE_SUCCEED => Press::Sign(Signing::RotateKey {
            wire: carry_line()?,
            to: new_key(o, &d).map_err(Err)?,
            reason: m(text(o, n::O_REASON))?,
            statement: m(o.req(n::O_STATEMENT).and_then(|a| cmd::read_text(a)))?,
            now: o.get(n::O_NOW).map(|a| cmd::int(a)).transpose().map_err(Err)?.unwrap_or_else(now),
            out: out_of(o).map_err(Err)?,
            steps: crate::work::Steps::default(),
        }),
        n::V_RESEND => {
            let tx = m(o.req(n::O_TX).and_then(|a| cmd::word(a)))?;
            crate::publish::key_gate(&signer).map_err(|r| rule(r.name()))?;
            let wire = line_on(o, &d, signer.account(), tx_chain(&d, signer.account(), &tx))?;
            Press::Sign(Signing::Resend { wire, tx, cap: o.req(n::O_CAP).and_then(|a| galeed_cli::net::wei(a)).map_err(Err)? })
        }
        n::A_OPEN_SEALED => Press::Sign(Signing::OpenSealed {
            case_id: m(o.req(n::O_CASE).and_then(|a| cmd::word(a)))?,
            manifest: m(o.req(n::O_MANIFEST).and_then(|a| cmd::word(a)))?,
            from: o.get(n::O_FROM).map(|a| cmd::path(a)).transpose().map_err(Err)?,
        }),
        n::V_GUILD_JOIN => Press::Sign(Signing::JoinGuild {
            wire: line()?,
            pointer: m(text(o, n::O_GUILD))?,
            again: false,
        }),
        n::V_GUILD_LEAVE => Press::Sign(Signing::LeaveGuild {
            wire: line()?,
            pointer: m(text(o, n::O_GUILD))?,
            note_md: o.get(n::O_NOTE_MD).map(|a| cmd::read_text(a)).transpose().map_err(Err)?.unwrap_or_default(),
        }),
        n::R_PUBLISH_VERB => {
            let wire = line()?;
            let doc = match o.get(n::O_BUILD) {
                Some(b) => built(b)?,
                None => crate::roster::build_now(&d, signer.account(), wire.chain_id, at()?).map(|b| b.doc).map_err(rule)?,
            };
            let receipt = o.req(n::O_RECEIPT).and_then(|a| cmd::read_json(a)).map_err(Err)?;
            Press::Sign(Signing::RosterPublish { wire, doc, receipt, now: at()?, ask: ask_of(o).map_err(Err)? })
        }
        n::V_COVENANT_PUBLISH => {
            let mut draft = crate::roster::Draft::default();
            draft.terms_draft.version = int(o, n::O_VERSION).map_err(Err)?;
            draft.terms_draft.text_md = m(o.req(n::O_TEXT).and_then(|a| cmd::read_text(a)))?;
            for v in o.many(n::O_VENUE) {
                let item = cmd::read_json(v).map_err(Err)?;
                let text = |k: &str| item.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
                let chain_id = match item.get(galeed_roster::key::CHAIN_ID) {
                    Some(Value::Int(c)) => *c,
                    _ => return Err(Err(Misuse::flag(n::O_VENUE, galeed_cli::out::Said::NotShape))),
                };
                draft.terms_draft.items.push(crate::amanah::Item { chain_id, contract: text(galeed_roster::key::CONTRACT), code_hash: text(galeed_roster::key::CODE_HASH), ..Default::default() });
            }
            if let Some(q) = o.get(n::O_QUOTES) {
                match cmd::read_json(q).map_err(Err)? {
                    Value::Obj(m) => draft.carried_quotes = m,
                    _ => return Err(Err(Misuse::flag(n::O_QUOTES, galeed_cli::out::Said::NotShape))),
                }
            }
            Press::Sign(Signing::CovenantPublish { wire: line()?, draft: Box::new(draft), now: at()?, ask: ask_of(o).map_err(Err)? })
        }
        n::V_GUILD_CARD_PUBLISH => {
            let card = crate::amanah::Card { name: m(text_or(o, n::O_NAME))?, home: m(text_or(o, n::O_HOME_PAGE))?, note_md: o.get(n::O_NOTE_MD).map(|a| cmd::read_text(a)).transpose().map_err(Err)?.unwrap_or_default() };
            Press::Sign(Signing::CardPublish { wire: line()?, card: Box::new(card), now: at()?, ask: ask_of(o).map_err(Err)? })
        }
        n::R_RETIRE_VERB | n::R_RESUME_VERB => Press::Sign(Signing::RosterStatus { wire: line()?, active: resumes(verb), now: at()?, ask: ask_of(o).map_err(Err)? }),
        n::R_SUCCEED_VERB if on(n::O_ESTIMATE)? => return Err(rekey_priced(crate::roles::Role::Guild, &new_key(o, &d).map_err(Err)?, carry_line()?, 0)),
        n::R_SUCCEED_VERB => {
            let form = crate::tenure::SucceedForm { to: Some(new_key(o, &d).map_err(Err)?), understood: true, out: out_of(o).map_err(Err)? };
            Press::Sign(Signing::Succeed { wire: carry_line()?, form, now: at()?, ask: ask_of(o).map_err(Err)?, steps: None })
        }
        n::P_ENGAGE_VERB => {
            let opt = |name: &'static str| text_or(o, name).map_err(Err);
            let book = o.get(n::O_PANEL_BOOK).is_some();
            let given = |set: &[&'static str]| set.iter().copied().filter(|f| o.get(f).is_some()).collect::<Vec<&'static str>>();
            let venue = given(&[n::O_VENUE, n::O_VENUE_CODE_HASH]);
            let panel = given(&[n::O_STANDARD_CODE_HASH]);
            let misuse = |flags: &[&'static str], said| Err(Err(Misuse::flags(flags, said)));
            match (book, venue.first().copied(), panel.first().copied()) {
                (true, Some(f), _) => return misuse(&[f, n::O_PANEL_BOOK], galeed_cli::out::Said::OnlyWith),
                (false, None, _) => return misuse(&[n::O_VENUE, n::O_PANEL_BOOK], galeed_cli::out::Said::OneOf),
                (false, Some(_), Some(f)) => return misuse(&[f, n::O_VENUE], galeed_cli::out::Said::OnlyWith),
                (false, Some(_), None) if venue.len() == 1 => return misuse(&[n::O_VENUE, n::O_VENUE_CODE_HASH], galeed_cli::out::Said::Together),
                _ => {}
            }
            if book && panel.is_empty() {
                return misuse(&[n::O_PANEL_BOOK, n::O_STANDARD_CODE_HASH], galeed_cli::out::Said::Together);
            }
            let shaped = |name: &'static str, gate: fn(&std::ffi::OsStr) -> Result<String, Misuse>| o.get(name).map(|v| gate(v)).transpose().map(Option::unwrap_or_default).map_err(Err);
            type Gate = fn(&std::ffi::OsStr) -> Result<String, Misuse>;
            let (as_address, as_word): (Gate, Gate) = (cmd::address, cmd::word);
            let form = crate::panel::EngageForm {
                book,
                venue: shaped(n::O_VENUE, as_address)?,
                venue_code_hash: shaped(n::O_VENUE_CODE_HASH, as_word)?,
                panel_book: shaped(n::O_PANEL_BOOK, as_address)?,
                standard_code_hash: shaped(n::O_STANDARD_CODE_HASH, as_word)?,
                router: shaped(n::O_ROUTER, as_address)?,
                expires: opt(n::O_EXPIRES)?,
                chains: crate::endpoints::home_chains(&d, &signer.account().to_string()).unwrap_or_default(),
            };
            if on(n::O_ESTIMATE)? {
                let w = line()?;
                return Err(answer(crate::panel::engage_estimate(&d, &signer.account().to_string(), &w, &form, at()?), |got| {
                    let unread = got.unread.iter().map(|(c, why)| cmd::obj(vec![(n::K_CHAIN, Value::Int(*c)), (n::K_WHY, s(why))])).collect();
                    vec![(n::K_SENT, Value::Int(got.sends)), (n::K_GAS, s(&got.wei.to_string())), (n::K_FELL_BACK, Value::Bool(got.fell_back)), (n::K_UNREAD_ON, Value::Arr(unread))]
                }));
            }
            Press::Sign(Signing::Engage { wire: line()?, form, now: at()?, ask: ask_of(o).map_err(Err)? })
        }
        n::R_PROPOSAL_EXECUTE_VERB => Press::Sign(Signing::CompanyExecute { wire: line()?, hash: m(o.req(n::O_HASH).and_then(|a| cmd::word(a)))? }),
        n::P_SERVICE_PUBLISH => {
            let change = match (o.get(n::O_ACCEPT), o.get(n::O_REMOVE), on(n::O_CLEAR)?, on(n::O_AGAIN)?) {
                (Some(a), None, false, false) => crate::served::Change::Accept(cmd::address(a).map_err(Err)?),
                (None, Some(a), false, false) => crate::served::Change::Remove(cmd::address(a).map_err(Err)?),
                (None, None, true, false) => crate::served::Change::Clear,
                (None, None, false, true) => crate::served::Change::Again,
                _ => return Err(Err(Misuse::flags(&[n::O_ACCEPT, n::O_REMOVE, n::O_CLEAR, n::O_AGAIN], galeed_cli::out::Said::OneOf))),
            };
            Press::Desk(DeskJob::ServicePublish { wire: line()?, change, at: at()? })
        }
        n::V_VENUE_ACCEPT | n::V_VENUE_ADVANCE => {
            let (wire, contract, case_id, seat) = (line()?, m(address(o, n::O_CONTRACT))?, m(o.req(n::O_CASE).and_then(|a| cmd::word(a)))?, int(o, n::O_SEAT).map_err(Err)?);
            Press::Sign(if verb == n::V_VENUE_ACCEPT { Signing::AcceptSeat { wire, contract, case_id, seat, auto: false } } else { Signing::AdvanceSeat { wire, contract, case_id, seat } })
        }
        _ => return Err(rule(R_NOT_A_STEP)),
    })
}

fn run(verb: &'static str, o: &Opts) -> Verb {
    crate::lock::as_command_line();
    crate::publish::given_indexes(o.many(n::O_LOG_INDEX).iter().filter_map(|v| v.to_str().map(str::to_string)).collect());
    if verb == n::VAULT_INIT {
        return crate::cli_build::built(o);
    }
    if let Some(v) = o.get(n::O_VAULT) {
        let v = cmd::path(v)?;
        if !galeed_cli::keysource::opened(&v) {
            if let Err(refusal) = galeed_cli::keysource::unlock(&v) {
                return Ok(refusal);
            }
        }
    }
    let acting_in = data(o).ok().and_then(|d| acting(o, &d).map(|a| (crate::account::root_of(&d, &a), d)));
    let seated = acting_in.clone().or_else(|| data(o).ok().and_then(|d| account_now(&d).map(|a| (a, d))));
    let home = match &acting_in {
        Some((a, d)) => crate::endpoints::home_chain(d, a),
        None => crate::register::now_row_listed().ok().flatten().and_then(|(row, _)| row.network.as_ref().and_then(|c| crate::deploy::named(c.name())).map(|d| d.chain_id)),
    };
    let unsaid = match &acting_in {
        Some((a, d)) => home.is_none() && crate::endpoints::family_home(d, a).is_none() && galeed_store::identity::read_settings(d, a).is_ok(),
        None => false,
    };
    let bare = matches!(verb, n::V_PAYOUT_VERIFY | n::V_REFERRAL_LIST | n::V_DUES_LIST) && o.get(n::O_DATA).is_none();
    let said_chain = match galeed_cli::verbs_own::said_chain(o.get(n::O_CHAIN).and_then(|v| v.to_str()), o.get(n::O_ISSUER).or_else(|| o.get(n::O_GUILD)).and_then(|v| v.to_str())) {
        Ok(c) => c,
        Err(()) => return Ok(ruled(R_NETWORK_FIXED)),
    };
    if (unsaid && o.get(n::O_CHAIN).is_none()) || (bare && said_chain.is_none()) {
        let text = |f: &'static str| o.get(f).map(|v| cmd::text(v).map(str::trim)).transpose();
        if galeed_cli::chain::other_on_every_row(text(n::O_REGISTRY)?, text(n::O_START_BLOCK)?)? {
            return Ok(ruled(R_NETWORK_FIXED));
        }
    } else if let Some(refused) = network_fixed(verb, o, home, &seated.as_ref().and_then(|(a, d)| crate::endpoints::home_chains(d, a)).unwrap_or_else(|| home.into_iter().collect()), &seated.as_ref().map(|(a, d)| crate::endpoints::kept(d, a)).unwrap_or_default())? {
        return Ok(refused);
    }
    if verb == n::A_TAKE_WRITER && o.get(n::O_ROOT).is_some() {
        let (d, who) = (data(o)?, given_root(o)?);
        let took = crate::pen::take(&d, &who);
        let left = took.as_ref().ok().and_then(|_| left_after(&d, &who));
        return answer(took.map_err(|r| r.name()), |mode| vec![(n::K_APPLIED, s(&format!("{mode:?}")))]).map(|a| crate::cli_build::told_over(a, left.as_ref()));
    }
    if let Some(got) = crate::cli_family::run(verb, o) {
        return got;
    }
    if matches!(verb, n::V_PAYOUT_VERIFY | n::V_REFERRAL_LIST | n::V_DUES_LIST) && o.get(n::O_DATA).is_none() {
        return bare_reading(verb, o);
    }
    let d = data(o)?;
    let seat = acting(o, &d);
    let _acting = seat.as_deref().map(|a| galeed_cli::net::acting_as(Some((d.as_path(), a))));
    if !galeed_cli::vault_own::port().is_open() && (PRESSES.contains(&verb) || RUNS.contains(&verb) || verb == n::A_REGISTRY_SAVE || verb == n::A_ENDPOINTS_SET) {
        let named = match o.get(n::O_KEY) {
            Some(k) => crate::account::Signer::held(&d, &cmd::key_bytes(k)?).map(|s| s.key().to_string()),
            None => o.get(n::O_ROOT).map(|r| cmd::address(r)).transpose()?,
        };
        if let Some(account) = named {
            if let Err(r) = crate::archive::bed(&d, &account) {
                return rule(r.name());
            }
        }
    }
    if galeed_cli::vault_own::port().is_open() {
        if let Err(f) = crate::desk_port::take_untaken() {
            return rule(f.said().split(':').next().unwrap_or_default());
        }
        if let Err(r) = crate::desk_port::bed_all(&d) {
            return rule(&r.name());
        }
    }
    if n::A_MSG_VERBS.contains(&verb) {
        return messages(verb, o, &d);
    }
    if n::A_EV_VERBS.contains(&verb) {
        return evidence(verb, o, &d);
    }
    match verb {
        n::V_REFERRAL_LIST | n::V_PAYOUT_VERIFY | n::V_PAYOUT_CASES | n::V_DUES_LIST => {
            let signer = signer_of(o, &d)?;
            let me = signer.account().to_string();
            match reading_line(o, Some((&d, &me))) {
                Ok(w) => referral_reading(verb, o, &w, Some((&d, &me))),
                Err(answer) => answer,
            }
        }
        n::V_GUILD_DUES => {
            let (who, pointer) = (given_root(o)?, text(o, n::O_GUILD)?);
            let acct = crate::account::root_of(&d, &who);
            let line = match said_line(o, n::O_GUILD, Some((&d, &acct))) {
                Ok(w) => w,
                Err(r) => return r,
            };
            let (from, to) = span_of(o)?;
            answer(crate::gstats::command_line(&d, &acct, &line, &pointer, std::slice::from_ref(&who), from, to), |m| m)
        }
        n::A_PAPERS_NOTE_EXPORT => match desk_as(o, &d) {
            Ok(sh) => {
                let Some(addr) = sh.account() else { return rule(galeed_cli::names::R_NO_KEY) };
                let (note, dir) = (text(o, n::O_NOTE)?, place_opt(o, n::O_DIR)?);
                let line = sh.line_first();
                answer(crate::dispatching::export_note_out(&d, &addr, &note, dir.as_deref(), &crate::exit::of(&line)), |at| vec![(n::K_FILE, s(&at.display().to_string()))])
            }
            Err(r) => r,
        },
        n::A_PAPERS_ABANDON_EXPORT => match desk_as(o, &d) {
            Ok(sh) => {
                let Some(addr) = sh.account() else { return rule(galeed_cli::names::R_NO_KEY) };
                let (note, dir) = (text(o, n::O_NOTE)?, place_opt(o, n::O_DIR)?);
                answer(crate::inbox::export_withdrawal(&d, &addr, &note, dir.as_deref()), |at| vec![(n::K_FILE, s(&at.display().to_string()))])
            }
            Err(r) => r,
        },
        n::A_KEYBINDING_CURRENT => {
            let signer = signer_of(o, &d)?;
            let mut sh = match desk_for(&d, &signer) {
                Ok(s) => s,
                Err(r) => return r,
            };
            sh.read_ledger();
            let rows = match sh.ledger.as_ref().map(crate::ledger::Read::rows) {
                Some(Ok(rows)) => rows.to_vec(),
                _ => return rule(R_LEDGER_UNREAD),
            };
            let w = match line_of(o, &d, signer.account()) {
                Ok(w) => w,
                Err(refused) => return refused,
            };
            let fragment = match crate::audit::fragment(&d, signer.account(), &w) {
                Ok(v) => v,
                Err(says) => return rule(says),
            };
            match crate::keybind::current(&rows, &fragment) {
                Ok(pick) => done(crate::keybind::current_face(&pick, crate::keybind::held_recipients(&d, &signer).as_deref())),
                Err(why) => rule(why),
            }
        }
        n::A_KITS_KEEP => match desk_as(o, &d) {
            Ok(mut sh) => {
                let Some(addr) = sh.account() else { return rule(galeed_cli::names::R_NO_KEY) };
                sh.read_ledger();
                let rows = match sh.ledger.as_ref().map(crate::ledger::Read::rows) {
                    Some(Ok(rows)) => rows.to_vec(),
                    _ => return rule(R_LEDGER_UNREAD),
                };
                match crate::publish::kits_keep(&d, &addr, &rows, &sh.line_first()) {
                    Ok(k) => {
                        let mut m: Vec<(&str, Value)> = k.detail.clone().map(|why| (n::K_DETAIL, Value::Str(why))).into_iter().collect();
                        m.extend([(n::K_KEPT, Value::Int(k.kept as u64)), (n::K_OWED, Value::Int(k.owed as u64))]);
                        kits_answer(m, k.owed, k.detail.as_deref())
                    }
                    Err(why) => rule(why),
                }
            }
            Err(r) => r,
        },
        n::R_DUES_VERB => {
            let pointer = text(o, n::O_GUILD)?;
            let Some((_, guild)) = galeed_roster::pointer(&pointer) else { return rule(galeed_cli::names::R_ROSTER_UNRESOLVED) };
            let line = match said_line(o, n::O_GUILD, None) {
                Ok(w) => w,
                Err(r) => return r,
            };
            let logs = galeed_cli::logs::file(o)?;
            let (who, excluded) = match galeed_cli::v4::member_set(&logs, line.chain_id, guild) {
                Ok(x) => x,
                Err(e) => return rule(e),
            };
            let (from, to) = span_of(o)?;
            answer(crate::gstats::command_line(&d, &guild.to_ascii_lowercase(), &line, &pointer, &who, from, to), |mut m| {
                m.push((n::K_EXCLUDED, Value::Arr(excluded)));
                m
            })
        }
        n::A_BENCH_WRITE => match desk_as(o, &d) {
            Ok(sh) => {
                let Some(acct) = sh.account() else { return rule(galeed_cli::names::R_NO_KEY) };
                let guild = sh.seat == crate::state::SEATS[1];
                answer(crate::panel::subs(&d, &acct).and_then(|rows| crate::desk_action::drafts::bench_write(&d, &acct, &rows, guild)), |(added, removed)| vec![(n::K_ADDED, Value::Int(added as u64)), (n::K_REMOVED, Value::Int(removed as u64))])
            }
            Err(r) => r,
        },
        n::A_ROSTER_JUDGE_ADD => answer(crate::desk_action::drafts::roster_judge_add(&d, &root(o, &d)?, &address(o, n::O_ADDRESS)?), none),
        n::A_ROUTER_SET => answer(crate::actions::set_router(&d, &root(o, &d)?, &text_or(o, n::O_ROUTER)?).map_err(|r| r.name()), none),
        n::A_DRAW_KEY_SET => answer(crate::panel::set_drawer(&d, &root(o, &d)?, &text_or(o, n::O_FROM)?), none),
        n::A_DRAFT_SAVE => answer({ let (at, who) = (place(o, n::O_FILE)?, root(o, &d)?); crate::desk_action::drafts::of_file(&at).and_then(|v| crate::desk_action::drafts::judge_save(&d, &who, &v)) }, |set| acceptance_set(&set)),
        n::A_DRAFT_READ => answer(crate::desk_action::drafts::judge_read(&d, &root(o, &d)?), |v| vec![(n::K_DRAFT, v)]),
        n::A_ROSTER_DRAFT_SAVE => answer({ let (at, who) = (place(o, n::O_FILE)?, root(o, &d)?); crate::desk_action::drafts::of_file(&at).and_then(|v| crate::desk_action::drafts::roster_save(&d, &who, &v)) }, none),
        n::A_ROSTER_DRAFT_READ => answer(crate::desk_action::drafts::roster_read(&d, &root(o, &d)?), |v| vec![(n::K_DRAFT, v)]),
        n::A_COVENANT_DRAFT_SAVE => answer({ let (at, who) = (place(o, n::O_FILE)?, root(o, &d)?); crate::desk_action::drafts::of_file(&at).and_then(|v| crate::desk_action::drafts::covenant_save(&d, &who, &v)) }, none),
        n::A_COVENANT_DRAFT_READ => answer(crate::desk_action::drafts::covenant_read(&d, &root(o, &d)?), |v| vec![(n::K_DRAFT, v)]),
        n::A_CARD_SAVE | n::A_GUILD_CARD_DRAFT_SAVE => {
            let who = root(o, &d)?;
            let judge = verb == n::A_CARD_SAVE;
            let _turn = crate::kept::changing();
            let was = if judge { Ok(crate::desk_action::drafts::judge_card_read(&d, &who)) } else { crate::desk_action::drafts::guild_card_read(&d, &who) };
            let was = match was {
                Ok(c) => c,
                Err(e) => return rule(&e),
            };
            let card = crate::amanah::Card {
                name: o.get(n::O_NAME).map(|v| cmd::text(v).map(str::to_string)).transpose()?.unwrap_or_else(|| was.name.clone()),
                home: o.get(n::O_HOME_PAGE).map(|v| cmd::text(v).map(str::to_string)).transpose()?.unwrap_or_else(|| was.home.clone()),
                note_md: o.get(n::O_NOTE_MD).map(|a| cmd::read_text(a)).transpose()?.unwrap_or_else(|| was.note_md.clone()),
            };
            let kept = if judge { crate::desk_action::drafts::keep_judge_card(&d, &who, &card, &was) } else { crate::desk_action::drafts::keep_guild_card(&d, &who, &card) };
            answer(kept.map(|_| card), |c| crate::desk_action::drafts::card_face(&c))
        }
        n::A_CARD_READ => answer(Ok::<_, String>(crate::desk_action::drafts::judge_card_read(&d, &root(o, &d)?)), |c| crate::desk_action::drafts::card_face(&c)),
        n::A_GUILD_CARD_DRAFT_READ => answer(crate::desk_action::drafts::guild_card_read(&d, &root(o, &d)?), |c| crate::desk_action::drafts::card_face(&c)),
        n::A_PARTY_LABEL => answer(crate::addrbook::pin(&d, &root(o, &d)?, &address(o, n::O_ADDRESS)?, &text_or(o, n::O_LABEL)?), none),
        n::A_MEMBER_LABEL => answer(crate::addrbook::pin(&d, &household(o, &d, n::O_GUILD)?, &address(o, n::O_ADDRESS)?, &text_or(o, n::O_LABEL)?), none),
        n::A_ADDRBOOK_LIST => {
            let me = root(o, &d)?;
            let q = text_or(o, n::O_QUERY)?;
            let b = crate::addrbook::book_at(&d, &me);
            if let Some(Err((e, _))) = &b.entries {
                return rule(e);
            }
            done(vec![(n::K_ENTRIES, Value::Arr(b.hits(&q).iter().map(|h| book_face(&(h.entry.address.clone(), h.entry.label.clone()))).collect()))])
        }
        n::A_ADDRBOOK_ADD | n::A_ADDRBOOK_RENAME | n::A_ADDRBOOK_READDRESS | n::A_ADDRBOOK_REMOVE => {
            use crate::addrbook::Change;
            let me = root(o, &d)?;
            let at = text_or(o, n::O_ADDRESS)?;
            let change = match verb {
                n::A_ADDRBOOK_ADD => Change::Add { to: at, label: text_or(o, n::O_LABEL)? },
                n::A_ADDRBOOK_RENAME => Change::Rename { to: at, label: text_or(o, n::O_LABEL)? },
                n::A_ADDRBOOK_READDRESS => Change::Readdress { was: at, to: text_or(o, n::O_TO)? },
                _ => Change::Remove { to: at },
            };
            answer(crate::addrbook::change(&d, &me, &crate::addrbook::book_at(&d, &me), &change), |w| w.last().map(|(a, l)| vec![(n::K_ADDRESS, Value::Str(a.clone())), (n::K_LABEL, Value::Str(l.clone()))]).unwrap_or_default())
        }
        n::A_COMPLAINT_RECEIVE => {
            let guild = household(o, &d, n::O_GUILD)?;
            let bytes = file(o, n::O_FILE)?;
            let w = match line_of(o, &d, &guild) {
                Ok(w) if o.get(n::O_CHAIN).is_none() => crate::complaints::filed_line(&d, &guild, &bytes, w),
                Ok(w) => w,
                Err(r) => return r,
            };
            let (net, eps) = match crate::publish::Line::Wire(&w).open(w.chain_id) {
                Ok(x) => x,
                Err(e) => return rule(e),
            };
            let chain_now = galeed_chain::chaintime::chain_time(&net.wire, &eps, w.chain_id).seconds;
            let guild_now = match crate::roster::on_chain(&d, &guild, None) {
                Ok(g) => g,
                Err(e) => return rule(e),
            };
            let draft = crate::roster::Draft::read(&d, &guild).unwrap_or_default();
            answer(crate::complaints::receive_filed(&d, &guild, &guild_now, &bytes, &net, &eps, w.chain_id, &w.registry, now(), chain_now, &draft), |r| crate::complaints::received_face(&r))
        }
        n::A_COMPLAINT_DISPOSE => answer(crate::complaints::dispose(&d, &household(o, &d, n::O_GUILD)?, &text(o, n::O_ID)?, &text(o, n::O_DISPOSITION)?, &text_or(o, n::O_NOTE)?, now()), |c| vec![(n::K_COMPLAINT, c.face())]),
        n::A_PAPERS_IMPORT => {
            let audit = o.get(n::O_AUDIT).map(|a| cmd::read_json(a)).transpose()?;
            answer(crate::inbox::import(&d, &household(o, &d, n::O_VERIFIER)?, &file(o, n::O_FILE)?, audit, now()), |row| vec![(n::K_RESULT, row.result)])
        }
        n::A_PROTOCOL_EXPORT => {
            let dir = place_opt(o, n::O_DIR)?;
            answer(crate::protocols::export_table(&d, &household(o, &d, n::O_VERIFIER)?, dir.as_deref()), |p| vec![(n::K_PATH, s(&p.display().to_string()))])
        }
        n::A_PROTOCOL_SAVE => {
            let verifier = household(o, &d, n::O_VERIFIER)?;
            let draft = cmd::read_json(o.req(n::O_FILE)?)?;
            let p = match crate::protocols::Protocol::of_draft(&draft) {
                Ok(p) => p,
                Err(e) => return rule(e),
            };
            let got = match o.get(n::O_HASH) {
                Some(h) => crate::protocols::edit(&d, &verifier, cmd::text(h)?, &p),
                None => crate::protocols::save(&d, &verifier, &p),
            };
            answer(got, |row| vec![(n::K_HASH, s(&row.hash))])
        }
        n::A_INVITATION_SHELVE => answer(crate::served::shelve(&d, &household(o, &d, n::O_VERIFIER)?, &address(o, n::O_FROM)?), none),
        n::A_INVITATION_RECEIVE => answer(crate::served::receive(&d, &household(o, &d, n::O_VERIFIER)?, &file(o, n::O_FILE)?), |row| vec![(n::K_FROM, s(&row.invitation.from))]),
        n::A_ZIKARON_DIR => answer(crate::zikaron::set_settings_dir(&d, &root(o, &d)?, Some(&place(o, n::O_DIR)?.display().to_string())), none),
        n::A_SILENCE_OPTIONS => {
            let guild = household(o, &d, n::O_GUILD)?;
            let mut opts = match crate::silence::options(&d, &guild) {
                Ok(x) => x,
                Err(e) => return rule(e),
            };
            if let Some(v) = o.get(n::O_DAYS) {
                opts.days = cmd::int(v)?;
            }
            if let Some(v) = o.get(n::O_NEAR_DAYS) {
                opts.near_days = cmd::int(v)?;
            }
            let (days, near) = (opts.days, opts.near_days);
            answer(crate::silence::set_options(&d, &guild, opts), |()| vec![(n::K_DAYS, Value::Int(days)), (n::K_NEAR_DAYS, Value::Int(near))])
        }
        n::A_AUDIT_OPTIONS => {
            let guild = household(o, &d, n::O_GUILD)?;
            let mut opts = match crate::guildaudit::options(&d, &guild) {
                Ok(x) => x,
                Err(e) => return rule(e),
            };
            if o.get(n::O_AUTO).is_some() {
                opts.auto = o.on(n::O_AUTO)?;
            }
            match (o.get(n::O_KITS), o.on(n::O_CLEAR)?) {
                (Some(_), true) => return Err(Misuse::flags(&[n::O_KITS, n::O_CLEAR], galeed_cli::out::Said::AtMostOne)),
                (Some(k), false) => opts.kits = Some(cmd::path(k)?.display().to_string()),
                (None, true) => opts.kits = None,
                (None, false) => {}
            }
            let face = opts.face();
            answer(crate::guildaudit::set_options(&d, &guild, opts), |()| vec![(n::K_RESULT, face)])
        }
        n::A_SEAT_REPORT_SAVE => {
            let body = cmd::read_text(o.req(n::O_FILE)?)?;
            answer(crate::seatreport::save(&d, &household(o, &d, n::O_GUILD)?, &body), |(a, b)| vec![(n::K_ID, s(&a)), (n::K_PATH, s(&b))])
        }
        n::A_PANEL_IMPORT => {
            let report = match text(o, n::O_KIND)?.as_str() {
                n::KIND_REPORT => true,
                n::KIND_NOTE => false,
                _ => return Err(Misuse::flag(n::O_KIND, galeed_cli::out::Said::OneOf)),
            };
            let (guild, from) = (household(o, &d, n::O_GUILD)?, place(o, n::O_FILE)?);
            let read = if report {
                let named = match named_of(o) {
                    Ok(x) => x,
                    Err(r) => return r,
                };
                let raw = galeed_store::local::read(&from).unwrap_or_default();
                match crate::panel::arrival(&d, &guild, &named, &raw) {
                    Ok(r) => r,
                    Err(why) => return rule(why),
                }
            } else {
                None
            };
            answer(crate::panel::import_paper(&d, &guild, report, &from, read), |id| vec![(n::K_ID, s(&id))])
        }
        n::A_PANEL_CLAIM => answer(crate::panel::claim(&d, &household(o, &d, n::O_GUILD)?, &address(o, n::O_VERIFIER)?, &text(o, n::O_NOTE)?, &text_or(o, n::O_MEMO)?, now(), o.on(n::O_CLOSE)?), none),
        n::A_PANEL_RELEASE => answer(crate::panel::release(&d, &root(o, &d)?, &address(o, n::O_VERIFIER)?, now()), none),
        n::A_PANEL_INVITE => answer(crate::panel::invite(&d, &root(o, &d)?, inviting_seat(o)?, &address(o, n::O_VERIFIER)?, &place(o, n::O_DIR)?, now()), |p| vec![(n::K_PATH, s(&p.display().to_string()))]),
        n::A_ROSTER_KEEP => {
            let (guild, listed) = (household(o, &d, n::O_GUILD)?, address(o, n::O_LISTED)?);
            let Some(draft) = crate::roster::Draft::read(&d, &guild) else { return rule(R_NO_DRAFT) };
            let w = match line_of(o, &d, &guild) {
                Ok(w) => w,
                Err(r) => return r,
            };
            let (fin, mark) = match crate::tenure::open_row(&d, &guild, &crate::publish::Line::Wire(&w), w.chain_id, &w.registry, &draft.judges, &listed) {
                Ok(x) => x,
                Err(e) => return rule(e),
            };
            if !o.on(n::O_FIN)? {
                return answer(crate::tenure::keep_listed(&d, &guild, &listed, &mark), |()| vec![(n::K_MOVED, Value::Bool(false))]);
            }
            let _turn = crate::kept::changing();
            let Some(mut draft) = crate::roster::Draft::read(&d, &guild) else { return rule(R_NO_DRAFT) };
            answer(crate::tenure::update_listed(&d, &guild, &mut draft, &listed, &fin, &mark), |moved| vec![(n::K_MOVED, Value::Bool(moved))])
        }
        n::A_PAYOUT_SET => answer(crate::actions::set_payout(&d, &root(o, &d)?, &address(o, n::O_ADDRESS)?).map_err(|r| r.name()), none),
        n::A_PAYOUT_READ => answer(crate::actions::payout_of(&d, &root(o, &d)?).map_err(|r| r.name()), |p| vec![(n::K_PAYOUT, p.map_or(Value::Null, |a| s(&a)))]),
        n::A_TOKEN_ADD => {
            let chain = match token_chain(o, &d)? {
                Ok(c) => c,
                Err(v) => return Ok(v),
            };
            let w = if o.many(n::O_RPC).is_empty() { None } else { match node_line_on(o, chain) { Ok(w) => Some(w), Err(v) => return v } };
            let read = w.as_ref().map(|w| move |a: &str| crate::tokens::read_chain(w, a));
            match crate::tokens::add_typed(&d, chain, &address(o, n::O_TOKEN)?, &text_or(o, n::O_LABEL)?, &text(o, n::O_DECIMALS)?, read.as_ref().map(|r| r as &dyn Fn(&str) -> crate::tokens::Reading)) {
                Err(r) if r == n::R_TOKEN_DECIMALS_UNREAD => Ok(cmd::refused(galeed_cli::codes::Reason::TokenDecimalsUnread, vec![(n::K_TOKEN, s(&address(o, n::O_TOKEN)?))])),
                got => answer(got, none),
            }
        }
        n::A_TOKEN_DECIMALS => match token_chain(o, &d)? {
            Ok(c) => answer(crate::tokens::set_manual(&d, c, &address(o, n::O_TOKEN)?, &text(o, n::O_DECIMALS)?), none),
            Err(v) => Ok(v),
        },
        n::A_TOKEN_REMOVE => match token_chain(o, &d)? {
            Ok(c) => answer(crate::tokens::remove(&d, c, &address(o, n::O_TOKEN)?), none),
            Err(v) => Ok(v),
        },
        n::A_CHAIN_BRIDGE_LIST => {
            let signer = signer_of(o, &d)?;
            let (account, me) = (signer.account().to_string(), signer.key().to_ascii_lowercase());
            let at = o.get(n::O_NOW).map(|a| cmd::int(a)).transpose()?.unwrap_or_else(now);
            let said = |(name, detail): (String, String)| rule(crate::lang::with_detail(&name, detail));
            let mut out: Vec<(&str, Value)> = Vec::new();
            if o.get(n::O_TX).is_some() {
                match crate::bridge::find_tx(&d, &account, &me, int(o, n::O_CHAIN)?, &text(o, n::O_TX)?, at) {
                    Ok(id) => out.push((n::K_ID, s(&id))),
                    Err(e) => return said(e),
                }
            }
            if o.on(n::O_SCAN)? {
                match crate::bridge::scan(&d, &account, &me, at) {
                    Ok(found) => out.push((n::K_SCAN, Value::Arr(found.iter().map(crate::bridge::Scanned::face).collect()))),
                    Err(e) => return said(e),
                }
            }
            match crate::bridge::judge_all(&d, &account, at) {
                Ok(r) => out.push((n::K_ROWS, Value::Arr(r.rows.iter().map(crate::bridge::Row::face).collect()))),
                Err(e) => return said(e),
            }
            done(out)
        }
        n::A_TOKEN_LIST => {
            let account = match o.get(n::O_ROOT) {
                Some(_) => Some(root(o, &d)?),
                None => account_now(&d),
            };
            let chains = match o.get(n::O_CHAIN) {
                Some(c) => vec![cmd::int(c)?],
                None => match account.as_deref().and_then(|a| crate::endpoints::home_chains(&d, a)).filter(|c| !c.is_empty()) {
                    Some(set) => set,
                    None => match crate::tokens::chain_of(&d, account.as_deref()) {
                        Ok(c) => vec![c],
                        Err(r) => return rule(r),
                    },
                },
            };
            done(vec![(n::K_TOKENS, crate::tokens::listed(&d, account.as_deref(), &chains))])
        }
        n::A_DRAFT_CARRY => {
            let who = root(o, &d)?;
            let to = int(o, n::O_CHAIN)?;
            let (venue, given) = (text(o, n::O_VENUE)?, given_of(o)?);
            let w = match line_of(o, &d, &who) {
                Ok(w) => w,
                Err(v) => return v,
            };
            if w.chain_id != to {
                return rule(crate::lang::with_detail(crate::endpoints::R_NO_NODES, to));
            }
            answer(crate::align::carry_in_draft(&d, &who, &crate::align::OnWire(&w), &venue, to, &given), |m| crate::align::draft_moved_face(&m, to, &m.given))
        }
        n::A_ACCOUNT_RECEIVE => {
            let machine = match crate::pen::this_machine(&d) {
                Ok(m) => m,
                Err(r) => return rule(r.name()),
            };
            let me = root(o, &d)?;
            let (lock, _held) = match crate::pen::hold(&d, &me) {
                Ok(h) => h,
                Err(r) => return rule(r.name()),
            };
            taken(&d, crate::archive::receive(&d, &me, lock, &machine, &place(o, n::O_DIR)?))
        }
        n::A_ACCOUNT_TAKE_OVER => {
            let machine = match crate::pen::this_machine(&d) {
                Ok(m) => m,
                Err(r) => return rule(r.name()),
            };
            let file = place(o, n::O_HANDOFF)?;
            let asked = match o.get(n::O_ROOT) {
                Some(_) => root(o, &d)?,
                None => String::new(),
            };
            let me = if asked.is_empty() { crate::archive::handoff_account(&file).unwrap_or_default() } else { asked.clone() };
            let (lock, _held) = match crate::pen::hold(&d, &me) {
                Ok(h) => h,
                Err(r) => return rule(r.name()),
            };
            taken(&d, crate::archive::take_over(&d, &asked, lock, &machine, &file))
        }
        n::A_ACCOUNT_HAND_OVER => {
            let machine = match crate::pen::this_machine(&d) {
                Ok(m) => m,
                Err(r) => return rule(r.name()),
            };
            let out = place(o, n::O_OUT)?;
            let me = match o.get(n::O_ROOT) {
                Some(_) => root(o, &d)?,
                None => match crate::archive::only_account(&d) {
                    Ok(a) => a,
                    Err(r) => return rule(r.name()),
                },
            };
            let (lock, _held) = match crate::pen::hold(&d, &me) {
                Ok(h) => h,
                Err(r) => return rule(r.name()),
            };
            handed(crate::archive::hand_over(&d, &me, lock, &machine, &out), &out)
        }
        n::A_VERDICT_DRAFT => {
            let md = cmd::read_text(o.req(n::O_FILE)?)?;
            let (me, case) = (root(o, &d)?, text(o, n::O_CASE)?);
            let seat = match (o.get(n::O_SEAT).map(|a| cmd::int(a)).transpose()?, crate::verdict::drafted_seats(&d, &me, &case).as_slice()) {
                (Some(n), _) => Some(n),
                (None, [one]) => Some(*one),
                (None, []) => None,
                (None, _) => return Err(cmd::Misuse::flag(n::O_SEAT, galeed_cli::out::Said::Missing)),
            };
            let saved = crate::verdict::save_draft(&d, &me, &case, seat, &md);
            if let Ok(Some(aside)) = &saved {
                galeed_cli::out::tell(&format!("{}: {}", galeed_cli::names::BINARY, crate::lang::fill1(crate::lang::Key::DoneDraftSavedAside, &aside.display().to_string())));
            }
            answer(saved.map(|_| ()), none)
        }
        n::A_ADOPT => answer(crate::archive::adopt(&d, &root(o, &d)?, &place(o, n::O_DIR)?).map_err(|r| r.name()), |a| vec![(n::K_ADOPTED, a.face())]),
        n::A_CASE_PACK => {
            let at = o.get(n::O_NOW).map(|a| cmd::int(a)).transpose()?.unwrap_or_else(now);
            let (me, case, manifest, from) = (root(o, &d)?, text(o, n::O_CASE)?, text(o, n::O_MANIFEST)?, place(o, n::O_FILE)?);
            let current = if crate::verdict::pack_notes(&from).is_empty() {
                Vec::new()
            } else {
                let w = match line_of(o, &d, &me) {
                    Ok(w) => w,
                    Err(r) => return r,
                };
                crate::verdict::pack_current(&d, &me, &crate::publish::Line::Wire(&w), w.chain_id, &from)
            };
            let pack = crate::verdict::take_pack(&d, &me, &case, &manifest, &from, at);
            if pack.unpacked && !current.is_empty() {
                if let Err(e) = crate::dossier::keep_current(&d, &me, &case, &manifest, &current) {
                    return rule(e);
                }
            }
            if pack.unpacked {
                let g = crate::governing::of_pack(&d, &me, &crate::governing::chain_seats(&d, &me), &case, &manifest);
                let files = pack.rows.iter().map(|r| crate::governing::file_face(&r.name, r.sha256.as_deref(), &g, &manifest)).collect();
                done(vec![(n::K_COUNT, Value::Int(pack.rows.len() as u64)), (n::K_FILES, Value::Arr(files))])
            } else {
                rule(pack.says)
            }
        }
        n::A_PRECEDENT_INDEX => {
            let me = root(o, &d)?;
            let read = crate::ledger::read(&d, &me);
            let rows = match read.rows() {
                Ok(r) => r,
                Err(e) => return rule(e),
            };
            let built = crate::precedent::build(rows);
            let count = built.rows.len();
            answer(crate::precedent::write(&d, &me, &built), |()| vec![(n::K_COUNT, Value::Int(count as u64))])
        }
        n::A_DOSSIER_DESTROY => {
            let me = root(o, &d)?;
            let read = crate::ledger::read(&d, &me);
            let rows = match read.rows() {
                Ok(r) => r,
                Err(e) => return rule(e),
            };
            let due = crate::dossier::queue(&crate::dossier::holdings(&d, &me, rows), now());
            match crate::dossier::destroy_and_record(&d, &me, &due, now()) {
                Ok((gone, failed)) if failed.is_empty() => done(vec![(n::K_DESTROYED, Value::Int(gone.len() as u64))]),
                Ok((_, failed)) => rule(failed.join(" ")),
                Err(e) => rule(e),
            }
        }
        n::A_CLAUSE_TEMPLATE => {
            let me = root(o, &d)?;
            let clause = crate::amanah::Clause { category: text(o, n::O_CATEGORY)?.trim().to_string(), title: text(o, n::O_NAME)?.trim().to_string(), text: cmd::read_text(o.req(n::O_FILE)?)?.trim().to_string() };
            let hash = clause.sha256();
            let _turn = crate::kept::changing();
            let mut rows = crate::amanah::templates_read(&d, &me).unwrap_or_default();
            rows.push(clause);
            answer(crate::amanah::templates_write(&d, &me, &rows), |()| vec![(n::K_HASH, s(&hash))])
        }
        n::A_WALLET_REMIND => {
            let me = root(o, &d)?;
            let mut sets = Vec::new();
            if o.get(n::O_EVERY).is_some() {
                sets.push(crate::wallet::Set::RemindSecs(int(o, n::O_EVERY)?));
            } else if o.get(n::O_DAYS).is_some() {
                sets.push(crate::wallet::Set::RemindSecs(int(o, n::O_DAYS)?.saturating_mul(86_400)));
            }
            if o.get(n::O_AUTO_REGISTER).is_some() {
                sets.push(crate::wallet::Set::AutoRegister(o.on(n::O_AUTO_REGISTER)?));
            }
            let (prefs, wrote) = crate::wallet::change(&d, &me, |p| sets.into_iter().for_each(|x| x.apply(p)));
            let (secs, auto) = (prefs.remind_secs, prefs.auto_register);
            answer(wrote, |()| vec![(n::K_REMIND_SECS, Value::Int(secs)), (n::K_AUTO_REGISTER, Value::Bool(auto))])
        }
        n::A_ROSTER_ADOPT => {
            let me = signer_of(o, &d)?.account().to_string();
            let w = match line_of(o, &d, &me) {
                Ok(w) => w,
                Err(answer) => return answer,
            };
            answer(crate::roster::adopt_latest(&d, &me, &w), |judges| vec![(n::K_JUDGES, Value::Int(judges as u64))])
        }
        n::A_ROSTER_REMOVE => {
            let (guild, listed) = (household(o, &d, n::O_GUILD)?, address(o, n::O_LISTED)?);
            let Some(draft) = crate::roster::Draft::read(&d, &guild) else { return rule(R_NO_DRAFT) };
            let judges = draft.judges;
            let keys_of = |listed: &str| {
                let w = crate::endpoints::account_line(&d, &guild, &crate::endpoints::Named { rpcs: Vec::new(), start: None, tape: Vec::new() })?;
                let logs = crate::moves::successions_kept(&d, &guild, &crate::publish::Line::Wire(&w), w.chain_id, &w.registry, &judges)?;
                Ok(crate::complaints::row_keys(listed, &[], &[], Some(&logs)))
            };
            let published = || {
                let w = crate::endpoints::account_line(&d, &guild, &crate::endpoints::Named { rpcs: Vec::new(), start: None, tape: Vec::new() })?;
                crate::roster::published_removals_on(&d, &guild, &w)
            };
            if let Err(e) = crate::tenure::removable(&d, &guild, &listed, &keys_of, &published) {
                return rule(&e);
            }
            let _turn = crate::kept::changing();
            let Some(mut draft) = crate::roster::Draft::read(&d, &guild) else { return rule(R_NO_DRAFT) };
            answer(crate::tenure::drop_listed(&d, &guild, &mut draft, &listed), |gone| vec![(n::K_GONE, Value::Bool(gone))])
        }
        n::A_COMPLAINT_CARRY => {
            let (guild, id) = (household(o, &d, n::O_GUILD)?, text(o, n::O_ID)?);
            let Some(c) = crate::complaints::book(&d, &guild).ok().and_then(|b| b.into_iter().find(|x| x.id == id)) else { return rule(crate::complaints::R_UNKNOWN) };
            let Some(draft) = crate::roster::Draft::read(&d, &guild) else { return rule(R_NO_DRAFT) };
            let w = match line_of(o, &d, &guild) {
                Ok(w) => w,
                Err(r) => return r,
            };
            let logs = match crate::moves::successions_kept(&d, &guild, &crate::publish::Line::Wire(&w), w.chain_id, &w.registry, &draft.judges) {
                Ok(l) => l,
                Err(e) => return rule(e),
            };
            let keys_of = |listed: &str| crate::complaints::row_keys(listed, &[], &[], Some(&logs));
            let _turn = crate::kept::changing();
            let Some(draft) = crate::roster::Draft::read(&d, &guild) else { return rule(R_NO_DRAFT) };
            answer(crate::complaints::carry(&d, &guild, draft, &c, &keys_of), |d| vec![(n::K_JUDGES, Value::Int(d.judges.len() as u64))])
        }
        n::A_PANEL_DRAW => {
            let signer = signer_of(o, &d)?;
            let guild = signer.account().to_string();
            let w = match line_of(o, &d, &guild) {
                Ok(w) => w,
                Err(r) => return r,
            };
            let from = o.get(n::O_FROM).map(|a| cmd::address(a)).transpose()?;
            let handed = signer.handed().and_then(|h| h.key());
            let set = crate::endpoints::home_chains(&d, &guild).unwrap_or_default();
            let chains = if o.get(n::O_CHAIN).is_none() && set.len() > 1 { crate::panel::engaged_chains(&crate::panel::engagements(&d, &guild).unwrap_or_default(), set[0]) } else { Vec::new() };
            if chains.iter().any(|c| *c != w.chain_id) {
                let mut all = Vec::new();
                let mut head: Option<crate::panel::Draws> = None;
                for c in chains {
                    let Some(l) = crate::endpoints::chain_line(&d, &guild, c) else {
                        all.push(crate::panel::DrawRow { case: String::new(), why: Some(crate::lang::with_detail(crate::endpoints::R_NO_NODES, c)), sent: None });
                        continue;
                    };
                    match crate::panel::draw_now(&d, &guild, &crate::publish::Line::Wire(&l), c, handed.as_ref(), from.as_deref()) {
                        Ok((st, rows)) => drawn_beside(&mut head, &mut all, c, st, rows),
                        Err(e) => all.push(crate::panel::DrawRow { case: String::new(), why: Some(crate::lang::with_detail(&e, &c.to_string())), sent: None }),
                    }
                }
                return draw_answer(&head.unwrap_or_default(), &all);
            }
            match crate::panel::draw_now(&d, &guild, &crate::publish::Line::Wire(&w), w.chain_id, handed.as_ref(), from.as_deref()) {
                Ok((st, rows)) => draw_answer(&st, &rows),
                Err(e) => rule(e),
            }
        }
        n::V_AMANAH_PUBLISH => {
            let signer = signer_of(o, &d)?;
            let me = signer.account().to_string();
            let mut sh = match desk_for(&d, &signer) {
                Ok(s) => s,
                Err(answer) => return answer,
            };
            let by = match o.get(n::O_DRAFT) {
                Some(f) => crate::amanah::Draft::of(&cmd::read_json(f)?).by_acceptance(),
                None => match crate::amanah::Draft::look_by(&d, &me) {
                    Ok(x) => x,
                    Err(_) => return rule(R_NO_STUDIO_DRAFT),
                },
            };
            let (draft, set) = (by.draft, acceptance_set(&by.set));
            let said = |v: Value| set.iter().fold(v, |v, (k, x)| cmd::with(v, k, x.clone()));
            let mut card = crate::amanah::Card::read(&d, &me);
            if let Some(v) = o.get(n::O_NAME) {
                card.name = cmd::text(v)?.to_string();
            }
            sh.card = card;
            sh.read_ledger();
            let (mine, copies) = match sh.ledger.as_ref().map(crate::ledger::Read::rows) {
                Some(Ok(rows)) => (crate::amanah::personal(&crate::amanah::versions(rows)), crate::amanah::cross_copies(rows)),
                _ => return rule(crate::ledger::REFUSED_KEY),
            };
            let cross = match crate::amanah::read_doc(&d, &me) {
                Ok(doc) => crate::amanah::cross_check(doc.as_ref(), mine.last(), &copies),
                Err(why) => return rule(&crate::lang::with_detail(crate::amanah::CROSS_DOC_UNREAD, &why)),
            };
            sh.pipeline = match sh.stopped_at(&me, &draft, &mine, &cross) {
                Some((p, anchors)) => {
                    sh.anchors = anchors;
                    p
                }
                None => crate::amanah::Pipeline::default(),
            };
            sh.line_over = match line_of(o, &d, signer.account()) {
                Ok(w) => Some(w),
                Err(answer) => return answer,
            };
            let (ran, carried) = sh.publish_all(&signer, &draft);
            let steps = Value::Arr(ran.iter().map(|(i, went, said)| cmd::obj(vec![(n::K_STEP, s(crate::amanah::STEPS[*i])), (n::K_OK, Value::Bool(*went)), (n::K_SAYS, s(said))])).collect());
            if let (Some(out), false) = (o.get(n::O_DOC_OUT), sh.doc_bytes.is_empty()) {
                cmd::write(out, &sh.doc_bytes)?;
            }
            if !sh.pipeline.done() {
                let why = ran.iter().find(|(_, went, _)| !went).map_or(R_NOT_A_STEP.to_string(), |(_, _, said)| said.clone());
                return Ok(said(align_next(crate::moves::carried_face(cmd::with(rule(&why)?, n::K_STEPS, steps), &carried))));
            }
            done(vec![(n::K_STEPS, steps), (n::K_AMANAH_HASH, s(&sh.pipeline.entry_id)), (n::K_ENTRY_ID, s(&sh.pipeline.entry_id)), (n::K_WORD, s(&sh.pipeline.amanah_hash))]).map(|v| finished(said(align_next(crate::moves::carried_face(v, &carried)))))
        }
        n::V_VENUE_PAYOUT | n::V_VENUE_WITHDRAW if o.on(n::O_ALL)? => {
            let signer = signer_of(o, &d)?;
            let me = signer.key().to_string();
            let w = match line_of(o, &d, signer.account()) {
                Ok(w) => w,
                Err(answer) => return answer,
            };
            let (net, eps) = match crate::publish::Line::Wire(&w).open(w.chain_id) {
                Ok(x) => x,
                Err(e) => return rule(e),
            };
            let targets = match galeed_cli::v3::deployments(o, &net, &eps, w.chain_id, &me)? {
                Ok(t) => t,
                Err(refusal) => return Ok(refusal),
            };
            let what = address(o, if verb == n::V_VENUE_PAYOUT { n::O_PAYOUT } else { n::O_TOKEN })?;
            let unread = targets.unread.into_iter().map(|(contract, holder, refusal)| cmd::with(cmd::with(refusal, n::K_CONTRACT, s(&contract)), n::K_HOLDER, s(&holder)));
            let rows = targets
                .held
                .into_iter()
                .map(|(contract, holder)| {
                    let step = if verb == n::V_VENUE_PAYOUT { crate::work::Signing::SetPayout { wire: w.clone(), contract: contract.clone(), payout: what.clone(), holder: holder.clone() } } else { crate::work::Signing::Withdraw { wire: w.clone(), contract: contract.clone(), token: what.clone(), holder: holder.clone() } };
                    let row = cmd::with(face(&crate::work::run(crate::work::Job::Signed { data: d.clone(), signer: signer.clone(), what: step })), n::K_CONTRACT, s(&contract));
                    let skipped = row.get(n::K_TOKEN).and_then(Value::as_str) == Some(n::R_PAYOUT_DECLARED);
                    let row = if skipped { cmd::with(row, n::K_SKIPPED, Value::Bool(true)) } else { row };
                    cmd::with(row, n::K_HOLDER, s(&holder))
                })
                .chain(unread)
                .collect();
            paid_rows(rows)
        }
        _ if PRESSES.contains(&verb) => {
            let signer = signer_of(o, &d)?;
            let got = match press(verb, o) {
                Ok(Press::Sign(what)) => job(crate::work::Job::Signed { data: d.clone(), signer, what }),
                Ok(Press::Desk(what)) => job(crate::work::Job::Desk { data: d.clone(), signer, what }),
                Err(answer) => answer,
            }?;
            Ok(got)
        }
        n::A_LEDGER_RETRIEVE => {
            let me = root(o, &d)?;
            let from = place(o, n::O_FILE)?;
            let registry = match crate::endpoints::registry_read(&d, &me) {
                Ok(r) => r.map(|(_, r)| r).unwrap_or_default(),
                Err(e) => return rule(e),
            };
            let home = crate::exit::home_wire(&d, &me, &registry);
            let w = home.as_ref().map(crate::exit::of).unwrap_or_else(|| crate::exit::nowhere());
            let password = o.get(n::O_BACKUP_PASSWORD_FILE).map(|a| cmd::secret_file(a)).transpose()?.unwrap_or_default();
            let is_backup = from.extension().is_some_and(|e| e.to_string_lossy() == crate::backup::EXT);
            let source = if is_backup { crate::exit::Source::Backup { file: &from, password: &password } } else { crate::exit::Source::Bundle(&from) };
            match crate::exit::retrieve(&d, &me, &source, o.on(n::O_REPLACE)?, &w, now()) {
                Ok(crate::exit::Retrieved::Placed { taken, anchored, aside }) => done(vec![(n::K_TAKEN, Value::Int(taken as u64)), (n::K_ANCHORED_COUNT, Value::Int(anchored as u64)), (n::K_ASIDE, aside.as_deref().map_or(Value::Null, s))]),
                Ok(crate::exit::Retrieved::Clashes(c)) => Ok(cmd::with(cmd::with(cmd::refused_by(Reason::DeskRule, R_CLASHES, vec![]), n::K_COUNT, Value::Int(c.len() as u64)), n::K_CLASHES, Value::Arr(c.iter().map(crate::exit::Clash::face).collect()))),
                Err(r) => rule(r.name()),
            }
        }
        n::A_REGISTRY_SAVE => {
            let me = root(o, &d)?;
            let chain = match said_or_named(o, &d, &me)? {
                Ok(c) => c,
                Err(refused) => return Ok(refused),
            };
            let registry = address(o, n::O_REGISTRY)?;
            let book = book_given(o, chain)?;
            let kept = match say_chain(o, &d, &me, chain)? {
                Ok(k) => k,
                Err(refused) => return Ok(refused),
            };
            let undo = |kept: Option<crate::endpoints::Kept>| {
                if let Some(k) = kept {
                    let _ = k.put_back();
                }
            };
            let over = if o.many(n::O_RPC).is_empty() {
                None
            } else {
                match line_of(o, &d, &me) {
                    Ok(w) => Some(w),
                    Err(answer) => {
                        undo(kept);
                        return answer;
                    }
                }
            };
            match crate::endpoints::save_registry_with(&d, &me, chain, &registry, book, over.as_ref()) {
                Ok(v) => done(vec![(n::K_RESULT, v)]),
                Err((why, face)) => {
                    undo(kept);
                    Ok(match crate::endpoints::registry_unread(why, &face) {
                        Some(token) => cmd::with(cmd::refused_by(Reason::Read, token, vec![]), n::K_DETAIL, face),
                        None => cmd::with(cmd::refused_by(Reason::DeskRule, why, vec![]), n::K_DETAIL, face),
                    })
                }
            }
        }
        n::A_ENDPOINTS_SET => {
            let chain = match said_or_named(o, &d, &root(o, &d)?)? {
                Ok(c) => c,
                Err(refused) => return Ok(refused),
            };
            let (account, section) = endpoints_asked(o, |_| chain)?;
            answer(crate::endpoints::write(&d, &crate::account::root_of(&d, &account), &section), none)
        }
        n::A_AUDIT_FORGET => answer(crate::checked::forget(&d, &root(o, &d)?), none),
        n::A_NOTICES => match crate::notify::Book::read(&d, &root(o, &d)?) {
            Some(b) => {
                let waiting = b.waiting();
                done(vec![(n::K_NOTIFIED, Value::Arr(b.notified.iter().map(|k| s(k)).collect())), (n::K_WAITING, Value::Int(waiting as u64))])
            }
            None => rule(R_BOOK_UNREAD),
        },
        n::A_ADMISSION => {
            let carry = o.on(n::O_CARRY)?;
            let guild = household(o, &d, n::O_GUILD)?;
            let kits = match o.get(n::O_KITS) {
                Some(k) => Some(cmd::path(k)?.display().to_string()),
                None => crate::guildaudit::kits(&d, &guild),
            };
            let w = match line_of(o, &d, &guild) {
                Ok(w) => w,
                Err(refused) => return refused,
            };
            let w = w.with_kits(kits);
            let mut c = crate::admission::Case { candidate: address(o, n::O_CANDIDATE)?, conclusion: text_or(o, n::O_CONCLUSION)?, ..Default::default() };
            let line = crate::publish::Line::Wire(&w);
            let got = crate::admission::step_resolve(&mut c, &line, w.chain_id, &w.registry)
                .and_then(|()| crate::admission::step_audit(&mut c, &line, w.chain_id, galeed_cli::v4::Whole::Typed))
                .and_then(|()| crate::admission::step_file(&mut c, &d, &guild, now()));
            let got = got.and_then(|()| if carry { crate::desk_action::drafts::admission_carry(&d, &guild, &c) } else { Ok(()) });
            answer(got, |()| vec![(n::K_HASH, c.hash.as_deref().map_or(Value::Null, s))])
        }
        n::A_DUTY => {
            let mut sh = match desk_as(o, &d) {
                Ok(x) => x,
                Err(r) => return r,
            };
            let sh = &mut sh;
            let at = now();
            sh.duty_refresh(at, None, true);
            let chain = sh.chain_now.known().then(|| sh.chain_now.secs());
            let rows = crate::duty::rows(sh, chain, at);
            let rows: Vec<Value> = rows.iter().map(duty_face).collect();
            done(vec![(n::K_CHAIN_NOW, chain.map_or(Value::Null, Value::Int)), (n::K_ROWS, Value::Arr(rows)), (n::K_SAYS, Value::Arr(sh.duty_extra.says.iter().map(|x| s(x)).collect())), (n::K_STATUS, s(&sh.notify_status))])
        }
        n::A_CASES => match desk_as(o, &d) {
            Ok(mut sh) => {
                sh.read_ledger();
                crate::deskcore::cases::read_chain(&mut sh);
                let me = sh.account().unwrap_or_default();
                let rows: Vec<Value> = sh
                    .seats
                    .iter()
                    .zip(&sh.seat_items)
                    .map(|(x, item)| {
                        let g = crate::governing::of_case(&d, &me, &x.at, &x.case_id, &crate::governing::seats_of(&sh.seats, &x.at, &x.case_id));
                        let mine = g.into_iter().find(|y| y.seat == x.seat).map_or(Value::Null, |y| y.face());
                        cmd::obj(vec![(n::K_CASE, s(&x.case_id)), (n::K_SEAT, Value::Int(x.seat)), (n::K_CHAIN, Value::Int(item.chain_id)), (n::K_CONTRACT, s(&x.at)), (n::K_STATE, s(&x.state_name)), (n::K_TOKEN, s(&x.token)), (crate::governing::K_GOVERNING, mine)])
                    })
                    .collect();
                if let Some(partial) = unqueried(&sh) {
                    return partial;
                }
                match &sh.chain_says {
                    Some(why) if rows.is_empty() && !crate::deskcore::cases::is_state(why) => rule(why),
                    Some(why) if rows.is_empty() => done(vec![(n::K_ROWS, Value::Arr(rows)), (n::K_STATE, s(why)), unread_chains(&sh)]),
                    _ => done(vec![(n::K_ROWS, Value::Arr(rows)), unread_chains(&sh)]),
                }
            }
            Err(r) => r,
        },
        n::A_DISPATCH_POINTER => {
            let signer = signer_of(o, &d)?;
            let w = match wire(&d, signer.account()) {
                Ok(w) => w,
                Err(r) => return r,
            };
            let pointer = text(o, n::O_POINTER)?;
            let w = crate::publish::guild_wire(&d, signer.account(), &pointer, &w);
            answer(crate::dispatching::pointer_candidates(&crate::publish::Line::Wire(&w), &w.registry, &pointer), |c| vec![(n::K_CANDIDATES, Value::Arr(c.iter().map(|x| s(x)).collect()))])
        }
        n::A_SUCCESSIONS => match desk_as(o, &d) {
            Ok(mut sh) => {
                sh.sync_guild();
                let Some(draft) = sh.roster.draft.clone() else { return rule(R_NO_DRAFT) };
                let w = sh.line_first();
                let acct = sh.account().unwrap_or_default();
                answer(crate::moves::successions_kept(&d, &acct, &crate::publish::Line::Wire(&w), w.chain_id, &w.registry, &draft.judges), |logs| vec![(n::K_LOGS, galeed_cli::logs::value(&logs))])
            }
            Err(r) => r,
        },
        n::A_SUBSCRIPTIONS => match desk_as(o, &d) {
            Ok(sh) => {
                let Some(acct) = sh.account() else { return rule(galeed_cli::names::R_NO_KEY) };
                let (mine, w) = (crate::deskcore::subscriptions::mine(&sh), sh.line_first());
                let first = w.chain_id;
                let lines = Some(crate::panel::home_lines(&d, &acct, &w)).filter(|l| !l.is_empty()).unwrap_or_else(|| vec![(first, w)]);
                let got = match crate::panel::read_each(&d, &acct, &mine, lines, first, now()) {
                    Ok(got) => got,
                    Err(e) => return rule(e),
                };
                if let (true, Some((_, why))) = (got.on.is_empty(), got.unread.first()) {
                    return rule(why);
                }
                answer(crate::panel::subs(&d, &acct), |rows| {
                    let face = |r: &crate::panel::Sub, c: u64| cmd::obj(vec![(n::K_ADDRESS, s(&r.addr)), (n::K_CHAIN, Value::Int(c)), ("everListed", Value::Bool(r.ever_listed)), ("listed", r.read_on(c, first).map_or(Value::Null, |x| Value::Bool(x.names_me))), ("released", r.released.map_or(Value::Null, Value::Int)), ("since", Value::Int(r.since))]);
                    vec![(n::K_ROWS, Value::Arr(rows.iter().flat_map(|r| got.on.iter().map(|c| face(r, *c))).collect())), (n::K_UNREAD_ON, crate::publish::covered::unread_face(&got.unread))]
                })
            }
            Err(r) => r,
        },
        n::A_PAPERS_TRACKS | n::A_PAPERS_SUBSCRIPTIONS => {
            let me = signer_of(o, &d)?.account().to_string();
            let at = now();
            if verb == n::A_PAPERS_TRACKS {
                answer(crate::served::wire_of(&d, &me).and_then(|w| crate::inbox::check_tracks_over(&d, &me, &w, at)), |count| vec![(n::K_COUNT, Value::Int(count as u64))])
            } else {
                answer(crate::served::wire_of(&d, &me).and_then(|w| crate::served::refresh(&d, &me, &crate::publish::Line::Wire(&w), w.chain_id, &w.registry, at).map(|l| (l, w))), |(l, w)| {
                    let mut m = vec![(n::K_SOURCING, s(&l.sourcing)), (n::K_COUNT, Value::Int(l.elements.len() as u64)), (n::K_UNREAD, unread_on(&w))];
                    m.extend(l.owed.list().map(|o| (crate::served::key::OWED, Value::Arr(o.iter().map(|a| s(a)).collect()))));
                    m.extend(l.owed.unread().map(|why| (crate::served::K_OWED_UNREAD, s(why))));
                    m
                })
            }
        }
        n::A_ROSTER_READ_MEMBERS => match desk_for(&d, &signer_of(o, &d)?) {
            Ok(mut sh) => {
                sh.sync_guild();
                let (Some(g), Some(draft)) = (sh.account(), sh.roster.draft.clone()) else { return rule(R_NO_DRAFT) };
                let judges: Vec<crate::roster::Judge> = match o.get(n::O_JUDGE) {
                    Some(j) => vec![crate::roster::Judge { addr: cmd::address(j)?, since: String::new(), carried: Vec::new() }],
                    None => draft.judges.clone(),
                };
                let w = if o.many(n::O_RPC).is_empty() {
                    sh.line_first()
                } else {
                    match line_of(o, &d, &g) {
                        Ok(w) => w,
                        Err(answer) => return answer,
                    }
                };
                answer(crate::roster::read_members(&d, &g, &w, &judges), |rows| {
                    let rows = rows
                        .iter()
                        .map(|(who, r)| match r {
                            Ok(count) => cmd::obj(vec![(n::K_COUNT, Value::Int(*count as u64)), (n::K_JUDGE, s(who))]),
                            Err(why) => cmd::obj(vec![(n::K_JUDGE, s(who)), (n::K_WHY, s(why))]),
                        })
                        .collect();
                    vec![(n::K_ROWS, Value::Arr(rows))]
                })
            }
            Err(r) => r,
        },
        n::A_NAME_CARD => match desk_as(o, &d) {
            Ok(sh) => {
                let Some(me) = sh.account() else { return rule(galeed_cli::names::R_NO_KEY) };
                let judge = match o.get(n::O_JUDGE) {
                    Some(j) => cmd::address(j)?,
                    None => me.clone(),
                };
                answer(crate::retire::card_on_desk(&sh.line_first(), &d, &me, &judge), |r| crate::namecard::face(&r, n::K_JUDGE))
            }
            Err(r) => r,
        },
        n::A_GUILD_CARD => match desk_as(o, &d) {
            Ok(sh) => {
                let Some(own) = sh.guild_chain() else { return rule(galeed_cli::names::R_NO_KEY) };
                let guild = match o.get(n::O_GUILD) {
                    Some(g) => cmd::address(g)?,
                    None => own,
                };
                answer(crate::namecard::read_guild(&sh.line_first(), &guild), |r| crate::namecard::face(&r, n::K_GUILD))
            }
            Err(r) => r,
        },
        n::A_ROSTER_HISTORY => match desk_as(o, &d) {
            Ok(mut sh) => {
                sh.read_roster_history(true);
                match (&sh.roster.logs, &sh.roster.read_says) {
                    (_, Some(why)) => rule(why),
                    (Some(logs), None) => {
                        let g = sh.guild_chain().unwrap_or_default();
                        let versions: Vec<Value> = crate::roster::history(logs, &g).into_iter().map(|(f, _)| f).collect();
                        done(vec![("versions", Value::Arr(versions)), ("active", Value::Bool(crate::roster::active(logs, &g)))])
                    }
                    (None, None) => rule(said(&sh).as_str().unwrap_or(galeed_cli::names::R_NO_KEY)),
                }
            }
            Err(r) => r,
        },
        n::A_GUILD => {
            let me = signer_of(o, &d)?.account().to_string();
            let w = match wire(&d, &me) {
                Ok(w) => w,
                Err(r) => return r,
            };
            let pointer = text(o, n::O_POINTER)?;
            answer(crate::publish::read_guild(&crate::publish::guild_wire(&d, &me, &pointer, &w), &pointer), |g| {
                vec![(n::K_CARD, g.card.clone().unwrap_or(Value::Null)), (n::K_GUILD, s(&g.guild)), (n::K_JUDGES, Value::Arr(g.judges.iter().map(|x| s(x)).collect())), (n::K_TERMS_SHA256, s(&g.sha256)), ("quotes", g.quotes.clone().unwrap_or(Value::Null)), (n::K_TERMS_VERSION, Value::Int(g.version))]
            })
        }
        n::A_QUALITY | n::A_SILENCE_DELIVER | n::A_COMPLAINT_COMPARE => match desk_as(o, &d) {
            Ok(mut sh) => {
                let Some(me) = sh.key().map(str::to_string) else { return rule(galeed_cli::names::R_NO_KEY) };
                let household = sh.account().unwrap_or_else(|| me.clone());
                sh.sync_guild();
                let Some(draft) = sh.roster.draft.clone() else { return rule(R_NO_DRAFT) };
                let w = sh.line_first();
                let pointer = match crate::quality::pool_pointer(&d, &household, w.chain_id) {
                    Ok(p) => p,
                    Err(e) => return rule(e),
                };
                let who: Vec<String> = draft.judges.iter().map(|j| j.addr.clone()).collect();
                let complained = if verb == n::A_COMPLAINT_COMPARE {
                    let id = text(o, n::O_ID)?;
                    crate::complaints::book(&d, &household).ok().and_then(|b| b.into_iter().find(|x| x.id == id)).map(|c| c.judge)
                } else {
                    None
                };
                let one: Vec<String> = complained.iter().flat_map(|j| who.iter().filter(move |a| a.eq_ignore_ascii_case(j))).cloned().collect();
                let profiles = crate::quality::profiles_on(&w, &pointer, if one.is_empty() { &who } else { &one }, &crate::panel::guild_chains(&d, &household, w.chain_id), &crate::quality::other_lines(&d, &household, w.chain_id));
                match verb {
                    n::A_QUALITY => done(vec![(n::K_PROFILES, Value::Arr(profiles.iter().map(profile_face).collect()))]),
                    n::A_SILENCE_DELIVER => {
                        let opts = match crate::silence::options(&d, &household) {
                            Ok(x) => x,
                            Err(e) => return rule(e),
                        };
                        let rows = match crate::silence::all(crate::quality::in_roster_order(&profiles, Some(&draft)), opts) {
                            Ok(r) => r,
                            Err(why) => return rule(why),
                        };
                        match crate::silence::deliver(&d, &household, &rows, &sh.notify_program) {
                            Ok(d) if !d.sent.errors.is_empty() => rule(d.sent.errors.join("; ")),
                            got => {
                                let said = answer(got, |d| d.face(&rows))?;
                                let off: Vec<(String, Value)> = profiles.iter().flat_map(|p| p.off.iter().map(|(c, why)| (format!("{}:{c}", p.listed), ruled(why)))).collect();
                                Ok(if said.get(n::K_OK) == Some(&Value::Bool(true)) { galeed_cli::codes_own::undone(off, said) } else { said })
                            }
                        }
                    }
                    _ => {
                        let id = text(o, n::O_ID)?;
                        let Some(c) = crate::complaints::book(&d, &household).ok().and_then(|b| b.into_iter().find(|x| x.id == id)) else { return rule(R_NO_COMPLAINT) };
                        let period = match crate::complaints::period(&text_or(o, n::O_FROM)?, &text_or(o, n::O_TO)?) {
                            Ok(p) => p,
                            Err(why) => return rule(why),
                        };
                        let prof = profiles.iter().find(|x| x.of_record(&c.judge)).cloned();
                        let Some(prof) = prof else { return rule(crate::complaints::R_NEED_PROFILE) };
                        let on = match crate::gcases::rows(&profiles).into_iter().find(|r| !c.case.is_empty() && r.seat.case_id.eq_ignore_ascii_case(&c.case)) {
                            Some(r) => r.item.chain_id,
                            None => match prof.off.first() {
                                Some((chain, why)) => return rule(crate::lang::with_detail(why, chain)),
                                None => w.chain_id,
                            },
                        };
                        let w = if on == w.chain_id { w } else { crate::endpoints::read_line(&d, &household, on) };
                        let got = crate::publish::Line::Wire(&w).open(w.chain_id).map(|(net, eps)| crate::complaints::ledger_compare_on(&net, &eps, w.chain_id, &prof, period));
                        match got {
                            Ok(v) => answer(crate::complaints::keep_ledger(&d, &household, &id, v.clone()), |()| vec![(n::K_LEDGER, v)]),
                            Err(e) => rule(e),
                        }
                    }
                }
            }
            Err(r) => r,
        },
        n::A_NETWORK_CHECK => {
            let w = match wire(&d, &root(o, &d)?) {
                Ok(w) => w,
                Err(r) => return r,
            };
            let (net, eps) = match crate::publish::net_with_wire(&w) {
                Ok(x) => x,
                Err(why) => return rule(why),
            };
            let (t, each, aside) = {
                let _shown = galeed_chain::nodes::shown();
                let served = whole_table(&net.wire, &net.rpcs);
                galeed_chain::consensus::kept_out(&net.wire, &served, w.chain_id);
                let t = galeed_chain::chaintime::chain_time(&net.wire, &eps, w.chain_id);
                let aside: Vec<String> = net.rpcs.iter().filter(|a| galeed_chain::consensus::unheard(&net.wire.place(a))).cloned().collect();
                (t, served, aside)
            };
            let nodes = node_answers(&w, &net.rpcs, &each, &aside);
            let block = t.reading.agreed_value().or_else(|| t.reading.single_source_value());
            match block.and_then(|v| v.get(galeed_chain::chaintime::TIMESTAMP)).and_then(Value::as_str).and_then(galeed_chain::chaintime::hex_quantity) {
                Some(secs) => done(vec![(n::K_CHAIN_NOW, Value::Int(secs)), (n::K_SOURCING, s(t.reading.kind())), (n::K_NODE_ANSWERS, nodes), (n::K_UNREAD, galeed_cli::net::unread_face(&net.wire, &eps, w.chain_id))]),
                None => rule(crate::publish::reading_failure(&t.reading)).map(|v| with_member(v, n::K_NODE_ANSWERS, nodes)),
            }
        }
        n::A_TOKEN_FILL => {
            let who = root(o, &d)?;
            let w = match wire(&d, &who) {
                Ok(w) => w,
                Err(r) => return r,
            };
            let lines = Some(crate::panel::home_lines(&d, &who, &w)).filter(|l| !l.is_empty()).unwrap_or_else(|| vec![(w.chain_id, w)]);
            filled_answer(crate::tokens::fill_each(&d, &lines.into_iter().map(|(_, w)| w).collect::<Vec<_>>()))
        }
        n::A_SUBMISSIONS => match desk_as(o, &d) {
            Ok(mut sh) => {
                match (o.get(n::O_CASE), o.get(n::O_CONTRACT)) {
                    (Some(case), Some(at)) => {
                        let (case, at) = (cmd::text(case)?.to_string(), cmd::text(at)?.to_ascii_lowercase());
                        crate::deskcore::cases::read_chain_at(&mut sh, &at);
                        crate::deskcore::verdicts::load_others(&mut sh, &at, &case, true);
                        if !sh.seats.iter().zip(sh.seat_items.iter()).any(|(x, i)| x.case_id == case && x.venue_at(i).eq_ignore_ascii_case(&at)) {
                            if let Some(partial) = unqueried(&sh) {
                                return partial;
                            }
                            if let Some((chain, _, why)) = sh.chains_unread.first() {
                                return rule(crate::lang::with_detail(why, chain));
                            }
                            if let Some(why) = sh.chain_says.as_ref().filter(|w| !crate::deskcore::cases::is_state(w)) {
                                return rule(why);
                            }
                        }
                        let rows: Vec<Value> = sh.submissions.iter().filter(|c| c.case_id == case && c.at == at).map(committed_face).collect();
                        match sh.committed.iter().find(|c| c.case_id == case && c.at == at).and_then(|c| c.all.clone()) {
                            Some(Err(why)) => rule(why.says()),
                            _ => done(vec![(n::K_ROWS, Value::Arr(rows))]),
                        }
                    }
                    _ => {
                        sh.read_ledger();
                        crate::deskcore::cases::read_chain(&mut sh);
                        crate::deskcore::verdicts::read_submissions(&mut sh, None, true);
                        if let Some(partial) = unqueried(&sh) {
                            return partial;
                        }
                        match &sh.chain_says {
                            Some(why) if sh.submissions.is_empty() && !crate::deskcore::cases::is_state(why) => rule(why),
                            _ => {
                                let unread = sh.committed.iter().filter_map(|c| Some(cmd::obj(vec![(n::K_CASE, s(&c.case_id)), (n::K_CHAIN, Value::Int(c.chain)), (n::K_CONTRACT, s(&c.at)), (n::K_WHY, s(&c.says.as_ref()?.says()))]))).collect();
                                done(vec![(n::K_ROWS, Value::Arr(sh.submissions.iter().map(committed_face).collect())), (n::K_UNREAD, Value::Arr(unread)), unread_chains(&sh)])
                            }
                        }
                    }
                }
            }
            Err(r) => r,
        },
        n::A_WALLET => match desk_as(o, &d) {
            Ok(mut sh) => {
                sh.wallet_refresh(None, false);
                if let Some(partial) = unqueried(&sh) {
                    return partial;
                }
                if let Some(why) = sh.chain_says.clone().filter(|w| sh.seats.is_empty() && !crate::deskcore::cases::is_state(w)) {
                    return rule(why);
                }
                let rows: Vec<Value> = sh
                    .wallet_rows
                    .iter()
                    .map(|r| cmd::obj(vec![("canWithdraw", Value::Bool(r.can_withdraw())), ("claimable", r.claimable.face()), (n::K_CHAIN, Value::Int(r.chain_id)), (n::K_CONTRACT, s(&r.contract)), (n::K_PAYOUT, s(&r.payout)), ("registered", Value::Bool(r.registered())), (n::K_TOKEN, s(&r.token))]))
                    .collect();
                match sh.wallet_says {
                    Some(why) => rule(why.to_string()),
                    None => done(vec![(n::K_ROWS, Value::Arr(rows)), unread_chains(&sh)]),
                }
            }
            Err(r) => r,
        },
        n::A_STUCK => {
            let me = root(o, &d)?;
            let keys = crate::moves::record_of(&d, &me);
            let rows = galeed_cli::net::in_flight_of(&d, &keys);
            let list = Value::Arr(rows.iter().map(|(c, h)| cmd::obj(vec![(n::B_CHAIN_ID, Value::Int(*c)), (n::K_TX_HASH, s(h))])).collect());
            match o.get(n::O_TX) {
                Some(tx) => {
                    let tx = cmd::text(tx)?.to_string();
                    let w = match line_on(o, &d, &me, rows.iter().find(|(_, h)| h.eq_ignore_ascii_case(tx.trim())).map(|(c, _)| *c)) {
                        Ok(w) => w,
                        Err(r) => return r,
                    };
                    let sender = crate::moves::sender_of(&d, &me, &tx).map_or_else(|| given_root(o), Ok)?;
                    done(vec![(n::K_ROWS, list), (n::K_CHECK, crate::publish::stuck_check(&w, &sender, &tx))])
                }
                None => done(vec![(n::K_ROWS, list)]),
            }
        }
        n::P_ENGAGE_LANDED_VERB => match desk_as(o, &d) {
            Ok(sh) => {
                let Some(acct) = sh.account() else { return rule(galeed_cli::names::R_NO_KEY) };
                let tx = o.req(n::O_TX).and_then(|a| cmd::word(a))?;
                let w = if o.many(n::O_RPC).is_empty() {
                    sh.line_first()
                } else {
                    match line_of(o, &d, &acct) {
                        Ok(w) => w,
                        Err(answer) => return answer,
                    }
                };
                answer(crate::panel::landed_by_tx(&d, &acct, &crate::publish::Line::Wire(&w), w.chain_id, &tx), |count| vec![(n::K_COUNT, Value::Int(count as u64))])
            }
            Err(r) => r,
        },
        n::A_COMPANY | n::A_COMPANY_SAVE => match desk_as(o, &d) {
            Ok(sh) => {
                let Some(acct) = sh.account() else { return rule(galeed_cli::names::R_NO_KEY) };
                let w = if o.many(n::O_RPC).is_empty() {
                    sh.line_first()
                } else {
                    match line_of(o, &d, &acct) {
                        Ok(w) => w,
                        Err(answer) => return answer,
                    }
                };
                let line = crate::publish::Line::Wire(&w);
                if verb == n::A_COMPANY {
                    answer(crate::company::refresh(&d, &acct, &line, w.chain_id, now()), |count| vec![(n::K_COUNT, Value::Int(count as u64))])
                } else {
                    let time_check = o.on(n::O_TIME_CHECK)?;
                    match crate::company::save(&d, &acct, o.on(n::O_OPEN)?, &text_or(o, n::O_COMPANY)?, time_check, &line, w.chain_id) {
                        Ok(v) => done(vec![(n::K_RESULT, v)]),
                        Err(face) => rule(crate::roster::reason_of(&face)),
                    }
                }
            }
            Err(r) => r,
        },
        n::A_ROSTER_ESTIMATE => match desk_as(o, &d) {
            Ok(sh) => {
                let Some(guild) = sh.account() else { return rule(R_NO_DRAFT) };
                let w = sh.line_first();
                let at = match crate::roster::on_chain(&d, &guild, None) {
                    Ok(a) => a,
                    Err(e) => return rule(e),
                };
                let built = match crate::roster::build_now(&d, &guild, w.chain_id, now()) {
                    Ok(b) => b,
                    Err(e) => return rule(e),
                };
                if let Some(refused) = crate::roster::build_refusal(&built) {
                    return Ok(refused);
                }
                if let Some(out) = o.get(n::O_OUT) {
                    cmd::write(out, &cmd::canon(&built.file)?)?;
                }
                match crate::roster::estimate(&w, &at, &built) {
                    Ok((gas, fee, fallback)) => done(vec![(n::K_GAS, Value::Int(gas)), (n::K_FEE, s(&fee.to_string())), (K_FEE_FALLBACK, Value::Bool(fallback)), (n::K_WORD, s(&built.hash))]),
                    Err(why) => rule(why),
                }
            }
            Err(r) => r,
        },
        _ => Ok(cmd::refused(Reason::Args, vec![])),
    }
}

#[cfg(test)]
mod node_tests {
    use super::*;
    use galeed_chain::consensus::Served;

    #[test]
    fn a_node_not_counted_right_now_is_named_with_the_reason_and_the_others_are_compared() {
        let w = crate::endpoints::Wire::of_nodes(1, &["https://a.example", "https://b.example", "https://c.example"]);
        let names: Vec<String> = ["rpc-1", "rpc-2", "rpc-3"].map(String::from).to_vec();
        let served = [(names[0].clone(), Served::Said(1)), (names[1].clone(), Served::Said(1)), (names[2].clone(), Served::Said(5))];
        let rows = node_answers(&w, &names, &served, &names[1..2]);
        let rows = rows.as_arr().expect("one row a node");
        let compared: Vec<bool> = rows.iter().map(|r| r.get(n::K_COMPARED) == Some(&Value::Bool(true))).collect();
        assert_eq!(compared, [true, false, false], "{rows:?}");
        let said = |i: usize| rows[i].get(n::K_SAID).and_then(Value::as_str).unwrap_or_default().to_string();
        assert_eq!(said(0), "");
        assert!(said(1).contains(&galeed_chain::errors::tail_of(&galeed_chain::errors::ChainError::of("b", galeed_chain::judge::Missing::Trouble(galeed_chain::consensus::chain_pending())).said().1)), "{}", said(1));
        assert!(!said(2).is_empty(), "the node of another chain says so");
    }
}

#[cfg(test)]
mod unsent_tests {
    use super::*;
    use crate::casepost::sent_tests::out;
    use galeed_casepost::post;

    #[test]
    fn a_letter_some_of_those_it_was_sent_to_took_nothing_is_refused_unsent_with_each_row_and_one_the_rest_do_not_receive_is_sent() {
        let (a, b, c) = ("0x00000000000000000000000000000000000000a1", "0x00000000000000000000000000000000000000a2", "0x00000000000000000000000000000000000000a3");
        let row = |x: &str, state: &str| post::Delivery { address: x.into(), seat: "party".into(), state: state.into(), why: None, stands_for: x.into() };
        let letter = |rows: Vec<post::Delivery>| post::Sent::Done(post::Out { id: "ef".repeat(32), seq: 5, to: rows });
        let v = post_kept(crate::casepost::judged(letter(vec![row(a, post::DELIVERED), row(b, post::DELIVERED), row(c, post::FAILED)]), &crate::casepost::Aim::All)).expect("an answer");
        assert_eq!(v.get(n::K_OK), Some(&Value::Bool(false)), "victim: a judge told a letter went to the case while one member it was sent to got nothing: {v:?}");
        assert_eq!(v.get(n::K_TOKEN).and_then(Value::as_str), Some(post::E_UNSENT), "{v:?}");
        assert_eq!(cmd::exit_of(&v), galeed_cli::codes::Exit::Unanswered, "{v:?}");
        assert_eq!(cmd::exit_of(&v).code(), 4, "no relay took it: a send to try again, the exit 4 as ERAVON answers: {v:?}");
        assert!(v.get(n::K_DETAIL).and_then(Value::as_str).is_some_and(|d| d.contains("1 of the 3")), "{v:?}");
        let states: Vec<&str> = match v.get("to") {
            Some(Value::Arr(rows)) => rows.iter().filter_map(|r| r.get("state").and_then(Value::as_str)).collect(),
            _ => Vec::new(),
        };
        assert_eq!(states, vec![post::DELIVERED, post::DELIVERED, post::FAILED], "each row as it stands: {v:?}");
        let calm = post_kept(crate::casepost::judged(letter(vec![row(a, post::DELIVERED), row(b, post::OFF)]), &crate::casepost::Aim::All)).expect("an answer");
        assert_eq!(calm.get(n::K_OK), Some(&Value::Bool(true)), "a member who does not receive is not a send that failed: {calm:?}");
        let handed = post_kept(crate::casepost::judged(letter(vec![row(a, post::NOT_CURRENT), row(b, post::NOT_CURRENT)]), &crate::casepost::Aim::All)).expect("an answer");
        assert_eq!(handed.get(n::K_TOKEN).and_then(Value::as_str), Some(post::E_NOT_CURRENT), "{handed:?}");
        assert!(matches!(handed.get("to"), Some(Value::Arr(r)) if r.len() == 2), "{handed:?}");
        let gone = |x: &str| post::Delivery { why: Some(post::NOT_MEMBER.into()), ..row(x, post::FAILED) };
        let left = post_kept(crate::casepost::judged(letter(vec![gone(a), gone(b)]), &crate::casepost::Aim::All)).expect("an answer");
        assert_eq!(left.get(n::K_TOKEN).and_then(Value::as_str), Some(galeed_casepost::refuse::NOT_MEMBER), "victim: a former judge told to resend what never leaves: {left:?}");
        let half = post_kept(crate::casepost::judged(letter(vec![gone(a), row(b, post::FAILED)]), &crate::casepost::Aim::All)).expect("an answer");
        assert_eq!(half.get(n::K_TOKEN).and_then(Value::as_str), Some(post::E_UNSENT), "one of them a relay's: to be resent: {half:?}");
    }

    #[test]
    fn the_command_line_answers_a_letter_no_relay_took_as_the_window_does() {
        let refused = post_said(crate::casepost::answer_of(post::Sent::Done(out(&[post::FAILED])), &crate::casepost::Aim::All)).expect("an answer");
        assert_eq!(refused.get(n::K_OK), Some(&Value::Bool(false)), "victim: one sending through the command line or MCP told ok while no relay took it: {refused:?}");
        assert!(galeed::json::canon_bytes(&refused).windows(post::E_UNSENT.len()).any(|w| w == post::E_UNSENT.as_bytes()), "{refused:?}");
        assert_ne!(cmd::exit_of(&refused).code(), 0, "the exit is not 0");
        let sent = post_said(crate::casepost::answer_of(post::Sent::Done(out(&[post::DELIVERED, post::OFF])), &crate::casepost::Aim::All)).expect("an answer");
        assert_eq!((sent.get(n::K_OK), cmd::exit_of(&sent).code()), (Some(&Value::Bool(true)), 0));
    }

    #[test]
    fn the_command_line_answers_a_resend_by_the_rows_sent_this_time_not_by_rows_reached_before() {
        let (a, b) = ("0x00000000000000000000000000000000000000a1", "0x00000000000000000000000000000000000000a2");
        let row = |x: &str, seat: &str, state: &str| post::Delivery { address: x.into(), seat: seat.into(), state: state.into(), why: None, stands_for: x.into() };
        let aim = crate::casepost::Aim::Rows(vec![row(b, "seller", post::FAILED)]);
        for (state, code) in [(post::FAILED, post::E_UNSENT), (post::NOT_CURRENT, post::E_NOT_CURRENT)] {
            let o = post::Out { id: "ef".repeat(32), seq: 5, to: vec![row(a, "buyer", post::DELIVERED), row(b, "seller", state)] };
            let refused = post_said(crate::casepost::answer_of(post::Sent::Done(o), &aim)).expect("an answer");
            assert_eq!(refused.get(n::K_OK), Some(&Value::Bool(false)), "{state}: victim: a script reading ok, told a resent letter went out while the member it went to this time got nothing: {refused:?}");
            assert!(galeed::json::canon_bytes(&refused).windows(code.len()).any(|w| w == code.as_bytes()), "{state}: {refused:?}");
            assert_ne!(cmd::exit_of(&refused).code(), 0, "{state}: the exit is not 0");
        }
    }

    #[test]
    fn the_command_line_refuses_a_letter_whose_signing_key_was_handed_over_and_never_answers_it_sent() {
        let refused = post_said(crate::casepost::answer_of(post::Sent::Done(out(&[post::NOT_CURRENT, post::NOT_CURRENT])), &crate::casepost::Aim::All)).expect("an answer");
        assert_eq!(refused.get(n::K_OK), Some(&Value::Bool(false)), "victim: a script reading ok, told a resent letter went out while every row stayed unsent: {refused:?}");
        assert!(galeed::json::canon_bytes(&refused).windows(post::E_NOT_CURRENT.len()).any(|w| w == post::E_NOT_CURRENT.as_bytes()), "{refused:?}");
        assert_ne!(cmd::exit_of(&refused).code(), 0, "the exit is not 0");
    }
}

#[cfg(test)]
mod partial_tests {
    #[test]
    fn a_step_left_undone_inside_an_answer_is_named_and_never_answered_as_a_piece_of_text() {
        use galeed::json::{read_open, Value};
        for (body, token) in [(r#"{"judgeDoc":{"ok":false,"owedOn":[],"says":"chain-read"},"ok":true}"#, "chain-read"), (r#"{"ok":true,"settled":{"ok":false,"why":"payout-unread:split:x"}}"#, "payout-unread")] {
            let got = super::finished(read_open(body.as_bytes()).expect("json"));
            assert_eq!((got.get("ok"), got.get("token").and_then(Value::as_str)), (Some(&Value::Bool(false)), Some(token)), "victim: a script that branches on the name and is given a piece of JSON: {got:?}");
        }
    }

    #[test]
    fn a_panel_the_second_network_could_not_judge_is_told_and_never_ok() {
        use crate::panel::Draws;
        let (mut head, mut all) = (None, Vec::new());
        super::drawn_beside(&mut head, &mut all, 1, Draws { cases: vec![("0xa1".into(), 1)], ..Draws::default() }, Vec::new());
        super::drawn_beside(&mut head, &mut all, 10, Draws { cases: vec![("0xa2".into(), 2)], unread: vec![("0xe7".into(), 7)], said: Some(crate::publish::CHAIN_UNREAD.to_string()), ..Draws::default() }, Vec::new());
        let got = super::draw_answer(&head.expect("both"), &all).expect("an answer");
        let said = galeed::json::canonical_text(&got);
        assert_eq!(got.get("ok"), Some(&galeed::json::Value::Bool(false)), "victim: a guild told every draw was made while a case on its second network waits: {said}");
        assert!(said.contains("0xe7") && got.get(crate::panel::draw_key::WATCHING).and_then(galeed::json::Value::as_int) == Some(2), "{said}");
    }

    #[test]
    fn a_chain_read_that_left_items_unasked_is_the_chain_not_read_never_ok_with_fewer_rows() {
        let d = std::env::temp_dir().join(format!("cli-unqueried-{}", std::process::id()));
        let mut sh = crate::state::Shell::new(d);
        assert!(super::unqueried(&sh).is_none(), "问全了即不拦");
        sh.cases_unqueried = 2;
        let got = super::unqueried(&sh).expect("有没问到的即拦").expect("一个答");
        assert_eq!(got.get(galeed_cli::names::K_REASON).and_then(galeed::json::Value::as_str), Some("E_UNREACHABLE"), "{got:?}");
    }
}

#[cfg(test)]
mod press_tests {
    use super::*;

    #[cfg(not(feature = "wire-fixture"))]
    #[test]
    fn the_desks_gate_names_a_network_value_not_in_form() {
        let opts = |verb: &str, args: &[&str]| {
            let (spec, _) = galeed_cli::rows_own::row(verb).expect("a desk verb's row");
            Opts::parse(&args.iter().map(std::ffi::OsString::from).collect::<Vec<_>>(), spec).expect("the flags read")
        };
        let flag = |r: Result<Option<Value>, Misuse>| r.err().map(|m| m.subject.spelled());
        assert_eq!(flag(network_fixed(n::A_REGISTRY_SAVE, &opts(n::A_REGISTRY_SAVE, &["--registry", "0xa7"]), None, &[], &[])), Some("--registry".to_string()));
        assert_eq!(flag(network_fixed(n::A_ENDPOINTS_SET, &opts(n::A_ENDPOINTS_SET, &["--start-block", "07"]), None, &[], &[])), Some("--start-block".to_string()));
        let other = network_fixed(n::A_REGISTRY_SAVE, &opts(n::A_REGISTRY_SAVE, &["--registry", "0x00000000000000000000000000000000000000a7"]), None, &[], &[]).expect("well-formed").expect("refused");
        assert_eq!(other.get(n::K_TOKEN).and_then(Value::as_str), Some(R_NETWORK_FIXED));
        for p in &galeed_cli::chain::ROWS {
            let own = p.from_block.to_string();
            assert_eq!(network_fixed(n::A_ENDPOINTS_SET, &opts(n::A_ENDPOINTS_SET, &["--start-block", own.as_str()]), Some(p.id), &[p.id], &[]).ok(), Some(None), "the home row's own start");
        }
        let sepolia = galeed_cli::chain::SEPOLIA_ROW.from_block.to_string();
        assert!(network_fixed(n::A_ENDPOINTS_SET, &opts(n::A_ENDPOINTS_SET, &["--start-block", sepolia.as_str()]), Some(galeed_cli::chain::MAINNET_ROW.id), &[galeed_cli::chain::MAINNET_ROW.id], &[]).ok().flatten().is_some(), "Sepolia's start on a mainnet home");
    }

    #[cfg(not(feature = "wire-fixture"))]
    #[test]
    fn a_home_with_no_chain_set_to_a_chain_off_the_table_is_judged_by_the_contract_check_and_a_home_with_a_chain_keeps_it() {
        let opts = |verb: &str, args: &[&str]| {
            let (spec, _) = galeed_cli::rows_own::row(verb).expect("a desk verb's row");
            Opts::parse(&args.iter().map(std::ffi::OsString::from).collect::<Vec<_>>(), spec).expect("the flags read")
        };
        let down = ["--chain", "424331", "--registry", "0x5fbdb2315678afecb367f032d93f642f64180aa3", "--rpc", "http://127.0.0.1:9/"];
        for verb in [n::A_REGISTRY_SAVE, n::A_ENDPOINTS_SET] {
            let args: Vec<&str> = down.iter().copied().filter(|a| verb == n::A_REGISTRY_SAVE || !a.starts_with("--registry") && !a.starts_with("0x5f")).collect();
            let got = network_fixed(verb, &opts(verb, &args), None, &[], &[]).expect("well-formed").expect("refused by the check");
            assert_ne!(got.get(n::K_TOKEN).and_then(Value::as_str), Some(R_NETWORK_FIXED), "{verb}:不再是 network-fixed,是检测的拒:{got:?}");
            assert_eq!(got.get(n::K_TOKEN).and_then(Value::as_str), Some(crate::fault::Known::Unreachable.as_str()), "{verb}:节点不通,照添链那一路具名:{got:?}");
        }
        assert_eq!(network_fixed(n::A_ENDPOINTS_SET, &opts(n::A_ENDPOINTS_SET, &["--chain", "424331"]), None, &[], &[]).ok(), Some(None), "没给节点:交给动词自己答 chain-unset");
        let on_home = network_fixed(n::A_REGISTRY_SAVE, &opts(n::A_REGISTRY_SAVE, &down), Some(galeed_cli::chain::MAINNET_ROW.id), &[galeed_cli::chain::MAINNET_ROW.id], &[]).expect("well-formed");
        assert!(on_home.is_some(), "已定链的家改到别的链照旧拒");
    }

    #[test]
    fn a_chain_named_on_a_home_verb_is_taken_from_the_homes_set_and_one_outside_it_is_refused_by_name() {
        let opts = |verb: &str, args: &[&str]| {
            let (spec, _) = galeed_cli::rows_own::row(verb).expect("a desk verb's row");
            Opts::parse(&args.iter().map(std::ffi::OsString::from).collect::<Vec<_>>(), spec).expect("the flags read")
        };
        let set = [galeed_cli::names::MAINNET, galeed_cli::names::OP_MAINNET];
        let on = |c: &str| network_fixed(n::A_REST_ADD, &opts(n::A_REST_ADD, &["--chain", c, "--base", "https://rest.example"]), Some(set[0]), &set, &[]);
        assert_eq!(on("10").ok(), Some(None), "a chain of the set");
        assert_eq!(on("1").ok(), Some(None), "the first chain");
        assert_eq!(on("424242").ok(), Some(None), "a verb the home's own action does names a chain it has not added itself: CHAIN_NOT_ADDED");
        let token = |c: &str| network_fixed(n::A_TOKEN_ADD, &opts(n::A_TOKEN_ADD, &["--chain", c, "--token", "0x00000000000000000000000000000000000000a7", "--decimals", "6"]), Some(set[0]), &set, &[]);
        assert_eq!(token("10").ok(), Some(None), "a chain of the set");
        let refused = token("424242").expect("well-formed").expect("refused");
        assert_eq!(refused.get(n::K_TOKEN).and_then(Value::as_str), Some(crate::align::R_NOT_ADDED), "{refused:?}");
        for verb in CHAIN_VERBS {
            assert!(galeed_cli::rows_own::row(verb).is_some(), "{verb} is a verb of the command line");
        }
        assert_eq!(network_fixed(n::A_CHAIN_ADD, &opts(n::A_CHAIN_ADD, &["--chain", "424242"]), Some(set[0]), &set, &[]).ok(), Some(None), "adding a chain names a chain outside the set");
    }

    #[test]
    fn chain_cells_are_the_preset_row_or_the_typed_cells_and_both_or_an_endpoint_of_another_chain_are_refused() {
        let opts = |verb: &str, args: &[&str]| {
            let (spec, _) = galeed_cli::rows_own::row(verb).expect("a desk verb's row");
            Opts::parse(&args.iter().map(std::ffi::OsString::from).collect::<Vec<_>>(), spec).expect("the flags read")
        };
        let op = crate::deploy::of_kind(crate::deploy::Kind::Preset).next().unwrap();
        assert_eq!(crate::cli_family::chain_cells(&opts(n::A_CHAIN_ADD, &["--preset", op.name])).unwrap(), crate::own::preset_cells(op));
        assert!(crate::cli_family::chain_cells(&opts(n::A_CHAIN_ADD, &["--preset", "nowhere"])).is_err(), "a preset not in the table");
        assert!(crate::cli_family::chain_cells(&opts(n::A_CHAIN_ADD, &["--preset", op.name, "--chain", "10"])).is_err(), "a preset and a chain both");
        let typed = crate::cli_family::chain_cells(&opts(n::A_CHAIN_ADD, &["--chain", "424242", "--endpoint", "424242=https://a.example", "--endpoint", "https://b.example", "--from-block", "9"])).unwrap();
        assert_eq!(typed[crate::chainpages::NODES], "https://a.example\nhttps://b.example");
        assert_eq!(typed[crate::chainpages::FROM], "9");
        assert_eq!(typed[crate::chainpages::CONTRACTS], crate::own::prefilled(crate::own::Contract::Registry, Some(424242)), "the registry is prefilled at the same address");
        let index = |args: &[&str]| crate::cli_family::chain_cells(&opts(n::A_CHAIN_ADD, args)).unwrap()[crate::chainpages::INDEXES].clone();
        let given = op.log_indexes.join(" ");
        assert_eq!(index(&["--chain", &op.chain_id.to_string(), "--endpoint", "https://own.example"]), given, "a known chain on the owner's own public node takes it");
        assert_eq!(index(&["--chain", &op.chain_id.to_string(), "--endpoint", "http://127.0.0.1:1"]), "", "none beside a node on this machine alone");
        assert_eq!(index(&["--chain", "42", "--endpoint", "https://own.example"]), "", "a chain off the table takes none");
        assert!(crate::cli_family::chain_cells(&opts(n::A_CHAIN_ADD, &["--chain", "424242", "--endpoint", "10=https://a.example"])).is_err(), "an endpoint of another chain");
    }

    #[test]
    fn a_refusals_token_is_the_rules_name_and_its_evidence_is_detail() {
        let got = ruled(&crate::lang::with_detail(crate::tenure::R_NOT_OWN, "refused=succeed-not-own"));
        assert_eq!(got.get(n::K_TOKEN).and_then(Value::as_str), Some(crate::tenure::R_NOT_OWN), "{got:?}");
        assert_eq!(got.get(n::K_DETAIL).and_then(Value::as_str), Some("refused=succeed-not-own"), "{got:?}");
        assert_eq!(got.get(n::K_REASON).and_then(Value::as_str), Some("E_DESK_RULE"));
        let bare = ruled(crate::tenure::R_NOT_OWN);
        assert_eq!(bare.get(n::K_TOKEN).and_then(Value::as_str), Some(crate::tenure::R_NOT_OWN));
        assert!(bare.get(n::K_DETAIL).is_none(), "无细节即无 detail:{bare:?}");
        let broke = ruled(&crate::lang::with_detail(R_BROKE, "a:b"));
        assert_eq!((broke.get(n::K_TOKEN).and_then(Value::as_str), broke.get(n::K_DETAIL).and_then(Value::as_str)), (Some(R_BROKE), Some("a:b")), "细节里再有冒号照留在 detail");
    }

    #[test]
    fn a_handed_on_key_is_refused_by_its_own_row_at_every_press() {
        let got = rule("already-succeeded:current=0x00000000000000000000000000000000000000c7:from=0x7e5f4552091a69125d5dfcb7b8c2659029395bdf").unwrap();
        assert_eq!(got.get(n::K_REASON).and_then(Value::as_str), Some("E_ALREADY_SUCCEEDED"));
        assert_eq!(got.get(n::K_TOKEN).and_then(Value::as_str), Some("already-succeeded"));
        assert_eq!(got.get(n::K_CURRENT).and_then(Value::as_str), Some("0x00000000000000000000000000000000000000c7"));
        assert_eq!(rule("not-the-current-key:already-succeeded:current=0xc7").unwrap().get(n::K_REASON).and_then(Value::as_str), Some("E_DESK_RULE"), "别一行的名不归这一行");
    }

    #[test]
    fn every_verb_that_sends_is_a_press_or_a_run_of_presses() {
        let family: Vec<&str> = crate::door::verbs().iter().map(|(v, _)| *v).collect();
        for &v in galeed_cli::verbs::VERBS.iter() {
            if crate::cover::sends(v) && !family.contains(&v) && !crate::cli_family::VERBS.contains(&v) && !KERNEL_RUNS.contains(&v) {
                assert!(PRESSES.contains(&v) || RUNS.contains(&v), "{v} sends and is no press");
            }
        }
        for v in PRESSES.iter().chain(RUNS) {
            assert!(crate::cover::answers(v), "{v} is no press of the window");
        }
    }

    #[test]
    fn a_node_given_on_the_command_line_stands_in_for_its_own_chain_and_the_homes_other_chains_keep_theirs() {
        const ADDED: u64 = 560_048;
        let (_turn, d, me) = crate::desk_port::bench::vault(&[0x61; 16], "judge");
        let home = crate::endpoints::family_home(&d, &me).expect("the seat's home");
        let mut s = crate::settings::Settings::read(&home).expect("its settings");
        let root = s.chain_id().expect("a root chain");
        s.chain_mut(root).expect("the root's row").nodes = vec!["http://127.0.0.1:7/".to_string()];
        s.chains.push(galeed_seal::ground::Chain::new(ADDED, galeed_seal::ground::Standing::Earlier, [0xa7; 20], 0));
        s.write(&home).expect("written");
        let (spec, _) = galeed_cli::rows_own::row(n::V_VENUE_ACCEPT).expect("its row");
        let parse = |extra: &[&str]| Opts::parse(&extra.iter().map(std::ffi::OsString::from).collect::<Vec<_>>(), spec).expect("its flags");
        let added = ADDED.to_string();
        let w = line_of(&parse(&["--rpc", "http://127.0.0.1:8/"]), &d, &me).ok().expect("the root's line");
        assert_eq!((w.chain_id, w.endpoint.as_str()), (root, "http://127.0.0.1:8/"), "no --chain: the node stands in for the root chain");
        let w = line_of(&parse(&[]), &d, &me).ok().expect("the root's line");
        assert_eq!((w.chain_id, w.endpoint.as_str()), (root, "http://127.0.0.1:7/"), "no node: the home's own");
        let w = line_of(&parse(&["--chain", &added, "--rpc", "http://127.0.0.1:8/"]), &d, &me).ok().expect("the added chain's line");
        assert_eq!((w.chain_id, w.endpoint.as_str()), (ADDED, "http://127.0.0.1:8/"), "--chain the added one with its node: that chain, that node");
        let refused = line_of(&parse(&["--chain", &added]), &d, &me).err().expect("refused").expect("a face");
        assert_eq!((refused.get(n::K_TOKEN).and_then(Value::as_str), refused.get(n::K_DETAIL).and_then(Value::as_str)), (Some(crate::endpoints::R_NO_NODES), Some(added.as_str())), "an added chain the home keeps no node for is named: {refused:?}");
    }

    #[test]
    fn given_values_read_as_old_equals_new_and_a_first_block_is_one_to_the_json_ceiling_each_misform_named_by_its_flag() {
        let (spec, _) = galeed_cli::rows_own::row(n::A_CHAIN_ADD).expect("chain-add's row");
        let given = |args: &[&str]| given_of(&Opts::parse(&args.iter().map(std::ffi::OsString::from).collect::<Vec<_>>(), spec).expect("its flags"));
        let g = given(&[
            "--standard-from-block",
            " 0xAB = 5 ",
            "--standard-from-block",
            "0xcd=9007199254740991",
            "--venue-address",
            "0xA1=0xB1",
            "--token-address",
            "0xA2=0xB2",
            "--token-address",
            "0xA3=0xB3",
        ])
        .ok()
        .expect("well-formed");
        assert_eq!(g.from_blocks.iter().map(|(c, b)| (c.as_str(), b.get())).collect::<Vec<_>>(), vec![("0xab", 5), ("0xcd", 9_007_199_254_740_991)]);
        assert_eq!(g.venues, vec![("0xa1".to_string(), "0xb1".to_string())]);
        assert_eq!(g.tokens, vec![("0xa2".to_string(), "0xb2".to_string()), ("0xa3".to_string(), "0xb3".to_string())]);
        assert!(given(&[]).ok().expect("none given").is_empty(), "no flag: no given values");
        for (flag, value) in [
            (n::O_STANDARD_FROM_BLOCK, "0xab=0"),
            (n::O_STANDARD_FROM_BLOCK, "0xab=9007199254740992"),
            (n::O_STANDARD_FROM_BLOCK, "0xab=-1"),
            (n::O_STANDARD_FROM_BLOCK, "0xab"),
            (n::O_VENUE_ADDRESS, "0xa1"),
            (n::O_VENUE_ADDRESS, "0xa1= "),
            (n::O_TOKEN_ADDRESS, "=0xb2"),
        ] {
            let flag_word = format!("--{flag}");
            let refused = given(&[flag_word.as_str(), value]).err().unwrap_or_else(|| panic!("{flag} {value} is refused"));
            assert_eq!(refused.subject.spelled(), flag_word, "{value}");
        }
    }

    #[test]
    fn the_trace_of_sends_rides_the_accounts_own_line() {
        let d = std::env::temp_dir().join(format!("press-own-line-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let a = "0x7e5f4552091a69125d5dfcb7b8c2659029395bdf";
        crate::archive::bed(&d, a).expect("the account's room");
        crate::endpoints::write(&d, a, &crate::endpoints::table(galeed_cli::chain::first().id, &["http://127.0.0.1:9/".to_string()], None)).expect("a node table");
        let (spec, _) = galeed_cli::rows_own::row(n::R_RETIRE_VERB).expect("its row");
        let trace = d.join("sends.json").display().to_string();
        let parse = |extra: &[&str]| {
            let mut v = vec!["--data".to_string(), d.display().to_string()];
            v.extend(extra.iter().map(|x| x.to_string()));
            Opts::parse(&v.iter().map(std::ffi::OsString::from).collect::<Vec<_>>(), spec).expect("its flags")
        };
        let traced = line_of(&parse(&["--sends-out", &trace]), &d, a).ok().expect("the account's line");
        assert_eq!(traced.tape(), &[(n::O_SENDS_OUT.to_string(), trace.clone())][..], "the trace rides the own line");
        assert_eq!(traced.endpoint, "http://127.0.0.1:9/", "over the account's own nodes");
        let plain = line_of(&parse(&[]), &d, a).ok().expect("the account's line");
        assert!(plain.tape().is_empty(), "none given, none carried");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_press_on_the_first_chain_answers_what_went_out_on_each_added_chain_and_a_one_chain_home_answers_as_before() {
        use crate::moves::Carried;
        let press = |followed: Vec<(u64, Carried)>| {
            let step = crate::publish::Step { ok: true, says: "0xab".into(), entry_id: String::new() };
            super::face(&crate::work::Done::Ok(crate::work::Outcome::Signed { what: crate::work::SignedKind::SetStatus, step, anchors: Vec::new(), doc: Vec::new(), hash: String::new(), reread: None, followed }))
        };
        let one = press(Vec::new());
        assert_eq!(one.get(crate::moves::K_CHAINS), None, "one chain: no rows: {one:?}");
        assert_eq!(one.get(crate::moves::K_OWED_ON), None);
        let two = press(vec![(10, Carried::Landed), (20, Carried::Owed("endpoints-none".into()))]);
        assert_eq!(two.get(n::K_OK), Some(&Value::Bool(false)), "{two:?}");
        assert_eq!(two.get(n::K_TOKEN).and_then(Value::as_str), Some("endpoints-none"), "{two:?}");
        let rows = match two.get(crate::moves::K_CHAINS) {
            Some(Value::Arr(a)) => a.iter().map(|r| (r.get("chain").and_then(Value::as_int).unwrap_or(0), r.get("state").and_then(Value::as_str).unwrap_or_default().to_string(), r.get("why").and_then(Value::as_str).map(str::to_string))).collect::<Vec<_>>(),
            _ => Vec::new(),
        };
        assert_eq!(rows, vec![(10, "landed".to_string(), None), (20, "owed".to_string(), Some("endpoints-none".to_string()))]);
        assert_eq!(two.get(crate::moves::K_OWED_ON), Some(&Value::Arr(vec![Value::Int(20)])));
        assert_eq!(press(vec![(10, Carried::Landed)]).get(crate::moves::K_OWED_ON), Some(&Value::Arr(Vec::new())), "all landed: owed on none");
    }

    #[test]
    fn a_guild_press_answers_its_route_face_as_members() {
        let done = |face: Value, calls: Option<&str>| {
            let hash = crate::roster::sent_line(&crate::roster::Sent { face, calls: calls.map(str::to_string) });
            let step = crate::publish::Step { ok: true, says: String::new(), entry_id: String::new() };
            super::face(&crate::work::Done::Ok(crate::work::Outcome::Signed { what: crate::work::SignedKind::RosterPublish, step, anchors: Vec::new(), doc: Vec::new(), hash, reread: None, followed: Vec::new() }))
        };
        let sent = cmd::obj(vec![(n::K_OK, Value::Bool(true)), (n::K_ROUTE, s(n::ROUTE_EOA)), (n::K_TX_HASH, s("0xab"))]);
        let got = done(sent.clone(), None);
        assert_eq!((got.get(n::K_SENT), got.get(n::K_HASH), got.get(crate::roster::key::CALLS)), (Some(&sent), Some(&s("0xab")), Some(&Value::Null)), "{got:?}");
        let proposed = cmd::obj(vec![(n::K_OK, Value::Bool(true)), (n::K_PROPOSAL_HASH, s("0xcd"))]);
        let got = done(proposed.clone(), Some("roster-calls/x.json"));
        assert_eq!((got.get(n::K_SENT), got.get(n::K_HASH), got.get(crate::roster::key::CALLS)), (Some(&proposed), Some(&s("0xcd")), Some(&s("roster-calls/x.json"))), "{got:?}");
    }

    #[test]
    fn every_verb_with_a_press_arm_is_a_press() {
        let d = std::env::temp_dir().join(format!("press-arm-{}", std::process::id()));
        for (v, spec, _) in galeed_cli::app_own::ROWS {
            let argv: Vec<std::ffi::OsString> = ["--data", &d.display().to_string(), "--as", "0x0000000000000000000000000000000000000001"].iter().map(std::ffi::OsString::from).collect();
            let Ok(o) = Opts::parse(&argv, spec) else { continue };
            let not_a_step = matches!(press(v, &o), Err(Ok(ref body)) if body.get(n::K_TOKEN).and_then(Value::as_str) == Some(R_NOT_A_STEP));
            assert!(not_a_step || PRESSES.contains(v) || RUNS.contains(v), "{v} has a press arm and is no press");
        }
    }

    #[test]
    fn each_press_verb_makes_its_own_step() {
        let d = std::env::temp_dir().join(format!("press-{}", std::process::id()));
        for v in PRESSES {
            let (spec, _) = galeed_cli::rows_own::row(v).expect("its row");
            let argv: Vec<std::ffi::OsString> = ["--data", &d.display().to_string(), "--as", "0x0000000000000000000000000000000000000001"].iter().map(std::ffi::OsString::from).collect();
            let o = Opts::parse(&argv, spec).expect("its flags");
            if let Err(Ok(body)) = press(v, &o) {
                assert_ne!(body.get(n::K_TOKEN).and_then(Value::as_str), Some(R_NOT_A_STEP), "{v}");
            }
        }
    }
}

#[cfg(test)]
mod refusal_desk_tests {
    use super::*;

    fn opts(verb: &str, args: &[String]) -> Opts {
        let (spec, _) = galeed_cli::rows_own::row(verb).expect("the verb's row");
        Opts::parse(&args.iter().map(std::ffi::OsString::from).collect::<Vec<_>>(), spec).expect("the flags read")
    }

    #[test]
    fn a_refusal_record_signed_with_a_data_directory_lands_in_the_tasks_book() {
        let (_turn, d, me) = crate::desk_port::bench::vault(&[9u8; 16], galeed::literals::SEAT_VERIFIER);
        let judge = galeed::cryptox::Privkey::from_bytes(&[0x74u8; 32]).unwrap();
        let protocol = crate::protocols::save(&d, &me, &crate::protocols::Protocol { name: "查验".into(), scene: String::new(), text_md: String::new(), items: Vec::new() }).unwrap().hash;
        let case = galeed::json::read_open(format!("{{\"chainId\":1,\"codeHash\":\"0x{}\",\"contract\":\"0x{}\",\"id\":\"0x{}\",\"kind\":\"evm\",\"seat\":0}}", "33".repeat(32), "44".repeat(20), "01".repeat(32)).as_bytes()).unwrap();
        let members = vec![
            (n::D_CASE, case),
            (n::D_DEADLINE, Value::Int(1_900_000_000)),
            (n::D_ISSUED, Value::Int(1_700_000_000)),
            (n::D_JUDGE, Value::Str(galeed::hexform::encode(&judge.address()))),
            (n::D_PROTOCOL, Value::Str(protocol.clone())),
            (n::D_SCOPE_MD, Value::Str(String::new())),
            (n::D_VERIFIER, Value::Str(me.clone())),
        ];
        let note = galeed_cli::papers::checked(galeed_papers::doc::Kind::Note, &judge, galeed::literals::SEAT_JUDGE, members, true).unwrap();
        let note_hash = galeed::hexform::encode(&galeed_papers::doc::doc_id(&note));
        crate::inbox::import(&d, &me, &note, None, 1_750_000_000).expect("the note is taken in");
        let work = std::env::temp_dir().join(format!("gd-t188-refusal-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&work);
        std::fs::create_dir_all(&work).unwrap();
        let note_file = work.join("note.json");
        std::fs::write(&note_file, &note).unwrap();
        let f = |p: &std::path::Path| p.display().to_string();
        let base = |verb: &str| vec![verb.to_string(), "--data".into(), f(&d), "--as".into(), me.clone(), "--note".into(), f(&note_file)];
        let mut pass_args = base(n::P_PASS_SIGN);
        pass_args.extend(["--from", "1800000000", "--to", "1800086400", "--order", "R-1"].map(String::from));
        let got = run(n::P_PASS_SIGN, &opts(n::P_PASS_SIGN, &pass_args[1..])).expect("no misuse");
        assert_eq!(got.get(n::K_OK), Some(&Value::Bool(true)), "the pass is issued: {got:?}");
        let pass = crate::passes::issued_for(&d, &me, &note_hash).unwrap().pop().expect("the issued book holds it");
        let pass_file = work.join("pass.json");
        std::fs::write(&pass_file, &pass).unwrap();
        let place = work.join("place.md");
        std::fs::write(&place, "北门\n").unwrap();
        let mut sign = base(n::P_REFUSAL_SIGN);
        sign.extend(["--pass".to_string(), f(&pass_file), "--at".into(), "1800000600".into(), "--place".into(), f(&place), "--order".into(), "R-1".into()]);
        let mut with = sign.clone();
        with.extend([format!("--{}", n::O_CURRENT), me.clone()]);
        let m = run(n::P_REFUSAL_SIGN, &opts(n::P_REFUSAL_SIGN, &with[1..])).expect_err("misuse");
        assert_eq!(m.subject.spelled(), format!("--{} --{}", n::O_DATA, n::O_CURRENT), "--current beside --data is named");
        assert!(crate::inbox::refusals(&d, &me).unwrap().is_empty(), "nothing signed on a misuse");
        let out = work.join("refusal.json");
        sign.extend([format!("--{}", n::O_OUT), f(&out)]);
        let got = run(n::P_REFUSAL_SIGN, &opts(n::P_REFUSAL_SIGN, &sign[1..])).expect("no misuse");
        assert_eq!(got.get(n::K_OK), Some(&Value::Bool(true)), "the record is signed: {got:?}");
        let kept = crate::inbox::refusals(&d, &me).unwrap();
        assert_eq!(kept.len(), 1, "the task's book holds the record");
        assert_eq!(std::fs::read(&out).expect("written to --out"), kept[0].bytes, "the bytes written are the book's");
        let at = crate::inbox::export_refusal(&d, &me, &kept[0]).expect("it is handed out");
        assert!(at.is_file(), "the export lands: {at:?}");
    }
}

#[cfg(test)]
mod pass_card_tests {
    use super::*;

    fn opts(verb: &str, args: &[String]) -> Opts {
        let (spec, _) = galeed_cli::rows_own::row(verb).expect("the verb's row");
        Opts::parse(&args.iter().map(std::ffi::OsString::from).collect::<Vec<_>>(), spec).expect("the flags read")
    }

    #[test]
    fn the_pass_cards_pair_and_folder_are_given_on_the_command_line() {
        let (_turn, d, me) = crate::desk_port::bench::vault(&[11u8; 16], galeed::literals::SEAT_VERIFIER);
        let judge = galeed::cryptox::Privkey::from_bytes(&[0x75u8; 32]).unwrap();
        let protocol = crate::protocols::save(&d, &me, &crate::protocols::Protocol { name: "查验".into(), scene: String::new(), text_md: String::new(), items: Vec::new() }).unwrap().hash;
        let case = galeed::json::read_open(format!("{{\"chainId\":1,\"codeHash\":\"0x{}\",\"contract\":\"0x{}\",\"id\":\"0x{}\",\"kind\":\"evm\",\"seat\":0}}", "33".repeat(32), "44".repeat(20), "02".repeat(32)).as_bytes()).unwrap();
        let members = vec![
            (n::D_CASE, case),
            (n::D_DEADLINE, Value::Int(1_900_000_000)),
            (n::D_ISSUED, Value::Int(1_700_000_000)),
            (n::D_JUDGE, Value::Str(galeed::hexform::encode(&judge.address()))),
            (n::D_PROTOCOL, Value::Str(protocol)),
            (n::D_SCOPE_MD, Value::Str(String::new())),
            (n::D_VERIFIER, Value::Str(me.clone())),
        ];
        let note = galeed_cli::papers::checked(galeed_papers::doc::Kind::Note, &judge, galeed::literals::SEAT_JUDGE, members, true).unwrap();
        let note_hash = galeed::hexform::encode(&galeed_papers::doc::doc_id(&note));
        crate::inbox::import(&d, &me, &note, None, 1_750_000_000).expect("the note is taken in");
        let work = std::env::temp_dir().join(format!("gd-t178-pass-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&work);
        std::fs::create_dir_all(&work).unwrap();
        let note_file = work.join("note.json");
        std::fs::write(&note_file, &note).unwrap();
        let folder = work.join("passes");
        let f = |p: &std::path::Path| p.display().to_string();
        let args: Vec<String> = ["--data", &f(&d), "--as", &me, "--note", &f(&note_file), "--from", "1800000000", "--to", "1800086400", "--order", "R-1", "--order", "R-2", "--dir", &f(&folder)].map(String::from).to_vec();
        let got = run(n::P_PASS_SIGN, &opts(n::P_PASS_SIGN, &args)).expect("no misuse");
        assert_eq!(got.get(n::K_OK), Some(&Value::Bool(true)), "the pair is issued: {got:?}");
        assert_eq!(crate::passes::issued_for(&d, &me, &note_hash).unwrap().len(), 2, "两张,一并签出");
        assert!(std::fs::read_dir(&folder).map(|r| r.count()).unwrap_or(0) >= 2, "落在 --dir 那一夹");
        let _ = std::fs::remove_dir_all(&work);
    }
}

#[cfg(test)]
mod relay_tests {
    use super::*;

    #[test]
    fn a_desk_rule_relayed_from_the_command_line_keeps_its_name_as_token() {
        let relayed = |face: Value| rule(crate::publish::says_of(&face)).expect("an answer");
        let got = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).map(str::to_string);
        let undeployed = relayed(cmd::undeployed(1));
        assert_eq!((got(&undeployed, n::K_REASON), got(&undeployed, n::K_TOKEN), got(&undeployed, n::K_DETAIL)), (Some("E_DESK_RULE".into()), Some(galeed_chain::logs::UNDEPLOYED.into()), Some("1".into())), "{undeployed:?}");
        let who = "0x00000000000000000000000000000000000000b2";
        let left = relayed(cmd::refused_by(Reason::DeskRule, n::R_PASS_LEFT_KEY, vec![(n::K_DETAIL, cmd::s(who))]));
        assert_eq!((got(&left, n::K_REASON), got(&left, n::K_TOKEN), got(&left, n::K_DETAIL)), (Some("E_DESK_RULE".into()), Some(n::R_PASS_LEFT_KEY.into()), Some(who.into())), "{left:?}");
        let fixed = relayed(cmd::refused(Reason::DeskRule, vec![(n::K_TOKEN, cmd::s(galeed_cli::chain::R_NETWORK_FIXED))]));
        assert_eq!((got(&fixed, n::K_TOKEN), fixed.get(n::K_DETAIL)), (Some(galeed_cli::chain::R_NETWORK_FIXED.into()), None), "{fixed:?}");
    }
}

#[cfg(test)]
mod reader_chains_tests {
    use super::*;

    #[test]
    fn a_verbs_answer_carries_the_chains_its_reads_of_other_ledgers_reached_and_missed() {
        let (_turn, _) = crate::desk_port::bench::empty();
        let rc = galeed_cli::v4::ReaderChains { read: [1].into_iter().collect(), unread: [(10, "sourcing.unavailable".to_string())].into_iter().collect() };
        let got = with_reader_chains(Ok(Value::Obj(vec![("ok".to_string(), Value::Bool(true))])), Some(rc.clone())).expect("answer");
        assert_eq!(got.get(n::K_READER_CHAINS), Some(&rc.face()));
        assert_eq!(with_reader_chains(Ok(Value::Obj(vec![("ok".to_string(), Value::Bool(true))])), None).expect("answer"), Value::Obj(vec![("ok".to_string(), Value::Bool(true))]), "no read of another ledger on two chains: the answer keeps its shape");
        crate::lang::set(crate::lang::Lang::Zh);
        let line = crate::deskcore::deskshell::reader_chains_line(&rc).expect("a chain missed is said on the page");
        assert!(line.contains(&crate::own::chains_said(&[10])) && line.contains(&crate::own::chains_said(&[1])), "{line}");
        assert_eq!(crate::deskcore::deskshell::reader_chains_line(&galeed_cli::v4::ReaderChains { read: [1, 10].into_iter().collect(), unread: Default::default() }), None, "all read: nothing said");
    }
}

#[cfg(test)]
mod t19_tests {
    #[test]
    fn chain_takes_a_custom_chain_the_acting_home_added_and_names_any_other() {
        let (_turn, d, me) = crate::desk_port::bench::vault(&[0x5cu8; 16], "judge");
        let mut sh = crate::shell::Shell::boot(galeed_ui::skin::Dressed { found: galeed_ui::fonts::Found::none(), missing: Vec::new() });
        crate::action::start(&mut sh);
        let (first, added, outside) = (galeed_cli::chain::ROWS[0].id, 424_262u64, 424_263u64);
        let registry = crate::key::Address::parse("0x5da2894fc5260832330305f50f948401b3c904d8").expect("an address");
        sh.commit_settings(|s| s.put_write(first, registry, 0, vec!["http://127.0.0.1:9/".to_string()])).expect("the first chain");
        let home = crate::home::Home::bare(sh.home.as_ref().expect("a home").root().to_path_buf());
        crate::settings::Settings::amend(&home, |s| s.put_chain(galeed_seal::ground::Chain { nodes: vec!["http://127.0.0.1:8/".to_string()], ..galeed_seal::ground::Chain::new(added, galeed_seal::ground::Standing::Earlier, registry.0, 0) })).expect("the added chain");
        galeed_cli::net::home_chains_by(crate::endpoints::home_chains);
        crate::bridge::wire_up();
        const SPEC: galeed_cli::cmd::Spec = galeed_cli::cmd::Spec { single: &[galeed_cli::names::O_CHAIN], multi: &[], dirs: &[], switches: &[] };
        let chain = |c: u64| galeed_cli::cmd::chain(&galeed_cli::cmd::Opts::parse(&[std::ffi::OsString::from("--chain"), std::ffi::OsString::from(c.to_string())], &SPEC).expect("the flag reads"));
        let refused = |r: Result<u64, galeed_cli::cmd::Misuse>| r.err().map(|m| m.reason);
        assert_eq!(refused(chain(added)), Some(galeed_cli::codes::Reason::OtherChain), "no home acting: only the table's rows, as before");
        let account = crate::account::root_of(&d, &me);
        let _acting = galeed_cli::net::acting_as(Some((d.as_path(), account.as_str())));
        assert_eq!(chain(added).ok(), Some(added), "the custom chain the acting home added is taken");
        assert_eq!(chain(first).ok(), Some(first));
        assert_eq!(refused(chain(outside)), Some(galeed_cli::codes::Reason::OtherChain), "a chain neither in the table nor in the home's set is still named");
    }
}

fn inviting_seat(o: &Opts) -> Result<&'static str, Misuse> {
    let given = cmd::text(o.req(n::O_SEAT)?)?;
    [galeed::literals::SEAT_JUDGE, galeed::literals::SEAT_GUILD].into_iter().find(|s| *s == given).ok_or_else(|| Misuse::flag(n::O_SEAT, galeed_cli::out::Said::NotSeat))
}

fn told(o: &Opts, name: &'static str) -> Result<bool, Misuse> {
    o.req(name)?;
    o.on(name)
}

pub(crate) fn post_kept(got: crate::casepost::Judged) -> Verb {
    match got {
        Ok(v) => Ok(v),
        Err((said, Value::Null)) => rule(crate::casepost::said_text(&said)),
        Err((said, rows)) => Ok(short(rows, &crate::casepost::said_text(&said))),
    }
}

pub(crate) fn post_said(got: Result<Value, galeed_casepost::host::Said>) -> Verb {
    match got {
        Ok(v) => Ok(v),
        Err(said) => rule(crate::casepost::said_text(&said)),
    }
}

fn post_put(got: Result<crate::casepost::Put, galeed_casepost::host::Said>) -> Verb {
    let put = match got {
        Ok(p) => p,
        Err(said) => return rule(crate::casepost::said_text(&said)),
    };
    let Some(said) = put.untaken() else { return post_said(put.told()) };
    let refused = rule(crate::casepost::said_text(&said))?;
    Ok(put.members().into_iter().fold(refused, |v, (k, x)| cmd::with(v, k, x)))
}

fn evidence(verb: &'static str, o: &Opts, d: &std::path::Path) -> Verb {
    use crate::casepost as cp;
    let signer = signer_of(o, d)?;
    let root = signer.account().to_string();
    let me = match cp::owner_of(&root) {
        Ok(m) => m,
        Err(said) => return rule(cp::said_text(&said)),
    };
    let now = now();
    let id = text(o, n::O_CASE)?;
    let at = address(o, n::O_CONTRACT)?;
    let chain = match o.get(n::O_CHAIN) {
        Some(c) => cmd::int(c)?,
        None => crate::endpoints::home_chain(d, &root).unwrap_or_default(),
    };
    let c = match cp::case_ref(chain, &at, &id) {
        Ok(c) => c,
        Err(said) => return rule(cp::said_text(&said)),
    };
    match verb {
        n::A_EV_LIST => {
            let ask = cp::Ask { data: d, me: &me, now, pulled: cp::pull_once(d, now, Some(&c.case)) };
            post_said(crate::exhibits::list(d, &me, &c).map(|v| ask.tail().into_iter().fold(v, |v, (k, x)| cmd::with(v, k, x))))
        }
        n::A_EV_SAVE => {
            let dir = place(o, n::O_DIR)?;
            let one = o.get(n::O_MANIFEST).map(|v| cmd::text(v).map(str::to_ascii_lowercase)).transpose()?;
            post_said(crate::exhibits::save_into(d, &me, &c, one.as_deref(), &dir, None)).map(saved)
        }
        n::A_EV_DROP => {
            let m = text(o, n::O_MANIFEST)?.to_ascii_lowercase();
            post_said(crate::exhibits::drop_self(d, &me, &c, &m))
        }
        n::A_EV_ADD => {
            let key = || crate::publish::signing_key(d, &signer).map_err(|r| rule(r.name()));
            if let Some(m) = o.get(n::O_MANIFEST) {
                let m = cmd::text(m)?.to_ascii_lowercase();
                let key = match key() {
                    Ok(k) => k,
                    Err(v) => return v,
                };
                return post_said(crate::exhibits::retry_self(d, &me, &key, &c, &m, now));
            }
            if o.get(n::O_VERIFIER).is_some() || o.get(n::O_FROM).is_some() {
                let verifier = cmd::address(o.req(n::O_VERIFIER)?)?;
                return post_said(crate::exhibits::add_verifier(d, &me, &c, &verifier, &place(o, n::O_FROM)?, now));
            }
            let mut files: Vec<(String, Vec<u8>)> = Vec::new();
            for f in o.many(n::O_FILE) {
                let p = cmd::path(f)?;
                let bytes = cmd::read(f)?;
                files.push((p.file_name().map(|x| x.to_string_lossy().into_owned()).unwrap_or_default(), bytes));
            }
            let key = match key() {
                Ok(k) => k,
                Err(v) => return v,
            };
            post_said(crate::exhibits::add_self(d, &me, &key, &c, &files, now))
        }
        _ => Ok(cmd::refused(Reason::Args, vec![])),
    }
}

fn messages(verb: &'static str, o: &Opts, d: &std::path::Path) -> Verb {
    use crate::casepost as cp;
    let signer = signer_of(o, d)?;
    let root = signer.account().to_string();
    let me = match cp::owner_of(&root) {
        Ok(m) => m,
        Err(said) => return rule(cp::said_text(&said)),
    };
    let now = now();
    let case = || -> Result<Result<galeed_casepost::post::CaseRef, Verb>, Misuse> {
        let id = text(o, n::O_CASE)?;
        let at = address(o, n::O_CONTRACT)?;
        let chain = match o.get(n::O_CHAIN) {
            Some(c) => cmd::int(c)?,
            None => crate::endpoints::home_chain(d, &root).unwrap_or_default(),
        };
        Ok(cp::case_ref(chain, &at, &id).map_err(|said| rule(cp::said_text(&said))))
    };
    let line = || text_or(o, n::O_LINE).map(|l| if l.is_empty() { cp::LINE_ALL.to_string() } else { l.to_ascii_lowercase() });
    let ask = |pulled: Option<u64>| cp::Ask { data: d, me: &me, now, pulled };
    match verb {
        n::A_MSG_STATUS => post_said(ask(cp::pulled_at()).status(o.on(n::O_CHECK)?)),
        n::A_MSG_INBOX => {
            let pulled = cp::pull_once(d, now, None);
            post_said(ask(pulled).inbox().map(|(_, v)| v))
        }
        n::A_MSG_SETTINGS => post_put(cp::switch(d, now, told(o, n::O_STATE)?)),
        n::A_MSG_INBOX_ADD | n::A_MSG_INBOX_REMOVE | n::A_MSG_FILES_ADD | n::A_MSG_FILES_REMOVE => {
            let which = if matches!(verb, n::A_MSG_INBOX_ADD | n::A_MSG_INBOX_REMOVE) { cp::Station::Inbox } else { cp::Station::Files };
            post_put(cp::station(d, now, which, &text(o, n::O_URL)?, matches!(verb, n::A_MSG_INBOX_ADD | n::A_MSG_FILES_ADD)))
        }
        _ => {
            let c = match case()? {
                Ok(c) => c,
                Err(v) => return v,
            };
            match verb {
                n::A_MSG_LINES => {
                    let pulled = cp::pull_once(d, now, Some(&c.case));
                    post_said(ask(pulled).lines(&c, true))
                }
                n::A_MSG_LIST => {
                    let pulled = cp::pull_once(d, now, Some(&c.case));
                    let after = o.get(n::O_AFTER).map(|v| cmd::int(v)).transpose()?.unwrap_or(0);
                    let count = o.get(n::O_COUNT).map(|v| cmd::int(v)).transpose()?.unwrap_or(200) as usize;
                    let one = o.get(n::O_MESSAGE).map(|v| cmd::text(v).map(str::to_ascii_lowercase)).transpose()?;
                    post_said(ask(pulled).list(&c, &line()?, after, count, o.on(n::O_UNREAD)?, one.as_deref()))
                }
                n::A_MSG_READ => {
                    let through = o.get(n::O_THROUGH).map(|v| cmd::int(v)).transpose()?;
                    let l = match ask(cp::pulled_at()).line(&c, &line()?) {
                        Ok(l) => l,
                        Err(said) => return rule(cp::said_text(&said)),
                    };
                    post_said(cp::mark_read(d, now, &me, &c, &l, through))
                }
                n::A_MSG_SEND => post_kept(cp::send_judged(d, now, &me, &c, &line()?, &text(o, n::O_TEXT)?, None)),
                n::A_MSG_SEND_FILE => {
                    let at = place(o, n::O_FILE)?;
                    let bytes = file(o, n::O_FILE)?;
                    let name = at.file_name().map(|x| x.to_string_lossy().into_owned()).unwrap_or_default();
                    post_kept(cp::send_judged(d, now, &me, &c, &line()?, &text_or(o, n::O_TEXT)?, Some((name, bytes))))
                }
                n::A_MSG_RESEND => post_kept(cp::resend_judged(d, now, &me, &c, &text(o, n::O_MESSAGE)?.to_ascii_lowercase())),
                n::A_MSG_FETCH => {
                    let dir = place(o, n::O_OUT)?;
                    post_said(cp::fetch(d, now, &me, &c, &text(o, n::O_MESSAGE)?.to_ascii_lowercase(), &dir))
                }
                n::A_MSG_MUTE => post_said(cp::mute(d, now, &me, &c, told(o, n::O_STATE)?)),
                n::A_MSG_RECEIVING => post_said(cp::receiving(d, now, &me, &c, told(o, n::O_STATE)?)),
                _ => Ok(cmd::refused(Reason::Args, vec![])),
            }
        }
    }
}

fn unread_on(w: &crate::publish::Wire) -> Value {
    match crate::publish::Line::Wire(w).open(w.chain_id) {
        Ok((net, eps)) => galeed_cli::net::unread_face(&net.wire, &eps, w.chain_id),
        Err(_) => Value::Arr(Vec::new()),
    }
}

#[cfg(test)]
mod draw_said_tests {
    use super::*;
    use galeed_chain::rpc::{Endpoint, Trouble};
    use galeed_chain::wire::W;

    const INDEX: &str = "https://logs.example.test/sepolia";
    const OUTSIDE: &str = r#"{"code":-32005,"message":"logs outside the galeed-logs index are served at most 200000 blocks per request"}"#;
    const DOWN: &str = r#"{"code":-32000,"message":"the log index is under maintenance"}"#;
    const HEAD: &str = "\"0x7a120\"";
    const CHAIN: u64 = 31_337;

    fn parsed(s: &str) -> W {
        galeed_chain::wire::parse(s.as_bytes()).expect("a fake answer reads")
    }

    struct Index(&'static str);

    impl Endpoint for Index {
        fn call(&mut self, method: &str, _: &galeed_chain::json::Value) -> Result<W, Trouble> {
            match method {
                "eth_chainId" => Ok(parsed("\"0x7a69\"")),
                "eth_blockNumber" => Ok(parsed(HEAD)),
                _ => Err(Trouble::Node(self.0.into())),
            }
        }
        fn name(&self) -> String {
            INDEX.into()
        }
        fn place(&self) -> String {
            INDEX.into()
        }
    }

    struct Node(String);

    impl Endpoint for Node {
        fn call(&mut self, method: &str, _: &galeed_chain::json::Value) -> Result<W, Trouble> {
            match method {
                "eth_chainId" => Ok(parsed("\"0x7a69\"")),
                "eth_blockNumber" => Ok(parsed(HEAD)),
                _ => Err(Trouble::Node(r#"{"code":-32601,"message":"the method does not exist"}"#.into())),
            }
        }
        fn name(&self) -> String {
            self.0.clone()
        }
        fn place(&self) -> String {
            self.0.clone()
        }
    }

    fn drawn(tag: &str, refusal: &'static str, cap: Option<u64>) -> Value {
        galeed_chain::patience::set_waits(Some(std::time::Duration::ZERO));
        let _opened = galeed_chain::action::open(None);
        if let Some(c) = cap {
            galeed_chain::action::ask_at_most(c);
        }
        galeed_chain::action::read_logs_at(galeed_chain::action::LogIndexes { nodes: vec![(CHAIN, INDEX.into())], seeded: Vec::new(), open: std::sync::Arc::new(move |_| Some(Box::new(Index(refusal)) as Box<dyn Endpoint + Send>)) });
        let nodes = galeed_chain::endpoints::Nodes::new(|name| (name.to_string(), Ok(Box::new(Node(name.to_string())) as Box<dyn Endpoint + Send>)));
        let eps = galeed_chain::endpoints::Endpoints::from_json(format!(r#"{{"formatVersion":1,"chains":[{{"chainId":31337,"endpoints":["{tag}-a","{tag}-b"]}}]}}"#).as_bytes()).expect("the table reads");
        let guild = format!("0x{}", "7e".repeat(20));
        let got = galeed_venue::read::panels_frozen(&nodes, &eps, CHAIN, &[guild], 1);
        let Err(e) = got else { panic!("the index never answered: unread, not {got:?}") };
        let answer = rule(crate::publish::says_of(&e.face())).expect("an answer");
        println!("{tag}: {answer:?}");
        answer
    }

    fn detail(answer: &Value) -> String {
        answer.get(n::K_DETAIL).and_then(Value::as_str).unwrap_or_default().to_string()
    }

    #[test]
    fn a_draw_whose_frozen_panels_the_log_index_refused_carries_what_the_index_said() {
        let answer = drawn("t55-down", DOWN, None);
        assert_eq!(answer.get(n::K_REASON).and_then(Value::as_str), Some("E_UNREACHABLE"), "{answer:?}");
        let detail = detail(&answer);
        assert!(detail.contains("under maintenance"), "victim: a guild told only that the draw could not read, never what the index said: {answer:?}");
        assert!(detail.contains(&galeed_net::sayable(INDEX)) && !detail.contains("/sepolia"), "the index named by scheme, host and port alone: {detail}");
    }

    #[test]
    fn a_draw_whose_frozen_panels_the_index_refuses_as_too_wide_carries_the_index_words_and_is_never_cut() {
        let answer = drawn("t56-wide", OUTSIDE, None);
        assert_eq!(answer.get(n::K_REASON).and_then(Value::as_str), Some("E_UNREACHABLE"), "{answer:?}");
        assert!(detail(&answer).contains("at most 200000 blocks"), "the index named with its own words, the events it is missing for the index service to add: {answer:?}");
        assert!(!detail(&answer).contains(galeed_chain::scan::OVER_ASKS), "never cut into pieces past a cap: {answer:?}");
    }
}

#[cfg(test)]
mod not_done_tests {
    use super::*;
    use galeed_cli::codes::Exit;

    fn signed(what: crate::work::SignedKind, doc: Vec<u8>, hash: String, followed: Vec<(u64, crate::moves::Carried)>) -> Value {
        let step = crate::publish::Step { ok: true, says: "0xab".into(), entry_id: "e1".into() };
        super::face(&crate::work::Done::Ok(crate::work::Outcome::Signed { what, step, anchors: Vec::new(), doc, hash, reread: None, followed }))
    }

    fn token(v: &Value) -> Option<&str> {
        v.get(n::K_TOKEN).and_then(Value::as_str)
    }

    fn refused_here(v: &Value, name: &str, exit: Exit) {
        assert_eq!(v.get(n::K_OK), Some(&Value::Bool(false)), "{v:?}");
        assert_eq!(token(v), Some(name), "{v:?}");
        assert_eq!(cmd::exit_of(v), exit, "{v:?}");
    }

    #[test]
    fn a_press_that_landed_on_the_first_chain_and_left_another_owed_is_refused_as_left_and_keeps_each_chain_row() {
        use crate::moves::Carried;
        let v = signed(crate::work::SignedKind::SetStatus, Vec::new(), String::new(), vec![(10, Carried::Landed), (20, Carried::Owed("endpoints-none".into()))]);
        refused_here(&v, "endpoints-none", Exit::Denied);
        assert_eq!(v.get(crate::moves::K_OWED_ON), Some(&Value::Arr(vec![Value::Int(20)])), "{v:?}");
        assert!(matches!(v.get(crate::moves::K_CHAINS), Some(Value::Arr(rows)) if rows.len() == 2), "{v:?}");
        assert_eq!(v.get(n::K_HASH), Some(&s("")), "{v:?}");
        let all = signed(crate::work::SignedKind::SetStatus, Vec::new(), String::new(), vec![(10, Carried::Landed), (20, Carried::NoBook)]);
        assert_eq!(all.get(n::K_OK), Some(&Value::Bool(true)), "{all:?}");
    }

    #[test]
    fn a_service_published_on_the_first_chain_with_another_chain_owed_is_refused_as_left() {
        use crate::moves::Carried;
        let gate = crate::moves::carried_face(cmd::obj(vec![(n::K_OK, Value::Bool(true)), (n::K_TX_HASH, s("0xab"))]), &[(10, Carried::Landed), (20, Carried::Owed("endpoints-none".into()))]);
        let dd = crate::work::DeskDone { what: crate::work::DeskWhat::Service, ok: true, says: "0xab".into(), gate: Some(gate), files: Vec::new(), note: None, reread: None };
        let v = super::face(&crate::work::Done::Ok(crate::work::Outcome::Desk(dd)));
        refused_here(&v, "endpoints-none", Exit::Denied);
        assert!(v.get(n::K_GATE).and_then(|g| g.get(crate::moves::K_OWED_ON)).is_some(), "{v:?}");
    }

    #[test]
    fn a_move_that_landed_but_whose_step_after_it_failed_is_refused_by_that_step_and_keeps_the_move() {
        let moved = cmd::obj(vec![(n::K_OK, Value::Bool(true)), (n::K_LANDED, Value::Bool(true)), (galeed::answer::REFUSED, s(crate::moves::R_SWEEP_UNKEPT))]);
        let v = signed(crate::work::SignedKind::RotateKey, galeed::json::canonical(&moved).expect("bytes"), String::new(), Vec::new());
        refused_here(&v, crate::moves::R_SWEEP_UNKEPT, Exit::Denied);
        assert!(v.get(K_MOVE).is_some_and(|m| m.get(n::K_LANDED) == Some(&Value::Bool(true))), "{v:?}");
    }

    #[test]
    fn a_move_whose_proposal_was_refused_is_refused_by_that_send_and_keeps_the_send() {
        let sent = cmd::refused_by(Reason::DeskRule, "company.not-owner", vec![]);
        let moved = cmd::obj(vec![(n::K_OK, Value::Bool(true)), (n::K_SENT, sent.clone())]);
        let v = signed(crate::work::SignedKind::Accede, galeed::json::canonical(&moved).expect("bytes"), String::new(), Vec::new());
        refused_here(&v, "company.not-owner", Exit::Denied);
        assert_eq!(v.get(K_MOVE).and_then(|m| m.get(n::K_SENT)), Some(&sent), "{v:?}");
    }

    #[test]
    fn a_roster_sent_on_chain_but_not_recorded_here_is_refused_by_the_record_and_keeps_the_send() {
        let face = cmd::obj(vec![(n::K_OK, Value::Bool(true)), (n::K_ROUTE, s(n::ROUTE_EOA)), (n::K_TX_HASH, s("0xab")), (galeed::answer::REFUSED, s("io"))]);
        let hash = crate::roster::sent_line(&crate::roster::Sent { face, calls: None });
        let v = signed(crate::work::SignedKind::RosterPublish, Vec::new(), hash, Vec::new());
        refused_here(&v, "io", Exit::Denied);
        assert_eq!(v.get(n::K_SENT).and_then(|x| x.get(n::K_TX_HASH)), Some(&s("0xab")), "{v:?}");
    }

    #[test]
    fn an_engagement_sent_on_the_first_chain_with_the_guild_absent_on_another_is_refused_as_left() {
        let rows = Value::Arr(vec![cmd::obj(vec![("chain", Value::Int(10)), ("state", s("landed"))]), cmd::obj(vec![("chain", Value::Int(20)), ("state", s("absent")), ("why", s(crate::panel::R_NO_TARGET))])]);
        let face = cmd::obj(vec![(n::K_OK, Value::Bool(true)), (n::K_ROUTE, s(n::ROUTE_EOA)), (n::K_TX_HASH, s("0xab")), (n::K_CHAINS, rows.clone())]);
        let hash = crate::roster::sent_line(&crate::roster::Sent { face, calls: None });
        let v = signed(crate::work::SignedKind::Engage, Vec::new(), hash, Vec::new());
        refused_here(&v, crate::panel::R_NO_TARGET, Exit::Denied);
        assert_eq!(v.get(n::K_SENT).and_then(|x| x.get(n::K_CHAINS)), Some(&rows), "{v:?}");
    }

    #[test]
    fn a_payout_over_all_contracts_with_one_contract_refused_is_refused_by_it_and_one_with_nothing_to_do_is_not() {
        let good = cmd::obj(vec![(n::K_OK, Value::Bool(true)), (n::K_CONTRACT, s("0x01"))]);
        let bad = cmd::with(cmd::refused_by(Reason::DeskRule, "wallet.payout-gate", vec![]), n::K_CONTRACT, s("0x02"));
        let idle = cmd::with(cmd::refused_by(Reason::DeskRule, crate::publish::R_NOTHING_CLAIMABLE, vec![]), n::K_CONTRACT, s("0x03"));
        let skipped = cmd::with(cmd::refused_by(Reason::DeskRule, n::R_PAYOUT_DECLARED, vec![]), n::K_SKIPPED, Value::Bool(true));
        let v = paid_rows(vec![good.clone(), bad, idle.clone()]).expect("an answer");
        refused_here(&v, "wallet.payout-gate", Exit::Denied);
        assert!(matches!(v.get(n::K_ROWS), Some(Value::Arr(rows)) if rows.len() == 3), "{v:?}");
        let calm = paid_rows(vec![good, idle, skipped]).expect("an answer");
        assert_eq!(calm.get(n::K_OK), Some(&Value::Bool(true)), "{calm:?}");
    }

    #[test]
    fn a_draw_over_two_chains_with_the_second_unread_is_refused_by_that_chain_and_keeps_every_row() {
        let rows = vec![crate::panel::DrawRow { case: "0xc1".into(), why: Some(galeed_cli::v4::DRAW_NOT_ARMED.into()), sent: None }, crate::panel::DrawRow { case: String::new(), why: Some(crate::lang::with_detail("chain-unreadable", "20")), sent: None }];
        let v = draw_answer(&crate::panel::Draws::default(), &rows).expect("an answer");
        refused_here(&v, "chain-unreadable", Exit::Unanswered);
        assert!(matches!(v.get(crate::panel::draw_key::ROWS), Some(Value::Arr(r)) if r.len() == 2), "{v:?}");
        let quiet = draw_answer(&crate::panel::Draws::default(), &rows[..1]).expect("an answer");
        assert_eq!(quiet.get(n::K_OK), Some(&Value::Bool(true)), "{quiet:?}");
    }

    #[test]
    fn kits_kept_in_part_are_refused_by_why_the_rest_were_not_and_keep_the_counts() {
        let v = kits_answer(vec![(n::K_DETAIL, s("chain-unreadable")), (n::K_KEPT, Value::Int(1)), (n::K_OWED, Value::Int(2))], 2, Some("chain-unreadable")).expect("an answer");
        refused_here(&v, "chain-unreadable", Exit::Unanswered);
        assert_eq!((v.get(n::K_KEPT), v.get(n::K_OWED)), (Some(&Value::Int(1)), Some(&Value::Int(2))), "{v:?}");
        let all = kits_answer(vec![(n::K_KEPT, Value::Int(3)), (n::K_OWED, Value::Int(0))], 0, None).expect("an answer");
        assert_eq!(all.get(n::K_OK), Some(&Value::Bool(true)), "{all:?}");
    }

    #[test]
    fn a_proposal_sent_whose_book_here_was_not_written_is_refused_by_the_book_and_keeps_the_send() {
        let face = crate::company::booked(cmd::obj(vec![(n::K_OK, Value::Bool(true)), (n::K_ROUTE, s(n::ROUTE_PROPOSE)), (n::K_ID, s("0x07"))]), Err("disk full".into()));
        let hash = crate::roster::sent_line(&crate::roster::Sent { face, calls: None });
        let v = signed(crate::work::SignedKind::RosterPublish, Vec::new(), hash, Vec::new());
        refused_here(&v, crate::company::R_BOOK, Exit::Denied);
        assert_eq!((v.get(n::K_SENT).and_then(|x| x.get(n::K_ID)), v.get(n::K_SENT).and_then(|x| x.get(n::K_WHAT))), (Some(&s("0x07")), Some(&s("disk full"))), "{v:?}");
        let kept = crate::company::booked(cmd::obj(vec![(n::K_OK, Value::Bool(true))]), Ok(()));
        assert_eq!(kept.get(galeed::answer::REFUSED), None);
    }

    #[test]
    fn an_accession_sent_whose_landing_reads_not_yet_is_refused_as_not_yet_and_keeps_the_move() {
        let moved = cmd::obj(vec![(n::K_ACCEDE, cmd::obj(vec![(n::K_OK, Value::Bool(true)), (n::K_TX_HASH, s("0xab"))])), (n::K_LANDED, Value::Bool(false)), (n::K_OK, Value::Bool(true))]);
        let v = signed(crate::work::SignedKind::Accede, galeed::json::canonical(&moved).expect("bytes"), String::new(), Vec::new());
        assert_eq!(v.get(n::K_OK), Some(&Value::Bool(false)), "{v:?}");
        assert_eq!(v.get(n::K_REASON).and_then(Value::as_str), Some("E_TX_NOT_YET"), "{v:?}");
        assert_eq!(cmd::exit_of(&v), Exit::Unanswered, "{v:?}");
        assert_eq!(v.get(K_MOVE).and_then(|m| m.get(n::K_ACCEDE)).and_then(|a| a.get(n::K_TX_HASH)), Some(&s("0xab")), "{v:?}");
        let declared = cmd::obj(vec![(n::K_ACCEDE, Value::Null), (n::K_LANDED, Value::Bool(false)), (n::K_OK, Value::Bool(true))]);
        let only = signed(crate::work::SignedKind::Accede, galeed::json::canonical(&declared).expect("bytes"), String::new(), Vec::new());
        assert_eq!(only.get(n::K_OK), Some(&Value::Bool(true)), "a declaration left for the new key to accede is not this one: {only:?}");
    }

    #[test]
    fn tokens_left_waiting_because_the_chain_did_not_read_are_refused_as_unread_and_keep_the_count_filled() {
        let v = filled_answer(Ok((2, vec![(10, 1)]))).expect("an answer");
        refused_here(&v, "chain-unreadable", Exit::Unanswered);
        assert_eq!((v.get(n::K_FILLED), v.get(n::K_DETAIL)), (Some(&Value::Int(2)), Some(&s("1"))), "{v:?}");
        let all = filled_answer(Ok((2, Vec::new()))).expect("an answer");
        assert_eq!(all.get(n::K_OK), Some(&Value::Bool(true)), "only by hand left: listed, not a failure: {all:?}");
    }

    #[test]
    fn a_publish_that_left_a_network_out_names_the_command_that_makes_it_up() {
        let base = || cmd::obj(vec![(n::K_OK, Value::Bool(true))]);
        let owed = align_next(crate::moves::carried_face(base(), &[(1, crate::moves::Carried::Landed), (10, crate::moves::Carried::Owed("send".into()))]));
        assert_eq!(owed.get(n::K_NEXT), Some(&s("chain-align --fix on")), "victim: one who runs amanah-publish again, pays for another version, and the network still lacks the first");
        let whole = align_next(crate::moves::carried_face(base(), &[(1, crate::moves::Carried::Landed)]));
        assert_eq!(whole.get(n::K_NEXT), None, "nothing left out: nothing to make up");
    }

    #[test]
    fn a_seat_step_that_landed_but_was_not_queued_for_anchoring_says_so_with_its_transaction() {
        let sent = cmd::obj(vec![(n::K_OK, Value::Bool(true)), (n::K_TX_HASH, s("0xab"))]);
        let tail = galeed_cli::v3::entered(cmd::obj(vec![(n::K_OK, Value::Bool(true)), (n::K_PENDING, cmd::refused(Reason::Queue, vec![])), (n::K_SENT, sent.clone())]));
        let (ok, landed) = crate::publish::entered_of(&tail);
        assert_eq!((ok, landed), (false, true), "{tail:?}");
        assert_eq!(crate::publish::entered_says(&tail, &sent, landed), crate::lang::with_detail(n::R_QUEUE, "0xab"));
        let step = crate::publish::Step { ok, says: crate::publish::entered_says(&tail, &sent, landed), entry_id: "e1".into() };
        let v = super::face(&crate::work::Done::Ok(crate::work::Outcome::Signed { what: crate::work::SignedKind::ResignSeat, step, anchors: Vec::new(), doc: Vec::new(), hash: String::new(), reread: None, followed: Vec::new() }));
        refused_here(&v, n::R_QUEUE, Exit::Denied);
        assert_eq!((v.get(n::K_DETAIL), v.get(n::K_ENTRY_ID)), (Some(&s("0xab")), Some(&s("e1"))), "{v:?}");
    }

    #[test]
    fn several_chains_left_with_one_reason_answer_that_reason_and_with_several_answer_some_undone() {
        use crate::moves::Carried;
        let same = signed(crate::work::SignedKind::SetStatus, Vec::new(), String::new(), vec![(10, Carried::Landed), (20, Carried::Owed("endpoints-none".into())), (30, Carried::Owed("endpoints-none".into()))]);
        refused_here(&same, "endpoints-none", Exit::Denied);
        assert_eq!(same.get(n::K_DETAIL), Some(&s("20, 30")), "each chain named: {same:?}");
        let mixed = signed(crate::work::SignedKind::SetStatus, Vec::new(), String::new(), vec![(10, Carried::Landed), (20, Carried::Owed("endpoints-none".into())), (30, Carried::Owed("chain-unreadable".into()))]);
        assert_eq!(mixed.get(n::K_OK), Some(&Value::Bool(false)), "{mixed:?}");
        assert_eq!(mixed.get(n::K_REASON).and_then(Value::as_str), Some("E_SOME_UNDONE"), "{mixed:?}");
        assert_eq!(cmd::exit_of(&mixed), Exit::Denied, "{mixed:?}");
        assert_eq!(mixed.get(n::K_DETAIL), Some(&s("20:endpoints-none, 30:chain-unreadable")), "each chain with its own reason: {mixed:?}");
        assert!(matches!(mixed.get(crate::moves::K_CHAINS), Some(Value::Arr(rows)) if rows.len() == 3), "{mixed:?}");
        let paid = paid_rows(vec![cmd::with(cmd::refused_by(Reason::DeskRule, "wallet.payout-gate", vec![]), n::K_CONTRACT, s("0x02")), cmd::with(cmd::refused_by(Reason::Read, "chain-unreadable", vec![]), n::K_CONTRACT, s("0x04"))]).expect("an answer");
        assert_eq!((paid.get(n::K_REASON).and_then(Value::as_str), paid.get(n::K_DETAIL)), (Some("E_SOME_UNDONE"), Some(&s("0x02:wallet.payout-gate, 0x04:chain-read"))), "{paid:?}");
        let rows = vec![crate::panel::DrawRow { case: "0xc1".into(), why: Some("chain-unreadable".into()), sent: None }, crate::panel::DrawRow { case: "0xc2".into(), why: Some("draw-no-funds".into()), sent: None }];
        let drawn = draw_answer(&crate::panel::Draws::default(), &rows).expect("an answer");
        assert_eq!(drawn.get(n::K_REASON).and_then(Value::as_str), Some("E_SOME_UNDONE"), "{drawn:?}");
        let bad = |m: &str, t: &str| cmd::obj(vec![(n::K_OK, Value::Bool(false)), ("manifest", s(m)), (n::K_TOKEN, s(t))]);
        let ev = saved(cmd::obj(vec![(n::K_OK, Value::Bool(true)), (n::K_ROWS, Value::Arr(vec![bad("0xm1", crate::exhibits::E_UNSAVED), bad("0xm2", crate::exhibits::E_UNSAVED)]))]));
        assert_eq!((token(&ev), ev.get(n::K_DETAIL)), (Some(crate::exhibits::E_UNSAVED), Some(&s("0xm1, 0xm2"))), "two items one reason: that reason, each named: {ev:?}");
    }

    #[test]
    fn a_ruling_landed_whose_venue_kit_was_not_kept_is_refused_by_the_kit_and_keeps_the_transaction() {
        let step = crate::publish::Step { ok: true, says: format!("0xab · {}disk full", crate::publish::KIT_NOT_KEPT), entry_id: "e1".into() };
        let v = super::face(&crate::work::Done::Ok(crate::work::Outcome::Signed { what: crate::work::SignedKind::RuleSeat, step, anchors: Vec::new(), doc: b"[]".to_vec(), hash: "state".into(), reread: None, followed: Vec::new() }));
        refused_here(&v, "kit-not-kept", Exit::Denied);
        assert_eq!((v.get(n::K_LANDED), v.get(n::K_TX_HASH), v.get(n::K_NEXT)), (Some(&Value::Bool(true)), Some(&s("0xab")), Some(&s(n::NEXT_RERUN))), "victim: a judge not told the ruling stands: {v:?}");
        assert_eq!((v.get(n::K_DETAIL), v.get(n::K_ENTRY_ID)), (Some(&s("disk full")), Some(&s("e1"))), "{v:?}");
        assert!(v.get(n::K_SAYS).and_then(Value::as_str).is_some_and(|w| w.starts_with("0xab")), "the transaction stays in the answer: {v:?}");
        let kept = crate::publish::Step { ok: true, says: "0xab".into(), entry_id: "e1".into() };
        let fine = super::face(&crate::work::Done::Ok(crate::work::Outcome::Signed { what: crate::work::SignedKind::RuleSeat, step: kept, anchors: Vec::new(), doc: b"[]".to_vec(), hash: "state".into(), reread: None, followed: Vec::new() }));
        assert_eq!(fine.get(n::K_OK), Some(&Value::Bool(true)), "{fine:?}");
    }

    #[test]
    fn evidence_saved_with_one_item_unsaved_is_refused_by_that_item_and_keeps_every_row() {
        let ok_row = cmd::obj(vec![(n::K_OK, Value::Bool(true)), ("manifest", s("0xm1"))]);
        let bad_row = cmd::obj(vec![(n::K_OK, Value::Bool(false)), ("manifest", s("0xm2")), (n::K_TOKEN, s(crate::exhibits::E_UNSAVED)), (n::K_DETAIL, s("disk full"))]);
        let v = saved(cmd::obj(vec![(n::K_OK, Value::Bool(true)), (n::K_ROWS, Value::Arr(vec![ok_row.clone(), bad_row]))]));
        refused_here(&v, crate::exhibits::E_UNSAVED, Exit::Denied);
        assert_eq!(v.get(n::K_DETAIL), Some(&s("disk full")), "{v:?}");
        assert!(matches!(v.get(n::K_ROWS), Some(Value::Arr(r)) if r.len() == 2), "{v:?}");
        let all = saved(cmd::obj(vec![(n::K_OK, Value::Bool(true)), (n::K_ROWS, Value::Arr(vec![ok_row]))]));
        assert_eq!(all.get(n::K_OK), Some(&Value::Bool(true)), "{all:?}");
    }
}
