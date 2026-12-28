use galeed::json::Value;

pub const R_NOT_A_FILE: &str = "complaint-file-unread";
pub const R_NOT_CANONICAL: &str = "complaint-file-not-canonical";
pub const R_SIG: &str = "complaint-file-signature";
pub const R_NO_SEAT: &str = "complaint-file-no-seat";
pub const R_NOT_STANDARD: &str = "complaint-file-roles-unread";
pub const R_NOT_PARTY: &str = "complaint-file-not-party";
pub const R_OTHER_GUILD: &str = "complaint-file-other-guild";
pub const R_OTHER_CHAIN: &str = "complaint-file-other-chain";
pub const R_ATTACHMENT: &str = "complaint-file-attachment";
pub const R_PASS: &str = "complaint-file-pass";

pub mod key {
    pub const V: &str = "v";
    pub const CHAIN_ID: &str = "chainId";
    pub const INSTANCE: &str = "instance";
    pub const CASE_ID: &str = "caseId";
    pub const LOGIC: &str = "logic";
    pub const JUDGE: &str = "judge";
    pub const GUILD: &str = "guild";
    pub const COMPLAINANT: &str = "complainant";
    pub const ADDRESS: &str = "address";
    pub const ROLE: &str = "role";
    pub const TEXT: &str = "text";
    pub const CREATED_AT: &str = "createdAt";
    pub const ATTACHMENTS: &str = "attachments";
    pub const KIND: &str = "kind";
    pub const NAME: &str = "name";
    pub const SHA256: &str = "sha256";
    pub const BASE64: &str = "base64";
    pub const SIG: &str = "sig";
}

