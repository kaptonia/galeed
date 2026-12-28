use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use galeed_net::{parse, Ask, Limits, Pull};

const CASE: &str = "GL_NET_CASE";
const PORT: &str = "GL_NET_PORT";

fn told(s: &mut (impl Read + Write)) -> String {
    let (mut head, mut one) = (Vec::new(), [0u8; 1]);
    while !head.ends_with(b"\r\n\r\n") && s.read(&mut one).unwrap_or(0) == 1 {
        head.push(one[0]);
    }
    let head = String::from_utf8_lossy(&head).into_owned();
    let length = head.lines().find_map(|l| l.strip_prefix("Content-Length: ")).and_then(|n| n.trim().parse::<usize>().ok()).unwrap_or(0);
    let _ = s.read_exact(&mut vec![0u8; length]);
    let _ = s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}");
    let _ = s.flush();
    head
}

fn heard(tls: bool) -> (u16, Arc<Mutex<Vec<String>>>) {
    let l = TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = l.local_addr().expect("addr").port();
    let heads = Arc::new(Mutex::new(Vec::new()));
    let kept = heads.clone();
    let cert = rustls::pki_types::CertificateDer::from(include_bytes!("fixtures/tls/localhost.crt.der").to_vec());
    let key = rustls::pki_types::PrivateKeyDer::Pkcs8(include_bytes!("fixtures/tls/localhost.key.der").to_vec().into());
    let config = rustls::ServerConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider())).with_safe_default_protocol_versions().expect("protocols").with_no_client_auth().with_single_cert(vec![cert], key).expect("certificate");
    let config = Arc::new(config);
    std::thread::spawn(move || {
        for mut s in l.incoming().flatten() {
            let head = match tls {
                true => told(&mut rustls::StreamOwned::new(rustls::ServerConnection::new(config.clone()).expect("a server"), s)),
                false => told(&mut s),
            };
            kept.lock().expect("kept").push(head);
        }
    });
    (port, heads)
}

fn alone(test: &str, case: &str, port: u16, env: &[(&str, Option<&str>)]) -> (bool, String) {
    let mut c = std::process::Command::new(std::env::current_exe().expect("this test"));
    c.args(["--exact", test, "--test-threads=1", "--nocapture"]).env(CASE, case).env(PORT, port.to_string());
    for (k, v) in env {
        match v {
            Some(v) => c.env(k, v),
            None => c.env_remove(k),
        };
    }
    let o = c.output().expect("the child runs");
    (o.status.success(), format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)))
}

fn case() -> Option<(String, u16)> {
    let port = std::env::var(PORT).ok()?.parse().ok()?;
    Some((std::env::var(CASE).ok()?, port))
}

fn five() -> Limits {
    Limits { deadline: Duration::from_secs(5), max_answer: 0 }
}

const ROADS: [&str; 5] = ["post_json", "post", "get", "pull", "pull_headed"];

fn only_tls(road: &str) -> bool {
    road.starts_with("pull")
}

fn at(road: &str, host: &str) -> String {
    format!("{}://{host}/x", if only_tls(road) { "https" } else { "http" })
}

fn go(road: &str, url: &str) -> bool {
    let _ = galeed_net::drive_trust_root(include_bytes!("fixtures/tls/ca.crt.der"));
    let t = parse(url).expect("an address");
    let stop = std::sync::atomic::AtomicBool::new(false);
    let p = Pull { idle: Duration::from_secs(5), most: 1 << 20, stop: &stop };
    match road {
        "post_json" => galeed_net::post_json(&t, b"{}", &five(), Ask::Once).is_ok(),
        "post" => galeed_net::post(&t, "text/plain", b"{}", &five(), Ask::Once).is_ok(),
        "get" => galeed_net::get(&t, &five()).is_ok(),
        "pull" => galeed_net::pull(url, &p, &mut Vec::new(), &mut |_, _| {}).is_ok(),
        _ => galeed_net::pull_headed(url, &p, &[("X-A", "b")], &mut Vec::new(), &mut |_, _| {}).is_ok(),
    }
}

