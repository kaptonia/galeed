use crate::rlp;
use crate::rpc::{Endpoint, Trouble};
use galeed::cryptox;
use galeed::hexform;
use galeed::json::Value;

pub const DESIGNATOR_PREFIX: [u8; 3] = [0xef, 0x01, 0x00];

pub const AUTHORIZATION_MAGIC: u8 = 0x05;

pub const SET_CODE_TYPE: u8 = 0x04;

pub const CLEAR_GAS: u64 = 50_000;

pub fn code_params(of: &[u8; 20]) -> Value {
    Value::Arr(vec![Value::Str(hexform::encode(of)), Value::Str("latest".to_string())])
}

pub const CODE_METHOD: &str = "eth_getCode";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyCode {
    None,
    Delegated([u8; 20]),
    Other,
}

pub fn key_code(code: &[u8]) -> KeyCode {
    if code.is_empty() {
        return KeyCode::None;
    }
    match code.strip_prefix(&DESIGNATOR_PREFIX[..]) {
        Some(to) if to.len() == 20 => {
            let mut a = [0u8; 20];
            a.copy_from_slice(to);
            KeyCode::Delegated(a)
        }
        _ => KeyCode::Other,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    Delegated { to: [u8; 20] },
    HasCode,
    Unread { said: Vec<String> },
}

impl Refusal {
    pub fn name(&self) -> &'static str {
        match self {
            Refusal::Delegated { .. } => "key-delegated",
            Refusal::HasCode => "key-has-code",
            Refusal::Unread { .. } => "key-code-unread",
        }
    }

    pub fn evidence(&self) -> String {
        match self {
            Refusal::Delegated { to } => format!("delegated to {}", hexform::encode(to)),
            Refusal::HasCode => "the account carries code".to_string(),
            Refusal::Unread { said } => said.join("; "),
        }
    }
}

pub fn may_send(answers: &[(String, Result<Value, Trouble>)]) -> Result<(), Refusal> {
    let mut said: Vec<String> = Vec::new();
    let mut codeless = false;
    let mut found: Option<Refusal> = None;
    for (node, a) in answers {
        match a {
            Ok(Value::Str(s)) => match s.strip_prefix("0x").and_then(|d| hexform::decode_digits(d.as_bytes())) {
                Some(bytes) => match key_code(&bytes) {
                    KeyCode::None => codeless = true,
                    KeyCode::Delegated(to) => {
                        if !matches!(found, Some(Refusal::Delegated { .. })) {
                            found = Some(Refusal::Delegated { to });
                        }
                    }
                    KeyCode::Other => {
                        if !matches!(found, Some(Refusal::Delegated { .. })) {
                            found = Some(Refusal::HasCode);
                        }
                    }
                },
                None => said.push(format!("{node}: code unreadable")),
            },
            Ok(other) => said.push(format!("{node}: code unreadable ({})", galeed::json::canonical_text(other))),
            Err(t) => said.push(format!("{node}: {t:?}")),
        }
    }
    if let Some(r) = found {
        return Err(r);
    }
    if codeless && said.iter().all(|w| !w.contains("code unreadable")) {
        return Ok(());
    }
    Err(Refusal::Unread { said })
}


