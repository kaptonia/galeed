use crate::codes::{Code, Trouble};

impl Code {
    pub const ALL: [Code; 9] = [Code::Conflict, Code::TooLarge, Code::Absent, Code::Unreadable, Code::NotAFile, Code::BadName, Code::NotADirectory, Code::Unaccounted, Code::Io];
}

impl Trouble {
    pub fn unreadable(name: impl Into<String>, said: impl Into<String>) -> Self {
        Trouble { code: Code::Unreadable, names: vec![name.into()], size: None, cap: None, said: Some(said.into()) }
    }

    pub fn face(&self) -> galeed::json::Value {
        use galeed::json::Value;
        let mut m = vec![("code".to_string(), Value::Str(self.code.as_str().to_string()))];
        if !self.names.is_empty() {
            m.push(("names".to_string(), Value::Arr(self.names.iter().map(|n| Value::Str(n.clone())).collect())));
        }
        if let Some(s) = self.size {
            m.push(("size".to_string(), Value::Int(s as u64)));
        }
        if let Some(c) = self.cap {
            m.push(("cap".to_string(), Value::Int(c as u64)));
        }
        if let Some(s) = &self.said {
            m.push(("said".to_string(), Value::Str(s.clone())));
        }
        Value::Obj(m)
    }
}

impl std::fmt::Display for Trouble {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.code.as_str())?;
        if !self.names.is_empty() {
            write!(f, " {}", self.names.join(" "))?;
        }
        if let (Some(s), Some(c)) = (self.size, self.cap) {
            write!(f, " {s}>{c}")?;
        }
        if let Some(s) = &self.said {
            write!(f, ": {s}")?;
        }
        Ok(())
    }
}
