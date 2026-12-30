use crate::codes::{Key, Reason};
use crate::out::{self, s, Answer, Said};
use crate::sealed::Opened;
use crate::verbs;
use galeed_send::batch::{self, Batch, GasAsk, Heard, Landed, Receipt, Sender, Stuck};
use galeed_send::node::{Endpoint, NodeAddr};
use galeed_send::{Code, End, Refused, Trouble, Why};

pub enum Fail {
    Send(Trouble),
    Held(Refused),
    Seal(galeed_seal::Trouble),
    Out { tx: String, why: Box<Fail> },
}

impl From<Trouble> for Fail {
    fn from(t: Trouble) -> Fail {
        Fail::Send(t)
    }
}

impl From<Refused> for Fail {
    fn from(r: Refused) -> Fail {
        match r {
            Refused::Sent(t) => Fail::Send(t),
            r => Fail::Held(r),
        }
    }
}

impl From<galeed_seal::Trouble> for Fail {
    fn from(t: galeed_seal::Trouble) -> Fail {
        Fail::Seal(t)
    }
}

struct Home<'a>(&'a Opened);

impl galeed_send::End for Home<'_> {
    type Fail = Fail;

    fn code_of(f: &Fail) -> Option<String> {
        match f {
            Fail::Send(t) => Some(t.code.as_str().to_string()),
            Fail::Held(r) => Some(r.code().to_string()),
            Fail::Seal(t) => Some(crate::sealed::word(t.code)),
            Fail::Out { why, .. } => Home::code_of(why),
        }
    }

    fn put_out(f: Fail, tx: &str) -> Fail {
        Fail::Out { tx: tx.to_string(), why: Box::new(f) }
    }

    fn read_queue(&self) -> Result<galeed_seal::queue::Queue, Fail> {
        Ok(self.0.read_queue()?)
    }

    fn write_queue(&self, q: &galeed_seal::queue::Queue) -> Result<(), Fail> {
        Ok(self.0.write_queue(q)?)
    }

    fn pile(&self) -> Result<Vec<Vec<u8>>, Fail> {
        Ok(self.0.pile()?)
    }

    fn behind(&self, lacks: &[String]) -> Fail {
        let state = galeed_seal::unfetched::State::lacking(lacks);
        match self.0.place_mark(&state) {
            Ok(()) => Trouble::text(Code::NewerElsewhere, lacks.len().to_string()).into(),
            Err(t) => t.into(),
        }
    }

    fn unread(&self, f: Fail) -> Fail {
        f
    }

    fn mark(&self) -> Result<Option<galeed_seal::unfetched::State>, Fail> {
        Ok(self.0.mark()?)
    }

    fn lift(&self) -> Result<(), Fail> {
        Ok(self.0.lift_mark()?)
    }

    fn machine(&self) -> Result<std::path::PathBuf, Fail> {
        Ok(self.0.machine().to_path_buf())
    }

    fn sent_beside(&self) -> Vec<galeed_chain::nonce::Own> {
        crate::net::sent_from(self.0.machine()).into_iter().chain(crate::net::queued()).collect()
    }
}

enum Gate {
    Fail(Fail),
    Tail,
}

impl From<Trouble> for Gate {
    fn from(t: Trouble) -> Gate {
        Gate::Fail(Fail::Send(t))
    }
}

impl From<galeed_seal::Trouble> for Gate {
    fn from(t: galeed_seal::Trouble) -> Gate {
        Gate::Fail(Fail::Seal(t))
    }
}

struct Writing<'a>(Home<'a>, bool);

