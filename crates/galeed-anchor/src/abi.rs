use alloy_sol_types::{sol, SolCall, SolEvent};
use galeed::cryptox;

sol! {
    interface GaleedRegistry {
        event Published(address indexed publisher, bytes32 indexed word, bytes document);
        event StatusChanged(address indexed who, bool active);
        event Anchored(address indexed sender, bytes32 indexed hash, bytes entry);

        function publish(bytes calldata document) external;
        function setStatus(bool active) external;
        function anchorCarried(bytes32 hash, bytes calldata entry) external;
        function anchorCarriedMany(bytes32[] calldata hashes, bytes[] calldata entries) external;
    }
}

sol! {
    interface GaleedSuccessionBook {
        event Declared(address indexed from, address indexed to);
        event Acceded(address indexed holder, address indexed to, address indexed root);

        function root(address a) public view returns (address);
        function current(address a) public view returns (address);
        function pending(address a) external view returns (address);
        function entered(address a) external view returns (bool);
        function declare(address to) external;
        function accede(address holder) external;
    }
}

pub const PUBLISH: &str = <GaleedRegistry::publishCall as SolCall>::SIGNATURE;
pub const SET_STATUS: &str = <GaleedRegistry::setStatusCall as SolCall>::SIGNATURE;
pub const ANCHOR_CARRIED: &str = <GaleedRegistry::anchorCarriedCall as SolCall>::SIGNATURE;
pub const ANCHOR_CARRIED_MANY: &str = <GaleedRegistry::anchorCarriedManyCall as SolCall>::SIGNATURE;

pub const PUBLISHED: &str = <GaleedRegistry::Published as SolEvent>::SIGNATURE;
pub const STATUS_CHANGED: &str = <GaleedRegistry::StatusChanged as SolEvent>::SIGNATURE;
pub const ANCHORED: &str = <GaleedRegistry::Anchored as SolEvent>::SIGNATURE;

pub const FUNCTIONS: [&str; 4] = [PUBLISH, SET_STATUS, ANCHOR_CARRIED, ANCHOR_CARRIED_MANY];
pub const EVENTS: [&str; 3] = [PUBLISHED, STATUS_CHANGED, ANCHORED];

pub const BOOK_DECLARE: &str = <GaleedSuccessionBook::declareCall as SolCall>::SIGNATURE;
pub const BOOK_ACCEDE: &str = <GaleedSuccessionBook::accedeCall as SolCall>::SIGNATURE;
pub const BOOK_CURRENT: &str = <GaleedSuccessionBook::currentCall as SolCall>::SIGNATURE;
pub const BOOK_ROOT: &str = <GaleedSuccessionBook::rootCall as SolCall>::SIGNATURE;
pub const BOOK_PENDING: &str = <GaleedSuccessionBook::pendingCall as SolCall>::SIGNATURE;
pub const BOOK_ENTERED: &str = <GaleedSuccessionBook::enteredCall as SolCall>::SIGNATURE;
pub const BOOK_DECLARED: &str = <GaleedSuccessionBook::Declared as SolEvent>::SIGNATURE;
pub const BOOK_ACCEDED: &str = <GaleedSuccessionBook::Acceded as SolEvent>::SIGNATURE;

pub const BOOK_FUNCTIONS: [&str; 6] = [BOOK_DECLARE, BOOK_ACCEDE, BOOK_CURRENT, BOOK_ROOT, BOOK_PENDING, BOOK_ENTERED];
pub const BOOK_EVENTS: [&str; 2] = [BOOK_DECLARED, BOOK_ACCEDED];

pub fn selector(signature: &str) -> [u8; 4] {
    let h = cryptox::keccak256(signature.as_bytes());
    [h[0], h[1], h[2], h[3]]
}


pub fn topic0(signature: &str) -> [u8; 32] {
    cryptox::keccak256(signature.as_bytes())
}

pub fn word(b: &[u8]) -> [u8; 32] {
    let mut w = [0u8; 32];
    let n = b.len().min(32);
    w[32 - n..].copy_from_slice(&b[b.len() - n..]);
    w
}

