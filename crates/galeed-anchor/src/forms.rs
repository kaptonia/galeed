#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unfit {
    Empty,
    Over { carried: usize },
}

pub fn fits(entries: &[Vec<u8>]) -> Result<(), Unfit> {
    if entries.is_empty() {
        return Err(Unfit::Empty);
    }
    let sizes: Vec<usize> = entries.iter().map(Vec::len).collect();
    match galeed_chain::send::batch_len(&sizes) {
        n if n == entries.len() => Ok(()),
        carried => Err(Unfit::Over { carried }),
    }
}

pub fn to_and_data(registry: &[u8; 20], entries: &[Vec<u8>]) -> ([u8; 20], Vec<u8>) {
    (*registry, galeed_chain::send::registry_calldata(entries))
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::abi;

    #[test]
    fn the_one_form_calls_the_registry_and_carries_the_bytes() {
        let reg = [0xabu8; 20];
        let (to, data) = to_and_data(&reg, &[b"entry".to_vec()]);
        assert_eq!(to, reg);
        assert_eq!(&data[..4], abi::selector(abi::ANCHOR_CARRIED));
        assert_eq!(&data[4..36], &galeed::cryptox::sha256(b"entry"), "哈希即字节的 sha256");
        assert!(data.windows(5).any(|w| w == b"entry"), "字节随调用走");
        let (to, data) = to_and_data(&reg, &[b"a".to_vec(), b"b".to_vec()]);
        assert_eq!((to, &data[..4]), (reg, abi::selector(abi::ANCHOR_CARRIED_MANY).as_slice()));
    }

    #[test]
    fn a_set_fits_one_transaction_or_says_how_much_does() {
        assert_eq!(fits(&[]), Err(Unfit::Empty));
        assert_eq!(fits(&[b"x".to_vec()]), Ok(()));
        let cap = galeed::entry::CARRIED_MAX;
        assert_eq!(fits(&[vec![1u8; cap]]), Ok(()), "核心上限的一条正好一笔");
        assert_eq!(fits(&[vec![1u8; cap], b"x".to_vec()]), Err(Unfit::Over { carried: 1 }));
        assert_eq!(fits(&[vec![1u8; cap + 1]]), Err(Unfit::Over { carried: 0 }), "越过上限的那一条永不携带");
    }
}
