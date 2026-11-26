pub const BOOK_SALT_WORDS: &str = "galeed/succession-book";

pub const BOOK_INIT_HASH: &str = "0x711aec6ad1a23808653588aeae574e048be00bbefd513646ed6785e4e465a397";

pub fn create2(deployer: &[u8; 20], salt: &[u8; 32], init: &[u8]) -> [u8; 20] {
    let mut b = vec![0xffu8];
    b.extend_from_slice(deployer);
    b.extend_from_slice(salt);
    b.extend_from_slice(&galeed::cryptox::keccak256(init));
    let h = galeed::cryptox::keccak256(&b);
    let mut a = [0u8; 20];
    a.copy_from_slice(&h[12..]);
    a
}

pub fn book_salt() -> [u8; 32] {
    galeed::cryptox::keccak256(BOOK_SALT_WORDS.as_bytes())
}

pub fn book_checked(init: &[u8], deployer: &[u8; 20], want: &str) -> Result<(), String> {
    let init_hash = galeed::hexform::encode(&galeed::cryptox::keccak256(init));
    if init_hash != BOOK_INIT_HASH {
        return Err(format!("succession book init code hash {init_hash} is not the family's {BOOK_INIT_HASH}: nothing sent"));
    }
    let at = galeed::hexform::encode(&create2(deployer, &book_salt(), init));
    if !at.eq_ignore_ascii_case(want) {
        return Err(format!("succession book address {at} is not the family's {want}: nothing sent"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_book_not_the_familys_or_landing_elsewhere_is_refused_before_sending() {
        let deployer = [0x4eu8; 20];
        let err = book_checked(b"not the book", &deployer, "0x3db7c505dd25361f1a66f6c5bd96b48df27f668c").unwrap_err();
        assert!(err.contains("init code hash"), "{err}");
        let init = b"some code";
        let at = galeed::hexform::encode(&create2(&deployer, &book_salt(), init));
        assert_ne!(at, galeed::hexform::encode(&create2(&[0x4fu8; 20], &book_salt(), init)), "the deployer moves the address");
        assert_ne!(at, galeed::hexform::encode(&create2(&deployer, &[0u8; 32], init)), "the salt moves the address");
    }
}
