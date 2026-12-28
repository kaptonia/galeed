use crate::rpc::{Broke, Endpoint, Trouble};
use crate::scan::{LogFilter, Topic};
use crate::send::{head_of, Fees, Unsigned};
use crate::wire::W;
use galeed::cryptox;
use galeed::hexform;

pub use zikaron_anchor::send::{Held, NotSaid, OnChain};

pub fn topic0() -> [u8; 32] {
    cryptox::keccak256(galeed::kit::ANCHORED_CARRIED_SIGNATURE.as_bytes())
}

pub fn lineage_filter(registries: &[[u8; 20]], senders: &[[u8; 20]]) -> LogFilter {
    LogFilter { addresses: registries.to_vec(), topics: vec![Topic::One(topic0()), Topic::AnyOf(senders.iter().map(word_of).collect())] }
}

pub const ANCHOR_CARRIED: &str = "anchorCarried(bytes32,bytes)";
pub const ANCHOR_CARRIED_MANY: &str = "anchorCarriedMany(bytes32[],bytes[])";

fn selector(sig: &str) -> [u8; 4] {
    let h = cryptox::keccak256(sig.as_bytes());
    [h[0], h[1], h[2], h[3]]
}

fn word(n: usize) -> [u8; 32] {
    let mut w = [0u8; 32];
    w[24..].copy_from_slice(&(n as u64).to_be_bytes());
    w
}

fn tail(bytes: &[u8]) -> Vec<u8> {
    let mut out = word(bytes.len()).to_vec();
    out.extend_from_slice(bytes);
    out.resize(32 + bytes.len().div_ceil(32) * 32, 0);
    out
}

pub fn calldata_max() -> usize {
    4 + 32 * 3 + galeed::entry::CARRIED_MAX
}

pub fn calldata_len(sizes: &[usize]) -> usize {
    let padded = |n: usize| n.div_ceil(32) * 32;
    match sizes {
        [one] => 4 + 32 * 3 + padded(*one),
        _ => 4 + 32 * 2 + 32 * (1 + sizes.len()) + 32 * (1 + sizes.len()) + sizes.iter().map(|n| 32 + padded(*n)).sum::<usize>(),
    }
}

pub fn batch_len(sizes: &[usize]) -> usize {
    let mut n = 0;
    while n < sizes.len() && sizes[n] <= galeed::entry::CARRIED_MAX && calldata_len(&sizes[..=n]) <= calldata_max() {
        n += 1;
    }
    n
}


pub fn hashes_of(entries: &[Vec<u8>]) -> Vec<[u8; 32]> {
    entries.iter().map(|e| cryptox::sha256(e)).collect()
}

pub fn registry_calldata(entries: &[Vec<u8>]) -> Vec<u8> {
    let hashes = hashes_of(entries);
    if let ([h], [e]) = (hashes.as_slice(), entries) {
        let mut out = selector(ANCHOR_CARRIED).to_vec();
        out.extend_from_slice(h);
        out.extend_from_slice(&word(64));
        out.extend_from_slice(&tail(e));
        return out;
    }
    let n = entries.len();
    let mut out = selector(ANCHOR_CARRIED_MANY).to_vec();
    out.extend_from_slice(&word(64));
    out.extend_from_slice(&word(64 + 32 + 32 * n));
    out.extend_from_slice(&word(n));
    for h in &hashes {
        out.extend_from_slice(h);
    }
    out.extend_from_slice(&word(n));
    let tails: Vec<Vec<u8>> = entries.iter().map(|e| tail(e)).collect();
    let mut at = 32 * n;
    for t in &tails {
        out.extend_from_slice(&word(at));
        at += t.len();
    }
    for t in &tails {
        out.extend_from_slice(t);
    }
    out
}

#[allow(clippy::too_many_arguments)]
pub fn sign_at(
    key: &[u8; 32],
    chain_id: u64,
    registry: Option<[u8; 20]>,
    entries: &[Vec<u8>],
    calldata_override: Option<Vec<u8>>,
    fees: Fees,
    nonce: u64,
) -> Result<(Vec<u8>, [u8; 32]), Trouble> {
    cryptox::address_of_privkey(key).ok_or(Trouble::Transport(Broke::KeyRange))?;
    let (to, data) = target(registry, entries, calldata_override)?;
    let unsigned = Unsigned {
        chain_id,
        nonce,
        max_priority_fee: fees.priority,
        max_fee: fees.max_fee,
        gas: fees.gas_limit,
        to,
        value: 0,
        data,
    };
    unsigned.sign(key).ok_or(Trouble::Transport(Broke::Unsigned))
}