impl galeed_send::End for Writing<'_> {
    type Fail = Gate;

    fn code_of(f: &Gate) -> Option<String> {
        match f {
            Gate::Fail(f) => Home::code_of(f),
            Gate::Tail => None,
        }
    }

    fn put_out(f: Gate, tx: &str) -> Gate {
        match f {
            Gate::Fail(f) => Gate::Fail(Home::put_out(f, tx)),
            Gate::Tail => Gate::Tail,
        }
    }

    fn read_queue(&self) -> Result<galeed_seal::queue::Queue, Gate> {
        self.0.read_queue().map_err(Gate::Fail)
    }

    fn write_queue(&self, q: &galeed_seal::queue::Queue) -> Result<(), Gate> {
        self.0.write_queue(q).map_err(Gate::Fail)
    }

    fn pile(&self) -> Result<Vec<Vec<u8>>, Gate> {
        self.0.pile().map_err(Gate::Fail)
    }

    fn behind(&self, lacks: &[String]) -> Gate {
        Gate::Fail(self.0.behind(lacks))
    }

    fn unread(&self, f: Gate) -> Gate {
        f
    }

    fn mark(&self) -> Result<Option<galeed_seal::unfetched::State>, Gate> {
        self.0.mark().map_err(Gate::Fail)
    }

    fn lift(&self) -> Result<(), Gate> {
        self.0.lift().map_err(Gate::Fail)
    }

    fn machine(&self) -> Result<std::path::PathBuf, Gate> {
        self.0.machine().map_err(Gate::Fail)
    }

    fn sent_beside(&self) -> Vec<galeed_chain::nonce::Own> {
        self.0.sent_beside()
    }

    fn tail(&self) -> Result<(), Gate> {
        if self.1 { Err(Gate::Tail) } else { Ok(()) }
    }
}

struct Key32([u8; 32]);

impl batch::Signer for Key32 {
    fn from(&self) -> Option<[u8; 20]> {
        galeed::cryptox::address_of_privkey(&self.0)
    }

    fn sign(&self, chain: u64, registry: Option<[u8; 20]>, entries: &[Vec<u8>], input: Option<Vec<u8>>, fees: galeed_chain::send::Fees, nonce: u64) -> Result<(Vec<u8>, [u8; 32]), galeed_chain::rpc::Trouble> {
        galeed_chain::send::sign_at(&self.0, chain, registry, entries, input, fees, nonce)
    }
}

impl Drop for Key32 {
    fn drop(&mut self) {
        galeed_os::wipe(&mut self.0);
    }
}

pub fn anchor(ledger: &str, wait: std::time::Duration) -> Answer {
    crate::seam();
    let mut home = match crate::sealed::open(ledger, now_secs()) {
        Ok(h) => h,
        Err(t) => return crate::sealed::refused(&t),
    };
    let mut gone: Vec<String> = Vec::new();
    let (a, failed) = match run(&mut home, wait, &mut gone) {
        Ok(a) => (a, None),
        Err(f) => {
            let on_chain = match &f {
                Fail::Send(Trouble { why: Why::OnChain { agreed, .. }, .. }) => Some(agreed.clone()),
                _ => None,
            };
            (refused(f), Some((on_chain, home.read_queue().unwrap_or_default())))
        }
    };
    let (held, owed) = left_and_owed(gone, failed.as_ref().map(|(on_chain, q)| (on_chain.as_deref(), q)));
    beside(a, &held, &owed)
}

pub fn left_and_owed(gone: Vec<String>, failed: Option<(Option<&[String]>, &galeed_seal::queue::Queue)>) -> (Vec<String>, Vec<String>) {
    let gone = each_once(gone);
    let Some((on_chain, q)) = failed else { return (gone, Vec::new()) };
    if gone.is_empty() && on_chain.is_none() {
        return (gone, Vec::new());
    }
    let there = on_chain.unwrap_or_default();
    let owed = each_once(q.items.iter().filter(|x| !x.step.in_flight() && !there.iter().any(|t| bare(t) == bare(&x.id))).map(|x| x.id.clone()).collect());
    match on_chain.is_some() && owed.is_empty() {
        true => (Vec::new(), Vec::new()),
        false => (gone, owed),
    }
}

fn each_once(ids: Vec<String>) -> Vec<String> {
    let mut seen = std::collections::BTreeSet::new();
    ids.into_iter().filter(|id| seen.insert(bare(id))).collect()
}

pub fn beside(a: Answer, held: &[String], owed: &[String]) -> Answer {
    let more: Vec<(Key, galeed::json::Value)> = [(Key::Held, held), (Key::Owed, owed)].into_iter().filter(|(_, ids)| !ids.is_empty()).map(|(k, ids)| (k, galeed::json::Value::Arr(ids.iter().map(|x| s(x)).collect()))).collect();
    match more.is_empty() {
        true => a,
        false => a.with(more),
    }
}

