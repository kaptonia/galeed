#[cfg(unix)]
#[path = "desk_unix.rs"]
mod unix;
#[cfg(unix)]
use unix as imp;

#[cfg(windows)]
#[path = "desk_windows.rs"]
mod windows;
#[cfg(windows)]
use windows as imp;

use std::path::{Path, PathBuf};

pub const EXIT_NO_HOME: i32 = 2;

#[cfg(not(test))]
pub fn home() -> PathBuf {
    super::home_dir().filter(|h| h.is_absolute()).unwrap_or_else(|| stop(&std::io::Error::new(std::io::ErrorKind::NotFound, "home: the system names no home directory for this user")))
}

#[cfg(not(test))]
pub fn app_data_place() -> PathBuf {
    super::app_data_dir(&home())
}

#[cfg(test)]
pub fn home() -> PathBuf {
    let d = std::env::temp_dir().join(format!("galeed-app-test-home-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&d);
    d
}

#[cfg(test)]
pub fn app_data_place() -> PathBuf {
    home()
}

#[cfg_attr(test, allow(dead_code))]
fn stop(e: &std::io::Error) -> ! {
    eprintln!("{}: {e}", galeed_cli::names::BINARY);
    std::process::exit(EXIT_NO_HOME)
}

pub fn default_data_dir_in(app_data: &Path) -> PathBuf {
    galeed_os::places::dir_in(app_data, galeed_os::LAYOUT)
}

pub fn default_data_dir() -> PathBuf {
    default_data_dir_in(&app_data_place())
}

pub fn machine_file_in(app_data: &Path) -> PathBuf {
    galeed_os::places::machine_file_in(app_data, galeed_os::LAYOUT)
}

pub fn machine_file() -> PathBuf {
    machine_file_in(&app_data_place())
}

#[cfg(not(test))]
pub fn documents_dir() -> PathBuf {
    galeed_os::documents_dir().unwrap_or_else(home)
}

#[cfg(test)]
pub fn documents_dir() -> PathBuf {
    let d = home().join("Documents");
    let _ = std::fs::create_dir_all(&d);
    d
}

pub fn temp_dir() -> PathBuf {
    std::env::temp_dir()
}

pub const NOTIFIER: &str = imp::NOTIFIER;

pub const NOTIFY_FILE_ENV: &str = "GALEED_DESK_NOTIFY_FILE";

pub const NOTIFY_FILE: &str = "notify.log";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Notifier {
    Program(String),
    File(PathBuf),
}

static STAND_IN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn stand_in_notifier() {
    STAND_IN.store(true, std::sync::atomic::Ordering::SeqCst);
}

pub fn notifier(data: &Path) -> Notifier {
    chosen(data, std::env::var_os(NOTIFY_FILE_ENV), STAND_IN.load(std::sync::atomic::Ordering::SeqCst))
}

fn chosen(data: &Path, named: Option<std::ffi::OsString>, stand_in: bool) -> Notifier {
    match named.filter(|p| !p.is_empty()) {
        Some(p) => Notifier::File(PathBuf::from(p)),
        None if stand_in => Notifier::File(data.join(NOTIFY_FILE)),
        None => system(data),
    }
}

pub const SYSTEM_NOTIFIER: &str = "system-notifier";

#[cfg(feature = "system-notifier")]
fn system(_: &Path) -> Notifier {
    Notifier::Program(NOTIFIER.to_string())
}

#[cfg(not(feature = "system-notifier"))]
fn system(data: &Path) -> Notifier {
    Notifier::File(data.join(NOTIFY_FILE))
}

pub fn notify(to: &Notifier, title: &str, body: &str) -> Result<(), String> {
    match to {
        Notifier::Program(program) => {
            let out = bounded(imp::notifier(program, title, body), NOTIFY_WAIT)?;
            if out.status.success() {
                return Ok(());
            }
            Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
        }
        Notifier::File(path) => {
            use std::io::{Seek, Write};
            let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
            let line = format!("{at}\t{}\t{}\n", one_line(title), one_line(body));
            if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
                std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
            }
            let mut o = galeed_os::Options::new();
            o.create(true).write(true);
            galeed_os::owner_only(&mut o);
            let mut f = o.open(path).map_err(|e| e.to_string())?;
            f.seek(std::io::SeekFrom::End(0)).map_err(|e| e.to_string())?;
            f.write_all(line.as_bytes()).map_err(|e| e.to_string())
        }
    }
}

fn one_line(s: &str) -> String {
    s.chars().map(|c| if matches!(c, '\n' | '\r' | '\t') { ' ' } else { c }).collect()
}

pub const NOTIFY_WAIT: std::time::Duration = std::time::Duration::from_secs(10);

fn bounded(mut cmd: std::process::Command, wait: std::time::Duration) -> Result<std::process::Output, String> {
    use std::io::Read;
    let mut child = galeed_os::spawn(cmd.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped())).map_err(|e| e.to_string())?;
    let drain = |pipe: Option<Box<dyn Read + Send>>| {
        crate::desk_task::start_named(&crate::desk_task::Kind::Drain.as_str(), move || {
            let mut out = Vec::new();
            if let Some(mut p) = pipe {
                let _ = p.read_to_end(&mut out);
            }
            out
        })
    };
    let drained = drain(child.stdout.take().map(|p| Box::new(p) as Box<dyn Read + Send>))
        .and_then(|out| drain(child.stderr.take().map(|p| Box::new(p) as Box<dyn Read + Send>)).map(|err| (out, err)));
    let (out, err) = match drained {
        Ok(both) => both,
        Err(e) => {
            let _ = child.kill();
            let _ = child.wait();
            return Err(e.to_string());
        }
    };
    let until = std::time::Instant::now() + wait;
    let status = loop {
        match child.try_wait().map_err(|e| e.to_string())? {
            Some(status) => break status,
            None if std::time::Instant::now() >= until => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("{:?} gave no answer in {}s", cmd.get_program(), wait.as_secs()));
            }
            None => std::thread::sleep(std::time::Duration::from_millis(20)),
        }
    };
    Ok(std::process::Output { status, stdout: out.join().unwrap_or_default(), stderr: err.join().unwrap_or_default() })
}

