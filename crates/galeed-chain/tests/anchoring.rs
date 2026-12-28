use galeed_chain::json::Value;
use galeed_chain::rpc::{Endpoint, Replay, Trouble};
use galeed_chain::wire::{self, W};
use galeed_chain::{rlp, scan, send};

fn w(json: &str) -> W {
    wire::parse(json.as_bytes()).expect("样本不是 JSON")
}

#[test]
fn rlp_writes_and_reads_back_the_same_value() {
    let cases: Vec<Vec<u8>> = vec![vec![], vec![0x7f], vec![0x80], vec![0u8; 55], vec![1u8; 1024]];
    for c in cases {
        let enc = rlp::bytes(&c);
        assert_eq!(rlp::decode_all(&enc).unwrap().bytes().unwrap(), &c[..]);
    }
    let list = rlp::list(&[rlp::quantity(0), rlp::quantity(1), rlp::bytes(b"galeed")]);
    let items = rlp::decode_all(&list).unwrap().list().unwrap().to_vec();
    assert_eq!(items.len(), 3);
    assert_eq!(items[0].u64(), Some(0));
    assert_eq!(items[1].u64(), Some(1));
    assert_eq!(items[2].bytes(), Some(&b"galeed"[..]));
}

#[test]
fn a_quantity_carries_no_leading_zero_and_zero_is_the_empty_string() {
    assert_eq!(rlp::quantity(0), rlp::bytes(&[]));
    assert_eq!(rlp::quantity(1), vec![0x01]);
    assert_eq!(rlp::scalar(&[0, 0, 5]), vec![0x05]);
}

#[test]
fn a_non_canonical_single_byte_encoding_is_refused() {
    assert!(rlp::decode_all(&[0x81, 0x7f]).is_none());
}



#[test]
fn an_endpoint_must_answer_with_the_chain_the_basis_declared() {
    assert!(scan::endpoint_serves(&w("\"0x7a69\""), 31337));
    assert!(!scan::endpoint_serves(&w("\"0x2105\""), 31337));
    assert!(!scan::endpoint_serves(&w("null"), 31337));
}


#[test]
fn a_question_the_recording_does_not_hold_is_an_error_and_never_a_guess() {
    let ex = vec![w("{\"method\":\"eth_chainId\",\"params\":[],\"result\":\"0x7a69\"}")];
    let mut r = Replay::new("t", &ex).unwrap();
    assert_eq!(r.call("eth_chainId", &Value::Arr(vec![])).unwrap().as_str(), Some("0x7a69"));
    match r.call("eth_getLogs", &Value::Arr(vec![])) {
        Err(Trouble::NotServed(_)) => {}
        other => panic!("录制里没有的那一问要报没录到,got {other:?}"),
    }
}

#[test]
fn a_recording_that_answers_one_question_two_ways_is_refused() {
    let ex = vec![
        w("{\"method\":\"eth_chainId\",\"params\":[],\"result\":\"0x7a69\"}"),
        w("{\"method\":\"eth_chainId\",\"params\":[],\"result\":\"0x2105\"}"),
    ];
    assert!(matches!(Replay::new("t", &ex), Err(Trouble::Contradiction(_))));
}

#[test]
fn the_same_answer_recorded_twice_is_one_answer() {
    let ex = vec![
        w("{\"method\":\"eth_chainId\",\"params\":[],\"result\":\"0x7a69\"}"),
        w("{\"method\":\"eth_chainId\",\"params\":[],\"result\":\"0x7a69\"}"),
    ];
    assert!(Replay::new("t", &ex).is_ok(), "两处逐字节相同的答是同一个答");
}

#[test]
fn a_node_error_is_carried_as_a_refusal_and_not_as_an_answer() {
    let ex = vec![w("{\"error\":{\"code\":-32000,\"message\":\"no\"},\"method\":\"eth_getCode\",\"params\":[]}")];
    let mut r = Replay::new("t", &ex).unwrap();
    assert!(matches!(r.call("eth_getCode", &Value::Arr(vec![])), Err(Trouble::Node(_))));
}

#[test]
fn the_transport_reader_takes_what_the_law_does_not() {
    let v = wire::parse(b"{\"code\":-32000,\"ratio\":1.5}").unwrap();
    assert_eq!(v.member("code").unwrap().as_u64(), None, "负数不是 §3 的整数,也不冒充一个");
    assert!(wire::to_core(&v).is_none(), "落不进 §3 值域的值不许被折进去");
    let ok = wire::parse(b"{\"a\":1}").unwrap();
    assert!(wire::to_core(&ok).is_some());
}