pub fn ask(ep: &mut dyn Endpoint, of: &[u8; 20]) -> (String, Result<Value, Trouble>) {
    crate::seam();
    let name = ep.name();
    (name, ep.call(CODE_METHOD, &crate::form::core(&code_params(of))).map(|w| crate::wire::value_of(&w).unwrap_or(Value::Null)))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Clear {
    pub chain_id: u64,
    pub nonce: u64,
    pub max_priority_fee: u64,
    pub max_fee: u64,
    pub gas: u64,
}

impl Clear {
    fn auth_nonce(&self) -> Option<u64> {
        self.nonce.checked_add(1)
    }


    fn authorization_payload(&self) -> Option<Vec<u8>> {
        let mut p = vec![AUTHORIZATION_MAGIC];
        p.extend_from_slice(&rlp::list(&[rlp::quantity(self.chain_id), rlp::bytes(&[0u8; 20]), rlp::quantity(self.auth_nonce()?)]));
        Some(p)
    }

    fn authorized(&self, key: &cryptox::Privkey) -> Option<([u8; 32], [u8; 32], u8)> {
        let cryptox::Sig { r, s, v } = key.sign(&cryptox::keccak256(&self.authorization_payload()?));
        Some((r, s, v.checked_sub(27)?))
    }

    pub fn estimate_call(&self, key: &cryptox::Privkey) -> Option<Value> {
        let (r, s, y) = self.authorized(key)?;
        let text = |x: String| Value::Str(x);
        let word = |w: &[u8; 32]| {
            let digits = w.iter().map(|b| format!("{b:02x}")).collect::<String>();
            text(format!("0x{:0>1$}", digits.trim_start_matches('0'), 1))
        };
        let me = text(hexform::encode(&key.address()));
        let authorization = Value::Obj(vec![
            ("address".to_string(), text(hexform::encode(&[0u8; 20]))),
            ("chainId".to_string(), text(format!("0x{:x}", self.chain_id))),
            ("nonce".to_string(), text(format!("0x{:x}", self.auth_nonce()?))),
            ("r".to_string(), word(&r)),
            ("s".to_string(), word(&s)),
            ("yParity".to_string(), text(format!("0x{y:x}"))),
        ]);
        Some(Value::Obj(vec![
            ("authorizationList".to_string(), Value::Arr(vec![authorization])),
            ("data".to_string(), text("0x".to_string())),
            ("from".to_string(), me.clone()),
            ("to".to_string(), me),
        ]))
    }

    fn fields(&self, key: &cryptox::Privkey) -> Option<Vec<Vec<u8>>> {
        let me = key.address();
        let (r, s, y) = self.authorized(key)?;
        let authorization = rlp::list(&[
            rlp::quantity(self.chain_id),
            rlp::bytes(&[0u8; 20]),
            rlp::quantity(self.auth_nonce()?),
            rlp::scalar(&[y]),
            rlp::scalar(&r),
            rlp::scalar(&s),
        ]);
        Some(vec![
            rlp::quantity(self.chain_id),
            rlp::quantity(self.nonce),
            rlp::quantity(self.max_priority_fee),
            rlp::quantity(self.max_fee),
            rlp::quantity(self.gas),
            rlp::bytes(&me),
            rlp::quantity(0),
            rlp::bytes(&[]),
            rlp::list(&[]),
            rlp::list(&[authorization]),
        ])
    }

    pub fn sign(&self, key: &[u8; 32]) -> Option<(Vec<u8>, [u8; 32])> {
        let k = cryptox::Privkey::from_bytes(key)?;
        let fields = self.fields(&k)?;
        let mut pre = vec![SET_CODE_TYPE];
        pre.extend_from_slice(&rlp::list(&fields));
        let cryptox::Sig { r, s, v } = k.sign(&cryptox::keccak256(&pre));
        let y = v.checked_sub(27)?;
        let mut all = fields;
        all.push(rlp::scalar(&[y]));
        all.push(rlp::scalar(&r));
        all.push(rlp::scalar(&s));
        let mut raw = vec![SET_CODE_TYPE];
        raw.extend_from_slice(&rlp::list(&all));
        let hash = cryptox::keccak256(&raw);
        Some((raw, hash))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(code: &str) -> (String, Result<Value, Trouble>) {
        ("n".to_string(), Ok(Value::Str(code.to_string())))
    }

    #[test]
    fn a_key_with_code_or_unread_code_does_not_send() {
        let to = "11".repeat(20);
        assert_eq!(may_send(&[said("0x")]), Ok(()));
        assert_eq!(may_send(&[said("0x"), ("m".into(), Err(Trouble::NotServed("x".into())))]), Ok(()), "不答的节点略过");
        assert_eq!(may_send(&[said("0x"), said(&format!("0xef0100{to}"))]), Err(Refusal::Delegated { to: [0x11; 20] }), "一个节点见委托指派符即拒");
        assert_eq!(may_send(&[said("0x6080")]), Err(Refusal::HasCode));
        assert_eq!(may_send(&[said("0x6080"), said(&format!("0xef0100{to}"))]), Err(Refusal::Delegated { to: [0x11; 20] }), "指派符说得出去处,先说它");
        assert!(matches!(may_send(&[]), Err(Refusal::Unread { .. })), "一个也没答:不放");
        assert!(matches!(may_send(&[("m".into(), Err(Trouble::NotServed("x".into())))]), Err(Refusal::Unread { .. })));
        assert!(matches!(may_send(&[said("0x"), said("0xzz")]), Err(Refusal::Unread { .. })), "读不成的答不当没码");
        assert!(matches!(may_send(&[said("0x"), ("m".into(), Ok(Value::Null))]), Err(Refusal::Unread { .. })));
        assert_eq!(key_code(&[0xef, 0x01, 0x00]), KeyCode::Other);
        assert_eq!(key_code(&[]), KeyCode::None);
    }

    #[test]
    fn the_clearing_transaction_authorizes_the_zero_address_from_the_key_itself() {
        let mut kb = [0u8; 32];
        kb[31] = 7;
        let key = cryptox::Privkey::from_bytes(&kb).unwrap();
        let c = Clear { chain_id: 31337, nonce: 4, max_priority_fee: 1, max_fee: 2_000_000_000, gas: 69_000 };
        let (raw, hash) = c.sign(&kb).unwrap();
        assert_eq!(raw[0], SET_CODE_TYPE);
        assert_eq!(cryptox::keccak256(&raw), hash);
        let body = rlp::decode_all(&raw[1..]).unwrap();
        let f = body.list().unwrap();
        assert_eq!(f.len(), 13);
        assert_eq!(f[0].u64(), Some(31337));
        assert_eq!(f[1].u64(), Some(4));
        assert_eq!(f[4].u64(), Some(69_000), "the limit it was priced at; victim: one on a chain that counts gas anew, whose clearing runs out at a fixed figure and is charged all the same");
        assert_eq!(f[5].bytes(), Some(&key.address()[..]), "打给自己");
        assert_eq!(f[6].bytes(), Some(&[][..]), "不带值");
        assert_eq!(f[7].bytes(), Some(&[][..]), "不带数据");
        let auths = f[9].list().unwrap();
        assert_eq!(auths.len(), 1, "恰一枚授权");
        let a = auths[0].list().unwrap();
        assert_eq!(a[0].u64(), Some(31337), "本链");
        assert_eq!(a[1].bytes(), Some(&[0u8; 20][..]), "指向零地址");
        assert_eq!(a[2].u64(), Some(5), "交易序号加一");
        let mut pre = vec![AUTHORIZATION_MAGIC];
        pre.extend_from_slice(&rlp::list(&[rlp::quantity(31337), rlp::bytes(&[0u8; 20]), rlp::quantity(5)]));
        let word = |b: &[u8]| {
            let mut w = [0u8; 32];
            w[32 - b.len()..].copy_from_slice(b);
            w
        };
        let (y, r, s) = (a[3].u64().unwrap(), word(a[4].bytes().unwrap()), word(a[5].bytes().unwrap()));
        assert_eq!(cryptox::recover_address(&cryptox::keccak256(&pre), &r, &s, y as u8), Some(key.address()));
    }
}
