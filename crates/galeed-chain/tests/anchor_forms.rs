use galeed_chain::scan::{self, Topic};

const SENDER: &str = "3be672658efa08b9820bbebaf7c4f0e77433f878";
const HASH: &str = "0x87f21b14f9c4ce5fbda869779510b41b43468621985e82d8396c457c6b90eba9";
const TX: &str = "0x3fd8ba927aab0bd61f3d11f7c87b1628f3607d53e93f99cd3f2f17e6bd347cf6";

fn hex(b: &[u8]) -> String {
    galeed::hexform::encode(b)
}

fn two_topic() -> [u8; 32] {
    galeed::cryptox::keccak256(scan::ANCHORED_SIGNATURE.as_bytes())
}

fn log(t0: &[u8; 32], data: &str) -> galeed_chain::wire::W {
    let text = format!(r#"{{"address":"0x36ea8a857a5fe813429d4d9947000c644a88809a","blockNumber":"0x18e9a5d","data":"{data}","logIndex":"0x0","topics":["{}","0x000000000000000000000000{SENDER}","{HASH}"],"transactionHash":"{TX}"}}"#, hex(t0));
    galeed_chain::wire::parse(text.as_bytes()).expect("a log")
}

#[test]
fn a_record_anchor_of_two_topics_is_read_and_this_products_carried_anchor_never_reads_as_one() {
    let read = scan::anchored_log(&log(&two_topic(), "0x"), &two_topic()).expect("the record anchor reads");
    assert_eq!((hex(&read.claimed), hex(&read.hash), hex(&read.tx), read.block_number), (format!("0x{SENDER}"), HASH.to_string(), TX.to_string(), 0x18e9a5d));
    let carried = log(&scan::topic0(), "0x0000000000000000000000000000000000000000000000000000000000000020");
    assert!(scan::anchored_log(&carried, &two_topic()).is_none(), "this product's three-parameter anchor is not a record anchor");
    assert!(scan::anchored_log(&log(&scan::topic0(), "0x"), &two_topic()).is_none(), "its topic alone keeps it out");
    assert!(scan::anchored_log(&log(&two_topic(), "0x00"), &two_topic()).is_none(), "a record anchor carries no data");
}

#[test]
fn this_products_own_scan_asks_only_for_its_carried_anchor() {
    assert_ne!(scan::topic0(), two_topic());
    assert_eq!(scan::topic0(), galeed::cryptox::keccak256(galeed::kit::ANCHORED_CARRIED_SIGNATURE.as_bytes()));
    let f = scan::lineage_filter(&[[0x36; 20]], &[[0x3b; 20]]);
    assert!(matches!(f.topics.first(), Some(Topic::One(t)) if *t == scan::topic0()), "the lineage read names the carried anchor's topic, so a record anchor is never in its answer");
}