pub const KIND_DISPATCH: &str = "dispatch";
pub const KIND_PASS: &str = "pass";
pub const KIND_AUDIT: &str = "audit-input";
pub const KIND_OTHER: &str = "other";
pub const KINDS: [&str; 4] = [KIND_DISPATCH, KIND_PASS, KIND_AUDIT, KIND_OTHER];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Attachment {
    pub kind: String,
    pub name: String,
    pub bytes: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Filed {
    pub chain_id: u64,
    pub instance: String,
    pub case_id: String,
    pub logic: String,
    pub judge: String,
    pub guild: String,
    pub complainant: String,
    pub role: String,
    pub text: String,
    pub created_at: u64,
    pub attachments: Vec<Attachment>,
}

impl Filed {
    pub fn attached(&self, kind: &str) -> Option<&[u8]> {
        self.attachments.iter().find(|a| a.kind == kind).map(|a| a.bytes.as_slice())
    }

    pub fn presented(&self) -> bool {
        self.attached(KIND_DISPATCH).is_some()
    }
}

fn hex20(v: &Value, k: &str) -> Result<String, String> {
    let a = v.get(k).and_then(Value::as_str).unwrap_or_default().to_ascii_lowercase();
    if galeed::hexform::is_hex20(&a) { Ok(a) } else { Err(crate::lang::with_detail(R_NOT_A_FILE, k)) }
}

pub fn read(bytes: &[u8]) -> Result<Filed, String> {
    let v = galeed::json::read_open(bytes).ok_or_else(|| R_NOT_A_FILE.to_string())?;
    let standard = v.get(key::V).and_then(Value::as_str).and_then(crate::standards::of_complaint).ok_or_else(|| crate::lang::with_detail(R_NOT_A_FILE, key::V))?;
    if galeed::json::canonical(&v).ok().as_deref() != Some(bytes) {
        return Err(R_NOT_CANONICAL.to_string());
    }
    let int = |k: &str| match v.get(k) {
        Some(Value::Int(n)) => Ok(*n),
        _ => Err(crate::lang::with_detail(R_NOT_A_FILE, k)),
    };
    let text_of = |o: &Value, k: &str| o.get(k).and_then(Value::as_str).map(str::to_string).ok_or_else(|| crate::lang::with_detail(R_NOT_A_FILE, k));
    let complainant = v.get(key::COMPLAINANT).ok_or_else(|| crate::lang::with_detail(R_NOT_A_FILE, key::COMPLAINANT))?;
    let role = text_of(complainant, key::ROLE)?;
    if !standard.takes(&role) {
        return Err(crate::lang::with_detail(R_NOT_A_FILE, key::ROLE));
    }
    let case_id = v.get(key::CASE_ID).and_then(Value::as_str).unwrap_or_default().to_ascii_lowercase();
    if !galeed::hexform::is_hex32(&case_id) {
        return Err(crate::lang::with_detail(R_NOT_A_FILE, key::CASE_ID));
    }
    let text = text_of(&v, key::TEXT)?;
    if text.trim().is_empty() {
        return Err(crate::lang::with_detail(R_NOT_A_FILE, key::TEXT));
    }
    let mut attachments = Vec::new();
    match v.get(key::ATTACHMENTS) {
        Some(Value::Arr(a)) => {
            for x in a {
                let kind = text_of(x, key::KIND)?;
                if !KINDS.contains(&kind.as_str()) {
                    return Err(crate::lang::with_detail(R_ATTACHMENT, &kind));
                }
                let name = text_of(x, key::NAME)?;
                let bytes = base64_std(&text_of(x, key::BASE64)?).ok_or_else(|| crate::lang::with_detail(R_ATTACHMENT, &name))?;
                let sha = x.get(key::SHA256).and_then(Value::as_str).unwrap_or_default().to_ascii_lowercase();
                if sha != galeed::hexform::encode(&galeed::cryptox::sha256(&bytes)) {
                    return Err(crate::lang::with_detail(R_ATTACHMENT, &name));
                }
                attachments.push(Attachment { kind, name, bytes });
            }
        }
        _ => return Err(crate::lang::with_detail(R_NOT_A_FILE, key::ATTACHMENTS)),
    }
    let address = hex20(complainant, key::ADDRESS)?;
    {
        let signer = signer(&v).ok_or_else(|| R_SIG.to_string())?;
        if signer != address {
            return Err(crate::lang::with_detail(R_SIG, &signer));
        }
    }
    let guild = text_of(&v, key::GUILD)?;
    if galeed_roster::pointer(&guild).is_none() {
        return Err(crate::lang::with_detail(R_NOT_A_FILE, key::GUILD));
    }
    Ok(Filed {
        chain_id: int(key::CHAIN_ID)?,
        instance: hex20(&v, key::INSTANCE)?,
        case_id,
        logic: hex20(&v, key::LOGIC)?,
        judge: hex20(&v, key::JUDGE)?,
        guild,
        complainant: address,
        role,
        text,
        created_at: int(key::CREATED_AT)?,
        attachments,
    })
}

pub fn base64_std(t: &str) -> Option<Vec<u8>> {
    let b = t.as_bytes();
    if b.len() % 4 != 0 {
        return None;
    }
    let val = |c: u8| -> Option<u32> {
        Some(match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        } as u32)
    };
    let mut out = Vec::with_capacity(b.len() / 4 * 3);
    for (i, q) in b.chunks(4).enumerate() {
        let last = i + 1 == b.len() / 4;
        let pads = q.iter().rev().take_while(|c| **c == b'=').count();
        if pads > 2 || (pads > 0 && !last) {
            return None;
        }
        let mut n: u32 = 0;
        for c in &q[..4 - pads] {
            n = (n << 6) | val(*c)?;
        }
        n <<= 6 * pads as u32;
        let bytes = [(n >> 16) as u8, (n >> 8) as u8, n as u8];
        if (pads == 1 && bytes[2] != 0) || (pads == 2 && (bytes[1] != 0 || bytes[2] != 0)) {
            return None;
        }
        out.extend_from_slice(&bytes[..3 - pads]);
    }
    Some(out)
}

pub fn signer(v: &Value) -> Option<String> {
    let Value::Obj(m) = v else { return None };
    let sig = galeed::hexform::decode(m.iter().find(|(k, _)| k == key::SIG)?.1.as_str()?)?;
    if sig.len() != 65 || !(27..=28).contains(&sig[64]) {
        return None;
    }
    let (r, s): ([u8; 32], [u8; 32]) = (sig[..32].try_into().ok()?, sig[32..64].try_into().ok()?);
    if !galeed::cryptox::in_range(&r) || !galeed::cryptox::in_range(&s) || !galeed::cryptox::is_low_s(&s) {
        return None;
    }
    let rest = Value::Obj(m.iter().filter(|(k, _)| k != key::SIG).cloned().collect());
    let signed = galeed::json::canonical(&rest).ok()?;
    galeed::cryptox::recover_address(&galeed::sign::digest(&signed), &r, &s, sig[64] - 27).map(|a| galeed::hexform::encode(&a))
}

