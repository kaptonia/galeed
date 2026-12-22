use galeed::json::Value;
use galeed_anchor::kitcap::receipt_rlp;
use galeed_anchor::trie::{index_key, Trie};

fn read(name: &str) -> Value {
    let at = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/op-sepolia-53003923").join(name);
    galeed::json::read_open(&std::fs::read(at).expect("the recorded block")).expect("its JSON")
}

#[test]
fn a_block_of_an_op_chain_opening_with_its_deposit_rebuilds_its_receipts_root_from_the_members_the_nodes_agree_on() {
    let block = read("block.json");
    let Value::Arr(receipts) = read("receipts.json") else { panic!("the recorded receipts") };
    assert_eq!(receipts[0].get("type").and_then(Value::as_str), Some("0x7e"), "the block opens with its deposit");
    let pairs: Vec<(Vec<u8>, Vec<u8>)> = receipts
        .iter()
        .enumerate()
        .map(|(i, r)| (index_key(i as u64), receipt_rlp(&galeed_chain::judge_own::project_value(r, &galeed_chain::judge_own::RECEIPT_FACTS)).expect("each receipt encodes")))
        .collect();
    let root = galeed::hexform::encode(&Trie::build(&pairs).root_hash);
    assert_eq!(Some(root.as_str()), block.get("receiptsRoot").and_then(Value::as_str), "victim: a judge whose ruling landed on an OP chain and whose evidence kit could never be kept");
}