pub fn target(registry: Option<[u8; 20]>, entries: &[Vec<u8>], calldata_override: Option<Vec<u8>>) -> Result<([u8; 20], Vec<u8>), Trouble> {
    let r = registry.ok_or(Trouble::Transport(Broke::NoRegistry))?;
    Ok((r, calldata_override.unwrap_or_else(|| registry_calldata(entries))))
}

pub fn on_chain(ep: &mut dyn Endpoint, chain: u64, registries: &[[u8; 20]], from: &[u8; 20], hashes: &[[u8; 32]], start: u64) -> Result<Vec<OnChain>, NotSaid> {
    if hashes.is_empty() {
        return Ok(Vec::new());
    }
    held(ep, chain, registries, from, hashes, start).map(|h| h.found)
}

pub fn held(ep: &mut dyn Endpoint, chain: u64, registries: &[[u8; 20]], from: &[u8; 20], hashes: &[[u8; 32]], start: u64) -> Result<Held, NotSaid> {
    crate::seam();
    let head = head_of(ep).map_err(NotSaid::Head)?;
    let t0 = topic0();
    let filter = LogFilter { addresses: registries.to_vec(), topics: vec![Topic::One(t0), Topic::One(word_of(from)), Topic::Any] };
    let logs = crate::scan::logs_over_window(ep, chain, &filter, start.min(head), head).map_err(NotSaid::Logs)?;
    Ok(held_in(&logs, registries, from, hashes))
}

#[allow(clippy::too_many_arguments)]
pub fn held_among(ep: &mut dyn Endpoint, chain: u64, registries: &[[u8; 20]], lineage: &[[u8; 20]], from: &[u8; 20], hashes: &[[u8; 32]], start: u64, head: Option<u64>, nodes: &str) -> Result<Held, NotSaid> {
    crate::seam();
    let head = match head {
        Some(h) => h,
        None => head_of(ep).map_err(NotSaid::Head)?,
    };
    let filter = lineage_filter(registries, lineage);
    let logs = crate::scan::logs_judged_over(ep, chain, &filter, start.min(head), head.max(start), nodes).map_err(NotSaid::Logs)?;
    Ok(held_in(&logs, registries, from, hashes))
}

#[allow(clippy::too_many_arguments)]
pub fn held_among_asks(ep: &dyn Endpoint, chain: u64, registries: &[[u8; 20]], lineage: &[[u8; 20]], start: u64, head: u64, nodes: &str) -> Vec<crate::rpc::Ask<'static>> {
    let filter = lineage_filter(registries, lineage);
    crate::scan::log_asks(ep, chain, &filter, start.min(head), head.max(start), Some(nodes))
}

fn word_of(a: &[u8; 20]) -> [u8; 32] {
    let mut w = [0u8; 32];
    w[12..].copy_from_slice(a);
    w
}

fn anchors_of<'a>(logs: &'a [W], registries: &'a [[u8; 20]], senders: &'a [[u8; 32]]) -> impl Iterator<Item = ([u8; 32], Option<[u8; 32]>, u64)> + 'a {
    let t0 = topic0();
    let h32 = |w: Option<&W>| -> Option<[u8; 32]> { hexform::decode(w?.as_str()?)?.try_into().ok() };
    logs.iter().filter_map(move |log| {
        let address = log.member("address").and_then(|a| a.as_str()).and_then(hexform::decode);
        let topics = log.member("topics").and_then(|t| t.as_arr()).unwrap_or(&[]);
        let (Some(t), Some(s), Some(hash)) = (h32(topics.first()), h32(topics.get(1)), h32(topics.get(2))) else { return None };
        if !address.is_some_and(|a| registries.iter().any(|r| a[..] == r[..])) || t != t0 || !senders.contains(&s) {
            return None;
        }
        let block = crate::settled::block_of(log)?;
        Some((hash, h32(log.member("transactionHash")), block))
    })
}

fn held_in(logs: &[W], registries: &[[u8; 20]], from: &[u8; 20], hashes: &[[u8; 32]]) -> Held {
    let mut out = Held::default();
    let me = [word_of(from)];
    for (hash, tx, block) in anchors_of(logs, registries, &me) {
        let Some(tx) = tx else { continue };
        out.latest = Some(out.latest.map_or(block, |l| l.max(block)));
        if !hashes.contains(&hash) {
            continue;
        }
        match out.found.iter_mut().find(|f| f.hash == hash) {
            Some(f) if f.block <= block => {}
            Some(f) => *f = OnChain { hash, tx, block },
            None => out.found.push(OnChain { hash, tx, block }),
        }
    }
    out.found.sort_by_key(|f| (f.block, f.hash));
    out
}

