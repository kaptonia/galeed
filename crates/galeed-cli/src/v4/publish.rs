use super::*;

pub fn publish_gate(new: &Built, given: &Value, logs: &ro::Logs, guild: &str, chain: u64) -> Result<Vec<(&'static str, Value)>, Value> {
    if let Some(refusal) = build_refused(new, guild, chain) {
        return Err(refusal);
    }
    let (diff, current) = diff_of(new, logs, guild);
    let fresh = receipt_of(new, &diff, &current);
    Ok(if receipt_matches(given, &fresh) { Vec::new() } else { vec![(n::R_DIFF_NOT_SEEN, fresh)] })
}

pub fn build_refused(new: &Built, guild: &str, chain: u64) -> Option<Value> {
    let checks = build_checks(new, guild, chain);
    (!checks_ok(&checks)).then(|| cmd::refused(crate::codes::Reason::Build, vec![(n::K_CHECKS, checks_value(checks.clone())), (n::K_TOKEN, token_of(new)), (n::K_VALUES, failing_values(&new.doc, &checks))]))
}

pub fn face_refused(face: &Value) -> Value {
    let member = |k: &str| face.member(k).cloned().unwrap_or(Value::Null);
    cmd::refused(crate::codes::Reason::Build, vec![(n::K_CHECKS, member(n::K_CHECKS)), (n::K_TOKEN, member(n::K_TOKEN)), (n::K_VALUES, member(n::K_VALUES))])
}

