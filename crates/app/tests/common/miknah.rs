#![allow(dead_code)]

use crate::common::*;
use galeed::json::Value;
use std::process::Command;

pub const INITCODES_SHA256: &str = "0x90bc777b83442ae4b9113e31c92933fffda7d515ca7d672a886471c55662486d";
pub const PROXY_CODE_HASH: &str = "0xda5d2dea137975e82a70010ac0f469e3ab7d075e7f9e06d6c8ed26c9e8b59281";
pub const LOGIC: &str = "0x1694dc753dadb1d9e4fbd94289cbbc807ac6e3e1";
pub const PANEL: &str = "0xc8b495e85131520d795e9779b47fc71addca22d9";
pub const VERIFIER: &str = "0x609c570887d1580e3f778f523176f781ca2f5ad8";

const PUBLIC_DEPLOYER: &str = "0x4e59b44847b379578588920ca78fbf26c0b4956c";
const PARTS: [(&str, &str, &str, &str); 5] = [
    ("MiknahPanelBook", "miknah/1/panel", PANEL, "0x91dc1b8a8092f9a24232897224f2cef9234c75b42e625d3b162092b49f5073d8"),
    ("MiknahVerifier", "miknah/1/verify", VERIFIER, "0xd9036196c38dcec73cd6ba3a12a5a4ca2f7de7ecc62784cf25db98fd1623d8b3"),
    ("MiknahTerm", "miknah/1/term", "0x1abc8f20dd9ff19fcf9ff23b5d1e8df5e94a7c99", "0x807702636c077129384b36b842565d6d52cc631785347e04df051b9f614f0067"),
    ("MiknahBench", "miknah/1/bench", "0x5d10b7791e3af0a72c615e0396ae2ec913a35a35", "0x6ecf712851dde0e8e0123dccb8d94e46905c226839b5099140c89d426776180e"),
    ("Miknah", "miknah/1", LOGIC, "0xe90549fdc7de32058bc5abb0f4eefb41c474591bf41d4b98c530e408d8bcd232"),
];
const PROXY_CREATES: &str = "3d602d80600a3d3981f3";
const PROXY_RUNS: &str = "363d3d373d3d3d363d73";
const PROXY_ENDS: &str = "5af43d82803e903d91602b57fd5bf3";
const ZERO: &str = "0x0000000000000000000000000000000000000000";

const RUNG: &str = "(uint16,uint16,uint32,uint16,uint16,uint256,uint8)";
const AMENDMENT: &str = "(bytes32,uint32,(int256,uint8,uint32,uint64)[],uint32,int256,uint256,uint32,bytes32)";

fn terms_form() -> String {
    format!("((address,address,address,address,address,address,uint256,uint32,bool,uint32,uint32,int256,uint256,uint32,uint8,uint32,uint32,(uint8,uint32,bytes32,uint8,{RUNG}[])[],(address,address,bytes32,bytes32)[],uint256,uint256,bytes32),address,address,uint8)")
}

pub const PERIOD: u64 = 30 * 86_400;
pub const FEE: u128 = 100_000_000;
pub const DEPOSIT_PERIODS: u128 = 3;
pub const BOND: u128 = 50_000_000;
pub const PREMIUM_BPS: u128 = 500;
pub const RULING_FEE: u128 = 1_000_000;

pub fn preset_here() -> app::amanah::kinds::Preset {
    let p = app::amanah::kinds::by_code(PROXY_CODE_HASH).expect("the shipped preset");
    assert!(p.on(CHAIN).is_none(), "not listed there: this one is the scene's");
    app::amanah::kinds::Preset { chains: vec![(CHAIN, PROXY_CODE_HASH.to_string(), 1)], panels: vec![(CHAIN, p.panel.clone())], ..p.clone() }
}

fn hex_of(b: &[u8]) -> String {
    galeed::hexform::encode(b)
}

fn bytes_of(h: &str) -> Vec<u8> {
    galeed::hexform::decode_digits(h.trim_start_matches("0x").as_bytes()).unwrap_or_else(|| panic!("no hex: {h}"))
}

fn word32(h: &str) -> [u8; 32] {
    bytes_of(h).try_into().expect("a word")
}