#[allow(clippy::too_many_arguments)]
pub fn latest_among(ep: &mut dyn Endpoint, chain: u64, registries: &[[u8; 20]], lineage: &[[u8; 20]], senders: &[[u8; 20]], hashes: &[[u8; 32]], start: u64, head: Option<u64>, nodes: &str) -> Result<Option<u64>, NotSaid> {
    crate::seam();
    if senders.is_empty() || hashes.is_empty() {
        return Ok(None);
    }
    let head = match head {
        Some(h) => h,
        None => head_of(ep).map_err(NotSaid::Head)?,
    };
    let filter = lineage_filter(registries, lineage);
    let logs = crate::scan::logs_judged_over(ep, chain, &filter, start.min(head), head.max(start), nodes).map_err(NotSaid::Logs)?;
    let words: Vec<[u8; 32]> = senders.iter().map(word_of).collect();
    Ok(latest_in(&logs, registries, &words, hashes))
}

fn latest_in(logs: &[W], registries: &[[u8; 20]], words: &[[u8; 32]], hashes: &[[u8; 32]]) -> Option<u64> {
    anchors_of(logs, registries, words).filter(|(hash, _, _)| hashes.contains(hash)).map(|(_, _, block)| block).max()
}

#[cfg(test)]
mod calldata_tests {
    use super::*;

    #[test]
    fn the_anchoring_call_carries_every_entry_and_its_hash_word_aligned() {
        let one = registry_calldata(&[b"entry".to_vec()]);
        assert_eq!(&one[..4], &selector(ANCHOR_CARRIED));
        assert_eq!(&one[4..36], &cryptox::sha256(b"entry"));
        assert_eq!(&one[36..68], &word(64), "bytes 的偏移在两个头字之后");
        assert_eq!(&one[68..100], &word(5));
        assert_eq!(&one[100..105], b"entry");
        assert_eq!(one.len(), 4 + 32 * 4, "补零到整字");
        let entries = vec![b"a".to_vec(), vec![7u8; 33], Vec::new()];
        let many = registry_calldata(&entries);
        assert_eq!(&many[..4], &selector(ANCHOR_CARRIED_MANY));
        let w = |i: usize| &many[4 + 32 * i..4 + 32 * (i + 1)];
        assert_eq!(w(0), &word(64));
        assert_eq!(w(1), &word(64 + 32 + 32 * 3));
        assert_eq!(w(2), &word(3));
        for (i, e) in entries.iter().enumerate() {
            assert_eq!(w(3 + i), &cryptox::sha256(e), "每枚哈希都在 4 加 32 的倍数处");
        }
        assert_eq!(w(6), &word(3), "bytes[] 的长度字");
        assert_eq!((w(7), w(8), w(9)), (&word(96)[..], &word(96 + 64)[..], &word(96 + 64 + 96)[..]), "各元素偏移从长度字之后算起");
        assert_eq!(w(10), &word(1));
        assert_eq!(&w(11)[..1], b"a");
        assert_eq!(w(12), &word(33));
        assert_eq!(w(15), &word(0), "空字节串只一个长度字");
        assert_eq!(many.len(), 4 + 32 * 16);
        assert_eq!(hashes_of(&entries), entries.iter().map(|e| cryptox::sha256(e)).collect::<Vec<_>>());
        assert_eq!(calldata_len(&[1, 33, 0]), many.len(), "按字节算出的长度即编码器写出的长度");
        assert_eq!(calldata_len(&[5]), one.len());
    }

    #[test]
    fn a_batch_carries_what_one_transaction_can_and_no_more() {
        let cap = galeed::entry::CARRIED_MAX;
        assert_eq!(registry_calldata(&[vec![1u8; cap]]).len(), calldata_max(), "上限一条正好装满一笔");
        assert_eq!(batch_len(&[cap, 1]), 1, "满了即止");
        assert_eq!(batch_len(&[cap + 1, 1]), 0, "越过核心上限的那一条永不携带");
        assert_eq!(batch_len(&[]), 0);
        let small = vec![1000usize; 500];
        let n = batch_len(&small);
        assert!(n > 1 && n < 500, "{n}");
        assert!(calldata_len(&small[..n]) <= calldata_max());
        assert!(calldata_len(&small[..=n]) > calldata_max(), "再多一条即越界");
        let entries: Vec<Vec<u8>> = small[..n].iter().map(|k| vec![2u8; *k]).collect();
        assert_eq!(registry_calldata(&entries).len(), calldata_len(&small[..n]));
    }
}