pub fn warnings_face(w: &[(&'static str, Value)]) -> Value {
    Value::Arr(w.iter().map(|(name, value)| cmd::obj(vec![(n::K_NAME, cmd::s(name)), (n::K_VALUE, value.clone())])).collect())
}

pub fn registry_checked(net: &Net, eps: &Endpoints, chain: u64, registry: &[u8; 20], want: &[u8; 32]) -> Result<(), Value> {
    if galeed_chain::nodes::undeployed(chain, &hexform::encode(registry)) {
        return Err(cmd::refused(crate::codes::Reason::CodeHash, vec![(n::K_TOKEN, cmd::s(galeed_chain::logs::UNDEPLOYED))]));
    }
    cmd::registry_code(codehash::verify(&net.wire, eps, chain, registry, want)).map(|_| ())
}

pub fn status_call(active: bool, registry: [u8; 20]) -> tx::Call {
    tx::Call::SetStatus { active: status_word(active), registry }
}

pub(super) fn status_word(active: bool) -> bool {
    active
}


pub struct SucceedIn {
    pub from: String,
    pub to: String,
    pub chain: u64,
}

pub fn succeed_run(signer: &Signer, conn: &mut Conn, a: &SucceedIn, taker: &Taker, on_calls: &mut dyn FnMut(&[Value]) -> Result<(), Misuse>) -> Verb {
    let line = conn.open()?;
    let (net, eps) = (line.net(), line.eps());
    if let Signer::Key(Some(k)) = signer {
        if hexform::encode(&k.address()).eq_ignore_ascii_case(&a.from) {
            return Ok(move_record(net, eps, a.chain, &a.from, Some(k), taker));
        }
    }
    let pending = match declare_ready(net, eps, a.chain, &a.from, &a.to) {
        Ok(p) => p,
        Err(refusal) => return Ok(refusal),
    };
    let book = match book_for_send(net, eps, a.chain) {
        Ok(b) => b,
        Err(refusal) => return Ok(refusal),
    };
    let Some(to) = hexform::decode(&lower(&a.to)).and_then(|b| <[u8; 20]>::try_from(b.as_slice()).ok()) else {
        return Ok(cmd::refused_by(crate::codes::Reason::SuccessionRefused, n::R_TO_ZERO, vec![(n::RD_TO, cmd::s(&a.to))]));
    };
    let declare = match route_with(signer, net, eps, a.chain, &a.from, tx::Call::Declare { book, to })? {
        Routed::Sent { face, .. } => face,
        Routed::Calldata { call, face } => {
            on_calls(std::slice::from_ref(&call))?;
            face
        }
    };
    let ok = !matches!(declare.get(n::K_OK), Some(Value::Bool(false)));
    let body = cmd::obj(vec![
        (n::K_ACCEDE, Value::Null),
        (n::K_DECLARE, declare.clone()),
        (n::K_HOLDER, cmd::s(&lower(&a.from))),
        (n::K_LANDED, Value::Bool(false)),
        (n::K_OK, Value::Bool(ok)),
        (n::K_REPLACES, pending.map_or(Value::Null, |p| cmd::s(&p))),
        (n::RD_TO, cmd::s(&lower(&a.to))),
    ]);
    Ok(if ok { body } else { cmd::refused_as(body, &galeed::answer::name_of(&declare).unwrap_or_else(|| n::R_SUCCESSION_REFUSED.to_string())) })
}

pub fn covenant_doc(guild: &str, chain: u64, issued: u64, version: u64, text_md: &str, venues: Vec<Value>, quotes: Option<Value>) -> Result<Vec<u8>, galeed::token::Token> {
    let mut m = vec![
        (ro::key::CHAIN_ID.to_string(), Value::Int(chain)),
        (ro::key::GUILD.to_string(), cmd::s(&lower(guild))),
        (ro::key::ISSUED.to_string(), Value::Int(issued)),
        (ro::key::KIND.to_string(), cmd::s(ro::KIND_GUILDAMANAH)),
        (ro::key::TEXT_MD.to_string(), cmd::s(text_md)),
        (ro::key::VERSION.to_string(), Value::Int(version)),
    ];
    if !venues.is_empty() {
        m.push((ro::key::VENUES.to_string(), Value::Arr(venues)));
    }
    if let Some(q) = quotes {
        m.push((ro::key::QUOTES.to_string(), q));
    }
    json::canonical(&Value::Obj(m))
}

pub fn covenant_refusal(doc: &[u8], guild: &str, chain: u64) -> Option<&'static str> {
    match ro::decode(&ro::Publication::of(&lower(guild), 0, 0, doc)) {
        Err(e) => Some(e.name()),
        Ok(ro::Doc::Covenant(c)) if c.guild != lower(guild) => Some(ro::E_GUILDAMANAH_GUILD_MISMATCH),
        Ok(ro::Doc::Covenant(c)) if c.chain_id != chain => Some(ro::E_GUILDAMANAH_CHAIN_MISMATCH),
        Ok(ro::Doc::Covenant(_)) => None,
        Ok(_) => Some(ro::E_UNKNOWN_KIND),
    }
}


pub(crate) fn covenant_publish(o: &Opts) -> Verb {
    crate::app_own::by_app(n::V_COVENANT_PUBLISH, o)
}

pub fn guild_card_doc(guild: &str, issued: u64, card: &crate::v3::Card) -> Result<Vec<u8>, galeed::token::Token> {
    let mut m = vec![
        (ro::key::GUILD.to_string(), cmd::s(&lower(guild))),
        (ro::key::ISSUED.to_string(), Value::Int(issued)),
        (ro::key::KIND.to_string(), cmd::s(ro::KIND_GUILDCARD)),
    ];
    for (k, v) in [(ro::key::HOME, &card.home), (ro::key::NAME, &card.name), (ro::key::NOTE_MD, &card.note_md)] {
        if let Some(v) = v {
            m.push((k.to_string(), cmd::s(v)));
        }
    }
    m.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
    json::canonical(&Value::Obj(m))
}


pub fn card_refusal(doc: &[u8], guild: &str) -> Option<&'static str> {
    match ro::decode(&ro::Publication::of(&lower(guild), 0, 0, doc)) {
        Err(e) => Some(e.name()),
        Ok(ro::Doc::GuildCard(c)) if c.guild != lower(guild) => Some(ro::CARD_MISMATCH),
        Ok(ro::Doc::GuildCard(_)) => None,
        Ok(_) => Some(ro::E_UNKNOWN_KIND),
    }
}