pub fn bare_title() -> bool {
    imp::bare_title()
}

pub fn is_sidecar(name: &str) -> bool {
    galeed_store::places::is_sidecar(name)
}

#[cfg(test)]
mod notifier_tests {
    use super::*;

    #[cfg(not(feature = "system-notifier"))]
    #[test]
    fn without_the_release_feature_the_notifier_never_answers_a_program() {
        let data = std::path::Path::new("/nonexistent-data");
        for named in [None, Some(std::ffi::OsString::new()), Some("/x/notes.log".into())] {
            for stand_in in [false, true] {
                assert!(matches!(chosen(data, named.clone(), stand_in), Notifier::File(_)), "{named:?} {stand_in}");
            }
        }
        assert!(matches!(notifier(data), Notifier::File(_)));
        let src = include_str!("desk.rs");
        let code = src.split("#[cfg(test)]\nmod notifier_tests").next().unwrap_or_default();
        assert_eq!(code.matches(&format!("Notifier::{}(", "Program")).count(), 2, "真程序只在 notify 读它与 system 造它两处");
        assert!(code.contains(&format!("#[cfg(feature = \"{SYSTEM_NOTIFIER}\")]\nfn system(")), "造真程序那一处只在发布 feature 下编");
    }

    #[test]
    fn the_notifier_is_chosen_in_one_place_and_the_stand_in_writes_a_line() {
        let data = std::env::temp_dir().join(format!("galeed-app-notifier-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        let named = data.join("named").join("notes.log");
        let system = if cfg!(feature = "system-notifier") { Notifier::Program(NOTIFIER.to_string()) } else { Notifier::File(data.join(NOTIFY_FILE)) };
        assert_eq!(chosen(&data, None, false), system, "两样都没有:发布件才是真程序,余者替身档");
        assert_eq!(chosen(&data, Some("".into()), false), system, "空值不算指了档");
        assert_eq!(chosen(&data, Some(named.clone().into()), false), Notifier::File(named.clone()), "环境变量即替身档");
        assert_eq!(chosen(&data, Some(named.clone().into()), true), Notifier::File(named.clone()));
        assert_eq!(chosen(&data, None, true), Notifier::File(data.join(NOTIFY_FILE)), "门起的进程缺省即替身档");
        let to = chosen(&data, None, true);
        notify(&to, "题\n目", "一句\t话").unwrap();
        notify(&to, "t", "b").unwrap();
        let Notifier::File(path) = to else { unreachable!() };
        let text = std::fs::read_to_string(&path).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 2);
        assert!(lines[0].ends_with("\t题 目\t一句 话"), "{}", lines[0]);
        assert!(galeed_os::is_owner_only(&path).unwrap(), "替身档只本人可读");
        let _ = std::fs::remove_dir_all(&data);
    }
}
