use galeed::json::Value;

pub fn node(chain: u64, holds: &[(&str, &'static str)]) -> String {
    node_answering(chain, holds, |_, _| Said::Nothing)
}

#[allow(dead_code)]
pub enum Said {
    Words(String),
    Reverted,
    Nothing,
}

pub fn node_answering(chain: u64, holds: &[(&str, &'static str)], call: impl Fn(&str, &str) -> Said + Send + Sync + 'static) -> String {
    use std::io::{Read, Write};
    let l = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
    let url = format!("http://{}/", l.local_addr().expect("its address"));
    let holds: std::sync::Arc<Vec<(String, &'static str)>> = std::sync::Arc::new(holds.iter().map(|(at, code)| (at.to_ascii_lowercase(), *code)).collect());
    let call = std::sync::Arc::new(call);
    let one = move |q: &Value, holds: &[(String, &'static str)]| {
        let answer = |k: &str, v: Value| Value::Obj(vec![("jsonrpc".into(), Value::Str("2.0".into())), ("id".into(), q.get("id").cloned().unwrap_or(Value::Null)), (k.into(), v)]);
        if q.get("method").and_then(Value::as_str) == Some("eth_call") {
            let asked = q.get("params").and_then(Value::as_arr).and_then(|a| a.first());
            let of = |k: &str| asked.and_then(|a| a.get(k)).and_then(Value::as_str).unwrap_or_default().to_ascii_lowercase();
            return match call(&of("to"), &[of("data"), of("input")].concat()) {
                Said::Words(w) => answer("result", Value::Str(w)),
                Said::Reverted => answer("error", Value::Obj(vec![("code".into(), Value::Int(3)), ("message".into(), Value::Str("execution reverted".into()))])),
                Said::Nothing => answer("error", Value::Obj(vec![("code".into(), Value::Int(5)), ("message".into(), Value::Str("the node is behind".into()))])),
            };
        }
        let result = match q.get("method").and_then(Value::as_str).unwrap_or_default() {
            "eth_chainId" => Value::Str(format!("0x{chain:x}")),
            "eth_blockNumber" => Value::Str("0x20".into()),
            "eth_getBlockByNumber" => Value::Obj(vec![("number".into(), Value::Str("0x20".into())), ("hash".into(), Value::Str(format!("0x{}", "11".repeat(32)))), ("timestamp".into(), Value::Str("0x1".into()))]),
            "eth_getCode" => {
                let at = q.get("params").and_then(Value::as_arr).and_then(|a| a.first()).and_then(Value::as_str).unwrap_or_default().to_ascii_lowercase();
                Value::Str(holds.iter().find(|(a, _)| *a == at).map_or("0x", |(_, c)| c).into())
            }
            _ => Value::Null,
        };
        answer("result", result)
    };
    std::thread::spawn(move || {
        for mut st in l.incoming().flatten() {
            let (holds, one) = (holds.clone(), one.clone());
            std::thread::spawn(move || {
                let (mut raw, mut buf) = (Vec::new(), [0u8; 65536]);
                while let Ok(n) = st.read(&mut buf) {
                    if n == 0 {
                        return;
                    }
                    raw.extend_from_slice(&buf[..n]);
                    let Some(i) = raw.windows(4).position(|w| w == b"\r\n\r\n") else { continue };
                    let head = String::from_utf8_lossy(&raw[..i]).to_ascii_lowercase();
                    let len: usize = head.lines().find_map(|l| l.strip_prefix("content-length:")?.trim().parse().ok()).unwrap_or(0);
                    if raw.len() < i + 4 + len {
                        continue;
                    }
                    let said = match galeed::json::read_open(&raw[i + 4..i + 4 + len]) {
                        Some(Value::Arr(a)) => Value::Arr(a.iter().map(|q| one(q, &holds)).collect()),
                        Some(q) => one(&q, &holds),
                        None => return,
                    };
                    raw.drain(..i + 4 + len);
                    let body = galeed::json::canonical_text(&said);
                    if st.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}", body.len()).as_bytes()).is_err() {
                        return;
                    }
                }
            });
        }
    });
    url
}
