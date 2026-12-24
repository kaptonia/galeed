use galeed::json::{self, Value};
use galeed_chain::phase::{Heights, Landing};
use galeed_send::checked::{Plain, Room as _};
use std::path::PathBuf;

pub const FILE: &str = "landings.json";
const K_ROWS: &str = "rows";
const K_CHAIN: &str = "chain";
const K_NODE: &str = "node";
const K_BLOCK: &str = "block";
const K_AT: &str = "at";

fn room() -> Option<Plain> {
    galeed_send::sent::machine().ok().map(Plain)
}

pub fn path() -> Option<PathBuf> {
    room().map(|r| r.dir().join(FILE))
}

pub fn heights() -> Heights {
    Heights { path, read, keep }
}

fn read() -> Vec<Landing> {
    room().and_then(|r| r.read(FILE)).map(|b| of_bytes(&b)).unwrap_or_default()
}

fn keep(new: &[Landing]) {
    let Some(room) = room() else { return };
    let _held = room.hold(FILE);
    let mut rows = galeed_chain::phase::still_new(room.read(FILE).map(|b| of_bytes(&b)).unwrap_or_default());
    for n in new {
        let was = rows.iter().find(|r| r.chain == n.chain && r.node == n.node).map_or(0, |r| r.block);
        rows.retain(|r| !(r.chain == n.chain && r.node == n.node));
        rows.push(Landing { block: n.block.max(was), ..n.clone() });
    }
    let faces = rows
        .iter()
        .map(|r| Value::Obj(vec![(K_AT.to_string(), Value::Int(r.at)), (K_BLOCK.to_string(), Value::Int(r.block)), (K_CHAIN.to_string(), Value::Int(r.chain)), (K_NODE.to_string(), Value::Str(r.node.clone()))]))
        .collect();
    let _ = room.put(FILE, &json::canon_bytes(&Value::Obj(vec![(K_ROWS.to_string(), Value::Arr(faces))])));
}

fn of_bytes(b: &[u8]) -> Vec<Landing> {
    let int = |v: &Value, k: &str| v.get(k).and_then(Value::as_int);
    json::read_open(b)
        .and_then(|v| v.get(K_ROWS).and_then(Value::as_arr).map(|rows| rows.iter().filter_map(|r| Some(Landing { chain: int(r, K_CHAIN)?, node: r.get(K_NODE)?.as_str()?.to_string(), block: int(r, K_BLOCK)?, at: int(r, K_AT)? })).collect()))
        .unwrap_or_default()
}