#[derive(Clone, Debug)]
pub struct Checked {
    pub seat: u64,
    pub parties: Vec<String>,
}

pub const SEATS_MOST: u64 = 2_048;

const SEATS_TOGETHER: u64 = 8;

pub fn on_chain(f: &Filed, net: &galeed_cli::net::Net, eps: &galeed_chain::endpoints::Endpoints, chain: u64, guild_now: &str) -> Result<Checked, String> {
    use galeed_cli::v4::current_of;
    let said = |face: Value| crate::publish::says_of(&face);
    if f.chain_id != chain {
        return Err(crate::lang::with_detail(R_OTHER_CHAIN, f.chain_id));
    }
    let Some((pchain, paddr)) = galeed_roster::pointer(&f.guild) else { return Err(R_OTHER_GUILD.to_string()) };
    if pchain != chain || current_of(net, eps, chain, paddr).map_err(said)? != current_of(net, eps, chain, guild_now).map_err(said)? {
        return Err(crate::lang::with_detail(R_OTHER_GUILD, paddr));
    }
    let case: [u8; 32] = galeed::hexform::decode(&f.case_id).and_then(|b| b.try_into().ok()).ok_or_else(|| R_NOT_A_FILE.to_string())?;
    use galeed_venue::deployment::Recognised as R;
    let code = match galeed_venue::deployment::recognise(&net.wire, eps, chain, &f.instance, "") {
        R::Yes { code_hash, .. } | R::RedLine { got: code_hash, .. } => code_hash,
        R::NoCode { .. } => return Err(R_NOT_STANDARD.to_string()),
        R::Unavailable { who, .. } => return Err(crate::publish::said_unread(&who)),
    };
    if !crate::standards::of(&code).is_some_and(|s| s.takes(&f.role)) {
        return Err(R_NOT_STANDARD.to_string());
    }
    let mut found = None;
    for k in 0..SEATS_MOST {
        if k % SEATS_TOGETHER == 0 {
            let next: Vec<(String, [u8; 32], u64)> = (k..(k + SEATS_TOGETHER).min(SEATS_MOST)).map(|j| (f.instance.clone(), case, j)).collect();
            galeed_venue::read::faces_together(&net.wire, eps, chain, &next);
        }
        match galeed_venue::read::seat_of(&net.wire, eps, chain, &f.instance, &case, k) {
            Ok(s) if s.value.judge.eq_ignore_ascii_case(&f.judge) => {
                found = Some((k, s.value));
                break;
            }
            Ok(_) => continue,
            Err(galeed_venue::read::ReadError::Refused { .. }) => break,
            Err(e) => return Err(said(e.face())),
        }
    }
    let Some((seat, view)) = found else { return Err(crate::lang::with_detail(R_NO_SEAT, &f.judge)) };
    let Some(party) = crate::standards::sides(&code, &view.parties).and_then(|sides| sides.into_iter().find(|(r, _)| r.word == f.role)).map(|(_, a)| a.to_string()) else { return Err(R_NOT_STANDARD.to_string()) };
    if party_now(net, eps, chain, &party).map_err(said)?.to_ascii_lowercase() != f.complainant {
        return Err(crate::lang::with_detail(R_NOT_PARTY, &f.complainant));
    }
    Ok(Checked { seat, parties: view.parties.clone() })
}


fn party_now(net: &galeed_cli::net::Net, eps: &galeed_chain::endpoints::Endpoints, chain: u64, party: &str) -> Result<String, Value> {
    galeed_cli::v4::current_of(net, eps, chain, party)
}


