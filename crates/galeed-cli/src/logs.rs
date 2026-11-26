use crate::cmd::{self, Misuse, Opts};
use crate::names as n;
use galeed::hexform;
use galeed::json::{self, Value};
use galeed_roster as ro;

pub fn file(o: &Opts) -> Result<ro::Logs, Misuse> {
    of(&cmd::read_json(o.req(n::O_LOGS)?)?).ok_or_else(|| Misuse::flag(n::O_LOGS, crate::out::Said::NotShape))
}

pub fn of(v: &Value) -> Option<ro::Logs> {
    ro::harness::logs_of(v)
}

pub fn value(logs: &ro::Logs) -> Value {
    let pubs = logs.publications.iter().map(|p| {
        cmd::obj(vec![
            (n::L_BLOCK_NUMBER, Value::Int(p.block_number)),
            (n::L_DOCUMENT, cmd::s(&hexform::encode(&p.document))),
            (n::L_EMITTER, cmd::s(&p.emitter)),
            (n::L_LOG_INDEX, Value::Int(p.log_index)),
            (n::L_WORD, cmd::s(&p.word)),
        ])
    });
    let stats = logs.statuses.iter().map(|s| {
        cmd::obj(vec![
            (n::L_ACTIVE, Value::Bool(s.active)),
            (n::L_BLOCK_NUMBER, Value::Int(s.block_number)),
            (n::L_EMITTER, cmd::s(&s.emitter)),
            (n::L_LOG_INDEX, Value::Int(s.log_index)),
        ])
    });
    let h = |k: &'static str, x: &str| (k, cmd::s(x));
    let i = |k: &'static str, x: u64| (k, Value::Int(x));
    use ro::harness::{F_BLOCK_NUMBER, F_EMITTER, F_HOLDER, F_LOG_INDEX, F_ROOT, F_TO};
    let decls = logs.declarations.iter().map(|d| cmd::obj(vec![i(F_BLOCK_NUMBER, d.block_number), h(F_EMITTER, &d.emitter), i(F_LOG_INDEX, d.log_index), h(F_TO, &d.to)]));
    let accs = logs.accessions.iter().map(|a| cmd::obj(vec![i(F_BLOCK_NUMBER, a.block_number), h(F_EMITTER, &a.emitter), h(F_HOLDER, &a.holder), i(F_LOG_INDEX, a.log_index), h(F_ROOT, &a.root)]));
    cmd::obj(vec![
        (ro::harness::F_ACCESSIONS, Value::Arr(accs.collect())),
        (ro::harness::F_DECLARATIONS, Value::Arr(decls.collect())),
        (n::L_PUBLICATIONS, Value::Arr(pubs.collect())),
        (n::L_STATUSES, Value::Arr(stats.collect())),
    ])
}

pub fn published(p: &ro::Publication) -> Option<(ro::Doc, Vec<u8>, Value)> {
    let d = ro::decode(p).ok()?;
    let v = json::read_open(&p.document)?;
    Some((d, p.document.clone(), v))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_written_logs_set_reads_back_whole() {
        let (a, b) = ("0x00000000000000000000000000000000000000a1", "0x00000000000000000000000000000000000000b2");
        let document = br#"{"kind":"x"}"#.to_vec();
        let word = hexform::encode(&galeed::cryptox::keccak256(&document));
        let logs = ro::Logs {
            publications: vec![ro::Publication { emitter: a.into(), block_number: 1, log_index: 0, document, word }],
            statuses: vec![ro::Status { emitter: a.into(), block_number: 1, log_index: 1, active: true }],
            declarations: vec![ro::Declaration { emitter: a.into(), block_number: 2, log_index: 0, to: b.into() }],
            accessions: vec![ro::Accession { emitter: b.into(), block_number: 2, log_index: 1, holder: a.into(), root: a.into() }],
        };
        assert_eq!(format!("{:?}", of(&value(&logs))), format!("{:?}", Some(logs)));
        assert_eq!(format!("{:?}", of(&value(&ro::Logs::default()))), format!("{:?}", Some(ro::Logs::default())), "an empty set is four empty arrays");
    }
}
