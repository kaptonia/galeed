use crate::abi;
use crate::split::SplitCall;
use galeed::cryptox::Privkey;
use galeed::hexform;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Call {
    Anchor { registry: [u8; 20], entries: Vec<Vec<u8>> },
    Publish { registry: [u8; 20], document: Vec<u8> },
    SetStatus { active: bool, registry: [u8; 20] },
    Declare { book: [u8; 20], to: [u8; 20] },
    Accede { book: [u8; 20], holder: [u8; 20] },
    Venue { venue: [u8; 20], data: Vec<u8> },
    Router { table: Vec<u8> },
    Split(SplitCall),
    ClearDelegation,
    WithValue { to: [u8; 20], value: u128, data: Vec<u8> },
}

pub const KIND_ANCHOR: &str = "anchor";
pub const KIND_PUBLISH: &str = "publish";
pub const KIND_SET_STATUS: &str = "set-status";
pub const KIND_DECLARE: &str = "declare";
pub const KIND_ACCEDE: &str = "accede";
pub const KIND_VENUE: &str = "venue";
pub const KIND_ROUTER: &str = "router";
pub const KIND_SPLIT: &str = "split";
pub const KIND_CLEAR_DELEGATION: &str = "clear-delegation";
pub const KIND_WITH_VALUE: &str = "with-value";

impl Call {
    pub fn kind(&self) -> &'static str {
        match self {
            Call::Anchor { .. } => KIND_ANCHOR,
            Call::Publish { .. } => KIND_PUBLISH,
            Call::SetStatus { .. } => KIND_SET_STATUS,
            Call::Declare { .. } => KIND_DECLARE,
            Call::Accede { .. } => KIND_ACCEDE,
            Call::Venue { .. } => KIND_VENUE,
            Call::Router { .. } => KIND_ROUTER,
            Call::Split(_) => KIND_SPLIT,
            Call::ClearDelegation => KIND_CLEAR_DELEGATION,
            Call::WithValue { .. } => KIND_WITH_VALUE,
        }
    }

    pub fn value(&self) -> u128 {
        match self {
            Call::WithValue { value, .. } => *value,
            _ => 0,
        }
    }

    pub fn to_and_data(&self, signer: &[u8; 20]) -> ([u8; 20], Vec<u8>) {
        match self {
            Call::Anchor { registry, entries } => crate::forms::to_and_data(registry, entries),
            Call::Publish { registry, document } => (*registry, abi::call_bytes(abi::PUBLISH, document)),
            Call::SetStatus { active, registry } => (*registry, abi::call_bool(abi::SET_STATUS, *active)),
            Call::Declare { book, to } => (*book, abi::call_address(abi::BOOK_DECLARE, to)),
            Call::Accede { book, holder } => (*book, abi::call_address(abi::BOOK_ACCEDE, holder)),
            Call::Venue { venue, data } => (*venue, data.clone()),
            Call::Router { table } => (public_deployer(), crate::router::deploy_data(&crate::router::init_code().unwrap_or_default(), signer, table)),
            Call::Split(c) => c.to_and_data(),
            Call::ClearDelegation => (*signer, Vec::new()),
            Call::WithValue { to, data, .. } => (*to, data.clone()),
        }
    }
}

mod key {
    pub const KIND: &str = "kind";
    pub const REGISTRY: &str = "registry";
    pub const ENTRIES: &str = "entries";
    pub const DOCUMENT: &str = "document";
    pub const ACTIVE: &str = "active";
    pub const VENUE: &str = "venue";
    pub const DATA: &str = "data";
    pub const BOOK: &str = "book";
    pub const TO: &str = "to";
    pub const HOLDER: &str = "holder";
    pub const TABLE: &str = "table";
    pub const VALUE: &str = "value";
}