fn run(home: &mut Opened, wait: std::time::Duration, gone: &mut Vec<String>) -> Result<Answer, Fail> {
    let cli = home.machine_settings()?;
    galeed_send::node::take_machine_route(cli.proxy.as_deref());
    let ground = home.ground()?;
    let queue = home.read_queue()?;
    let leaves = cli.cli_anchor == galeed_seal::machine::CliAnchor::Queue;
    let (queue, unread) = match ground.chain_id().map(|chain| (chain, Place::of(&ground, chain))) {
        Some((_, Err(_))) if leaves => (queue, None),
        Some((chain, at)) if batch::out_first(&queue).is_none() => {
            let at = at?;
            let published: Vec<String> = home.last_anchored()?.map(|a| a.rows.into_iter().map(|(id, _)| id.to_ascii_lowercase()).collect()).unwrap_or_default();
            let read = galeed_send::keep::caught_up(&Home(home), chain, &ground.other_chains(), now_secs(), &published, |pile| galeed_send::keep::owed_on(&at.eps, chain, &at.registry, ground.from_block(), pile));
            match read {
                Err(_) if leaves && queue.sendable() > 0 => (queue, None),
                read => read?,
            }
        }
        _ => (queue, None),
    };
    let places = galeed_seal::queue::Place::of_pile(&home.items);
    let place = |id: &str| places.get(&id.to_ascii_lowercase()).copied();
    let lane = queue.next_batch(usize::MAX, place);
    let next = lane.as_ref().map(|(_, ids)| ids.clone()).unwrap_or_default();
    let count = queue.sendable();
    match galeed_seal::machine::turn(cli.cli_anchor, next.len()) {
        galeed_seal::machine::Turn::Leave => Ok(verbs::queued(count as u64)),
        galeed_seal::machine::Turn::Nothing => match batch::out_first(&queue) {
            Some((txs, chain, ids)) => {
                let nonce = ids.first().and_then(|id| queue.step_on(id, chain)).and_then(galeed_seal::queue::Step::nonce);
                let at = Place::of(&ground, chain)?;
                let sender = sender_of(home, who(home)?, at.registry, &ids);
                let l = match landed(home, at.urls(None), chain, txs, ids.clone(), None, wait, Some(sender), nonce)? {
                    Ok(l) => l,
                    Err(out) => return Ok(out),
                };
                match batch::again_at(&l, cli.cli_anchor) {
                    Some((stuck, fees)) => again(home, &ground, &at, ids, stuck, fees, wait, &l),
                    None => Ok(answer_of(&l)),
                }
            }
            None => nothing_queued(unread),
        },
        galeed_seal::machine::Turn::Send => {
            ground.chain_id().ok_or_else(|| Trouble::text(Code::NoChainId, ""))?;
            let chain = lane.as_ref().map(|(c, _)| *c).unwrap_or_default();
            let at = Place::of(&ground, chain)?;
            let mut ids = next;
            let mut hashes = galeed_seal::queue::Queue::hashes(&ids).map_err(|t| Trouble::text(Code::ContentShape, t.tail))?;
            let signer = Key32(home.key);
            let from = who(home)?;
            let mut entries = batch::entries_of(&Home(home).pile()?, &hashes)?;
            let fits = galeed_chain::send::batch_len(&entries.iter().map(Vec::len).collect::<Vec<_>>());
            if fits == 0 {
                return Err(Trouble::text(Code::ContentShape, "").into());
            }
            ids.truncate(fits);
            hashes.truncate(fits);
            entries.truncate(fits);
            let data = galeed_chain::send::registry_calldata(&entries);
            let call = galeed_chain::send::estimate_call(&from, &at.registry, &data);
            let est = batch::estimate(&GasAsk { chain, call, data, eps: at.eps.clone() })?;
            let ask = gate_ask(home, &ground)?;
            let b = Batch { ids: ids.clone(), hashes, chain, registry: at.registry, urls: at.urls(None), backoff: galeed_send::node::SEND_BACKOFF.to_vec(), cleared: Vec::new(), basis: lanes_of(&ground) };
            let sent = match batch::anchor(&Home(home), b, &signer, Some(est.gas), est.fees, ask) {
                Ok(s) => s,
                Err(f) => {
                    if let Fail::Send(Trouble { code: Code::OnChain, why: Why::OnChain { agreed, .. }, .. }) = &f {
                        let left = seen_on_chain(home, agreed, chain)?;
                        let more = !left.is_empty();
                        gone.extend(left);
                        if more && home.read_queue()?.sendable() > 0 {
                            return run(home, wait, gone);
                        }
                    }
                    return Err(f);
                }
            };
            let txs = sent.ids.first().and_then(|id| sent.queue.step_on(id, chain)).and_then(galeed_seal::queue::Step::awaited).map(|(t, _)| t).unwrap_or_else(|| vec![sent.tx.clone()]);
            let nonce = sent.ids.first().and_then(|id| sent.queue.step_on(id, chain)).and_then(galeed_seal::queue::Step::nonce);
            let sender = sender_of(home, from, at.registry, &sent.ids);
            settled(home, at.urls(Some(&sent.url)), sent.chain, txs, sent.ids, sent.gas, wait, Some(sender), nonce)
        }
    }
}

