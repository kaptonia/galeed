pub fn is_kit_path(p: &str) -> bool {
    let b = p.as_bytes();
    if b.is_empty() || b.len() > 1024 || b[0] == b'/' {
        return false;
    }
    p.split('/').all(|seg| {
        let s = seg.as_bytes();
        !s.is_empty() && s.len() <= 255 && seg != "." && seg != ".." && s[0] != b'-' && s.iter().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'.' | b'_' | b'-'))
    })
}

#[cfg(test)]
mod tests {
    use super::is_kit_path;

    #[test]
    fn a_kit_path_is_read_by_its_segments() {
        for ok in ["manifest.json", "entries/0a.gl1", "files/a_b-c.txt"] {
            assert!(is_kit_path(ok), "{ok}");
        }
        let long = "a".repeat(256);
        for bad in ["", "/abs", "a//b", "./a", "a/../b", "-a", "A.txt", "a b", &long] {
            assert!(!is_kit_path(bad), "{bad}");
        }
        assert!(!is_kit_path(&"a/".repeat(600)), "past 1024 bytes");
    }
}
