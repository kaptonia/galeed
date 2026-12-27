use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, Once};

pub const PIN: &str = "49285037";

static TURN: Mutex<()> = Mutex::new(());

pub type Turn = MutexGuard<'static, ()>;

pub fn turn() -> Turn {
    TURN.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn stations(_held: &Turn, directory: &str, inbox: &str, files: &str) {
    let one = |x: &str| vec![x.to_string()];
    galeed_casepost::table::set_stations(Some(galeed_casepost::table::Stations { directory: one(directory), inbox: one(inbox), files: one(files) }));
}

pub fn no_station(held: &Turn) {
    stations(held, "ws://127.0.0.1:1", "ws://127.0.0.1:1", "http://127.0.0.1:2");
}

fn machine() -> PathBuf {
    let t = std::env::temp_dir();
    let base = if t.as_os_str().len() <= 40 { t } else { PathBuf::from("/tmp") };
    base.join(format!("gd-desk-bench-{}", std::process::id()))
}

pub fn vault(entropy: &[u8], seat: &'static str) -> (MutexGuard<'static, ()>, PathBuf, String) {
    let (guard, data) = empty();
    crate::kept::forget();
    crate::keybox::set_pin(PIN).expect("这一趟的库设得了口令");
    let address = galeed_cli::vault_own::port().add_words(entropy, seat, "", 1).expect("词身份进得了库");
    on_first_row(&data, &address);
    (guard, data, address)
}

pub fn on_first_row(data: &std::path::Path, address: &str) {
    let Some(home) = crate::endpoints::family_home(data, address) else { return };
    let mut s = crate::settings::Settings::read(&home).ok().expect("这一席的家设置读得");
    s.put_write(galeed_cli::chain::first().id, crate::key::Address(galeed_cli::chain::registry_bytes()), 0, Vec::new());
    s.write(&home).ok().expect("这一席的家设置写得");
}

#[allow(unsafe_code)]
#[used]
#[cfg_attr(target_os = "macos", unsafe(link_section = "__DATA,__mod_init_func"))]
#[cfg_attr(target_os = "linux", unsafe(link_section = ".init_array"))]
#[cfg_attr(windows, unsafe(link_section = ".CRT$XCU"))]
static PLACE_FIRST: extern "C" fn() = {
    extern "C" fn first() {
        place();
    }
    first
};

pub fn place() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        crate::places::set(crate::places::Places { key_account: crate::places::ACCOUNT.to_string(), machine_dir: Some(machine()), user_home: None });
        assert!(crate::keybox::set_light_kdf(None), "测试进程的轻钥派生只设一次,且在任何派生之前");
        super::install();
        crate::kept::count_disk();
    });
    assert_eq!(crate::places::get().machine_dir.as_deref(), Some(machine().as_path()), "测试进程的地点没落在临时机器目录,不往下做");
}

pub fn empty() -> (MutexGuard<'static, ()>, PathBuf) {
    let guard = TURN.lock().unwrap_or_else(|e| e.into_inner());
    crate::lang::set(crate::lang::Lang::Zh);
    place();
    crate::keybox::lock();
    crate::local::forget_labels();
    let data = machine();
    let _ = std::fs::remove_dir_all(&data);
    std::fs::create_dir_all(&data).expect("临时机器目录建得了");
    (guard, data)
}