impl Call {
    pub fn face(&self) -> galeed::json::Value {
        use galeed::json::Value;
        let s = |k: &str, v: String| (k.to_string(), Value::Str(v));
        let mut m = vec![s(key::KIND, self.kind().to_string())];
        match self {
            Call::Anchor { registry, entries } => {
                m.push(s(key::REGISTRY, hexform::encode(registry)));
                m.push((key::ENTRIES.to_string(), Value::Arr(entries.iter().map(|e| Value::Str(hexform::encode(e))).collect())));
            }
            Call::Publish { registry, document } => {
                m.push(s(key::REGISTRY, hexform::encode(registry)));
                m.push(s(key::DOCUMENT, hexform::encode(document)));
            }
            Call::SetStatus { active, registry } => {
                m.push((key::ACTIVE.to_string(), Value::Bool(*active)));
                m.push(s(key::REGISTRY, hexform::encode(registry)));
            }
            Call::Declare { book, to } => {
                m.push(s(key::BOOK, hexform::encode(book)));
                m.push(s(key::TO, hexform::encode(to)));
            }
            Call::Accede { book, holder } => {
                m.push(s(key::BOOK, hexform::encode(book)));
                m.push(s(key::HOLDER, hexform::encode(holder)));
            }
            Call::Venue { venue, data } => {
                m.push(s(key::VENUE, hexform::encode(venue)));
                m.push(s(key::DATA, hexform::encode(data)));
            }
            Call::Router { table } => m.push(s(key::TABLE, hexform::encode(table))),
            Call::Split(c) => m.extend(c.members()),
            Call::ClearDelegation => {}
            Call::WithValue { to, value, data } => {
                m.push(s(key::TO, hexform::encode(to)));
                m.push(s(key::VALUE, value.to_string()));
                m.push(s(key::DATA, hexform::encode(data)));
            }
        }
        m.sort_by(|a, b| a.0.cmp(&b.0));
        Value::Obj(m)
    }

    pub fn goes_to(&self, at: &[u8; 20]) -> bool {
        matches!(self, Call::WithValue { to, data, .. } if to == at && data.is_empty())
    }

    pub fn of_face(v: &galeed::json::Value) -> Option<Call> {
        use galeed::json::Value;
        let text = |k: &str| v.get(k).and_then(Value::as_str);
        let hex = |t: &str| hexform::decode_digits(t.strip_prefix("0x")?.as_bytes());
        let bytes = |k: &str| text(k).and_then(hex);
        let addr = |k: &str| -> Option<[u8; 20]> { bytes(k)?.try_into().ok() };
        let members = |want: &[&str]| v.as_obj().is_some_and(|m| m.len() == want.len() && m.iter().all(|(k, _)| want.contains(&k.as_str())));
        match text(key::KIND)? {
            KIND_ANCHOR if members(&[key::KIND, key::REGISTRY, key::ENTRIES]) => {
                let Some(Value::Arr(es)) = v.get(key::ENTRIES) else { return None };
                let entries = es.iter().map(|e| hex(e.as_str()?)).collect::<Option<Vec<_>>>()?;
                (!entries.is_empty()).then_some(Call::Anchor { registry: addr(key::REGISTRY)?, entries })
            }
            KIND_PUBLISH if members(&[key::KIND, key::REGISTRY, key::DOCUMENT]) => Some(Call::Publish { registry: addr(key::REGISTRY)?, document: bytes(key::DOCUMENT)? }),
            KIND_SET_STATUS if members(&[key::KIND, key::ACTIVE, key::REGISTRY]) => match v.get(key::ACTIVE) {
                Some(Value::Bool(active)) => Some(Call::SetStatus { active: *active, registry: addr(key::REGISTRY)? }),
                _ => None,
            },
            KIND_DECLARE if members(&[key::KIND, key::BOOK, key::TO]) => Some(Call::Declare { book: addr(key::BOOK)?, to: addr(key::TO)? }),
            KIND_ACCEDE if members(&[key::KIND, key::BOOK, key::HOLDER]) => Some(Call::Accede { book: addr(key::BOOK)?, holder: addr(key::HOLDER)? }),
            KIND_VENUE if members(&[key::KIND, key::VENUE, key::DATA]) => Some(Call::Venue { venue: addr(key::VENUE)?, data: bytes(key::DATA)? }),
            KIND_ROUTER if members(&[key::KIND, key::TABLE]) => Some(Call::Router { table: bytes(key::TABLE)? }),
            KIND_SPLIT => SplitCall::of_members(v).map(Call::Split).filter(|c| c.face().as_obj().map(<[_]>::len) == v.as_obj().map(<[_]>::len)),
            KIND_CLEAR_DELEGATION if members(&[key::KIND]) => Some(Call::ClearDelegation),
            KIND_WITH_VALUE if members(&[key::KIND, key::TO, key::VALUE, key::DATA]) => Some(Call::WithValue { to: addr(key::TO)?, value: text(key::VALUE)?.parse().ok()?, data: bytes(key::DATA)? }),
            _ => None,
        }
    }
}