fn sender_of(home: &mut Opened, from: [u8; 20], registry: [u8; 20], ids: &[String]) -> Sender {
    let entries = galeed_seal::queue::Queue::hashes(ids).ok().and_then(|h| Home(home).pile().ok().and_then(|p| batch::entries_of(&p, &h).ok())).unwrap_or_default();
    Sender { from, registry, entries }
}

fn gate_ask(home: &Opened, ground: &galeed_seal::ground::Ground) -> Result<galeed_send::gate::Ask, Fail> {
    let eps = galeed_send::node::settings_nodes(ground);
    let mut ask = galeed_send::gate::ask(home.home().to_path_buf(), ground, &eps, Some(home.author.clone()))?;
    let (chain, registry) = (ask.anchoring().chain, ask.anchoring().registry);
    let root = home.items.iter().filter_map(|b| galeed::entry::check(b).ok()).find(|e| e.seq == 0).map_or_else(|| home.author.clone(), |e| e.author);
    ask.basis = crate::basisgen::seat_parts_of(&home.items, &root, chain, Some(&galeed::hexform::encode(&registry)), &[], None)
        .ok()
        .map(|parts| crate::basisgen::merge(&parts, &std::collections::BTreeMap::new()));
    Ok(ask)
}

#[allow(clippy::too_many_arguments)]
fn again(home: &mut Opened, ground: &galeed_seal::ground::Ground, at: &Place, ids: Vec<String>, stuck: Stuck, fees: galeed_chain::send::Fees, wait: std::time::Duration, l: &Landed) -> Result<Answer, Fail> {
    let before = stuck.txs.clone();
    let stuck_chain = stuck.chain;
    if batch::out_on(&home.read_queue()?, &ids, stuck_chain).map(|(t, _, _)| t).as_ref() != Some(&before) {
        return Ok(answer_of(l));
    }
    let hashes = galeed_seal::queue::Queue::hashes(&ids).map_err(|t| Trouble::text(Code::ContentShape, t.tail))?;
    let ask = gate_ask(home, ground)?;
    let b = Batch { ids: ids.clone(), hashes, chain: stuck.chain, registry: at.registry, urls: at.urls(None), backoff: galeed_send::node::SEND_BACKOFF.to_vec(), cleared: Vec::new(), basis: lanes_of(ground) };
    let signer = Key32(home.key);
    let sender = sender_of(home, stuck.from, at.registry, &ids);
    let nonce = stuck.nonce;
    let sent = batch::again(&Home(home), b, stuck, fees, &signer, ask)?;
    let txs = sent.ids.first().and_then(|id| sent.queue.step_on(id, sent.chain)).and_then(galeed_seal::queue::Step::awaited).map(|(t, _)| t).unwrap_or_else(|| vec![sent.tx.clone()]);
    settled(home, at.urls(Some(&sent.url)), sent.chain, txs, sent.ids, None, wait, Some(sender), Some(nonce))
}

fn seen_on_chain(home: &Opened, agreed: &[String], chain: u64) -> Result<Vec<String>, Fail> {
    let on_chain = leaving(&home.read_queue()?, agreed, chain);
    if !on_chain.is_empty() {
        galeed_send::keep::follow(&Home(home), &on_chain, &[], &[], now_secs())?;
    }
    Ok(on_chain.into_iter().map(|(id, _)| id).collect())
}

fn bare(id: &str) -> String {
    id.trim().trim_start_matches("0x").to_ascii_lowercase()
}

pub fn leaving(q: &galeed_seal::queue::Queue, anchored: &[String], chain: u64) -> Vec<(String, u64)> {
    q.items.iter().filter(|x| (x.chain == chain || x.chain == 0) && !x.step.in_flight() && anchored.iter().any(|a| bare(a) == bare(&x.id))).map(|x| (x.id.clone(), chain)).collect()
}

