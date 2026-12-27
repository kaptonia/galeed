use crate::cmd;
use crate::names as n;
use crate::net::Net;
use galeed::hexform;
use galeed::json::Value;
use galeed_chain::endpoints::Endpoints;
use galeed_venue::{abi as vabi, deployment, read};

pub type Row = (String, [u8; 32], u64);

pub fn rows_ahead(net: &Net, eps: &Endpoints, chain: u64, asks: &[(String, String)]) {
    let topics: Vec<(&str, String)> = asks.iter().map(|(c, j)| (c.as_str(), n::address_topic(j))).collect();
    let qs: Vec<read::LogQuery> = topics.iter().map(|(c, t)| judge_query(c, t)).collect();
    read::events_ahead(&net.wire, eps, chain, &qs.iter().collect::<Vec<_>>());
}

fn judge_query<'a>(contract: &'a str, judge_topic: &'a str) -> read::LogQuery<'a> {
    read::LogQuery::of(contract, vabi::SEATED, Some(judge_topic), 0)
}

pub fn rows(net: &Net, eps: &Endpoints, chain: u64, contract: &str, judge: Option<&str>, case: Option<&[u8; 32]>) -> Result<Vec<Row>, Value> {
    let judge_topic = judge.map(n::address_topic);
    let case_topic: Vec<String> = case.filter(|_| judge.is_none()).map(|c| hexform::encode(c)).into_iter().collect();
    let q = match judge_topic.as_deref() {
        Some(t) => judge_query(contract, t),
        None => read::LogQuery { second: &case_topic, subject: read::Position::Second, ..read::LogQuery::of(contract, vabi::SEATED, None, 0) },
    };
    let logs = read::events(&net.wire, eps, chain, &q).map_err(|e| cmd::read_refused(crate::codes::Reason::VenueRead, &e, vec![]))?;
    if logs.value.not_ours > 0 {
        return Err(cmd::refused(crate::codes::Reason::VenueRead, vec![(n::K_ERROR, cmd::s(n::SEATED_UNREADABLE))]));
    }
    let mut out = Vec::new();
    for l in logs.value.ours {
        let topics: Vec<&str> = match l.get(n::LOG_TOPICS) {
            Some(Value::Arr(a)) => a.iter().filter_map(Value::as_str).collect(),
            _ => Vec::new(),
        };
        let case_id: Option<[u8; 32]> = topics.get(2).and_then(|t| deployment::code_bytes(t)).and_then(|b| b.try_into().ok());
        let seat = l.get(n::K_DATA).and_then(Value::as_str).and_then(deployment::code_bytes).filter(|b| b.len() == 32 && b[..24].iter().all(|x| *x == 0)).map(|b| b[24..].iter().fold(0u64, |a, x| (a << 8) | u64::from(*x)));
        let (Some(c), Some(s)) = (case_id, seat) else {
            return Err(cmd::refused(crate::codes::Reason::VenueRead, vec![(n::K_ERROR, cmd::s(n::SEATED_UNREADABLE))]));
        };
        if case.is_none_or(|want| *want == c) {
            out.push((contract.to_string(), c, s));
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsString;

    #[test]
    fn a_case_is_asked_by_its_case_when_no_judge_is_given() {
        let dir = std::env::temp_dir().join(format!("galeed-seated-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let contract = "0x00000000000000000000000000000000000000c0";
        let case = [0x22u8; 32];
        let t0 = hexform::encode(&vabi::topic0(vabi::SEATED));
        let case_hex = hexform::encode(&case);
        let judge = format!("0x{}{}", "00".repeat(12), "11".repeat(20));
        let log = format!(r#"{{"address":"{contract}","topics":["{t0}","{judge}","{case_hex}"],"data":"0x{:064x}","blockNumber":"0x2"}}"#, 3);
        let params = format!(r#"[{{"address":"{contract}","fromBlock":"0x0","toBlock":"0x9","topics":["{t0}",null,["{case_hex}"]]}}]"#);
        let exchanges = format!(r#"{{"method":"eth_blockNumber","params":[],"result":"0x9"}},{{"method":"eth_getLogs","params":{params},"result":[{log}]}}"#);
        let file = dir.join("seated.replay.json");
        std::fs::write(&file, format!(r#"{{"rpc":{{"rpc-1":[{exchanges}],"rpc-2":[{exchanges}]}}}}"#)).unwrap();
        let spec = cmd::Spec { single: &[n::O_REPLAY, n::O_PROXY], multi: &[n::O_RPC], dirs: &[], switches: &[] };
        let args: Vec<OsString> = vec!["--replay".into(), file.clone().into_os_string(), "--rpc".into(), "rpc-1".into(), "--rpc".into(), "rpc-2".into()];
        let net = Net::from(&cmd::Opts::parse(&args, &spec).unwrap()).unwrap();
        let eps = net.endpoints(&[31337]).unwrap();
        let got = rows(&net, &eps, 31337, contract, None, Some(&case)).expect("按案号问,录上有");
        assert_eq!(got, vec![(contract.to_string(), case, 3)]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