pub fn public_deployer() -> [u8; 20] {
    hexform::decode_form(crate::chelek::DEPLOYER).try_into().unwrap_or([0u8; 20])
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    pub chain_id: u64,
    pub nonce: u64,
    pub gas_limit: u64,
    pub max_fee: u64,
    pub max_priority: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Signed {
    pub raw: Vec<u8>,
    pub tx_hash: [u8; 32],
    pub sender: [u8; 20],
    pub kind: &'static str,
}

impl Signed {
    pub fn raw_hex(&self) -> String {
        hexform::encode(&self.raw)
    }
}

fn unsigned(plan: &Plan, call: &Call, sender: &[u8; 20]) -> galeed_chain::send::Unsigned {
    let (to, data) = call.to_and_data(sender);
    galeed_chain::send::Unsigned { chain_id: plan.chain_id, nonce: plan.nonce, max_priority_fee: plan.max_priority, max_fee: plan.max_fee, gas: plan.gas_limit, to, value: call.value(), data }
}


pub fn sign_and_encode(key: &Privkey, plan: &Plan, call: &Call) -> Option<Signed> {
    let sender = key.address();
    let (raw, tx_hash) = match call {
        Call::ClearDelegation => galeed_chain::delegation::Clear { chain_id: plan.chain_id, nonce: plan.nonce, max_priority_fee: plan.max_priority, max_fee: plan.max_fee, gas: plan.gas_limit }.sign(key.bytes())?,
        _ => unsigned(plan, call, &sender).sign(key.bytes())?,
    };
    Some(Signed { tx_hash, raw, sender, kind: call.kind() })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn calls() -> Vec<Call> {
        let reg = [0x5f; 20];
        vec![
            Call::Anchor { registry: reg, entries: vec![b"one".to_vec(), Vec::new()] },
            Call::Publish { registry: reg, document: br#"{"kind":"galeed.roster/1"}"#.to_vec() },
            Call::SetStatus { active: false, registry: reg },
            Call::Declare { book: [7; 20], to: [8; 20] },
            Call::Accede { book: [7; 20], holder: [9; 20] },
            Call::Venue { venue: [6; 20], data: vec![0xde, 0xad] },
            Call::Split(SplitCall::Open(crate::split::Terms::new(vec![([1; 20], 100)], [2; 20]).unwrap())),
            Call::Split(SplitCall::Release { terms: crate::split::Terms::new(vec![([1; 20], 100)], [2; 20]).unwrap(), token: [3; 20] }),
            Call::ClearDelegation,
            Call::WithValue { to: [5; 20], value: 7_000_000_000_000_000, data: vec![0x09, 0xfc] },
        ]
    }

    #[test]
    fn a_call_record_reads_back_as_the_same_call_and_nothing_else() {
        for c in &calls() {
            assert_eq!(Call::of_face(&c.face()).as_ref(), Some(c), "{}", c.kind());
        }
        let read = |t: &str| galeed::json::read_open(t.as_bytes()).unwrap();
        assert_eq!(Call::of_face(&read(r#"{"kind":"transfer","to":"0x00"}"#)), None, "表外一类读不回");
        let older = format!(r#"{{"form":"registry","hashes":["0x{}"],"kind":"anchor","registry":"0x{}"}}"#, "11".repeat(32), "5f".repeat(20));
        assert_eq!(Call::of_face(&read(&older)), None, "旧形(只有哈希)读不成");
        let empty = format!(r#"{{"entries":[],"kind":"anchor","registry":"0x{}"}}"#, "5f".repeat(20));
        assert_eq!(Call::of_face(&read(&empty)), None, "一条也不带的锚不是锚");
        assert_eq!(Call::of_face(&read(r#"{"kind":"clear-delegation","to":"0x00"}"#)), None, "多一员即不是那一类");
        let shares = |bps: &str| format!(r#"{{"does":"open","kind":"split","rest":"0x{0}","shares":[{{"bps":{bps},"payee":"0x{0}"}}]}}"#, "11".repeat(20));
        assert!(Call::of_face(&read(&shares("100"))).is_some());
        for bad in [shares("0"), shares("10001"), shares("65637"), shares("100").replace("\"open\"", "\"init\""), shares("100").replace("\"does\"", "\"to\":\"0x00\",\"does\""), shares("100").replace("\"open\"", "\"release\"")] {
            assert_eq!(Call::of_face(&read(&bad)), None, "{bad}: only the two calls, on terms in their form");
        }
        let hexed = format!(r#"{{"data":"0x","kind":"with-value","to":"0x{}","value":"0x10"}}"#, "05".repeat(20));
        assert_eq!(Call::of_face(&read(&hexed)), None, "金额只认十进制");
    }

    fn key() -> Privkey {
        let mut kb = [0u8; 32];
        kb[31] = 1;
        Privkey::from_bytes(&kb).unwrap()
    }
    fn plan() -> Plan {
        Plan { chain_id: 31337, nonce: 0, gas_limit: 100_000, max_fee: 2_000_000_000, max_priority: 1 }
    }

    #[test]
    fn every_class_has_a_name_and_a_destination_and_only_the_valued_class_carries_value() {
        let k = key();
        let signer = k.address();
        let mut kinds: Vec<&str> = calls().iter().map(Call::kind).collect();
        kinds.sort_unstable();
        kinds.dedup();
        assert_eq!(kinds.len(), 9, "九类各有各的名");
        for c in &calls() {
            let signed = sign_and_encode(&k, &plan(), c).expect("signed");
            assert_eq!(signed.sender, signer);
            let body = galeed::rlp::decode(&signed.raw[1..]).unwrap();
            let items = body.list().unwrap();
            let value = items[6].bytes().unwrap();
            match c {
                Call::WithValue { value: v, .. } => assert_eq!(value, &v.to_be_bytes()[v.leading_zeros() as usize / 8..], "带金额一类:value 即它带的金额"),
                _ => assert_eq!(value, b"", "除带金额一类外只出 gas:value 恒零"),
            }
            assert_eq!(items[0].uint().unwrap(), 31337);
        }
    }

    #[test]
    fn each_kind_goes_where_it_says_with_what_it_carries() {
        let k = key();
        let reg = [0x5f; 20];
        let anchor = sign_and_encode(&k, &plan(), &Call::Anchor { registry: reg, entries: vec![b"entry".to_vec()] }).unwrap();
        let items = galeed::rlp::decode(&anchor.raw[1..]).unwrap();
        let items = items.list().unwrap();
        assert_eq!(items[5].bytes().unwrap(), reg);
        assert_eq!(&items[7].bytes().unwrap()[..4], abi::selector(abi::ANCHOR_CARRIED));
        let publish = Call::Publish { registry: reg, document: b"doc".to_vec() }.to_and_data(&k.address());
        assert_eq!((publish.0, &publish.1[..4]), (reg, abi::selector(abi::PUBLISH).as_slice()));
        let clear = sign_and_encode(&k, &plan(), &Call::ClearDelegation).unwrap();
        assert_eq!(clear.raw[0], 0x04, "类型 4");
        let items = galeed::rlp::decode(&clear.raw[1..]).unwrap();
        let items = items.list().unwrap();
        assert_eq!(items[4].uint().unwrap(), plan().gas_limit, "the plan's own limit, as for every other kind");
        assert_eq!(items[5].bytes().unwrap(), k.address(), "打给自己");
        assert_eq!(items[7].bytes().unwrap(), b"", "不带数据");
    }

    #[test]
    fn a_transaction_is_signed_by_the_familys_door() {
        let k = key();
        let call = Call::SetStatus { active: true, registry: [0x5f; 20] };
        let signed = sign_and_encode(&k, &plan(), &call).expect("signed");
        let (to, data) = call.to_and_data(&k.address());
        let family = galeed_chain::send::Unsigned { chain_id: 31337, nonce: 0, max_priority_fee: 1, max_fee: 2_000_000_000, gas: 100_000, to, value: 0, data }.sign(k.bytes()).expect("the family signs");
        assert_eq!((signed.raw, signed.tx_hash), family);
    }
}
