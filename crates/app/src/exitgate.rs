use crate::fault::Fault;
use std::path::PathBuf;

pub use galeed_send::gate::{Ask, Exit, Lane, Pass, Reading};

pub fn ask_of(shell: &crate::shell::Shell) -> Result<Ask, Fault> {
    let home = shell.home.as_ref().ok_or_else(|| Fault::known(crate::fault::Known::NoHome, String::new()))?;
    let own = shell.anchor.map(|a| a.hex());
    let mut ask = ask_from(home.root().to_path_buf(), &shell.settings, &shell.endpoints, own.clone())?;
    ask.basis = Some(seat_window(home, &shell.desk.data, &shell.desk.account().unwrap_or_default(), own.as_deref(), &ask)?);
    Ok(ask)
}

pub fn ask_for_home(home: &crate::home::Home, data: &std::path::Path, own: Option<String>) -> Result<Ask, Fault> {
    let s = crate::settings::Settings::read(home)?;
    let eps = crate::chainx::nodes_of(&s);
    let mut ask = ask_from(home.root().to_path_buf(), &s, &eps, own.clone())?;
    ask.basis = Some(seat_window(home, data, own.as_deref().unwrap_or_default(), own.as_deref(), &ask)?);
    Ok(ask)
}

fn ask_from(root: PathBuf, s: &crate::settings::Settings, eps: &[crate::chainx::Endpoint], own: Option<String>) -> Result<Ask, Fault> {
    Ok(galeed_send::gate::ask(root, &s.ground(), eps, own)?)
}

pub fn seat_window(home: &crate::home::Home, data: &std::path::Path, seat: &str, own: Option<&str>, ask: &Ask) -> Result<galeed::json::Value, Fault> {
    let pile = home.ledger()?.pile()?;
    let root = window_root(&pile.items, own)?;
    let parts = crate::audit::parts_at(&pile.items, &root, data, seat, ask.anchoring().chain, Some(&galeed::hexform::encode(&ask.anchoring().registry)))
        .map_err(|why| Fault::known(crate::fault::Known::AuditInput, why))?;
    Ok(galeed_cli::basisgen::merge(&parts, &std::collections::BTreeMap::new()))
}

fn window_root(items: &[Vec<u8>], own: Option<&str>) -> Result<String, Fault> {
    match crate::auditx::root_of(items) {
        Ok(r) => Ok(r),
        Err(f) if f.which() == Some(crate::fault::Known::NoGenesis) => Ok(own.map(str::to_string).unwrap_or_default()),
        Err(f) => Err(f),
    }
}

pub fn read(ask: &Ask) -> Result<Reading, Fault> {
    galeed_send::gate::read(ask, &crate::sendx::Desk::open(&ask.root)?)
}

pub fn tail(ask: &Ask) -> Result<crate::restorex::Tail, Fault> {
    let (lacks, anchors) = galeed_send::gate::tail(ask, &crate::sendx::Desk::open(&ask.root)?)?;
    let missing = lacks.len();
    Ok(if missing == 0 { crate::restorex::Tail::Pass { anchors } } else { crate::restorex::Tail::NewerElsewhere { missing, anchors, lacks } })
}

pub use galeed_send::gate::Touches;

pub fn pass(ask: &Ask) -> Result<Pass, Fault> {
    pass_touching(ask, &Touches::All)
}

pub fn pass_touching(ask: &Ask, touches: &Touches) -> Result<Pass, Fault> {
    let desk = crate::sendx::Desk::open(&ask.root).map_err(|f| f.worded(None, Some(crate::lang::Key::ExitRetryLater)))?;
    galeed_send::gate::pass(ask, &desk, touches)
}

#[cfg(test)]
mod t3_tests {
    #[test]
    fn a_ledger_with_two_roots_is_refused_by_name_and_none_is_the_own_key() {
        let genesis = |seed: u8| {
            let k = galeed::cryptox::Privkey::from_bytes(&[seed; 32]).expect("key");
            let author = galeed::hexform::encode(&k.address());
            let body = galeed::json::read(br#"{"statement_md":"s"}"#).expect("body");
            let sign = |pre: &[u8]| galeed::sign::sign_as(&k, pre, galeed::literals::SEAT_JUDGE, galeed::LAW).map(|s| galeed::hexform::encode(&s.sig));
            (author.clone(), galeed::envelope::assemble(&author, "genesis", 0, None, body, sign).expect("signed").expect("bytes"))
        };
        let ((a, ga), (_, gb)) = (genesis(1), genesis(2));
        assert_eq!(super::window_root(std::slice::from_ref(&ga), Some("0xown")).expect("one root"), a, "one genesis: its author");
        assert_eq!(super::window_root(&[], Some("0xown")).expect("no root yet"), "0xown", "no genesis: the identity's own key");
        let two = super::window_root(&[ga, gb], Some("0xown")).expect_err("two roots");
        assert_eq!(two.which(), Some(crate::fault::Known::ForkedRoot), "two roots: refused by name");
    }
}
