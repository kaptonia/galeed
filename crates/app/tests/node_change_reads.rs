use app::action::{apply, Action};

struct Gone(std::path::PathBuf);

impl Drop for Gone {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn shell_with_home() -> (app::shell::Shell, std::path::PathBuf) {
    let base = std::env::temp_dir().join(format!("gl-t40-reads-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    app::places::set(app::places::Places { key_account: app::places::ACCOUNT.to_string(), machine_dir: Some(base.join("machine")), user_home: None });
    app::keybox::set_pin("27618394").expect("开得了这一趟的库");
    let ctx = galeed_ui::egui::Context::default();
    let mut shell = app::shell::Shell::boot(galeed_ui::skin::dress(&ctx));
    let home = app::home::Home::open_or_create(&base.join("home")).expect("a home");
    shell.lock = Some(app::lock::take(&home).expect("the lock"));
    shell.home = Some(home);
    (shell, base)
}

fn node(wei: Option<u64>, delay: std::time::Duration) -> String {
    use std::io::{Read, Write};
    let l = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let url = format!("http://{}", l.local_addr().expect("addr"));
    std::thread::spawn(move || {
        for s in l.incoming().flatten() {
            std::thread::spawn(move || {
                let mut s = s;
                let mut raw = Vec::new();
                let mut buf = [0u8; 4096];
                let body = loop {
                    match s.read(&mut buf) {
                        Ok(0) | Err(_) => return,
                        Ok(n) => raw.extend_from_slice(&buf[..n]),
                    }
                    let text = String::from_utf8_lossy(&raw).to_string();
                    if let Some(i) = text.find("\r\n\r\n") {
                        let len: usize = text[..i].lines().find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").and_then(|n| n.trim().parse().ok())).unwrap_or(0);
                        if raw.len() >= i + 4 + len {
                            break text[i + 4..].to_string();
                        }
                    }
                };
                let method = body.split("\"method\":\"").nth(1).and_then(|r| r.split('"').next()).unwrap_or("").to_string();
                let id = body.split("\"id\":").nth(1).and_then(|r| r.split([',', '}']).next()).unwrap_or("1").trim().to_string();
                let result = match method.as_str() {
                    "eth_chainId" => "\"0xaa36a7\"".to_string(),
                    "eth_blockNumber" => "\"0x100\"".to_string(),
                    "eth_getBalance" => {
                        std::thread::sleep(delay);
                        match wei {
                            Some(w) => format!("\"0x{w:x}\""),
                            None => {
                                let body = format!("{{\"id\":{id},\"jsonrpc\":\"2.0\",\"error\":{{\"code\":-32000,\"message\":\"header not found\"}}}}");
                                let _ = s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes());
                                return;
                            }
                        }
                    }
                    "eth_getBlockByNumber" => "{\"baseFeePerGas\":\"0x7\",\"number\":\"0x100\",\"timestamp\":\"0x64\"}".to_string(),
                    _ => "null".to_string(),
                };
                let body = format!("{{\"id\":{id},\"jsonrpc\":\"2.0\",\"result\":{result}}}");
                let _ = s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes());
            });
        }
    });
    url
}

fn settle(shell: &mut app::shell::Shell, secs: u64) {
    let until = std::time::Instant::now() + std::time::Duration::from_secs(secs);
    while std::time::Instant::now() < until {
        let _ = shell.drain();
        if !shell.tasks.in_flight(app::task::Kind::Chain) {
            std::thread::sleep(std::time::Duration::from_millis(1500));
            let _ = shell.drain();
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    panic!("the chain reads did not land");
}

#[test]
fn a_change_of_nodes_voids_the_chain_reading_and_its_failure_and_reads_again() {
    galeed_chain::patience::set_waits(Some(std::time::Duration::ZERO));
    let (mut shell, base) = shell_with_home();
    let _gone = Gone(base.clone());
    shell
        .commit_settings(|s| {
            s.chain_id = Some(11155111);
            s.registry = app::key::Address::parse("0x36Ea8A857a5FE813429d4D9947000C644A88809A");
            s.endpoints = vec!["11155111=http://127.0.0.1:9".into()];
        })
        .expect("a basis");
    shell.endpoints = app::chainx::nodes_of(&shell.settings);
    shell.anchor = Some(app::key::Address([0x11; 20]));
    shell.failed.insert(app::task::Kind::Chain, app::fault::Fault::known(app::fault::Known::Unreachable, "the old nodes"));
    let slow = std::time::Duration::from_millis(800);
    for (old, fresh, wei) in [(node(Some(0x111), slow), node(Some(0x222), std::time::Duration::ZERO), 0x222), (node(None, slow), node(Some(0x333), std::time::Duration::ZERO), 0x333)] {
        let _ = apply(&mut shell, Action::SetEndpoints { specs: format!("11155111={old}") });
        assert!(!shell.failed.contains_key(&app::task::Kind::Chain), "旧节点的读败随它们作废");
        assert!(shell.chain.is_none(), "旧节点的读数随它们作废");
        assert!(shell.tasks.in_flight(app::task::Kind::Chain), "有钥有节点即起一次读链");
        let _ = apply(&mut shell, Action::SetEndpoints { specs: format!("11155111={fresh}") });
        settle(&mut shell, 20);
        let got = match &shell.chain {
            Some(app::task::Done::Chain { gas_wei, .. }) => *gas_wei,
            other => panic!("新的一组的读数:{other:?}"),
        };
        assert_eq!(got, Some(wei), "换组时还在途的旧读落地作废,读数是新的一组的");
        assert!(!shell.failed.contains_key(&app::task::Kind::Chain), "换组时还在途的旧读失败也作废:{:?}", shell.failed.get(&app::task::Kind::Chain));
    }
    drop(shell);
    let _ = std::fs::remove_dir_all(&base);
}
