use crate::law::{self, Answer, Cover, Seat, Split, Verdict};
use crate::publisher::{office, Dated, Publisher};
use galeed_roster as ro;

#[derive(Clone, Debug)]
pub struct Key {
    pub address: String,
    pub acceded: Option<(u64, u64)>,
    pub publisher: Publisher,
}

#[derive(Clone, Debug)]
pub struct Guild {
    pub keys: Vec<Key>,
}

#[derive(Clone, Debug)]
pub struct Under<'a> {
    pub key: &'a Key,
    pub answer: Answer,
}

impl Guild {
    pub fn of(d: &Dated, address: &str, chain: u64) -> Guild {
        let keys = ro::record_keys(&d.logs, address);
        let acceded = |k: &str| d.logs.accessions.iter().filter(|a| a.emitter == k).map(|a| (a.block_number, a.log_index)).min();
        Guild { keys: keys.into_iter().map(|k| Key { acceded: acceded(&k), publisher: Publisher::guild(d, &k, chain), address: k }).collect() }
    }

    pub fn first(&self) -> &Key {
        &self.keys[0]
    }

    pub fn counting(&self, seat: &Seat) -> Vec<(&Key, Option<Cover>)> {
        let mut out: Vec<(&Key, Option<Cover>)> = self.keys.iter().map(|k| (k, law::cover(&k.publisher, seat))).collect();
        let open = out[0].1.is_none();
        let mut at = 0;
        out.retain(|(k, c)| {
            at += 1;
            at == 1 || open || c.as_ref().is_some_and(|c| k.acceded.is_some_and(|a| (c.named().1.0, c.named().1.1) < a))
        });
        out
    }


    pub fn covers(&self, seat: &Seat) -> Vec<(&Key, Cover)> {
        self.counting(seat).into_iter().filter_map(|(k, c)| c.map(|c| (k, c))).collect()
    }

    pub fn worst(&self, seat: &Seat, split: &Split) -> Option<Under<'_>> {
        self.counting(seat).into_iter().map(|(key, _)| Under { key, answer: law::verdict(&key.publisher, seat, split) }).min_by_key(|u| u.answer.verdict)
    }

    pub fn on_track(&self, seat: &Seat) -> bool {
        self.keys.iter().any(|k| k.publisher.on_track(seat))
    }
}

pub fn listed(d: &Dated, key: &str, before: u64, judge: &[String]) -> Option<bool> {
    office(&d.logs, key)
        .iter()
        .filter(|p| p.block_number < before)
        .filter_map(|p| match ro::decode(p) {
            Ok(ro::Doc::Roster(r)) if r.guild == p.emitter => Some(r.judges),
            _ => None,
        })
        .next_back()
        .map(|judges| judges.iter().any(|j| judge.contains(j)))
}

