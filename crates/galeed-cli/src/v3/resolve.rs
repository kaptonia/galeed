use super::*;

#[derive(Clone, Debug)]
pub struct Version {
    pub entry_id: String,
    pub text_sha256: String,
    pub version: Value,
    pub track: String,
    pub quotes: Value,
    pub standards: Vec<(String, Option<String>)>,
}

pub(crate) fn standards_of(v: &Value) -> Vec<(String, Option<String>)> {
    arr_at(v, KEY_STANDARDS).iter().filter_map(|e| Some((lower(str_at(e, n::S_CODE_HASH)?), str_at(e, n::S_QUOTE_KEYS).map(str::to_string)))).collect()
}

pub fn track_of(body: &Value) -> &str {
    body.get(n::B_TRACK).filter(|t| str_at(t, n::T_KIND) == Some(n::TRACK_GUILD)).and_then(|t| str_at(t, n::T_POINTER)).unwrap_or(n::TRACK_PERSONAL)
}

pub fn version_of_entry(body: &Value, entry_id: &str) -> Option<Version> {
    let text = str_at(body, n::B_TEXT_MD)?;
    Some(Version {
        entry_id: lower(entry_id),
        text_sha256: hexform::encode(&cryptox::sha256(text.as_bytes())),
        version: body.get(n::B_VERSION).cloned().unwrap_or(Value::Null),
        track: track_of(body).to_string(),
        quotes: body.get(n::B_QUOTES).cloned().unwrap_or(Value::Null),
        standards: standards_of(body),
    })
}

pub(crate) fn versions_of(entries: &[Vec<u8>]) -> Vec<Version> {
    entries.iter().filter_map(|b| envelope::accept(b).ok()).filter_map(|e| version_of_entry(e.body_of_type(body::AMANAH)?, &hexform::encode(&e.entry_id))).collect()
}

pub fn offered(logs: &ro::Logs, keys: &[String]) -> std::collections::BTreeSet<String> {
    keys.iter().flat_map(|k| logs.publications_of(k).into_iter().filter(move |p| bound_at(logs, p, k)).filter_map(move |p| offered_by(p, k))).collect()
}

pub fn retired(logs: &ro::Logs, handed: &[String], key: &str) -> bool {
    let key = lower(key);
    handed.iter().any(|h| lower(h) == key) || ro::current(logs, &key) != key
}

pub(crate) fn bound_at(logs: &ro::Logs, p: &ro::Publication, key: &str) -> bool {
    ro::current_at(logs, key, (p.block_number, p.log_index)) == key
}


pub(super) fn offered_by(p: &ro::Publication, key: &str) -> Option<String> {
    match ro::decode(p) {
        Ok(ro::Doc::Judge(d)) if d.judge == key => Some(lower(&d.entry_id)),
        _ => None,
    }
}


pub fn offered_in_hand(docs: &[Vec<u8>], keys: &[String]) -> std::collections::BTreeSet<String> {
    docs.iter()
        .filter_map(|b| {
            let judge = json::read_open(b).and_then(|v| str_at(&v, n::J_JUDGE).map(lower))?;
            keys.iter().any(|k| lower(k) == judge).then(|| offered_by(&ro::Publication::of(&judge, 0, 0, b), &judge)).flatten()
        })
        .collect()
}

pub fn provided(logs: &ro::Logs, judge: &str, lineage: &[String], handed: &[String], docs: &[Vec<u8>]) -> std::collections::BTreeSet<String> {
    let judge = lower(judge);
    let own: Vec<Vec<u8>> = docs.iter().cloned().chain(logs.publications_of(&judge).into_iter().map(|p| p.document.clone())).collect();
    let mut keys: Vec<String> = lineage.iter().map(|k| lower(k)).collect();
    keys.extend(declared_lineage(&own, &judge));
    keys.extend(ro::record_keys(logs, &judge));
    keys.push(judge.clone());
    keys.sort();
    keys.dedup();
    keys.retain(|k| !retired(logs, handed, k));
    let mut out = offered(logs, &keys);
    out.extend(offered_in_hand(docs, &keys));
    out
}