fn create2(salt: &[u8; 32], init: &[u8]) -> String {
    let deployer: [u8; 20] = bytes_of(PUBLIC_DEPLOYER).try_into().unwrap();
    hex_of(&galeed_anchor::deploy::create2(&deployer, salt, init))
}

fn stands(ep: &str, at: &str) -> bool {
    ask(ep, "eth_getCode", &format!("[\"{at}\",\"latest\"]")).as_str().is_some_and(|c| c != "0x")
}

fn through_deployer(ep: &str, salt: &[u8; 32], init: &[u8]) {
    let from = account(ep, 8);
    let data = format!("{}{}", hex_of(salt), hex_of(init).trim_start_matches("0x"));
    let tx = ask(ep, "eth_sendTransaction", &format!("[{{\"from\":\"{from}\",\"to\":\"{PUBLIC_DEPLOYER}\",\"data\":\"{data}\",\"gas\":\"0x1c9c380\"}}]"));
    let r = receipt(ep, tx.as_str().expect("sent"));
    assert_eq!(r.get("status").and_then(Value::as_str), Some("0x1"), "{r:?}");
}

pub fn lay_standard(ep: &str) {
    let at = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/miknah/initcodes.json");
    let raw = std::fs::read(&at).expect("the creation codes");
    assert_eq!(hex_of(&galeed::cryptox::sha256(&raw)), INITCODES_SHA256, "the creation codes are the ones pinned");
    let codes = galeed::json::read_open(&raw).expect("json");
    let book = galeed::literals::succession_book(CHAIN).expect("the family's book").to_ascii_lowercase();
    if !stands(ep, &book) {
        deploy_book_from(ep, 9);
    }
    for (name, salt, at, code) in PARTS {
        let init = bytes_of(codes.get(name).and_then(Value::as_str).unwrap_or_else(|| panic!("no {name}")));
        let salt = galeed::cryptox::keccak256(salt.as_bytes());
        assert_eq!(create2(&salt, &init), at, "{name}");
        if !stands(ep, at) {
            through_deployer(ep, &salt, &init);
        }
        assert_eq!(code_hash_at(ep, at), code, "{name}");
    }
}

pub fn key_of(k: u32) -> [u8; 32] {
    let mut b = [0u8; 32];
    b[28..].copy_from_slice(&k.to_be_bytes());
    b
}

pub fn addr_of(k: u32) -> String {
    hex_of(&galeed::cryptox::Privkey::from_bytes(&key_of(k)).unwrap().address())
}

pub fn key_hex(k: u32) -> String {
    hex_of(&key_of(k))
}

#[derive(Clone, Debug)]
pub enum Pick {
    Judge(String),
    Guild { at: String, members: Vec<String> },
}

#[derive(Clone, Debug)]
pub struct Deal {
    pub serving: u32,
    pub paying: u32,
    pub pick: Pick,
    pub token: String,
    pub amanah: String,
    pub auto_accept: bool,
    pub nonce: u64,
}

#[derive(Clone, Debug)]
pub struct Contract {
    pub instance: String,
    pub case_id: String,
    pub serving: u32,
    pub paying: u32,
    pub token: String,
    pub parties: [String; 5],
    pub opened_at: u64,
}

fn word_u(n: u128) -> String {
    format!("{n:064x}")
}

fn word_a(a: &str) -> String {
    format!("{:0>64}", a.trim_start_matches("0x").to_ascii_lowercase())
}

pub fn quote_words(token: &str, auto_accept: bool) -> String {
    let mut w = vec![word_a(token), word_u(PREMIUM_BPS)];
    w.extend((0..4).map(|_| word_u(0)));
    w.extend([RULING_FEE, 0, 0, 0, 0, 7 * 86_400, 3 * 86_400, u128::from(auto_accept)].map(word_u));
    format!("0x{}", w.concat())
}

fn chain_now(ep: &str) -> u64 {
    let b = ask(ep, "eth_getBlockByNumber", "[\"latest\",false]");
    u64::from_str_radix(b.get("timestamp").and_then(Value::as_str).unwrap().trim_start_matches("0x"), 16).unwrap()
}

