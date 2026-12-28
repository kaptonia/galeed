use galeed_chain::json::Value;
use galeed_chain::judge::{self, FactTables, NoReading, Rule};
use galeed_chain::rpc::Trouble;
use galeed_chain::wire::{self, W};

fn w(text: &str) -> W {
    wire::parse(text.as_bytes()).expect("an answer")
}

fn said(a: &str, b: &str) -> Vec<(String, Result<W, Trouble>)> {
    vec![("http://a.example".into(), Ok(w(a))), ("http://b.example".into(), Ok(w(b)))]
}

#[test]
fn this_products_tables_are_what_every_answer_is_compared_by_and_none_given_later_takes_their_place() {
    let given = FactTables { block: &["gasUsed", "baseFeePerGas"], fee_history: &["oldestBlock", "reward"], receipt: &["blockNumber", "gasUsed", "status"], receipt_maybe: &["contractAddress"], ..FactTables::default() };
    assert!(!judge::compare_by(given), "this product's are given before any other's");

    let none = Value::Arr(Vec::new());
    let block = Value::Arr(vec![Value::Str("0x40".into()), Value::Bool(false)]);
    assert!(matches!(judge::rule_of("eth_getBlockByNumber", &block), Rule::Facts(f) if f.contains(&"parentHash") && f.contains(&"stateRoot")), "a block is compared by this product's own table, its whole header");
    assert!(matches!(judge::rule_of("eth_getTransactionReceipt", &none), Rule::Facts(f) if f.contains(&"logsBloom")), "and a receipt by its own");
    assert_eq!(judge::maybe_of("eth_getTransactionReceipt"), judge::RECEIPT_MAYBE);
    assert_eq!(judge::facts_of("eth_feeHistory", &none), Some(&judge::FEE_HISTORY_FACTS[..]));

    let (one, two) = ("{\"baseFeePerGas\":\"0x5\",\"gasUsed\":\"0x1\",\"number\":\"0x40\"}", "{\"baseFeePerGas\":\"0x5\",\"gasUsed\":\"0x2\",\"number\":\"0x40\"}");
    assert!(matches!(judge::judge("eth_getBlockByNumber", &block, said(one, two)), Err(NoReading::Differ(_))), "a field of the header that differs: the answers differ; victim: a host that keeps whole blocks and would hold one of two");
}
