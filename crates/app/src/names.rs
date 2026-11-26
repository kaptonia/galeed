pub use galeed_seal::names::{is_home_name, Logical, NameKey, LABELS};

pub fn key() -> Result<NameKey, crate::fault::Fault> {
    crate::keybox::name_key()
}
