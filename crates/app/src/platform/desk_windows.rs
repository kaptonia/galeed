use std::os::windows::process::CommandExt;

pub const NOTIFIER: &str = "powershell.exe";
const ARGS: [&str; 4] = ["-NoProfile", "-NonInteractive", "-STA", "-EncodedCommand"];
const NO_WINDOW: u32 = 0x0800_0000;
const UTF8_OUT: &str = "[Console]::OutputEncoding = [System.Text.Encoding]::UTF8; ";
const TOAST_APP_ID: &str = r"{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\WindowsPowerShell\v1.0\powershell.exe";

pub fn notifier(program: &str, title: &str, body: &str) -> std::process::Command {
    let script = format!(
        "{UTF8_OUT}$m = [Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime]; \
         $x = $m::GetTemplateContent([Windows.UI.Notifications.ToastTemplateType]::ToastText02); \
         $t = $x.GetElementsByTagName('text'); \
         [void]$t.Item(0).AppendChild($x.CreateTextNode({})); \
         [void]$t.Item(1).AppendChild($x.CreateTextNode({})); \
         $m::CreateToastNotifier({}).Show([Windows.UI.Notifications.ToastNotification]::new($x))",
        quoted(title),
        quoted(body),
        quoted(TOAST_APP_ID)
    );
    command(program, &script)
}

pub fn bare_title() -> bool {
    false
}

fn command(program: &str, script: &str) -> std::process::Command {
    let mut c = std::process::Command::new(program);
    c.args(ARGS).arg(encoded(script)).creation_flags(NO_WINDOW);
    c
}

pub fn quoted(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('\'');
    for c in s.chars() {
        match c {
            '\'' | '\u{2018}' | '\u{2019}' | '\u{201a}' | '\u{201b}' => {
                out.push(c);
                out.push(c);
            }
            '\n' | '\r' => out.push(' '),
            _ => out.push(c),
        }
    }
    out.push('\'');
    out
}

fn encoded(script: &str) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let bytes: Vec<u8> = script.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = chunk.iter().enumerate().fold(0u32, |n, (i, b)| n | (u32::from(*b) << (16 - 8 * i)));
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(char::from(ALPHABET[(n >> (18 - 6 * i) & 0x3f) as usize]));
            } else {
                out.push('=');
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_quote_or_a_newline_cannot_break_the_script() {
        assert_eq!(super::quoted("他说'好'"), "'他说''好'''");
        assert_eq!(super::quoted("a\u{2019}b"), "'a\u{2019}\u{2019}b'");
        assert_eq!(super::quoted("两\n行"), "'两 行'");
    }

    #[test]
    fn a_script_is_encoded_as_utf16le_base64() {
        assert_eq!(super::encoded("ab"), "YQBiAA==");
        assert_eq!(super::encoded("a"), "YQA=");
    }
}