pub fn declared_lineage(docs: &[Vec<u8>], judge: &str) -> Vec<String> {
    let judge = lower(judge);
    let mut keys: Vec<String> = docs
        .iter()
        .filter_map(|b| match ro::decode(&ro::Publication::of(&judge, 0, 0, b)) {
            Ok(ro::Doc::Judge(d)) if d.judge == judge => Some(d.basis),
            _ => None,
        })
        .flat_map(|basis| arr_at(&basis, "chains").iter().flat_map(|c| arr_at(c, "senders").iter().filter_map(|s| s.as_str().map(lower)).collect::<Vec<_>>()).collect::<Vec<_>>())
        .collect();
    keys.sort();
    keys.dedup();
    keys
}

#[derive(Clone, Copy, Debug)]
pub enum Frozen<'a> {
    Named(&'a Version),
    NotOffered(&'a Version),
    Pool(&'a Version),
    GuildCopy(&'a Version),
    Unknown,
}

impl Frozen<'_> {
    pub fn version(&self) -> Option<&Version> {
        match self {
            Frozen::Named(v) | Frozen::NotOffered(v) | Frozen::Pool(v) => Some(v),
            Frozen::GuildCopy(_) | Frozen::Unknown => None,
        }
    }

    pub fn track(&self) -> Option<&str> {
        self.version().map(|v| v.track.as_str())
    }
}

pub fn resolve<'a>(word: &str, versions: &'a [Version], offered: &std::collections::BTreeSet<String>) -> Frozen<'a> {
    let w = lower(word);
    if let Some(v) = versions.iter().find(|v| v.track == n::TRACK_PERSONAL && v.entry_id == w) {
        return if offered.contains(&w) { Frozen::Named(v) } else { Frozen::NotOffered(v) };
    }
    if let Some(v) = versions.iter().find(|v| v.track != n::TRACK_PERSONAL && v.text_sha256 == w) {
        return Frozen::Pool(v);
    }
    guild_copy_named(&w, versions)
}

fn placed<'a>(frozen: Frozen<'a>, versions: &'a [Version], quoted: impl Fn(&Version) -> bool) -> Result<Frozen<'a>, ()> {
    let Frozen::Pool(v) = frozen else { return Ok(frozen) };
    let same: Vec<&Version> = versions.iter().filter(|x| x.track == v.track && x.text_sha256 == v.text_sha256).collect();
    if same.len() < 2 {
        return Ok(frozen);
    }
    same.into_iter().rev().find(|x| quoted(x)).map(Frozen::Pool).ok_or(())
}

fn guild_copy_named<'a>(w: &str, versions: &'a [Version]) -> Frozen<'a> {
    versions.iter().find(|v| v.track != n::TRACK_PERSONAL && v.entry_id == w).map_or(Frozen::Unknown, Frozen::GuildCopy)
}


fn narrowed_out(key: &str, chain: u64, code_hash: &str, keys: ro::QuoteKeys) -> bool {
    keys == ro::QuoteKeys::Token && (key == chain.to_string() || key == format!("{chain}:{}", lower(code_hash)))
}

pub fn quote_keys(chain: u64, contract: &str, code_hash: &str, token: Option<&str>, keys: ro::QuoteKeys) -> Vec<String> {
    ro::quote_order(chain, &lower(contract), &lower(code_hash), token.map(lower).as_deref()).into_iter().filter(|k| !narrowed_out(k, chain, code_hash, keys)).collect()
}

pub fn quote_read(quotes: &Value, chain: u64, contract: &str, code_hash: &str, token: Option<&str>, keys: ro::QuoteKeys) -> ro::QuoteReading {
    let taken: Value = match quotes.as_obj() {
        Some(m) => Value::Obj(m.iter().filter(|(k, _)| !narrowed_out(k, chain, code_hash, keys)).cloned().collect()),
        None => quotes.clone(),
    };
    ro::quote_of(&taken, chain, &lower(contract), &lower(code_hash), token.map(lower).as_deref())
}


pub fn narrowing_of(v: &Version, code_hash: &str) -> Option<ro::QuoteKeys> {
    ro::QuoteKeys::of(v.standards.iter().find(|(h, _)| *h == lower(code_hash)).and_then(|(_, k)| k.as_deref()))
}

pub fn quote_bytes(v: &Version, chain: u64, contract: &str, code_hash: &str, token: Option<&str>) -> Option<Vec<u8>> {
    match quote_read(&v.quotes, chain, contract, code_hash, token, narrowing_of(v, code_hash)?) {
        ro::QuoteReading::Quote { quote, .. } => deployment::code_bytes(&quote),
        _ => None,
    }
}

