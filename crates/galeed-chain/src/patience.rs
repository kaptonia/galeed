use crate::json::Value;
use crate::rpc::{Endpoint, Trouble};
use crate::wire::W;

pub use zikaron_anchor::patience::*;

pub fn ask(ep: &mut dyn Endpoint, method: &str, params: &Value) -> Result<W, Trouble> {
    crate::here();
    zikaron_anchor::patience::ask(ep, method, params)
}