pub fn pass_of(bytes: &[u8]) -> Result<Vec<u8>, String> {
    if bytes.first() == Some(&b'{') {
        return Ok(bytes.to_vec());
    }
    let text = if bytes.starts_with(galeed_papers::literals::PAYLOAD_PREFIX.as_bytes()) { bytes.to_vec() } else { crate::passscan::from_file(bytes).map_err(|why| crate::lang::with_detail(R_PASS, why))? };
    galeed_papers::payload::decode(&text).map(|d| d.pass).map_err(|_| R_PASS.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    const FORM: &str = "eravon.complaint/1";
    const ROLE_BUYER: &str = "buyer";
    const ROLE_SELLER: &str = "seller";

    pub fn signed(key: &[u8; 32], edit: impl FnOnce(&mut Vec<(String, Value)>)) -> Vec<u8> {
        let me = galeed::hexform::encode(&galeed::cryptox::Privkey::from_bytes(key).unwrap().address());
        let s = |x: &str| Value::Str(x.to_string());
        let att = Value::Obj(vec![
            (key::BASE64.into(), s("5rS+6YGj5Lmm")),
            (key::KIND.into(), s(KIND_OTHER)),
            (key::NAME.into(), s("证据-一.txt")),
            (key::SHA256.into(), s(&galeed::hexform::encode(&galeed::cryptox::sha256("派遣书".as_bytes())))),
        ]);
        let mut m: Vec<(String, Value)> = vec![
            (key::ATTACHMENTS.into(), Value::Arr(vec![att])),
            (key::CASE_ID.into(), s(&format!("0x{}", "ab".repeat(32)))),
            (key::CHAIN_ID.into(), Value::Int(11155111)),
            (key::COMPLAINANT.into(), Value::Obj(vec![(key::ADDRESS.into(), s(&me)), ("nickname".into(), Value::Obj(vec![("zh".into(), s("买家甲"))])), (key::ROLE.into(), s(ROLE_BUYER))])),
            (key::CREATED_AT.into(), Value::Int(1_794_240_000)),
            (key::GUILD.into(), s("galeed:guild:11155111:0x00000000000000000000000000000000000000a1")),
            (key::INSTANCE.into(), s("0x00000000000000000000000000000000000000c1")),
            (key::JUDGE.into(), s("0x00000000000000000000000000000000000000d1")),
            (key::LOGIC.into(), s("0x00000000000000000000000000000000000000e1")),
            (key::TEXT.into(), s("判官拖延不裁\n第二行")),
            (key::V.into(), s(FORM)),
        ];
        edit(&mut m);
        let unsigned = galeed::json::canonical(&Value::Obj(m.clone())).unwrap();
        let (r, sg, v) = galeed::cryptox::sign_digest(key, &galeed::sign::digest(&unsigned)).unwrap();
        let mut sig = r.to_vec();
        sig.extend_from_slice(&sg);
        sig.push(v);
        m.push((key::SIG.into(), s(&galeed::hexform::encode(&sig))));
        galeed::json::canonical(&Value::Obj(m)).unwrap()
    }

    #[test]
    fn a_partys_complaint_file_reads_whole() {
        let key = [7u8; 32];
        let b = signed(&key, |_| {});
        let f = read(&b).expect("读得出");
        assert_eq!((f.role.as_str(), f.text.as_str(), f.chain_id), (ROLE_BUYER, "判官拖延不裁\n第二行", 11155111));
        assert_eq!(f.attachments, vec![Attachment { kind: KIND_OTHER.into(), name: "证据-一.txt".into(), bytes: "派遣书".as_bytes().to_vec() }]);
        assert!(!f.presented(), "没附派遣书即没出示");
        let v = galeed::json::read_open(&b).unwrap();
        assert_eq!(v.get(key::COMPLAINANT).and_then(|c| c.get("nickname")).and_then(|n| n.get("zh")).and_then(Value::as_str), Some("买家甲"), "格式没点名的嵌套成员原样留着");
    }

    #[test]
    fn a_service_contracts_complaint_reads_with_its_own_two_words_and_with_no_others() {
        let key = [7u8; 32];
        let of = |form: &str, role: &str| signed(&key, |m| {
            for (k, v) in m.iter_mut() {
                match (k.as_str(), v) {
                    (key::V, v) => *v = Value::Str(form.into()),
                    (key::COMPLAINANT, Value::Obj(c)) => {
                        c.retain(|(k, _)| k != key::ROLE);
                        c.push((key::ROLE.into(), Value::Str(role.into())));
                    }
                    _ => {}
                }
            }
        });
        for role in ["serving", "paying"] {
            assert_eq!(read(&of("miknah.complaint/1", role)).map(|f| f.role), Ok(role.to_string()), "victim: a guild that cannot take in what a party of a service contract says of its judge");
        }
        for (form, role) in [("miknah.complaint/1", ROLE_BUYER), (FORM, "serving"), ("miknah.complaint/1", "judge")] {
            assert_eq!(read(&of(form, role)), Err(crate::lang::with_detail(R_NOT_A_FILE, key::ROLE)), "{form} {role}");
        }
        assert_eq!(read(&of("another.complaint/1", "serving")), Err(crate::lang::with_detail(R_NOT_A_FILE, key::V)));
    }

    #[test]
    fn a_complaint_file_is_refused_by_name() {
        let key = [7u8; 32];
        let head = |r: Result<Filed, String>| r.err().unwrap_or_default().split(':').next().unwrap_or_default().to_string();
        let mut b = signed(&key, |_| {});
        let at = b.iter().position(|c| *c == b'{').unwrap() + 1;
        b.insert(at, b' ');
        assert_eq!(head(read(&b)), R_NOT_CANONICAL);
        let mut tampered = String::from_utf8(signed(&key, |_| {})).unwrap();
        tampered = tampered.replace("判官拖延不裁", "判官拖延不判");
        assert_eq!(head(read(tampered.as_bytes())), R_SIG, "改了字签名即不符");
        let other = signed(&key, |m| {
            m.retain(|(k, _)| k != key::COMPLAINANT);
            m.push((key::COMPLAINANT.into(), Value::Obj(vec![(key::ADDRESS.into(), Value::Str("0x00000000000000000000000000000000000000f1".into())), (key::ROLE.into(), Value::Str(ROLE_SELLER.into()))])));
        });
        assert_eq!(head(read(&other)), R_SIG, "别的钥签的");
        let role = signed(&key, |m| {
            for (k, v) in m.iter_mut() {
                if k == key::COMPLAINANT {
                    if let Value::Obj(c) = v {
                        c.retain(|(k, _)| k != key::ROLE);
                        c.push((key::ROLE.into(), Value::Str("judge".into())));
                    }
                }
            }
        });
        assert_eq!(head(read(&role)), R_NOT_A_FILE);
        let att = |a: Value| signed(&key, move |m| {
            m.retain(|(k, _)| k != key::ATTACHMENTS);
            m.push((key::ATTACHMENTS.into(), Value::Arr(vec![a])));
        });
        let one = |kind: &str, b64: &str, sha: String| Value::Obj(vec![(key::BASE64.into(), Value::Str(b64.into())), (key::KIND.into(), Value::Str(kind.into())), (key::NAME.into(), Value::Str("x".into())), (key::SHA256.into(), Value::Str(sha))]);
        let good = galeed::hexform::encode(&galeed::cryptox::sha256(b"ab"));
        assert_eq!(head(read(&att(one(KIND_OTHER, "YWI=", galeed::hexform::encode(&galeed::cryptox::sha256(b"zz")))))), R_ATTACHMENT, "摘要不符");
        assert_eq!(head(read(&att(one(KIND_OTHER, "YWI", good.clone())))), R_ATTACHMENT, "缺补齐");
        assert_eq!(head(read(&att(one(KIND_OTHER, "YWJ=", good.clone())))), R_ATTACHMENT, "补齐处剩位不为零");
        assert_eq!(head(read(&att(one("photo", "YWI=", good.clone())))), R_ATTACHMENT, "种类不在四种之内");
        assert!(read(&att(one(KIND_OTHER, "YWI=", good))).is_ok(), "标准写法读得出");
        let empty = signed(&key, |m| {
            m.retain(|(k, _)| k != key::TEXT);
            m.push((key::TEXT.into(), Value::Str("  ".into())));
        });
        assert_eq!(head(read(&empty)), R_NOT_A_FILE);
        assert_eq!(head(read(b"not json")), R_NOT_A_FILE);
    }

    #[test]
    fn an_attached_pass_is_read_as_the_door_reads_it() {
        assert_eq!(pass_of(b"{\"kind\":\"galeed.pass/1\"}"), Ok(b"{\"kind\":\"galeed.pass/1\"}".to_vec()));
        assert_eq!(pass_of(b"galeed-pass:x").err().map(|e| e.split(':').next().unwrap_or_default().to_string()), Some(R_PASS.to_string()));
        assert!(pass_of(b"%PDF-1.4 no code").is_err());
    }
}