#[test]
fn whichever_road_a_process_takes_first_its_requests_carry_this_products_name() {
    if let Some((road, port)) = case() {
        assert!(go(&road, &at(&road, &format!("localhost:{port}"))), "{road}");
        return;
    }
    assert_eq!(galeed_net::USER_AGENT, "GALEED");
    for road in ROADS {
        let (port, heads) = heard(only_tls(road));
        let (ok, said) = alone("whichever_road_a_process_takes_first_its_requests_carry_this_products_name", road, port, &[]);
        assert!(ok, "{road}: {said}");
        let heads = heads.lock().expect("heads").clone();
        let agents: Vec<&str> = heads.iter().flat_map(|h| h.lines()).filter(|l| l.to_ascii_lowercase().starts_with("user-agent:")).collect();
        assert_eq!(agents, ["User-Agent: GALEED"], "{road}; victim: whoever downloads an update or writes to a relay, told to the other end under another product's name");
    }
}

#[test]
fn the_three_variables_of_this_product_still_set_the_limits() {
    if let Some((want, _)) = case() {
        let l = galeed_net::limits();
        assert_eq!(format!("{} {}", l.deadline.as_millis(), l.max_answer), want);
        return;
    }
    let other = [("ZKA_TIMEOUT_MS", Some("7")), ("ZKA_TIMEOUT_SECS", Some("9")), ("ZKA_MAX_ANSWER_BYTES", Some("11"))];
    for (want, own) in [
        ("1234 4096", vec![("GALEED_DESK_TIMEOUT_MS", Some("1234")), ("GALEED_DESK_MAX_ANSWER_BYTES", Some("4096"))]),
        ("3000 67108864", vec![("GALEED_DESK_TIMEOUT_SECS", Some("3")), ("GALEED_DESK_TIMEOUT_MS", None), ("GALEED_DESK_MAX_ANSWER_BYTES", None)]),
        ("30000 67108864", vec![("GALEED_DESK_TIMEOUT_SECS", None), ("GALEED_DESK_TIMEOUT_MS", None), ("GALEED_DESK_MAX_ANSWER_BYTES", None)]),
    ] {
        let env: Vec<(&str, Option<&str>)> = other.iter().copied().chain(own).collect();
        let (ok, said) = alone("the_three_variables_of_this_product_still_set_the_limits", want, 0, &env);
        assert!(ok, "victim: whoever set {env:?} for a slow link and is held to another limit: {said}");
    }
}

#[test]
fn a_process_held_to_loopback_by_this_products_name_alone_stops_before_it_dials() {
    if let Some((road, port)) = case() {
        assert!(go(&road, &at(&road, &format!("localhost:{port}"))));
        assert!(!go(&road, &at(&road, "192.0.2.1:9")), "an address off this machine is not dialled");
        return;
    }
    let theirs = galeed_net::LOOPBACK_ONLY_VAR;
    assert_eq!(theirs, "ZIKARON_LOOPBACK_ONLY", "the name the transport reads");
    for road in ROADS {
        let (port, heads) = heard(only_tls(road));
        let test = "a_process_held_to_loopback_by_this_products_name_alone_stops_before_it_dials";
        let (ok, said) = alone(test, road, port, &[(galeed_net::LOOPBACK_ONLY_NAME, Some("1")), (theirs, None)]);
        assert!(!ok && said.contains("GALEED_LOOPBACK_ONLY is set without ZIKARON_LOOPBACK_ONLY"), "{road}; victim: whoever's public node a test asks once the lock is no longer read: {said}");
        assert!(heads.lock().expect("heads").is_empty(), "{road}: nothing was sent");
        let (ok, said) = alone(test, road, port, &[(galeed_net::LOOPBACK_ONLY_NAME, Some("1")), (theirs, Some("1"))]);
        assert!(ok, "{road}: {said}");
    }
}
