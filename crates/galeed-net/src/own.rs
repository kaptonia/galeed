use crate::Fail;

fn tls_error_fail(e: &rustls::Error) -> Fail {
    match e {
        rustls::Error::InvalidCertificate(c) => Fail::Certificate(format!("{c:?}")),
        rustls::Error::NoCertificatesPresented => Fail::Certificate("NoCertificatesPresented".into()),
        rustls::Error::InvalidCertRevocationList(c) => Fail::Certificate(format!("{c:?}")),
        other => Fail::Handshake(other.to_string()),
    }
}

pub fn check_chain(host: &str, chain: &[Vec<u8>], now: u64) -> Result<(), Fail> {
    let mut roots = rustls::RootCertStore::empty();
    roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    check_chain_over(roots, host, chain, now)
}

pub fn check_chain_with_roots(roots_der: &[Vec<u8>], host: &str, chain: &[Vec<u8>], now: u64) -> Result<(), Fail> {
    let mut roots = rustls::RootCertStore::empty();
    for d in roots_der {
        roots.add(rustls::pki_types::CertificateDer::from(d.clone())).map_err(|e| Fail::Handshake(e.to_string()))?;
    }
    check_chain_over(roots, host, chain, now)
}

fn check_chain_over(roots: rustls::RootCertStore, host: &str, chain: &[Vec<u8>], now: u64) -> Result<(), Fail> {
    use rustls::client::danger::ServerCertVerifier;
    use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
    let (leaf, rest) = chain.split_first().ok_or_else(|| tls_error_fail(&rustls::Error::NoCertificatesPresented))?;
    let name = ServerName::try_from(host.to_string()).map_err(|e| Fail::Name(format!("{host}: {e}")))?;
    let rest: Vec<CertificateDer<'_>> = rest.iter().map(|d| CertificateDer::from(d.as_slice())).collect();
    let provider = std::sync::Arc::new(rustls::crypto::ring::default_provider());
    let verifier = rustls::client::WebPkiServerVerifier::builder_with_provider(std::sync::Arc::new(roots), provider).build().map_err(|e| Fail::Handshake(e.to_string()))?;
    verifier
        .verify_server_cert(&CertificateDer::from(leaf.as_slice()), &rest, &name, &[], UnixTime::since_unix_epoch(std::time::Duration::from_secs(now)))
        .map(|_| ())
        .map_err(|e| tls_error_fail(&e))
}