pub fn overall<'a>(under: impl IntoIterator<Item = &'a Answer>) -> Verdict {
    law::overall(under.into_iter().map(|a| a.verdict))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doc::{document_bytes, Body, Client, Dues, DuesTo, Issue, Referral, ReferralTo, Segment};
    use galeed::json::{self, Value};

    const K1: &str = "0x00000000000000000000000000000000000000a1";
    const K2: &str = "0x00000000000000000000000000000000000000a2";
    const BROKER: &str = "0x00000000000000000000000000000000000000b1";
    const CLIENT: &str = "0x00000000000000000000000000000000000000c1";
    const JUDGE: &str = "0x00000000000000000000000000000000000000e1";
    const VENUE: &str = "0x00000000000000000000000000000000000000d1";
    const TEXT: &str = "会章";

    fn s(x: &str) -> Value {
        Value::Str(x.into())
    }

    fn covenant(g: &str) -> Vec<u8> {
        let quotes = Value::Obj(vec![(format!("1:{VENUE}"), s("1%"))]);
        let m = vec![("kind", s(ro::KIND_GUILDAMANAH)), ("guild", s(g)), ("chainId", Value::Int(1)), ("issued", Value::Int(1)), ("version", Value::Int(1)), ("text_md", s(TEXT)), ("quotes", quotes)];
        json::canonical(&Value::Obj(m.into_iter().map(|(k, v)| (k.to_string(), v)).collect())).unwrap()
    }

    fn roster(g: &str, judges: &[&str]) -> Vec<u8> {
        let m = vec![("kind", s(ro::KIND_ROSTER)), ("guild", s(g)), ("chainId", Value::Int(1)), ("issued", Value::Int(1)), ("judges", Value::Arr(judges.iter().map(|j| s(j)).collect()))];
        json::canonical(&Value::Obj(m.into_iter().map(|(k, v)| (k.to_string(), v)).collect())).unwrap()
    }

    fn doc(g: &str, b: Body) -> Vec<u8> {
        document_bytes(Some(&Issue { guild: g.into(), issued: 1 }), &b).unwrap()
    }

    fn referral(to: &str) -> Body {
        Body::Referral(Referral { chain_id: 1, broker: BROKER.into(), from: 0, until: 10_000, schedule: vec![Segment { bps: 1_000, days: None }], to: ReferralTo::Address(to.into()), replaces: None, note_md: None })
    }

    fn at(n: u8) -> String {
        format!("0x{}", format!("{n:02x}").repeat(20))
    }

    fn dated(pubs: &[(&str, u64, Vec<u8>)], moved: Option<u64>) -> Dated {
        let mut logs = ro::Logs { publications: pubs.iter().map(|(g, b, d)| ro::Publication::of(g, *b, 0, d)).collect(), ..ro::Logs::default() };
        if let Some(b) = moved {
            logs.declarations.push(ro::Declaration { emitter: K1.into(), block_number: b, log_index: 1, to: K2.into() });
            logs.accessions.push(ro::Accession { emitter: K2.into(), block_number: b, log_index: 2, holder: K1.into(), root: K1.into() });
        }
        Dated::of::<()>(logs, |p| Ok(p.block_number * 10)).unwrap()
    }

    fn seat(block: u64, payout: &str) -> Seat {
        Seat { contract: VENUE.into(), code_hash: format!("0x{}", "cc".repeat(32)), judge: JUDGE.into(), amanah_hash: ro::text_word(TEXT), parties: vec![CLIENT.into()], standby_credited: "100".into(), ruling_credited: "0".into(), block_number: block, block_timestamp: block * 10, accepted: 1, payout: Some(payout.into()), others: vec![] }
    }

    fn note(id: &str) -> Body {
        Body::Client(Client { declaration: id.into(), client: CLIENT.into(), until: None })
    }

    #[test]
    fn a_guild_that_changed_its_key_answers_under_the_first_with_what_every_key_published() {
        let second = doc(K2, referral(&at(9)));
        let id = ro::Publication::of(K2, 0, 0, &second).word;
        let d = dated(&[(K1, 1, covenant(K1)), (K2, 30, second), (K2, 31, doc(K2, note(&id)))], Some(20));
        let g = Guild::of(&d, K2, 1);
        assert_eq!(g.keys.iter().map(|k| k.address.as_str()).collect::<Vec<_>>(), [K1, K2]);
        let u = g.worst(&seat(40, &at(9)), &Split::default()).unwrap();
        assert_eq!((u.key.address.as_str(), u.answer.verdict), (K1, Verdict::Declared), "victim: the broker of a guild whose covenant stands under its first key, told the case is not covered");
        assert_eq!(law::cover(&g.keys[1].publisher, &seat(40, &at(9))), None, "the new key alone published no covenant");
    }

    #[test]
    fn a_later_keys_own_older_declaration_counts_beside_the_first_and_the_two_must_agree() {
        let (one, two) = (doc(K1, referral(&at(1))), doc(K2, referral(&at(2))));
        let (id1, id2) = (ro::Publication::of(K1, 0, 0, &one).word, ro::Publication::of(K2, 0, 0, &two).word);
        let pubs = [(K1, 1, covenant(K1)), (K2, 2, covenant(K2)), (K1, 3, one), (K2, 4, two), (K1, 5, doc(K1, note(&id1))), (K2, 6, doc(K2, note(&id2)))];
        let g = Guild::of(&dated(&pubs, Some(20)), K1, 1);
        let covers = g.covers(&seat(40, &at(1)));
        assert_eq!(covers.iter().map(|(k, c)| (k.address.as_str(), c.named().0)).collect::<Vec<_>>(), [(K1, id1.as_str()), (K2, id2.as_str())]);
        let u = g.worst(&seat(40, &at(1)), &Split::default()).unwrap();
        assert_eq!((u.key.address.as_str(), u.answer.verdict), (K2, Verdict::Broken), "registered as one says is a breach under the other");
    }

    #[test]
    fn a_later_keys_answer_does_not_count_where_its_declaration_came_after_it_took_office() {
        let dues = |to: &str| Body::Dues(Dues { chain_id: 1, bps: 500, from: 0, until: 10_000, to: DuesTo::Address(to.into()), note_md: None });
        let pubs = [(K1, 1, covenant(K1)), (K2, 2, covenant(K2)), (K2, 30, doc(K2, dues(&at(7))))];
        let g = Guild::of(&dated(&pubs, Some(20)), K1, 1);
        let covers = g.covers(&seat(40, &at(7)));
        assert_eq!(covers.iter().map(|(k, _)| k.address.as_str()).collect::<Vec<_>>(), [K1], "read once, under the first key");
    }

    #[test]
    fn a_judge_left_off_the_roster_is_covered_all_the_same_and_said_to_be_off_it() {
        let pubs = [(K1, 1, covenant(K1)), (K1, 2, roster(K1, &[BROKER])), (K1, 3, doc(K1, Body::Dues(Dues { chain_id: 1, bps: 500, from: 0, until: 10_000, to: DuesTo::Address(at(7)), note_md: None }))), (K1, 50, roster(K1, &[JUDGE]))];
        let d = dated(&pubs, None);
        let g = Guild::of(&d, K1, 1);
        assert_eq!(g.worst(&seat(40, &at(8)), &Split::default()).unwrap().answer.verdict, Verdict::NotAsDeclared, "victim: the broker told an unlisted member's case is out of scope");
        assert_eq!(listed(&d, K1, 40, &[JUDGE.into()]), Some(false));
        assert_eq!(listed(&d, K1, 60, &[JUDGE.into()]), Some(true));
        assert_eq!(listed(&d, K1, 2, &[JUDGE.into()]), None);
    }
}
