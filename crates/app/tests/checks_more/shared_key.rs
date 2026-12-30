use app::fault::Known;
use app::identity::{Fresh, Registry};
use app::key::{Address, Secret};
use app::roles::Role;

const A: &str = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
const B: &str = "legal winner thank year wave sausage worth useful legal winner thank yellow";
const C: &str = "letter advice cage absurd amount doctor acoustic avoid letter advice cage above";

fn words(w: &str) -> Fresh {
    app::identity::from_words(w).expect("the words")
}

fn enrolled(w: &str) -> String {
    app::register::change(|reg| app::identity::add_words(reg, &words(w), true, "")).expect("enrolled").id
}

fn held(k: &[u8; 32]) -> Address {
    let at = Secret::take(*k).and_then(|s| s.address()).expect("an address");
    app::keybox::put(&app::places::key_slot(&at), k).expect("in the vault");
    at
}

fn turned(id: &str, seat: Role, at: Address) {
    app::register::change(|reg| {
        app::identity::set_next(reg, id, seat, Some(at))?;
        app::identity::take_office(reg, id, seat)
    })
    .expect("in office");
}

fn view() -> Registry {
    app::register::view().expect("the register")
}

fn outside(id: &str) -> Vec<Role> {
    app::identity::outside_words(view().find(id).expect("the row"))
}

#[test]
fn the_same_words_turned_several_times_still_give_the_seat() {
    if super::alone_in(module_path!(), "the_same_words_turned_several_times_still_give_the_seat") {
        return;
    }
    super::vault_open();
    let id = enrolled(A);
    let entropy = app::cryptx::entropy_of(A).expect("the words");
    for group in 1..=3 {
        turned(&id, Role::Judge, held(&app::cryptx::derive(&entropy, &app::family::path_at(Role::Judge, group)).expect("derives")));
        assert!(outside(&id).is_empty(), "group {group}; victim: one whose identity could not be deleted though its words give every key");
    }
}

fn deleted(id: &str) -> Result<(), Option<Known>> {
    app::register::change(|reg| app::identity::delete(reg, id, false)).map(|_| ()).map_err(|f| f.which())
}

fn there(at: &Address) -> bool {
    app::keybox::present(&app::places::key_slot(at)).expect("the vault reads")
}

fn turned_to_the_others() -> (String, String, Address) {
    super::vault_open();
    enrolled(C);
    let (other, id) = (enrolled(B), enrolled(A));
    let theirs = app::identity::derived_keys(&words(B)).expect("the other identity's keys")[0];
    turned(&id, Role::Judge, theirs);
    (other, id, theirs)
}

#[test]
fn deleting_an_identity_leaves_the_key_another_identity_stands_on() {
    if super::alone_in(module_path!(), "deleting_an_identity_leaves_the_key_another_identity_stands_on") {
        return;
    }
    let (other, id, theirs) = turned_to_the_others();
    assert_eq!(deleted(&id), Ok(()));
    assert!(there(&theirs), "victim: one who changed a seat to the key of their other identity here and then deleted the first: the other's judge key is gone");
    assert_eq!(deleted(&other), Ok(()));
    assert!(!there(&theirs), "the last one standing on it takes it along");
}

#[test]
fn deleting_the_keys_own_identity_leaves_it_to_the_seat_that_took_it() {
    if super::alone_in(module_path!(), "deleting_the_keys_own_identity_leaves_it_to_the_seat_that_took_it") {
        return;
    }
    let (other, _id, theirs) = turned_to_the_others();
    assert_eq!(deleted(&other), Ok(()));
    assert!(there(&theirs), "victim: a judge whose current key went with the identity it came from");
}

#[test]
fn words_written_down_do_not_let_go_of_a_key_they_do_not_give() {
    if super::alone_in(module_path!(), "words_written_down_do_not_let_go_of_a_key_they_do_not_give") {
        return;
    }
    super::vault_open();
    enrolled(C);
    let id = enrolled(A);
    let k = held(&[9; 32]);
    turned(&id, Role::Judge, k);
    assert_eq!(deleted(&id), Err(Some(Known::DeleteUnbacked)), "victim: one whose words are on paper and whose judge key is not in them");
    assert!(there(&k), "refused: nothing went");
    let dir = std::env::temp_dir().join(format!("gl-shared-key-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a folder");
    let file = |k: [u8; 32], name: &str| {
        let made = app::keystore::encrypt(&Secret::take(k).expect("a key"), "a long key file password", app::keystore::Params::standard(), 1_800_000_000).expect("a key file");
        let at = dir.join(name);
        std::fs::write(&at, &made.json).expect("written");
        at.display().to_string()
    };
    let elsewhere = file([8; 32], "another.json");
    app::register::change(|reg| app::identity::mark(reg, &id, false, true, Some(&elsewhere))).expect("on record");
    assert_eq!(deleted(&id), Err(Some(Known::DeleteUnbacked)), "a key file of another key is no way back to this one");
    let own = file([9; 32], "own.json");
    app::register::change(|reg| app::identity::mark(reg, &id, false, true, Some(&own))).expect("on record");
    assert_eq!(deleted(&id), Ok(()), "its own key file is");
    assert!(!there(&k));
    let _ = std::fs::remove_dir_all(&dir);
}


#[test]
fn the_command_line_does_not_take_a_change_of_key_for_a_ledger_handed_away() {
    if super::alone_in(module_path!(), "the_command_line_does_not_take_a_change_of_key_for_a_ledger_handed_away") {
        return;
    }
    use galeed::json::Value;
    super::vault_open();
    app::desk_port::install();
    enrolled(C);
    let first = Secret::take([5; 32]).expect("a key");
    let id = app::register::change(|reg| app::identity::add_existing(reg, &first, Role::Judge, true, "")).expect("imported with its key file").id;
    app::desk_port::taken_as(&id, "judge").expect("its seat is on the list");
    let k = held(&[9; 32]);
    let ledger = view().find(&id).and_then(|r| r.home(Role::Judge)).expect("its home").join("ledger");
    std::fs::create_dir_all(&ledger).expect("the ledger's folder");
    let text = |s: &str| Value::Str(s.to_string());
    let mint = |entry_type: &str, body: Vec<(&str, Value)>| {
        let body = Value::Obj(body.into_iter().map(|(k, v)| (k.to_string(), v)).collect());
        let key = galeed::cryptox::Privkey::from_bytes(&[5; 32]).expect("the key");
        let made = galeed_cli::v1::mint(galeed_cli::v1::Mint { key, root: id.clone(), dir: ledger.clone(), entry_type, body });
        assert_eq!(made.get("ok"), Some(&Value::Bool(true)), "{made:?}");
    };
    mint(galeed::body::GENESIS, vec![("statement_md", text("open"))]);
    mint(galeed::body::SUCCESSION, vec![("effective", Value::Int(3)), ("kind", text(galeed_cli::names::SUCCESSION_REASONS[0])), ("statement_md", text("rotate")), ("to", text(&k.hex()))]);
    turned(&id, Role::Judge, k);
    let gone = galeed_cli::vault_own::port().remove(&id);
    assert!(there(&k), "victim: a judge whose AI deletes the identity after a change of key: the current key has no file anywhere: {:?}", gone.is_ok());
    assert!(gone.is_err_and(|v| galeed::json::canonical_text(&v).contains("DELETE_UNBACKED")), "refused by name");
}