fn fail_said(f: &Fail) -> String {
    match f {
        Fail::Send(t) => said(&t.why),
        Fail::Held(r) => r.tail(),
        Fail::Seal(t) => t.tail.clone(),
        Fail::Out { why, .. } => fail_said(why),
    }
}

#[allow(clippy::too_many_arguments)]
fn settled(home: &mut Opened, urls: Vec<NodeAddr>, chain: u64, txs: Vec<String>, ids: Vec<String>, gas: Option<u64>, wait: std::time::Duration, sender: Option<Sender>, nonce: Option<u64>) -> Result<Answer, Fail> {
    Ok(match landed(home, urls, chain, txs, ids, gas, wait, sender, nonce)? {
        Ok(l) => answer_of(&l),
        Err(out) => out,
    })
}

#[allow(clippy::too_many_arguments)]
fn landed(home: &mut Opened, urls: Vec<NodeAddr>, chain: u64, txs: Vec<String>, ids: Vec<String>, gas: Option<u64>, wait: std::time::Duration, sender: Option<Sender>, nonce: Option<u64>) -> Result<Result<Landed, Answer>, Fail> {
    home.let_go();
    let last = txs.last().cloned().unwrap_or_default();
    let heard: Heard = match batch::wait(urls, chain, txs, ids, gas, wait, &galeed_chain::send::RECEIPT_BACKOFF, sender, nonce) {
        Ok(h) => h,
        Err(t) => return Ok(Err(verbs::tx_unheard(&last, &said(&t.why)))),
    };
    home.take_back()?;
    Ok(Ok(batch::settle(&Home(home), heard)?))
}

fn answer_of(l: &Landed) -> Answer {
    match &l.receipt {
        _ if l.voided => verbs::tx_void(&l.tx),
        Receipt::Included { status: 1, block } => verbs::anchored(&l.tx, Some(*block)),
        Receipt::Included { status, .. } => verbs::tx_failed(&l.tx, *status),
        Receipt::Unheard(said) => verbs::tx_unheard(&l.tx, said),
        Receipt::NotYet | Receipt::Split { .. } | Receipt::Void | Receipt::Unused => verbs::tx_not_yet(&l.tx, l.waited),
    }
}

pub(crate) fn nodes_of(g: &galeed_seal::ground::Ground, chain: u64) -> Vec<Endpoint> {
    galeed_send::node::nodes_of(g, chain)
}

struct Place {
    registry: [u8; 20],
    eps: Vec<Endpoint>,
}

impl Place {
    fn of(g: &galeed_seal::ground::Ground, chain: u64) -> Result<Place, Fail> {
        let (registry, _) = g.window_of(chain).ok_or_else(|| Trouble::text(Code::NoRegistry, ""))?;
        let eps = nodes_of(g, chain);
        if eps.is_empty() {
            return Err(Trouble::text(Code::NoEndpoint, chain.to_string()).into());
        }
        Ok(Place { registry, eps })
    }

    fn urls(&self, taken: Option<&NodeAddr>) -> Vec<NodeAddr> {
        let mut out: Vec<NodeAddr> = taken.cloned().into_iter().collect();
        for e in &self.eps {
            if !out.contains(&e.url) {
                out.push(e.url.clone());
            }
        }
        out
    }
}

fn lanes_of(g: &galeed_seal::ground::Ground) -> Vec<galeed_send::batch::Lane> {
    g.chain_id()
        .into_iter()
        .chain(g.other_chains())
        .filter_map(|c| {
            let (registry, from_block) = g.window_of(c)?;
            Some(galeed_send::batch::Lane { chain: c, registry, urls: nodes_of(g, c).into_iter().map(|e| e.url).collect(), from_block })
        })
        .collect()
}

fn who(home: &Opened) -> Result<[u8; 20], Fail> {
    galeed::cryptox::address_of_privkey(&home.key).ok_or_else(|| Trouble::new(Code::KeyMalformed, Why::NoAddress).into())
}

pub fn write_gates(home: &Opened, tail_refused: bool) -> Option<Answer> {
    match galeed_send::shut::check(&Writing(Home(home), tail_refused)) {
        Ok(()) | Err(Gate::Tail) => None,
        Err(Gate::Fail(f)) => gate_answer(Err(f)),
    }
}

