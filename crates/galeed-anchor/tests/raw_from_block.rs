use galeed::json::Value;
use galeed_anchor::kitcap::raw_of;

fn landed() -> Vec<(String, galeed_chain::wire::W)> {
    let at = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/landed-txs/txs.json");
    let Some(Value::Arr(rows)) = galeed::json::read_open(&std::fs::read(at).expect("the recorded transactions")) else { panic!("a list") };
    rows.iter()
        .map(|r| {
            let chain = r.get("chain").and_then(Value::as_str).expect("chain").to_string();
            (chain, galeed_chain::wire::from_core(r.get("tx").expect("tx")))
        })
        .collect()
}

fn hash_of(tx: &galeed_chain::wire::W) -> Vec<u8> {
    galeed::hexform::decode(tx.member("hash").and_then(|h| h.as_str()).expect("hash")).expect("hex")
}

#[test]
fn every_kind_of_landed_transaction_is_rebuilt_from_its_block_down_to_its_hash() {
    let mut kinds: Vec<(String, String)> = Vec::new();
    for (chain, tx) in landed() {
        let ty = tx.member("type").and_then(|v| v.as_str()).expect("type").to_string();
        let raw = raw_of(&tx).unwrap_or_else(|| panic!("{chain} {ty}: rebuilt"));
        assert_eq!(galeed::cryptox::keccak256(&raw).to_vec(), hash_of(&tx), "{chain} {ty}: victim: a judge whose nodes do not give a transaction's original bytes and whose evidence kit is not kept");
        kinds.push((chain, ty));
    }
    for want in [("op", "0x7e"), ("op", "0x2"), ("sepolia", "0x3"), ("sepolia", "0x2")] {
        assert!(kinds.iter().any(|(c, t)| (c.as_str(), t.as_str()) == want), "{want:?} is among {kinds:?}");
    }
}

#[test]
fn a_transaction_with_one_field_changed_never_passes_for_the_landed_one() {
    let (_, deposit) = landed().into_iter().find(|(c, t)| c == "op" && t.member("type").and_then(|v| v.as_str()) == Some("0x7e")).expect("the deposit");
    let core = galeed_chain::wire::to_core(&deposit).expect("core");
    for (k, v) in [("gas", "0xf4241"), ("mint", "0x1"), ("to", "0x4200000000000000000000000000000000000016"), ("input", "0x00")] {
        let Value::Obj(mut m) = core.clone() else { panic!("an object") };
        m.iter_mut().filter(|(n, _)| n == k).for_each(|(_, x)| *x = Value::Str(v.into()));
        let raw = raw_of(&galeed_chain::wire::from_core(&Value::Obj(m))).expect("bytes of some transaction");
        assert_ne!(galeed::cryptox::keccak256(&raw).to_vec(), hash_of(&deposit), "{k}: the hash tells");
    }
    let Value::Obj(m) = core else { panic!("an object") };
    let without: Vec<(String, Value)> = m.into_iter().filter(|(k, _)| k != "sourceHash").collect();
    assert!(raw_of(&galeed_chain::wire::from_core(&Value::Obj(without))).is_none(), "no source hash: nothing to rebuild from");
}