pub(crate) fn guild_card_publish(o: &Opts) -> Verb {
    crate::app_own::by_app(n::V_GUILD_CARD_PUBLISH, o)
}

#[cfg(test)]
mod undeployed_tests {
    use super::*;

    #[test]
    fn a_roster_send_on_a_chain_whose_registry_is_not_deployed_asks_no_node() {
        let chain = 4_242_001;
        let registry = [0x5d; 20];
        galeed_chain::nodes::build_lacks(chain, &hexform::encode(&registry));
        let dir = std::env::temp_dir().join(format!("gd-undeployed-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let line = |c: u64| {
            let file = dir.join(format!("chain-{c}.replay.json"));
            let id = format!(r#"{{"method":"eth_chainId","params":[],"result":"0x{c:x}"}}"#);
            std::fs::write(&file, format!(r#"{{"rpc":{{"rpc-1":[{id}],"rpc-2":[{id}]}}}}"#)).unwrap();
            let spec = cmd::Spec { single: &[n::O_REPLAY], multi: &[n::O_RPC], dirs: &[], switches: &[] };
            let args: Vec<std::ffi::OsString> = vec!["--replay".into(), file.into_os_string(), "--rpc".into(), "rpc-1".into(), "--rpc".into(), "rpc-2".into()];
            let net = Net::from(&cmd::Opts::parse(&args, &spec).unwrap()).unwrap();
            let eps = net.endpoints(&[c]).unwrap();
            (net, eps)
        };
        let (net, eps) = line(chain);
        let got = registry_checked(&net, &eps, chain, &registry, &[0u8; 32]).expect_err("refused");
        assert_eq!(got.get(n::K_TOKEN).and_then(Value::as_str), Some(galeed_chain::logs::UNDEPLOYED), "named, no node asked: {got:?}");
        let other = chain + 1;
        let (net, eps) = line(other);
        let asked = registry_checked(&net, &eps, other, &registry, &[0u8; 32]).expect_err("no code on the replay");
        assert_eq!((asked.get(n::K_REASON).and_then(Value::as_str), asked.get(n::K_TOKEN).and_then(Value::as_str)), (Some("E_UNREACHABLE"), Some(n::REGISTRY_CHECK_UNREAD)), "a deployed row's registry is asked, and a code that did not read is unread: {asked:?}");
        assert!(asked.get(n::K_CODE_HASH).is_some(), "the code check carried: {asked:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod card_tests {
    use super::*;

    #[test]
    fn a_card_is_written_with_its_given_cells_and_read_back_before_it_leaves() {
        let g = "0x1eff47bc3a10a45d4b230b5d10e37751fe6aa718";
        let card = crate::v3::Card { name: Some("知产行会".into()), home: None, note_md: Some("联络:desk@ip-guild.example\n\n- 入会先发判官文件".into()) };
        let bytes = guild_card_doc(g, 1_790_000_000, &card).unwrap();
        assert_eq!(card_refusal(&bytes, g), None);
        match ro::decode(&ro::Publication::of(g, 0, 0, &bytes)) {
            Ok(ro::Doc::GuildCard(c)) => {
                assert_eq!((c.name.as_deref(), c.home.as_deref(), c.note_md.as_deref(), c.issued), (Some("知产行会"), None, card.note_md.as_deref(), 1_790_000_000));
            }
            other => panic!("the writer's bytes read as a card: {other:?}"),
        }
        assert_eq!(card_refusal(&bytes, "0x00000000000000000000000000000000000000a1"), Some(ro::CARD_MISMATCH));
        let roster = format!(r#"{{"chainId":1,"guild":"{g}","issued":1,"judges":[],"kind":"{}"}}"#, ro::KIND_ROSTER);
        assert_eq!(card_refusal(roster.as_bytes(), g), Some(ro::E_UNKNOWN_KIND));
    }
}