#[test]
fn a_value_keeps_the_bytes_it_was_written_as() {
    let src = b"{\"basis\":{\"b\":1,\"a\":2}}";
    let v = wire::parse(src).unwrap();
    assert_eq!(v.member("basis").unwrap().raw(src), b"{\"b\":1,\"a\":2}", "原文照留:重写一遍会把形上的病治好");
}

#[test]
fn a_reading_stands_only_when_the_endpoints_agree() {
    use galeed_chain::endpoints::agree;
    let one = Value::Obj(vec![("anchors".into(), Value::Arr(vec![]))]);
    let two = Value::Obj(vec![("anchors".into(), Value::Arr(vec![Value::Null]))]);
    let r = agree(vec![("a".into(), one.clone()), ("b".into(), one.clone())]).ok().unwrap();
    assert!(!r.single_source);
    let single = agree(vec![("a".into(), one.clone())]).ok().unwrap();
    assert!(single.single_source, "单源那一栏必须随读数走");
    assert!(agree(vec![("a".into(), one), ("b".into(), two)]).is_err(), "不一致不取多数");
}




#[test]
fn a_deeply_nested_rlp_is_refused_and_never_overflows_the_stack() {
    let mut deep = rlp::list(&[]);
    for _ in 0..50_000 {
        deep = rlp::list(&[deep]);
    }
    assert!(rlp::decode_all(&deep).is_none(), "越过嵌套上限即拒,不许递归下去");
    let shallow = rlp::list(&[rlp::list(&[rlp::bytes(b"ok")])]);
    assert!(rlp::decode_all(&shallow).is_some());
}

#[test]
fn one_endpoint_on_one_chain_is_a_single_source_however_many_rounds_ran() {
    use galeed_chain::endpoints::agree_over;
    let f = Value::Obj(vec![("anchors".into(), Value::Arr(vec![]))]);
    let r = agree_over(
        vec![("1=A,2=C".into(), f.clone()), ("1=B,2=C".into(), f.clone())],
        vec![2],
    )
    .ok()
    .unwrap();
    assert!(r.single_source, "跑了两趟不等于有两个来源");
    assert_eq!(r.single_source_chains, vec![2]);
    let both = agree_over(vec![("1=A".into(), f.clone()), ("1=B".into(), f)], vec![]).ok().unwrap();
    assert!(!both.single_source);
}

#[test]
fn an_incomplete_receipt_is_an_answer_so_the_deadline_says_not_yet() {
    struct Half;
    impl Endpoint for Half {
        fn call(&mut self, method: &str, _params: &Value) -> Result<W, Trouble> {
            match method {
                "eth_getTransactionReceipt" => Ok(w("{\"transactionHash\":\"0x0000000000000000000000000000000000000000000000000000000000000001\"}")),
                _ => Err(Trouble::Transport(galeed_chain::rpc::Broke::Said("not asked here".into()))),
            }
        }
        fn name(&self) -> String {
            "half".into()
        }
        fn place(&self) -> String {
            self.name()
        }
    }
    let mut ep = Half;
    let got = send::confirm_each(&mut [&mut ep], &[1u8; 32], std::time::Duration::from_millis(50), &[]);
    assert!(matches!(got, send::Confirm::NotYet), "收据不全也是答了:{got:?}");
    let look = send::confirm_each(&mut [&mut ep], &[1u8; 32], std::time::Duration::from_millis(0), &[]);
    assert!(matches!(look, send::Confirm::NotYet), "零等候那一看照件只答还没有:{look:?}");
}


#[test]
fn every_public_verb_of_this_crate_marks_the_trace() {
    let src = |f: &str| std::fs::read_to_string(format!("{}/../../vendor/zikaron-crates/crates/zikaron-anchor/src/{f}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    for (file, sig) in [
        ("endpoints.rs", "pub fn agree_over("),
    ] {
        let text = src(file);
        let at = text.find(sig).unwrap_or_else(|| panic!("{file} 里没有 {sig}"));
        let body = &text[at..];
        let head: String = body.chars().take(600).collect();
        assert!(head.contains("crate::seam()"), "{file} 的 {sig} 体首没有吐记号");
    }
}
