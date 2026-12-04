use super::*;

pub const R_NO_DEPLOYER: &str = "no-deployer";
pub const R_INIT_HASH: &str = "router-init-hash";

pub fn table_given(rules: Option<&Value>) -> Result<Vec<u8>, Value> {
    match rules {
        None => Ok(galeed_anchor::router::catch_all()),
        Some(v) => galeed_anchor::router::table_of(v).map_err(|e| {
            let detail = e.strip_prefix(galeed_anchor::router::R_RULES_SHAPE).map(|d| d.trim_start_matches(':')).unwrap_or_default().to_string();
            cmd::refused_by(crate::codes::Reason::Panel, galeed_anchor::router::R_RULES_SHAPE, vec![(n::K_DETAIL, cmd::s(&detail))])
        }),
    }
}

pub(crate) fn router_deploy(o: &Opts) -> Verb {
    let held = match keysource::signing(o, galeed::literals::SEAT_GUILD)? {
        Ok(h) => h,
        Err(refusal) => return Ok(refusal),
    };
    let rules = o.get(n::O_RULES).map(|r| cmd::read_json(r)).transpose()?;
    let table = match table_given(rules.as_ref()) {
        Ok(t) => t,
        Err(refusal) => return Ok(refusal),
    };
    let chain = cmd::chain(o)?;
    let net = Net::from(o)?;
    let eps = net.endpoints(&[chain])?;
    let got = router_deploy_on(&net, &eps, chain, &held.key, &table);
    let (Some(d), Some(at)) = (o.get(n::O_DATA), got.get(n::K_ROUTER).and_then(Value::as_str).filter(|_| got.get(n::K_OK) == Some(&Value::Bool(true)))) else { return Ok(got) };
    let data = cmd::path(d)?;
    Ok(match keep(&data, &hexform::encode(&held.key.address()), at) {
        Ok(()) => got,
        Err(word) => cmd::refused_by(crate::codes::Reason::Panel, &word, vec![(n::K_ROUTER, cmd::s(at))]),
    })
}

pub fn keep(data: &std::path::Path, address: &str, router: &str) -> Result<(), String> {
    let mut now = galeed_store::settings::read(data, address).map_err(|e| e.kind().to_string())?;
    let typed = router.trim().to_lowercase();
    now.router = (!typed.is_empty()).then_some(typed);
    galeed_store::settings::write(data, address, &galeed_store::settings::face(&now)).map(|_| ()).map_err(|e| e.kind().to_string())
}

