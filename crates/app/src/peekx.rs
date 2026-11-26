#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Ask {
    Landing { dir: String },
}

impl Ask {
    pub fn which(&self) -> u8 {
        match self {
            Ask::Landing { .. } => 4,
        }
    }
}

#[derive(Clone, Debug)]
pub enum Got {
    Landing(crate::home::Chosen),
}

pub fn read(ask: &Ask) -> Got {
    match ask {
        Ask::Landing { dir } => Got::Landing(crate::home::choose(&crate::home::Kind::Home, std::path::Path::new(dir))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ask_reads_its_own_input() {
        let dir = std::env::temp_dir().join(format!("gd-peek-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("empty")).expect("a folder");
        let empty = dir.join("empty").display().to_string();
        assert!(matches!(read(&Ask::Landing { dir: empty.clone() }), Got::Landing(c) if c.at == dir.join("empty")));
        assert_eq!(Ask::Landing { dir: empty.clone() }, Ask::Landing { dir: empty });
        let _ = std::fs::remove_dir_all(&dir);
    }
}
