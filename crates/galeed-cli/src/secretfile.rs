pub struct Secret(String);

impl Secret {
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl Drop for Secret {
    fn drop(&mut self) {
        galeed_os::wipe_string(&mut self.0);
    }
}

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Secret({} bytes)", self.0.len())
    }
}

pub fn read(path: &std::path::Path) -> Result<Secret, crate::cmd::Misuse> {
    let mut bytes = crate::cmd::secret_file(path.as_os_str())?;
    let cut = if bytes.ends_with(b"\r\n") {
        2
    } else if bytes.ends_with(b"\n") {
        1
    } else {
        0
    };
    let keep = bytes.len() - cut;
    bytes[keep..].fill(0);
    bytes.truncate(keep);
    match String::from_utf8(bytes) {
        Ok(text) => Ok(Secret(text)),
        Err(e) => {
            let mut b = e.into_bytes();
            galeed_os::wipe(&mut b);
            Err(crate::cmd::Misuse::new(crate::codes::Reason::Key, crate::out::typed(&path.display().to_string()), crate::out::Said::NotUtf8))
        }
    }
}

pub fn need(path: &str) -> Secret {
    match read(std::path::Path::new(path)) {
        Ok(s) => s,
        Err(m) => crate::out::misuse(m.reason, m.subject, m.said),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_passcode_file_is_read_owner_only_with_one_line_end_off() {
        let d = std::env::temp_dir().join(format!("galeed-secretfile-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let put = |name: &str, bytes: &[u8]| {
            let p = d.join(name);
            let mut o = galeed_os::Options::new();
            o.write(true).create_new(true);
            std::io::Write::write_all(&mut galeed_os::owner_only(&mut o).open(&p).unwrap(), bytes).unwrap();
            p.display().to_string()
        };
        assert_eq!(super::read(std::path::Path::new(&put("one", b"49285037\n"))).unwrap().expose(), "49285037", "one line end off");
        assert_eq!(super::read(std::path::Path::new(&put("crlf", b"pass\r\n"))).unwrap().expose(), "pass");
        assert_eq!(super::read(std::path::Path::new(&put("two", b"pass\n\n"))).unwrap().expose(), "pass\n", "only one");
        assert!(super::read(std::path::Path::new(&put("bad", &[0xff, 0xfe]))).is_err(), "not UTF-8: refused");
        #[cfg(unix)]
        {
            let open = d.join("open");
            std::fs::write(&open, b"pass").unwrap();
            std::fs::set_permissions(&open, std::os::unix::fs::PermissionsExt::from_mode(0o644)).unwrap();
            assert!(super::read(&open).is_err(), "readable by others: refused; victim: a passcode another account can read");
        }
        let _ = std::fs::remove_dir_all(&d);
    }
}