fn cast_call(port: u16, to: &str, sig: &str, args: &[&str]) -> Vec<String> {
    let url = format!("http://{}:{port}", galeed_chain::body::LOOPBACK);
    let out = Command::new("cast").args(["call", "--rpc-url", &url, to, sig]).args(args).output().expect("cast on the path");
    assert!(out.status.success(), "cast call {sig}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).lines().map(|l| l.trim().to_string()).collect()
}

fn landed(r: Value, what: &str) -> Value {
    assert_eq!(r.get("status").and_then(Value::as_str), Some("0x1"), "{what}: {r:?}");
    r
}

fn signed(k: u32, digest: &str) -> String {
    let (r, s, v) = galeed::cryptox::sign_digest(&key_of(k), &word32(digest)).unwrap();
    hex_of(&[&r[..], &s[..], &[v]].concat())
}

fn purse(port: u16, ep: &str, owner: u32, key: u32, token: &str) -> String {
    let (at, from) = (addr_of(owner), account(ep, 8));
    fund(ep, &at);
    cast_send(port, &from, token, "mint(address,uint256)", &[&at, &(100 * FEE).to_string()]);
    cast_send_key(port, &key_hex(owner), token, "approve(address,uint256)", &[LOGIC, &(100 * FEE).to_string()]);
    cast_send_key(port, &key_hex(owner), LOGIC, "acceptFunding(address)", &[&addr_of(key)]);
    at
}

pub fn open(port: u16, ep: &str, d: &Deal) -> Contract {
    let (serving, paying) = (addr_of(d.serving), addr_of(d.paying));
    for who in [&serving, &paying] {
        fund(ep, who);
    }
    let serving_payout = addr_of(d.serving + 0x1000);
    let serving_fund = purse(port, ep, d.serving + 0x2000, d.serving, &d.token);
    let paying_fund = purse(port, ep, d.paying + 0x2000, d.paying, &d.token);
    let quote = quote_words(&d.token, d.auto_accept);
    let quote_hash = hex_of(&galeed::cryptox::keccak256(&bytes_of(&quote)));
    let word = d.amanah.to_ascii_lowercase();
    let (judge, guild, members) = match &d.pick {
        Pick::Judge(j) => (j.clone(), ZERO.to_string(), Vec::new()),
        Pick::Guild { at, members } => (ZERO.to_string(), at.clone(), members.clone()),
    };
    let rung = |unpaid: u32, escrow: u32| format!("({unpaid},0,0,{escrow},0,0,1)");
    let nothing = "(0,0,0,0,0,0,0)";
    let claims = format!(
        "[(0,604800,0x{},1,[{nothing},{},{}]),(1,604800,0x{},1,[{nothing},{},{}])]",
        "aa".repeat(32),
        rung(5_000, 0),
        rung(10_000, 0),
        "bb".repeat(32),
        rung(0, 5_000),
        rung(0, 10_000)
    );
    let offer = format!(
        "({serving},{serving_payout},{serving_fund},{paying},{paying_fund},{},{FEE},{PERIOD},false,86400,{DEPOSIT_PERIODS},0,{BOND},1,0,259200,259200,{claims},[({judge},{guild},{word},{quote_hash})],{},{},0x{})",
        d.token,
        d.nonce,
        chain_now(ep) + 30 * 86_400,
        "22".repeat(32)
    );
    let terms = format!("({offer},{paying},{paying_fund},0)");
    let ids = cast_call(port, VERIFIER, &format!("contractId({})(bytes32,bytes32)", terms_form()), &[&terms]);
    let (id, offer_hash) = (ids[0].to_ascii_lowercase(), ids[1].to_ascii_lowercase());
    let init = bytes_of(&format!("{PROXY_CREATES}{PROXY_RUNS}{}{PROXY_ENDS}", &LOGIC[2..]));
    let instance = create2(&word32(&id), &init);
    through_deployer(ep, &word32(&id), &init);
    assert_eq!(code_hash_at(ep, &instance), PROXY_CODE_HASH);
    let digest = |over: &str, hash: &str| cast_call(port, VERIFIER, "digest(address,bytes32)(bytes32)", &[over, hash])[0].clone();
    let (by_serving, by_paying) = (signed(d.serving, &digest(LOGIC, &offer_hash)), signed(d.paying, &digest(&instance, &id)));
    let list = |v: Vec<String>| format!("[{}]", v.join(","));
    let words = list(members.iter().map(|_| word.clone()).collect());
    let from = account(ep, 8);
    let got = cast_send(port, &from, &instance, &format!("init({},bytes,bytes,bytes,address[],bytes32[])", terms_form()), &[&terms, &quote, &by_serving, &by_paying, &list(members), &words]);
    let r = landed(got, "init");
    let opened_at = u64::from_str_radix(r.get("blockNumber").and_then(Value::as_str).unwrap_or("0x0").trim_start_matches("0x"), 16).unwrap();
    Contract { instance, case_id: id, serving: d.serving, paying: d.paying, token: d.token.clone(), parties: [serving, paying, serving_payout, serving_fund, paying_fund], opened_at }
}

pub fn engage(port: u16, ep: &str, guild: &str, members: &[String], word: &str) {
    let list = |v: Vec<String>| format!("[{}]", v.join(","));
    let words = list(members.iter().map(|_| word.to_ascii_lowercase()).collect());
    let until = (chain_now(ep) + 60 * 86_400).to_string();
    landed(cast_send(port, guild, PANEL, "engage(bytes32,address[],bytes32[],bytes32,uint64,address)", &[PROXY_CODE_HASH, &list(members.to_vec()), &words, &format!("0x{}", "00".repeat(32)), &until, ZERO]), "engage");
    ask(ep, "evm_mine", "[]");
}

pub fn draw(port: u16, ep: &str, c: &Contract, members: &[String], word: &str) {
    ask(ep, "evm_mine", "[]");
    let list = |v: Vec<String>| format!("[{}]", v.join(","));
    let words = list(members.iter().map(|_| word.to_ascii_lowercase()).collect());
    landed(cast_send(port, &account(ep, 8), &c.instance, "redraw(address[],bytes32[])", &[&list(members.to_vec()), &words]), "redraw");
}

pub fn pay(port: u16, c: &Contract, period: u64) {
    landed(cast_send_key(port, &key_hex(c.paying), &c.instance, "pay(uint64)", &[&period.to_string()]), "pay");
}

pub fn amend(port: u16, c: &Contract, more: i128, note: &str) {
    let head = cast_call(port, &c.instance, "head()(bytes32,uint32,uint256,uint256,uint32)", &[]);
    let seq = head[1].split_whitespace().next().unwrap_or("0").parse::<u32>().expect("a number") + 1;
    let link = format!("({},{seq},[({more},1,0,0)],{DEPOSIT_PERIODS},0,{BOND},1,{})", head[0], hex_of(&galeed::cryptox::sha256(note.as_bytes())));
    let hash = cast_call(port, VERIFIER, &format!("hashAmendment({AMENDMENT})(bytes32)"), &[&link])[0].clone();
    let digest = cast_call(port, VERIFIER, "digest(address,bytes32)(bytes32)", &[&c.instance, &hash])[0].clone();
    landed(cast_send_key(port, &key_hex(c.serving), &c.instance, &format!("register({AMENDMENT},bytes,bytes)"), &[&link, "0x", &signed(c.paying, &digest)]), "register");
}

pub const BY_SERVING: u8 = 0;
pub const BY_PAYING: u8 = 1;

impl Contract {
    fn side(&self, side: u8) -> u32 {
        if side == BY_SERVING { self.serving } else { self.paying }
    }
}

pub fn file(port: u16, c: &Contract, side: u8, rung: u8) {
    landed(cast_send_key(port, &key_hex(c.side(side)), &c.instance, "fileClaim(uint8[],uint8[],bytes[])", &[&format!("[{side}]"), &format!("[{rung}]"), "[0x]"]), "fileClaim");
}

pub fn contested(port: u16, c: &Contract, claim: u64, by: u8) {
    landed(cast_send_key(port, &key_hex(c.side(1 - by)), &c.instance, "contest(uint64,bytes)", &[&claim.to_string(), "0x"]), "contest");
    landed(cast_send_key(port, &key_hex(c.side(by)), &c.instance, "followUp(uint64,bytes)", &[&claim.to_string(), "0x"]), "followUp");
}

pub type Written = (Vec<[u8; 32]>, Vec<u8>);

pub fn seated_log(judge: &str, case_id: &str) -> Written {
    (vec![galeed_venue::abi::topic0(galeed_venue::abi::SEATED), word32(&word_a(judge)), word32(case_id)], vec![0u8; 32])
}

pub fn frozen_log(guild: &str, root: &str) -> Written {
    let mut data = bytes_of(&word_a(root));
    data.extend([0u8; 96]);
    (vec![galeed_venue::abi::topic0(galeed_venue::abi::PANEL_FROZEN), word32(&word_a(guild))], data)
}

pub fn forge(ep: &str, logs: &[Written]) -> String {
    let runtime = bytes_of(&format!("{PROXY_RUNS}{}{PROXY_ENDS}", &LOGIC[2..]));
    let mut code: Vec<u8> = Vec::new();
    for (topics, data) in logs {
        for (i, w) in data.chunks(32).enumerate() {
            let mut full = [0u8; 32];
            full[..w.len()].copy_from_slice(w);
            code.push(0x7f);
            code.extend(full);
            code.extend([0x61, (i * 32 / 256) as u8, (i * 32 % 256) as u8, 0x52]);
        }
        for t in topics.iter().rev() {
            code.push(0x7f);
            code.extend(t);
        }
        code.extend([0x61, (data.len() / 256) as u8, (data.len() % 256) as u8, 0x5f, 0xa0 + topics.len() as u8]);
    }
    let at = code.len() + 12;
    code.extend([0x60, runtime.len() as u8, 0x61, (at / 256) as u8, (at % 256) as u8, 0x5f, 0x39, 0x60, runtime.len() as u8, 0x5f, 0xf3, 0x00]);
    assert_eq!(code.len(), at);
    code.extend(&runtime);
    let forged = deploy_code(ep, &account(ep, 7), &hex_of(&code));
    assert_eq!(code_hash_at(ep, &forged), PROXY_CODE_HASH, "the same code, an account of its own making");
    forged.to_ascii_lowercase()
}

pub fn owes(ep: &str, at: &str, who: &str, token: &str, payout: &str, amount: u128) {
    let slot = |key: &str, base: &[u8]| galeed::cryptox::keccak256(&[&bytes_of(&word_a(key))[..], base].concat());
    let put = |s: &[u8; 32], v: &str| {
        ask(ep, "anvil_setStorageAt", &format!("[\"{at}\",\"{}\",\"0x{v}\"]", hex_of(s)));
    };
    for i in 0..96u128 {
        let base = bytes_of(&word_u(i));
        let own = slot(who, &base);
        put(&own, &word_a(payout));
        put(&slot(token, &own), &word_u(amount));
    }
}

pub struct Complaint<'a> {
    pub instance: &'a str,
    pub case_id: &'a str,
    pub judge: &'a str,
    pub guild: &'a str,
    pub role: &'a str,
    pub text: &'a str,
}

pub fn complaint_file(k: u32, c: &Complaint) -> Vec<u8> {
    let s = |x: &str| Value::Str(x.to_string());
    let mut m: Vec<(String, Value)> = vec![
        ("attachments".into(), Value::Arr(Vec::new())),
        ("caseId".into(), s(c.case_id)),
        ("chainId".into(), Value::Int(CHAIN)),
        ("complainant".into(), Value::Obj(vec![("address".into(), s(&addr_of(k))), ("role".into(), s(c.role))])),
        ("createdAt".into(), Value::Int(1_798_000_000)),
        ("guild".into(), s(c.guild)),
        ("instance".into(), s(c.instance)),
        ("judge".into(), s(c.judge)),
        ("logic".into(), s(LOGIC)),
        ("text".into(), s(c.text)),
        ("v".into(), s("miknah.complaint/1")),
    ];
    let unsigned = galeed::json::canonical(&Value::Obj(m.clone())).unwrap();
    let (r, sg, v) = galeed::cryptox::sign_digest(&key_of(k), &galeed::sign::digest(&unsigned)).unwrap();
    m.push(("sig".into(), s(&hex_of(&[&r[..], &sg[..], &[v]].concat()))));
    galeed::json::canonical(&Value::Obj(m)).unwrap()
}
