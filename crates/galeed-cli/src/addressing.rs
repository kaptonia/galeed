use galeed::cryptox;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AddressFault {
    Empty,
    Shape,
    NoChecksum,
    Checksum,
    Zero,
}

impl AddressFault {
    pub fn word(self) -> &'static str {
        match self {
            AddressFault::Empty => "empty",
            AddressFault::Shape => "shape",
            AddressFault::NoChecksum => "no-checksum",
            AddressFault::Checksum => "checksum",
            AddressFault::Zero => "zero",
        }
    }
}

pub fn checksum(lower40: &str) -> String {
    let h = cryptox::keccak256(lower40.as_bytes());
    let mut out = String::from("0x");
    for (i, ch) in lower40.chars().enumerate() {
        let nibble = (h[i / 2] >> if i % 2 == 0 { 4 } else { 0 }) & 0x0f;
        out.push(if ch.is_ascii_alphabetic() && nibble >= 8 { ch.to_ascii_uppercase() } else { ch });
    }
    out
}

pub fn read_address(raw: &str, strict: bool) -> Result<String, AddressFault> {
    let v = raw.trim();
    if v.is_empty() {
        return Err(AddressFault::Empty);
    }
    let body = v.strip_prefix("0x").filter(|b| b.len() == 40 && b.bytes().all(|c| c.is_ascii_hexdigit())).ok_or(AddressFault::Shape)?;
    let lowered = body.to_ascii_lowercase();
    let one_case = body == lowered || body == body.to_ascii_uppercase();
    if one_case {
        if strict && body.bytes().any(|c| c.is_ascii_alphabetic()) {
            return Err(AddressFault::NoChecksum);
        }
    } else if checksum(&lowered) != v {
        return Err(AddressFault::Checksum);
    }
    if lowered.bytes().all(|c| c == b'0') {
        return Err(AddressFault::Zero);
    }
    Ok(format!("0x{lowered}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_checksum_form_is_eip55s() {
        for a in ["0x5aAeb6053F3E94C9b9A09f33669435E7Ef1BeAed", "0xfB6916095ca1df60bB79Ce92cE3Ea74c37c5d359", "0xdbF03B407c01E7cD3CBea99509d93f8DDDC8C6FB", "0xD1220A0cf47c7B9Be7A2E6BA89F429762e7b9aDb"] {
            assert_eq!(checksum(&a[2..].to_ascii_lowercase()), a);
            assert_eq!(read_address(a, true).unwrap(), a.to_ascii_lowercase());
        }
    }

    #[test]
    fn an_address_reads_by_its_form() {
        let good = "0x5aAeb6053F3E94C9b9A09f33669435E7Ef1BeAed";
        let low = good.to_ascii_lowercase();
        let flipped = "0x5aAeb6053F3E94C9b9A09f33669435E7Ef1BeAeD";
        assert_eq!(read_address(&low, false).unwrap(), low);
        assert_eq!(read_address(&low, true), Err(AddressFault::NoChecksum));
        assert_eq!(read_address(flipped, false), Err(AddressFault::Checksum));
        assert_eq!(read_address(flipped, true), Err(AddressFault::Checksum));
        assert_eq!(read_address("0x0000000000000000000000000000000000000000", true), Err(AddressFault::Zero));
        assert_eq!(read_address("0x12", false), Err(AddressFault::Shape));
        assert_eq!(read_address("  ", false), Err(AddressFault::Empty));
    }
}