pub fn router_deploy_on(net: &Net, eps: &Endpoints, chain: u64, key: &Privkey, table: &[u8]) -> Value {
    use galeed_anchor::router;
    if let Err(word) = galeed_venue::seat::router_rules_of(table) {
        return cmd::refused_by(crate::codes::Reason::Panel, n::PANEL_ROUTER_TABLE, vec![(n::K_ERROR, cmd::s(word))]);
    }
    let want_init = galeed::literals::datum_text(galeed::literals::DATA_ROUTER_INIT_HASH).unwrap_or_default();
    let Some(init) = router::init_code().filter(|i| router::init_is(i, &want_init)) else {
        return cmd::refused_by(crate::codes::Reason::Panel, R_INIT_HASH, vec![]);
    };
    let Some(want) = super::panel::router_code_hash() else { return cmd::refused_by(crate::codes::Reason::Panel, n::PANEL_ROUTER_CODE_HASH, vec![]) };
    let deployer = tx::public_deployer();
    match super::route::code_at(net, eps, chain, &hexform::encode(&deployer)) {
        Ok(true) => {}
        Ok(false) => return cmd::refused_by(crate::codes::Reason::SendRefused, R_NO_DEPLOYER, vec![(n::K_CONTRACT, cmd::s(&hexform::encode(&deployer)))]),
        Err(refusal) => return refusal,
    }
    let at = router::address(&deployer, &init, &key.address(), table);
    let at_text = hexform::encode(&at);
    let answer = |deployed: bool, code_hash: &[u8; 32], sent: Option<Value>| {
        let mut m = vec![(n::K_CODE_HASH, cmd::s(&hexform::encode(code_hash))), (n::K_DEPLOYED, Value::Bool(deployed)), (n::K_OK, Value::Bool(true)), (n::K_ROUTER, cmd::s(&at_text))];
        if let Some(face) = sent {
            for k in [n::K_STATUS, n::K_TX_HASH] {
                if let Some(v) = face.get(k) {
                    m.push((k, v.clone()));
                }
            }
        }
        cmd::obj(m)
    };
    let judged = |net: &Net| match codehash::verify(&net.wire, eps, chain, &at, &want) {
        c if c.ok() => Ok(Some(want)),
        codehash::CodeCheck::NoCode => Ok(None),
        c @ codehash::CodeCheck::Differs { .. } => Err(cmd::refused_by(crate::codes::Reason::Panel, n::PANEL_ROUTER_CODE_HASH, vec![(n::K_ROUTER, cmd::s(&at_text)), (n::K_CODE_HASH, c.face())])),
        c => Err(cmd::refused(crate::codes::Reason::Read, vec![(n::K_ROUTER, cmd::s(&at_text)), (n::K_CODE_HASH, c.face())])),
    };
    match judged(net) {
        Ok(Some(h)) => return answer(false, &h, None),
        Ok(None) => {}
        Err(refusal) => return refusal,
    }
    let mut weakest = galeed_chain::consensus::SOURCING_AGREED;
    let face = match net.send_call(eps, chain, key, &tx::Call::Router { table: table.to_vec() }, &mut weakest) {
        Ok((signed, receipt)) => crate::net::receipt_face(&signed, &receipt),
        Err(refusal) => return refusal,
    };
    if face.get(n::K_OK) != Some(&Value::Bool(true)) {
        return face;
    }
    match judged(net) {
        Ok(Some(_)) => {}
        Ok(None) => return cmd::refused_by(crate::codes::Reason::Panel, n::PANEL_ROUTER_NO_CODE, vec![(n::K_ROUTER, cmd::s(&at_text))]),
        Err(refusal) => return refusal,
    }
    match read::router_rules(&net.wire, eps, chain, &at_text) {
        Ok(r) if r.value == galeed_venue::seat::router_rules_of(table) => answer(true, &want, Some(face)),
        Ok(r) => cmd::refused_by(crate::codes::Reason::Panel, n::PANEL_ROUTER_TABLE, vec![(n::K_ROUTER, cmd::s(&at_text)), (n::K_ERROR, cmd::s(r.value.err().unwrap_or("table-differs")))]),
        Err(e) => cmd::read_refused(crate::codes::Reason::Read, &e, vec![(n::K_ROUTER, cmd::s(&at_text))]),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_creation_code_carries_the_standard_runtime() {
        let init = galeed_anchor::router::init_code().expect("the creation code is hex");
        let want_init = galeed::literals::datum_text(galeed::literals::DATA_ROUTER_INIT_HASH).expect("the registry names routerInitHash");
        assert!(galeed_anchor::router::init_is(&init, &want_init), "the creation code is the one the registry names");
        let runtime = super::super::panel::router_code_hash().expect("the registry names routerCodeHash");
        let tail = (0..init.len()).find(|k| galeed::cryptox::keccak256(&init[*k..]) == runtime);
        assert!(tail.is_some_and(|k| k > 0), "the creation code ends with the standard runtime");
    }

    #[test]
    fn the_catch_all_table_passes_the_panel_gates_reading() {
        let rules = galeed_venue::seat::router_rules_of(&galeed_anchor::router::catch_all()).expect("the gate reads it");
        assert_eq!(rules.len(), 1);
        assert_eq!((rules[0].mode, rules[0].pool.len(), rules[0].weights.len()), (0, 0, 0));
        let empty = galeed_anchor::router::table_of(&galeed::json::Value::Arr(Vec::new())).unwrap();
        assert_eq!(galeed_venue::seat::router_rules_of(&empty).err(), Some("empty-table"), "an empty table is the gate's empty-table");
    }
}
