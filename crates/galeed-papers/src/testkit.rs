use galeed::cryptox::{self, Privkey};
use galeed::hexform;
use galeed::json::{self, Value};

pub fn key(n: u8) -> Privkey {
    let mut k = [0u8; 32];
    k[31] = n;
    Privkey::from_bytes(&k).unwrap()
}

pub fn addr(k: &Privkey) -> String {
    hexform::encode(&k.address())
}

pub fn entry(k: &Privkey, seq: u64, prev: Option<&str>, entry_type: &str, body: &str) -> Vec<u8> {
    let mut six = vec![
        ("body".to_string(), json::read(body.as_bytes()).unwrap()),
        ("entryType".to_string(), Value::Str(entry_type.into())),
        ("judge".to_string(), Value::Str(addr(k))),
        ("prev".to_string(), prev.map_or(Value::Null, |p| Value::Str(p.into()))),
        ("seq".to_string(), Value::Int(seq)),
        ("spec".to_string(), Value::Str(galeed::LAW.into())),
    ];
    let signed = galeed::sign::sign_as(k, &json::canonical(&Value::Obj(six.clone())).unwrap(), galeed::literals::SEAT_JUDGE, galeed::LAW).unwrap();
    six.push(("sig".to_string(), Value::Str(hexform::encode(&signed.sig))));
    json::canonical(&Value::Obj(six)).unwrap()
}

pub fn id(b: &[u8]) -> String {
    hexform::encode(&cryptox::sha256(b))
}

pub fn record(n: u64, sender: &str, verdict: &str, hash: &str, carried: Option<&[u8]>) -> String {
    let entry = carried.map(|b| format!(r#","entry":"{}""#, hexform::encode(b))).unwrap_or_default();
    format!(r#"{{"chainId":1,"blockNumber":{n},"blockTimestamp":{n},"tx":"0x{n:064x}","sender":"{sender}","hash":"{hash}","verdict":"{verdict}"{entry}}}"#)
}

pub fn input(root: &str, records: &[String], senders: &[String]) -> Value {
    let mut s: Vec<String> = senders.to_vec();
    s.sort();
    s.dedup();
    let senders = s.iter().map(|a| format!("\"{a}\"")).collect::<Vec<_>>().join(",");
    let text = format!(
        r#"{{"root":"{root}","anchors":[{}],"basis":{{"chains":[{{"chainId":1,"fromBlock":0,"toBlock":100,"registries":["0x00000000000000000000000000000000000000ee"],"senders":[{senders}]}}]}}}}"#,
        records.join(",")
    );
    json::read_open(text.as_bytes()).unwrap()
}
