use galeed::cryptox;
use galeed::rlp::{self, Rlp};

#[derive(Clone, Debug)]
enum Node {
    Empty,
    Leaf(Vec<u8>, Vec<u8>),
    Ext(Vec<u8>, Box<Node>),
    Branch(Vec<Option<Node>>, Option<Vec<u8>>),
}

fn nibbles(key: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(key.len() * 2);
    for b in key {
        out.push(b >> 4);
        out.push(b & 0x0f);
    }
    out
}

fn hex_prefix(path: &[u8], leaf: bool) -> Vec<u8> {
    let flag = u8::from(leaf) * 2;
    let odd = path.len() % 2 == 1;
    let mut out = Vec::with_capacity(path.len() / 2 + 1);
    out.push(if odd { ((flag + 1) << 4) | path[0] } else { flag << 4 });
    let rest = if odd { &path[1..] } else { path };
    for pair in rest.chunks(2) {
        out.push((pair[0] << 4) | pair[1]);
    }
    out
}

fn list_header(len: usize) -> Vec<u8> {
    if len < 56 {
        vec![0xc0 + len as u8]
    } else {
        let be = (len as u64).to_be_bytes();
        let start = be.iter().position(|x| *x != 0).unwrap_or(7);
        let body = &be[start..];
        let mut out = vec![0xf7 + body.len() as u8];
        out.extend_from_slice(body);
        out
    }
}

fn enc_list(items: &[Vec<u8>]) -> Vec<u8> {
    let payload: usize = items.iter().map(Vec::len).sum();
    let mut out = list_header(payload);
    for i in items {
        out.extend_from_slice(i);
    }
    out
}

fn enc_bytes(b: &[u8]) -> Vec<u8> {
    rlp::encode(&Rlp::Bytes(b))
}

fn encode_node(n: &Node) -> Vec<u8> {
    match n {
        Node::Empty => enc_bytes(&[]),
        Node::Leaf(path, value) => enc_list(&[enc_bytes(&hex_prefix(path, true)), enc_bytes(value)]),
        Node::Ext(path, child) => enc_list(&[enc_bytes(&hex_prefix(path, false)), child_ref(child)]),
        Node::Branch(children, value) => {
            let mut items: Vec<Vec<u8>> = children.iter().map(|c| c.as_ref().map_or_else(|| enc_bytes(&[]), child_ref)).collect();
            items.push(enc_bytes(value.as_deref().unwrap_or(&[])));
            enc_list(&items)
        }
    }
}

fn child_ref(n: &Node) -> Vec<u8> {
    let e = encode_node(n);
    if e.len() < 32 { e } else { enc_bytes(&cryptox::keccak256(&e)) }
}

fn build(items: &[(Vec<u8>, Vec<u8>)]) -> Node {
    match items.len() {
        0 => Node::Empty,
        1 => Node::Leaf(items[0].0.clone(), items[0].1.clone()),
        _ => {
            let first = &items[0].0;
            let common = (0..first.len())
                .take_while(|i| items.iter().all(|(k, _)| k.len() > *i && k[*i] == first[*i]))
                .count();
            if common > 0 {
                let stripped: Vec<(Vec<u8>, Vec<u8>)> = items.iter().map(|(k, v)| (k[common..].to_vec(), v.clone())).collect();
                return Node::Ext(first[..common].to_vec(), Box::new(build(&stripped)));
            }
            let mut children: Vec<Option<Node>> = vec![None; 16];
            let mut value = None;
            for slot in 0..16u8 {
                let group: Vec<(Vec<u8>, Vec<u8>)> = items.iter().filter(|(k, _)| k.first() == Some(&slot)).map(|(k, v)| (k[1..].to_vec(), v.clone())).collect();
                if !group.is_empty() {
                    children[slot as usize] = Some(build(&group));
                }
            }
            if let Some((_, v)) = items.iter().find(|(k, _)| k.is_empty()) {
                value = Some(v.clone());
            }
            Node::Branch(children, value)
        }
    }
}

pub struct Trie {
    root: Node,
    pub root_hash: [u8; 32],
}

pub fn index_key(index: u64) -> Vec<u8> {
    rlp::encode(&Rlp::Bytes(&rlp::uint_bytes(index)))
}

impl Trie {
    pub fn build(pairs: &[(Vec<u8>, Vec<u8>)]) -> Trie {
        let mut items: Vec<(Vec<u8>, Vec<u8>)> = pairs.iter().map(|(k, v)| (nibbles(k), v.clone())).collect();
        items.sort_by(|a, b| a.0.cmp(&b.0));
        let root = build(&items);
        let root_hash = cryptox::keccak256(&encode_node(&root));
        Trie { root, root_hash }
    }

    pub fn proof(&self, key: &[u8]) -> Vec<Vec<u8>> {
        let path = nibbles(key);
        let mut out = Vec::new();
        out.push(encode_node(&self.root));
        walk(&self.root, &path, &mut out);
        out
    }
}

fn walk(n: &Node, path: &[u8], out: &mut Vec<Vec<u8>>) {
    match n {
        Node::Empty | Node::Leaf(..) => {}
        Node::Ext(p, child) => {
            if path.starts_with(p) {
                descend(child, &path[p.len()..], out);
            }
        }
        Node::Branch(children, _) => {
            let Some(first) = path.first() else { return };
            if let Some(Some(child)) = children.get(*first as usize) {
                descend(child, &path[1..], out);
            }
        }
    }
}

fn descend(child: &Node, rest: &[u8], out: &mut Vec<Vec<u8>>) {
    let e = encode_node(child);
    if e.len() >= 32 {
        out.push(e);
    }
    walk(child, rest, out);
}

#[cfg(test)]
mod tests {
    use super::*;
    use galeed::kit;

    fn roundtrip(n: u64, value_of: impl Fn(u64) -> Vec<u8>) {
        let pairs: Vec<(Vec<u8>, Vec<u8>)> = (0..n).map(|i| (index_key(i), value_of(i))).collect();
        let t = Trie::build(&pairs);
        for i in 0..n {
            let key = index_key(i);
            let proof = t.proof(&key);
            let got = kit::verify_proof(t.root_hash, &key, &proof).expect("证明要成立");
            assert_eq!(got.as_deref(), Some(value_of(i).as_slice()), "第 {i} 条的值要现得出来");
        }
        let absent = index_key(n + 41);
        let proof = t.proof(&absent);
        assert_eq!(kit::verify_proof(t.root_hash, &absent, &proof), Ok(None), "不在树里的键答排除");
    }

    #[test]
    fn one_entry_tree_proves_itself() {
        roundtrip(1, |i| vec![0xa0 + i as u8; 40]);
    }

    #[test]
    fn many_entries_prove_each_other() {
        for n in [2u64, 3, 5, 16, 17, 40, 130] {
            roundtrip(n, |i| {
                let mut v = vec![0x02u8];
                v.extend_from_slice(&[(i % 251) as u8; 33]);
                v
            });
        }
    }

    #[test]
    fn short_values_embed_and_still_verify() {
        roundtrip(4, |i| vec![i as u8]);
    }

    #[test]
    fn the_empty_tree_has_the_known_root() {
        let t = Trie::build(&[]);
        assert_eq!(galeed::hexform::encode(&t.root_hash), "0x56e81f171bcc55a6ff8345e692c0f86e5b48e01b996cadc001622fb5e363b421", "空树根是 keccak(rlp(\"\"))");
    }
}
