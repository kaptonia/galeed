use super::vault_open;
use app::action::{apply, Action, Applied};
use galeed_seal::ground::{Chain, Standing};

const REG: [u8; 20] = [0x11; 20];

fn shell_with_home(name: &str) -> (app::shell::Shell, std::path::PathBuf) {
    vault_open();
    let dir = std::env::temp_dir().join(format!("gl-chains-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let ctx = galeed_ui::egui::Context::default();
    let mut shell = app::shell::Shell::boot(galeed_ui::skin::dress(&ctx));
    let home = app::home::Home::open_or_create(&dir).expect("a home");
    shell.lock = Some(app::lock::take(&home).expect("the lock"));
    shell.home = Some(home);
    (shell, dir)
}

fn refused(a: Applied) -> String {
    match a {
        Applied::Trouble(f) => f.said().split([' ', ':']).next().unwrap_or_default().to_string(),
        other => panic!("refused by name: {other:?}"),
    }
}

#[test]
fn a_log_index_node_is_added_and_removed_beside_the_public_nodes_and_no_road_to_the_public_nodes_hands_it_out() {
    let (mut shell, dir) = shell_with_home("log-index");
    shell
        .commit_settings(|s| {
            s.put_write(31337, app::key::Address(REG), 0, vec!["http://127.0.0.1:1".into(), "http://127.0.0.1:2".into()]);
            s.put_chain(Chain::new(10, Standing::Watch, [0x22; 20], 0));
        })
        .expect("two chains");
    let url = "http://127.0.0.1:3/logs/x";
    assert!(matches!(apply(&mut shell, Action::AddLogIndex { chain: "31337".into(), url: url.into() }), Applied::LogIndexAdded { added: true, .. }));
    assert!(matches!(apply(&mut shell, Action::AddLogIndex { chain: "31337".into(), url: url.into() }), Applied::LogIndexAdded { added: false, .. }), "listed once");
    assert_eq!(shell.settings.chain(31337).map(|c| (c.log_indexes.clone(), c.nodes.len())), Some((vec![url.to_string()], 2)), "kept beside the public nodes, which are as they were");
    let g = shell.settings.ground();
    let public: Vec<String> = galeed_send::node::settings_nodes(&g).iter().chain(galeed_send::node::nodes_of(&g, 31337).iter()).chain(app::chainx::nodes_of(&shell.settings).iter()).map(|e| e.url.for_transport().to_string()).collect();
    assert!(!public.is_empty() && public.iter().all(|u| !u.contains("/logs/")), "no road to the public nodes hands out a log index node; victim: one whose receipts and balances are asked of a node that only reads logs: {public:?}");
    assert!(shell.endpoints.iter().all(|e| !e.url.for_transport().contains("/logs/")));
    assert!(app::chainx::chain_nodes(&g, 31337).iter().all(|u| !u.contains("/logs/")));
    assert_eq!(galeed_send::node::log_indexes_of(&g), vec![(31337, url.to_string())]);
    assert_eq!(refused(apply(&mut shell, Action::AddLogIndex { chain: "5".into(), url: url.into() })), "CHAIN_NOT_ADDED");
    assert_eq!(refused(apply(&mut shell, Action::AddLogIndex { chain: "31337".into(), url: "not a node".into() })), "SETTINGS_SHAPE");
    assert_eq!(refused(apply(&mut shell, Action::RemoveLogIndex { chain: "10".into(), url: url.into() })), "NOT_IN_LIST", "not listed on that chain: named as such, not as a malformed setting; victim: one who removes a node already gone and is sent to check how the address is written");
    assert_eq!(refused(apply(&mut shell, Action::RemoveLogIndex { chain: "31337".into(), url: "not a node".into() })), "SETTINGS_SHAPE", "an address that does not read is still a malformed setting");
    assert!(matches!(apply(&mut shell, Action::RemoveLogIndex { chain: "31337".into(), url: galeed_net::sayable(url) }), Applied::LogIndexRemoved { left: 0 }), "removed by the form the list shows; victim: one who copies the address the list says and cannot remove it");
    assert!(shell.settings.chain(31337).is_some_and(|c| c.log_indexes.is_empty() && c.nodes.len() == 2));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_old_home_on_a_preset_row_takes_its_log_index_node_on_opening_and_one_removed_stays_removed() {
    if super::alone_in(module_path!(), "an_old_home_on_a_preset_row_takes_its_log_index_node_on_opening_and_one_removed_stays_removed") {
        return;
    }
    vault_open();
    let dir = std::env::temp_dir().join(format!("gl-chains-old-index-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let row = app::deploy::named("mainnet").expect("the mainnet row");
    let public = galeed_chain::deploy::ROWS.iter().find(|r| r.name == row.name).expect("the deploy row").nodes[0];
    let (own, theirs) = (dir.join("own"), dir.join("public"));
    for (at, nodes) in [(&dir, vec![public.to_string()]), (&own, vec!["http://127.0.0.1:9".to_string()]), (&theirs, vec!["https://own.example".to_string()])] {
        let h = app::home::Home::open_or_create(at).expect("a home");
        let mut s = app::settings::Settings::read(&h).expect("reads");
        s.chains = vec![Chain { nodes, ..Chain::new(row.chain_id, Standing::Write, row.registry_address().0, row.from_block) }];
        s.write(&h).expect("a home written before log index nodes");
    }
    let indexes = |shell: &app::shell::Shell| shell.settings.chain(row.chain_id).map(|c| c.log_indexes.clone()).unwrap_or_default();
    let shell = opened_test_home(&dir);
    assert_eq!(indexes(&shell), vec![row.log_indexes[0].to_string()], "opened, the old home takes the row's log index node; victim: one whose wide log reads the public nodes refuse");
    assert_eq!(shell.settings.chain(row.chain_id).map(|c| c.nodes.clone()), Some(vec![public.to_string()]), "its public nodes as they were");
    let on_disk = app::settings::Settings::read(shell.home.as_ref().expect("a home")).expect("reads");
    assert_eq!(on_disk.chain(row.chain_id).map(|c| c.log_indexes.clone()), Some(vec![row.log_indexes[0].to_string()]), "kept on disk");
    drop(shell);
    let mut shell = opened_test_home(&dir);
    assert_eq!(indexes(&shell), vec![row.log_indexes[0].to_string()], "taken once");
    let read = |shell: &app::shell::Shell| app::chainx::log_indexes_of(&shell.settings).into_iter().map(|(_, u)| u).collect::<Vec<_>>();
    assert_eq!(read(&shell), vec![row.log_indexes[0].to_string()], "read while the chain reads a public node");
    let put = |shell: &mut app::shell::Shell, nodes: Vec<String>| shell.commit_settings(|s| if let Some(c) = s.chain_mut(row.chain_id) { c.nodes = nodes }).expect("saved");
    put(&mut shell, vec!["http://127.0.0.1:9".into()]);
    assert!(read(&shell).is_empty(), "the public nodes all the owner's: the seeded log index node is not read; victim: one on a fork whose own anchors would read as not on chain");
    assert_eq!(indexes(&shell), vec![row.log_indexes[0].to_string()], "and still listed");
    let hand = "http://127.0.0.1:11/logs";
    assert!(matches!(apply(&mut shell, Action::AddLogIndex { chain: row.chain_id.to_string(), url: hand.into() }), Applied::LogIndexAdded { added: true, .. }));
    assert_eq!(read(&shell), vec![hand.to_string()], "one added by hand is read");
    assert!(matches!(apply(&mut shell, Action::RemoveLogIndex { chain: row.chain_id.to_string(), url: hand.into() }), Applied::LogIndexRemoved { left: 1 }));
    put(&mut shell, vec![public.to_string()]);
    assert_eq!(read(&shell), vec![row.log_indexes[0].to_string()], "a public node put back: read again");
    assert!(matches!(apply(&mut shell, Action::RemoveLogIndex { chain: row.chain_id.to_string(), url: row.log_indexes[0].into() }), Applied::LogIndexRemoved { left: 0 }));
    drop(shell);
    let shell = opened_test_home(&dir);
    assert!(indexes(&shell).is_empty(), "one the owner removed is not put back at the next opening; victim: one whose removal is undone each time");
    drop(shell);
    let shell = opened_test_home(&own);
    assert!(indexes(&shell).is_empty(), "a home reading through nodes on this machine alone takes none; victim: one on a local fork whose logs would come from the real chain");
    drop(shell);
    let mut shell = opened_test_home(&theirs);
    assert_eq!(indexes(&shell), vec![row.log_indexes[0].to_string()], "a home reading a known chain through its own public node takes it too; victim: one whose node refuses a wide log read");
    assert!(matches!(apply(&mut shell, Action::RemoveLogIndex { chain: row.chain_id.to_string(), url: row.log_indexes[0].into() }), Applied::LogIndexRemoved { left: 0 }));
    drop(shell);
    let shell = opened_test_home(&theirs);
    assert!(indexes(&shell).is_empty(), "and one removed there stays removed");
    drop(shell);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_old_home_on_the_nodes_it_was_shipped_with_reads_through_todays_from_its_first_opening_and_what_its_owner_sets_after_stays() {
    if super::alone_in(module_path!(), "an_old_home_on_the_nodes_it_was_shipped_with_reads_through_todays_from_its_first_opening_and_what_its_owner_sets_after_stays") {
        return;
    }
    vault_open();
    let base = std::env::temp_dir().join(format!("gl-chains-shipped-nodes-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let (sepolia, op) = (app::deploy::named("sepolia").expect("a row"), app::deploy::named("op-mainnet").expect("a row"));
    let shipped = |id: u64| galeed_chain::deploy::SHIPPED.iter().find(|(c, _)| *c == id).map(|(_, t)| t.iter().map(|x| x.to_string()).collect::<Vec<_>>()).expect("a table shipped before");
    let today = |d: &app::deploy::Deployment| d.nodes.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    let laid = |d: &app::deploy::Deployment, standing, nodes: Vec<String>| galeed_seal::ground::Chain { nodes, ..galeed_seal::ground::Chain::new(d.chain_id, standing, d.registry_address().0, d.from_block) };
    let own = vec!["https://own.example".to_string()];
    let write = |at: &std::path::Path, chains: Vec<galeed_seal::ground::Chain>| {
        let h = app::home::Home::open_or_create(at).expect("a home");
        let mut s = app::settings::Settings::read(&h).expect("reads");
        s.chains = chains;
        s.write(&h).expect("a home written by an older version");
    };
    let nodes = |s: &app::settings::Settings, id: u64| s.chain(id).map(|c| c.nodes.clone()).unwrap_or_default();
    let specs = |list: Vec<String>| list.iter().map(|u| format!("{}={u}", sepolia.chain_id)).collect::<Vec<_>>().join(" ");
    let dir = base.join("shipped");
    write(&dir, vec![laid(sepolia, Standing::Write, shipped(sepolia.chain_id)), laid(op, Standing::Watch, own.clone())]);
    let shell = opened_test_home(&dir);
    assert_eq!(nodes(&shell.settings, sepolia.chain_id), today(sepolia), "opened, the old home is on today's table; victim: one whose reads wait on a node that answers nothing");
    let asked: Vec<String> = shell.endpoints.iter().filter(|e| e.chain == sepolia.chain_id).map(|e| e.url.for_transport().to_string()).collect();
    assert_eq!(asked, today(sepolia), "and asks it from this opening on");
    assert_eq!(nodes(&shell.settings, op.chain_id), own, "a chain on the owner's own nodes is as it was");
    let on_disk = app::settings::Settings::read(shell.home.as_ref().expect("a home")).expect("reads");
    assert_eq!(nodes(&on_disk, sepolia.chain_id), today(sepolia), "kept on disk");
    drop(shell);
    for after in [today(sepolia)[..2].to_vec(), shipped(sepolia.chain_id)] {
        let mut shell = opened_test_home(&dir);
        assert!(!matches!(apply(&mut shell, Action::SetEndpoints { specs: specs(after.clone()) }), Applied::Trouble(_)), "the owner sets them");
        drop(shell);
        let shell = opened_test_home(&dir);
        assert_eq!(nodes(&shell.settings, sepolia.chain_id), after, "left as set; victim: one whose change is undone at each opening");
        drop(shell);
    }
    let dir = base.join("own-then-old");
    write(&dir, vec![laid(sepolia, Standing::Write, own.clone())]);
    let mut shell = opened_test_home(&dir);
    assert!(!matches!(apply(&mut shell, Action::SetEndpoints { specs: specs(shipped(sepolia.chain_id)) }), Applied::Trouble(_)), "nodes typed that are the old table's");
    drop(shell);
    let shell = opened_test_home(&dir);
    assert_eq!(nodes(&shell.settings, sepolia.chain_id), shipped(sepolia.chain_id), "typed by the owner, so theirs");
    drop(shell);
    let _ = std::fs::remove_dir_all(&base);
}

fn opened_test_home(dir: &std::path::Path) -> app::shell::Shell {
    let ctx = galeed_ui::egui::Context::default();
    let mut shell = app::shell::Shell::boot(galeed_ui::skin::dress(&ctx));
    super::seated(&mut shell, dir);
    answers!(apply(&mut shell, Action::OpenHome { root: dir.display().to_string() }), Applied::Homed { .. });
    shell
}

#[test]
fn a_preset_node_written_another_way_is_the_preset_node_for_its_log_index() {
    let d = app::deploy::KNOWN.iter().find(|d| !d.log_indexes.is_empty() && galeed_chain::deploy::ROWS.iter().any(|r| r.chain_id == d.chain_id)).expect("a preset row with a log index");
    let node = galeed_chain::deploy::ROWS.iter().find(|r| r.chain_id == d.chain_id).and_then(|r| r.nodes.iter().find(|n| n.starts_with("https://"))).expect("an https public node of the preset table");
    let rest = node.trim_start_matches("https://");
    let (host, path) = rest.split_at(rest.find(['/', '?', '#']).unwrap_or(rest.len()));
    for written in [format!("https://{}{path}", host.to_ascii_uppercase()), format!("https://{host}:443{path}")] {
        let mut c = galeed_seal::ground::Chain::new(d.chain_id, galeed_seal::ground::Standing::Watch, d.registry_address().0, d.from_block);
        c.nodes = vec![written.clone()];
        assert!(app::own::seed_log_indexes(&mut c), "{written}: an old home opened gets the preset log index node row");
        let url = d.log_indexes[0];
        assert!(c.log_indexes.iter().any(|u| u == url), "{written}: {:?}", c.log_indexes);
        assert!(app::chainx::log_index_in_use(&c, url), "{written}: listed as in use, as reads use it; victim: one told the log index node is unused while it is used");
    }
}

fn set_of(s: &app::settings::Settings) -> Vec<(u64, Standing)> {
    s.chains.iter().map(|c| (c.chain_id, c.standing)).collect()
}

#[test]
fn a_new_home_is_made_on_the_chain_it_writes_alone_and_nothing_stands_half_added() {
    for row in [app::deploy::named(app::deploy::DEFAULT).expect("the main row"), app::deploy::test_row().expect("the test row")] {
        let (mut shell, dir) = shell_with_home(&format!("alone-{}", row.name));
        let got = apply(&mut shell, Action::ChooseNetwork { name: row.name.into() });
        assert!(matches!(got, Applied::NetworkChosen { .. }), "{}: {got:?}", row.name);
        assert_eq!(set_of(&shell.settings), vec![(row.chain_id, Standing::Write)], "{}: victim: a new home whose preset stands half-added, so that no other chain can be added until it is carried", row.name);
        assert_eq!(shell.settings.test_mode(), app::deploy::is_test_row(row.name), "{}", row.name);
        drop(shell);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn a_rooted_home_with_no_writing_chain_choosing_the_test_row_takes_test_mode_as_a_new_home_does() {
    let (mut shell, dir) = shell_with_home("rooted-test");
    shell.rooted = true;
    let test = app::deploy::test_row().expect("the test row");
    let got = apply(&mut shell, Action::ChooseNetwork { name: test.name.into() });
    assert!(matches!(got, Applied::NetworkChosen { .. }), "{got:?}");
    assert!(shell.settings.test_mode() && shell.settings.chain_id() == Some(test.chain_id), "victim: one whose ledger came before its network, meaning to test and writing to Sepolia outside test mode");
    drop(shell);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_old_main_home_with_one_chain_keeps_one_chain_on_opening() {
    if super::alone_in(module_path!(), "an_old_main_home_with_one_chain_keeps_one_chain_on_opening") {
        return;
    }
    vault_open();
    let dir = std::env::temp_dir().join(format!("gl-chains-old-main-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let main = app::deploy::named(app::deploy::DEFAULT).expect("the main row");
    {
        let h = app::home::Home::open_or_create(&dir).expect("a home");
        let mut s = app::settings::Settings::read(&h).expect("reads");
        s.put_write(main.chain_id, main.registry_address(), main.from_block, vec!["http://127.0.0.1:9".into()]);
        s.network = Some(main.name.to_string());
        s.write(&h).expect("an old main home: mainnet alone");
    }
    for _ in 0..2 {
        let shell = opened_test_home(&dir);
        assert_eq!(set_of(&shell.settings), vec![(main.chain_id, Standing::Write)], "guards a main home from before left as it was; victim: one who finds a chain added that was never asked for");
        drop(shell);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_home_with_no_ledger_watching_sepolia_takes_the_test_row_with_sepolia_its_writing_chain() {
    let (mut shell, dir) = shell_with_home("watch-sepolia-test");
    let test = app::deploy::test_row().expect("the test row");
    shell.commit_settings(|s| s.put_chain(Chain::new(test.chain_id, Standing::Watch, test.registry_address().0, test.from_block))).expect("Sepolia watched");
    assert!(matches!(apply(&mut shell, Action::ChooseNetwork { name: test.name.into() }), Applied::NetworkChosen { .. }), "victim: one watching Sepolia refused the test row whose writing chain it is");
    assert!(shell.settings.test_mode() && shell.settings.chain_id() == Some(test.chain_id));
    let mut set = set_of(&shell.settings);
    set.sort();
    assert_eq!(set, vec![(test.chain_id, Standing::Write)], "the watched row turned writing, no second row");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_home_already_in_test_mode_choosing_the_test_row_again_moves_nothing() {
    if super::alone_in(module_path!(), "a_home_already_in_test_mode_choosing_the_test_row_again_moves_nothing") {
        return;
    }
    let (mut shell, dir) = shell_with_home("test-again");
    let test = app::deploy::test_row().expect("the test row");
    assert!(matches!(apply(&mut shell, Action::ChooseNetwork { name: test.name.into() }), Applied::NetworkChosen { .. }));
    shell.commit_settings(|s| s.put_chain(Chain::new(31_337, Standing::Watch, [0x22; 20], 0))).expect("a chain of its own, as test mode lets it");
    let before = shell.settings.clone();
    for name in [test.name] {
        let got = apply(&mut shell, Action::ChooseNetwork { name: name.into() });
        assert!(matches!(got, Applied::NetworkChosen { filled: true, .. }), "{name}: victim: one who walks the setup again before opening a ledger and is told to remove the chain test mode just let them add: {got:?}");
        assert!(shell.settings.chains == before.chains && shell.settings.test_mode(), "{name}: nothing moves");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
