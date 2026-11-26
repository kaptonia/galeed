#[cfg(target_os = "macos")]
pub const NOTIFIER: &str = "osascript";
#[cfg(target_os = "macos")]
const ARG_E: &str = "-e";

#[cfg(not(target_os = "macos"))]
pub const NOTIFIER: &str = "notify-send";

#[cfg(target_os = "macos")]
pub fn notifier(program: &str, title: &str, body: &str) -> std::process::Command {
    let script = format!("display notification {} with title {}", quoted(body), quoted(title));
    let mut c = std::process::Command::new(program);
    c.arg(ARG_E).arg(script);
    c
}

#[cfg(not(target_os = "macos"))]
pub fn notifier(program: &str, title: &str, body: &str) -> std::process::Command {
    let mut c = std::process::Command::new(program);
    c.arg(title).arg(body);
    c
}

#[cfg(target_os = "macos")]
pub fn quoted(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        if c == '\\' || c == '"' {
            out.push('\\');
        }
        out.push(if c == '\n' || c == '\r' { ' ' } else { c });
    }
    out.push('"');
    out
}

pub fn bare_title() -> bool {
    cfg!(target_os = "macos")
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    #[test]
    fn a_quote_or_a_newline_cannot_break_the_script() {
        assert_eq!(super::quoted(r#"他说"好""#), r#""他说\"好\"""#);
        assert_eq!(super::quoted("a\\b"), r#""a\\b""#);
        assert_eq!(super::quoted("两\n行"), r#""两 行""#, "换行换成空格:通知只一句话");
    }
}