pub fn covenant_quotes(logs: &ro::Logs, chain: u64, pointer: &str) -> Option<Value> {
    let (_, addr) = ro::pointer(pointer)?;
    let fin = ro::resolve_identity(logs, addr).final_addr;
    match ro::covenant_of(logs, chain, &fin) {
        ro::CovenantReading::Covenant(f) => Some(f.quotes.clone().unwrap_or(Value::Obj(vec![]))),
        _ => None,
    }
}

pub(crate) fn amanah_resolve(o: &Opts) -> Verb {
    let contract = cmd::address(o.req(n::O_CONTRACT)?)?;
    let case = cmd::word_bytes(o.req(n::O_CASE)?)?.1;
    let seat_no = cmd::int(o.req(n::O_SEAT)?)?;
    let docs: Vec<Vec<u8>> = o.many(n::O_DOC).iter().map(|d| cmd::read(d)).collect::<Result<_, _>>()?;
    let published = match o.get(n::O_LOGS) {
        Some(_) => logs::file(o)?,
        None => ro::Logs::default(),
    };
    let data = o.get(n::O_DATA).map(|d| cmd::path(d)).transpose()?;
    let (net, eps, chain) = net_and_eps(o)?;
    let seat = match read::seat_of(&net.wire, &eps, chain, &contract, &case, seat_no) {
        Ok(s) => s,
        Err(e) => return Ok(cmd::read_refused(crate::codes::Reason::VenueRead, &e, vec![])),
    };
    let judge = lower(&seat.value.judge);
    let (versions, lineage, handed) = match &data {
        Some(root) => {
            let account = ledger::account_root(root, &judge);
            let dir = places::ledger_dir(root, &account).ok_or_else(|| Misuse::flag(n::O_DATA, crate::ledger::no_place(&account)))?;
            match ledger::pile(&dir) {
                Ok(p) => (versions_of(&p.entries), ledger::lineage_keys(&dir, &account), ledger::handed_keys(&p.entries)),
                Err(face) => return Ok(ledger::store_refused(face)),
            }
        }
        None => (Vec::new(), Vec::new(), Vec::new()),
    };
    let offers = provided(&published, &judge, &lineage, &handed, &docs);
    let frozen = resolve(&seat.value.amanah_hash, &versions, &offers);
    let zero = hexform::encode(&[0u8; 32]);
    let mut unplaced = false;
    let mut frozen = frozen;
    let quote = match (frozen, seat.value.quote_hash == zero) {
        (Frozen::Named(v) | Frozen::NotOffered(v) | Frozen::Pool(v), false) => {
            let code = match deployment::recognise(&net.wire, &eps, chain, &contract, &zero) {
                deployment::Recognised::Yes { code_hash, .. } | deployment::Recognised::RedLine { got: code_hash, .. } => code_hash,
                r @ deployment::Recognised::Unavailable { .. } => return Ok(cmd::refused(unrecognised(&r), vec![(n::K_CONTRACT, cmd::s(&contract)), (n::K_RECOGNISED, r.face())])),
                _ => zero.clone(),
            };
            let quoted = |s: &Version| quote_bytes(s, chain, &contract, &code, Some(&seat.value.token)).is_some_and(|b| keccak_hex(&b) == lower(&seat.value.quote_hash));
            match placed(frozen, &versions, quoted) {
                Ok(at) => frozen = at,
                Err(()) => unplaced = true,
            }
            let source = match frozen {
                Frozen::Pool(p) if quoted(p) => Some(p.clone()),
                Frozen::Pool(_) => covenant_quotes(&published, chain, &v.track).map(|q| Version { quotes: q, ..v.clone() }),
                _ => Some(v.clone()),
            };
            source.map_or(Value::Null, |s| Value::Bool(quoted(&s)))
        }
        _ => Value::Null,
    };
    let hit_face = match frozen {
        Frozen::Unknown | Frozen::GuildCopy(_) => Value::Null,
        _ if unplaced => Value::Null,
        f => {
            let v = f.version().expect("a resolved word has its version");
            let by = if matches!(f, Frozen::Pool(_)) { n::HIT_TEXT } else { n::HIT_ENTRY_ID };
            cmd::obj(vec![
                (n::K_BY, cmd::s(by)),
                (n::K_ENTRY_ID, cmd::s(&v.entry_id)),
                (n::K_OFFERED, Value::Bool(!matches!(f, Frozen::NotOffered(_)))),
                (n::B_TRACK, cmd::s(&v.track)),
                (n::J_VERSION, v.version.clone()),
            ])
        }
    };
    let mut face = vec![(n::K_HIT, hit_face), (n::K_QUOTE_MATCH, quote), (n::K_SEAT, seat.value.face()), (n::K_SOURCING, cmd::s(seat.sourcing)), (n::K_UNREAD, crate::net::unread_face(&net.wire, &eps, chain))];
    if matches!(frozen, Frozen::NotOffered(_)) {
        face.push((n::K_WHY, cmd::s(n::D_VERSION_NOT_OFFERED)));
    }
    if matches!(frozen, Frozen::GuildCopy(_)) {
        face.push((n::K_WHY, cmd::s(n::R_GUILD_COPY)));
    }
    if unplaced {
        face.push((n::K_WHY, cmd::s(n::D_VERSION_UNPLACED)));
    }
    Ok(cmd::obj(face))
}