pub fn hand_gates(home: &Opened) -> Option<Answer> {
    match galeed_send::shut::check(&Home(home)) {
        Err(Fail::Send(t)) if t.code == Code::HandedOff => None,
        judged => gate_answer(judged),
    }
}

fn gate_answer(judged: Result<(), Fail>) -> Option<Answer> {
    match judged {
        Ok(()) => None,
        Err(Fail::Seal(t)) => Some(crate::sealed::refused(&t)),
        Err(Fail::Send(t)) if t.code == Code::HandedOff => Some(crate::sealed::refused(&galeed_seal::Trouble::new(galeed_seal::Code::HandedOff, said(&t.why)))),
        Err(Fail::Send(t)) if matches!(t.code, Code::NotFetched | Code::NewerElsewhere | Code::Broken) => {
            Some(out::denied(Reason::ReadOnly, vec![(Key::Token, s(t.code.as_str())), (Key::Detail, s(&said(&t.why)))]).telling(Said::ReadOnly.text().to_string()))
        }
        Err(f) => Some(refused(f)),
    }
}

fn refused(f: Fail) -> Answer {
    match f {
        Fail::Out { tx, why } => verbs::tx_unheard(&tx, &fail_said(&why)),
        Fail::Seal(t) => crate::sealed::refused(&t),
        Fail::Send(Trouble { code: Code::OnChain, why: Why::OnChain { names, tx, block, .. }, .. }) => verbs::on_chain(&names, &tx, block),
        Fail::Send(Trouble { code: Code::TooEarly, why: Why::TooEarly { chain, head_time, after }, .. }) => verbs::too_early(&verbs::fence_detail(chain, head_time, after)),
        Fail::Held(r) => send_refused(r.code(), &r.tail(), false, Said::SendRefused.text().to_string()),
        Fail::Send(t @ Trouble { why: Why::Scan { .. }, .. }) if matches!(&t.why, Why::Scan { refused, .. } if refused.iter().any(|r| r.over_asks().is_some())) => send_refused(t.code.as_str(), &said(&t.why), t.network(), out::over_asks_line()),
        Fail::Send(t) => send_refused(t.code.as_str(), &said(&t.why), t.network(), Said::SendRefused.text().to_string()),
    }
}

fn nothing_queued(unread: Option<Trouble>) -> Result<Answer, Fail> {
    match unread {
        Some(t) => Ok(send_refused(t.code.as_str(), &said(&t.why), true, Said::OwedUnread.text().to_string())),
        None => Err(Trouble::text(Code::QueueEmpty, "").into()),
    }
}

pub fn send_refused(code: &str, detail: &str, network: bool, line: String) -> Answer {
    if code == Code::TooEarly.as_str() {
        return verbs::too_early(detail);
    }
    if code == Code::NonceGap.as_str() {
        return verbs::nonce_gap(detail);
    }
    let members = vec![(Key::Token, s(code)), (Key::Detail, s(detail))];
    let a = if network { out::unanswered(Reason::SendRefused, members) } else { out::denied(Reason::SendRefused, members) };
    a.telling(line)
}

pub use galeed_send::said;

fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ledger_read_that_did_not_read_is_answered_by_its_reason_not_an_empty_queue() {
        let t = Trouble::new(Code::ScanRefused, Why::Scan { unanswered: vec![Why::Text("http://127.0.0.1:9: history not available".into())], refused: Vec::new() });
        let Ok(a) = nothing_queued(Some(t)) else { panic!("answered, not failed") };
        let v = String::from_utf8_lossy(&galeed::json::canon_bytes(&a.value)).into_owned();
        assert_eq!(a.exit.code(), 4, "a read that did not read: 4, as a network refusal; victim: one told the queue is empty while the ledger never reaches the chain: {v}");
        assert!(v.contains("SEND_REFUSED") && v.contains("SCAN_REFUSED") && !v.contains("QUEUE_EMPTY"), "{v}");
        assert!(v.contains("http://127.0.0.1:9: history not available"), "the node and its words as the read gave them: {v}");
        let told = a.told.unwrap_or_default();
        assert_eq!(told.matches(['。', '.']).count() >= 1 && (told.contains("请稍后重试") || told.contains("Try again later")), true, "two parts, the second how to go on: {told}");
        let Err(Fail::Send(t)) = nothing_queued(None) else { panic!("nothing uncovered or nothing owed: the empty queue") };
        assert_eq!(t.code, Code::QueueEmpty);
    }
}