pub fn call_bool(signature: &str, yes: bool) -> Vec<u8> {
    let mut out = selector(signature).to_vec();
    out.extend_from_slice(&word(&[u8::from(yes)]));
    out
}

pub fn call_address(signature: &str, a: &[u8; 20]) -> Vec<u8> {
    let mut out = selector(signature).to_vec();
    out.extend_from_slice(&word(a));
    out
}

pub fn call_bytes(signature: &str, b: &[u8]) -> Vec<u8> {
    let mut out = selector(signature).to_vec();
    out.extend_from_slice(&word(&32u64.to_be_bytes()));
    out.extend_from_slice(&word(&(b.len() as u64).to_be_bytes()));
    out.extend_from_slice(b);
    out.resize(4 + 64 + b.len().div_ceil(32) * 32, 0);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use galeed::hexform;

    #[test]
    fn selectors_are_the_first_four_bytes_of_the_signature_hash() {
        let k = cryptox::keccak256(ANCHOR_CARRIED.as_bytes());
        assert_eq!(selector(ANCHOR_CARRIED), [k[0], k[1], k[2], k[3]]);
        assert_eq!(ANCHORED, galeed::kit::ANCHORED_CARRIED_SIGNATURE, "同一处常量");
        assert_eq!(hexform::encode(&topic0(ANCHORED)).len(), 66);
        assert_eq!(ANCHOR_CARRIED, galeed_chain::send::ANCHOR_CARRIED);
        assert_eq!(ANCHOR_CARRIED_MANY, galeed_chain::send::ANCHOR_CARRIED_MANY);
        assert_eq!(FUNCTIONS, ["publish(bytes)", "setStatus(bool)", "anchorCarried(bytes32,bytes)", "anchorCarriedMany(bytes32[],bytes[])"]);
        assert_eq!(EVENTS, ["Published(address,bytes32,bytes)", "StatusChanged(address,bool)", "Anchored(address,bytes32,bytes)"]);
    }

    #[test]
    fn the_two_tables_are_closed_and_seven_names_are_distinct() {
        let mut all: Vec<&str> = FUNCTIONS.iter().chain(EVENTS.iter()).copied().collect();
        assert_eq!(all.len(), 7);
        all.sort_unstable();
        all.dedup();
        assert_eq!(all.len(), 7, "七个签名两两不同");
        let mut sels: Vec<[u8; 4]> = FUNCTIONS.iter().map(|f| selector(f)).collect();
        sels.sort_unstable();
        sels.dedup();
        assert_eq!(sels.len(), 4, "四个选择子两两不同");
    }

    #[test]
    fn the_book_table_is_closed_and_its_calls_are_one_address_word() {
        assert_eq!(BOOK_FUNCTIONS, ["declare(address)", "accede(address)", "current(address)", "root(address)", "pending(address)", "entered(address)"]);
        assert_eq!(BOOK_EVENTS, ["Declared(address,address)", "Acceded(address,address,address)"]);
        let mut sels: Vec<[u8; 4]> = BOOK_FUNCTIONS.iter().map(|f| selector(f)).collect();
        sels.sort_unstable();
        sels.dedup();
        assert_eq!(sels.len(), 6);
        let d = call_address(BOOK_DECLARE, &[0xab; 20]);
        assert_eq!(d.len(), 36);
        assert_eq!(&d[4..16], &[0u8; 12]);
        assert_eq!(&d[16..], &[0xab; 20]);
    }

    #[test]
    fn a_bytes_call_is_offset_length_and_padded_body() {
        let d = call_bytes(PUBLISH, b"ab");
        assert_eq!(d.len(), 4 + 32 * 3);
        assert_eq!(&d[..4], selector(PUBLISH));
        assert_eq!(&d[4..36], &word(&32u64.to_be_bytes()));
        assert_eq!(&d[36..68], &word(&2u64.to_be_bytes()));
        assert_eq!(&d[68..70], b"ab");
        assert_eq!(call_bytes(PUBLISH, b"").len(), 4 + 64, "空文书只两个字");
        assert_eq!(call_bytes(PUBLISH, &[1u8; 32]).len(), 4 + 96);
        assert_eq!(call_bool(SET_STATUS, true).len(), 36);
    }
}