#[cfg(test)]
mod resolve_tests {
    use super::*;

    const J: &str = "0x00000000000000000000000000000000000000a1";
    const X: &str = "0x00000000000000000000000000000000000000c3";

    fn version(entry_id: &str, track: &str, text: &str) -> Version {
        Version { entry_id: entry_id.into(), text_sha256: hexform::encode(&cryptox::sha256(text.as_bytes())), version: Value::Int(1), track: track.into(), quotes: Value::Null, standards: Vec::new() }
    }

    #[test]
    fn a_named_word_binds_only_a_version_a_document_offered() {
        let e1 = format!("0x{}", "11".repeat(32));
        let pool_id = format!("0x{}", "22".repeat(32));
        let versions = vec![version(&e1, n::TRACK_PERSONAL, "个人约法"), version(&pool_id, "galeed:guild:31337:0x00000000000000000000000000000000000000b2", "行会约法")];
        let offered: std::collections::BTreeSet<String> = [e1.clone()].into_iter().collect();
        assert!(matches!(resolve(&e1, &versions, &offered), Frozen::Named(_)));
        assert!(matches!(resolve(&e1, &versions, &Default::default()), Frozen::NotOffered(_)), "无文书提供即 version-not-offered");
        assert!(matches!(resolve(&versions[1].text_sha256, &versions, &offered), Frozen::Pool(_)));
        assert!(matches!(resolve(&pool_id, &versions, &offered), Frozen::GuildCopy(_)), "池抄本的 entry_id 不是命名席的词:具名为行会轨抄本");
    }

    #[test]
    fn of_guild_versions_with_one_text_the_frozen_quote_says_which() {
        let g = "galeed:guild:31337:0x00000000000000000000000000000000000000b2";
        let versions = vec![version("0xe1", g, "a"), version("0xe2", g, "a"), version("0xe3", g, "b")];
        let word = versions[0].text_sha256.clone();
        let at = |quoted: &str| placed(resolve(&word, &versions, &Default::default()), &versions, |v| v.entry_id == quoted).map(|f| f.version().map(|v| v.entry_id.clone()));
        assert_eq!((at("0xe1"), at("0xe2")), (Ok(Some("0xe1".into())), Ok(Some("0xe2".into()))), "victim: a judge told a case fixed to the second version rests on the first");
        assert_eq!(at("0xe3"), Err(()), "neither fits: said so");
        assert!(matches!(placed(resolve(&versions[2].text_sha256, &versions, &Default::default()), &versions, |_| false), Ok(Frozen::Pool(_))), "one version with that text is the one, whatever its quotes");
    }

    #[test]
    fn only_a_judge_document_its_own_key_sent_offers() {
        let e1 = format!("0x{}", "11".repeat(32));
        let basis = crate::basisgen::reader_window(31337, X, &[J.to_string()], 9);
        let doc = crate::v3::judge_doc(J, 5, &e1, J, basis, &crate::v3::Card::default()).unwrap();
        assert_eq!(offered_by(&ro::Publication::of(J, 1, 0, &doc), J), Some(e1.clone()));
        assert_eq!(offered_by(&ro::Publication::of(X, 1, 0, &doc), X), None, "别人发的那一份不算");
        let note = br#"{"amanah":{"entry_id":"0x1111111111111111111111111111111111111111111111111111111111111111"},"kind":"galeed.note/1"}"#;
        assert_eq!(offered_by(&ro::Publication::of(J, 1, 0, note), J), None, "别的 kind 不算");
    }

    #[test]
    fn the_lineage_a_key_s_own_document_declares_counts_its_earlier_keys_offers() {
        let k = "0x00000000000000000000000000000000000000b2";
        let (e1, e2) = (format!("0x{}", "11".repeat(32)), format!("0x{}", "22".repeat(32)));
        let old = crate::v3::judge_doc(J, 5, &e1, J, crate::basisgen::reader_window(31337, X, &[J.to_string()], 9), &crate::v3::Card::default()).unwrap();
        let new = crate::v3::judge_doc(k, 6, &e2, J, crate::basisgen::reader_window(31337, X, &[J.to_string(), k.to_string()], 9), &crate::v3::Card::default()).unwrap();
        let mut keys = vec![k.to_string()];
        assert!(!offered_in_hand(&[old.clone(), new.clone()], &keys).contains(&e1), "只认本钥时旧钥那一份不算");
        keys.extend(declared_lineage(&[old.clone(), new.clone()], k));
        assert!(keys.contains(&J.to_string()), "本钥文档声明的发送者即世系");
        let offers = offered_in_hand(&[old.clone(), new], &keys);
        assert!(offers.contains(&e1) && offers.contains(&e2), "{offers:?}");
        assert!(declared_lineage(&[old.clone()], k).is_empty(), "别的钥发的文档不替本钥声明世系");
        let new = crate::v3::judge_doc(k, 6, &e2, J, crate::basisgen::reader_window(31337, X, &[J.to_string(), k.to_string()], 9), &crate::v3::Card::default()).unwrap();
        let in_hand = provided(&ro::Logs::default(), k, &[], &[], &[old.clone(), new.clone()]);
        assert!(in_hand.contains(&e1) && in_hand.contains(&e2), "{in_hand:?}");
        let logs = ro::Logs { publications: vec![ro::Publication::of(J, 1, 0, &old), ro::Publication::of(k, 2, 0, &new)], ..ro::Logs::default() };
        let on_chain = provided(&logs, k, &[], &[], &[]);
        assert!(on_chain.contains(&e1) && on_chain.contains(&e2), "no hand-off read: the record's documents, the old key's included: {on_chain:?}");
        let in_hand = provided(&ro::Logs::default(), k, &[], &[J.to_string()], &[old.clone(), new.clone()]);
        assert!(!in_hand.contains(&e1) && in_hand.contains(&e2), "the ledger shows the old key handed off: {in_hand:?}");
        let moved = ro::Logs {
            declarations: vec![ro::Declaration { emitter: J.to_string(), block_number: 1, log_index: 1, to: k.to_string() }],
            accessions: vec![ro::Accession { emitter: k.to_string(), block_number: 1, log_index: 2, holder: J.to_string(), root: J.to_string() }],
            ..logs.clone()
        };
        let moved = ro::Logs { publications: vec![ro::Publication::of(J, 1, 0, &old), ro::Publication::of(k, 2, 0, &new)], ..moved };
        assert!(retired(&moved, &[], J) && !retired(&moved, &[], k), "the book moved the record past the old key");
        let on_chain = provided(&moved, k, &[], &[], &[]);
        assert!(!on_chain.contains(&e1) && on_chain.contains(&e2), "the book shows the old key handed off: {on_chain:?}");
        let asked_by_old = provided(&moved, J, &[], &[], &[]);
        assert_eq!(asked_by_old, on_chain, "asked by the old key's address (a venue's frozen judge), the record answers alike");
    }

    #[test]
    fn a_standard_narrowed_to_the_token_form_never_reads_the_tokenless_key() {
        let code = format!("0x{}", "ab".repeat(32));
        let token = "0x00000000000000000000000000000000000000d4";
        let quotes = Value::Obj(vec![(format!("31337:{code}"), Value::Str(format!("0x{}", "01".repeat(32))))]);
        assert!(matches!(quote_read(&quotes, 31337, X, &code, Some(token), ro::QuoteKeys::Token), ro::QuoteReading::None));
        assert!(matches!(quote_read(&quotes, 31337, X, &code, Some(token), ro::QuoteKeys::Any), ro::QuoteReading::Quote { .. }));
    }
}
