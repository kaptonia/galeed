#![forbid(unsafe_code)]

pub const A2: &str = "A2";

pub fn seam() {
    galeed::trace::mark(A2);
}

pub fn here() {
    static HERE: std::sync::Once = std::sync::Once::new();
    HERE.call_once(|| {
        galeed_net::here();
        assert!(zikaron_anchor::judge::compare_by(judge_own::FACTS), "the chain layer was given other fact tables before this product's");
        assert!(zikaron_anchor::node::open_nodes_with(std::sync::Arc::new(node::opened)), "the chain layer was given another way to open nodes before this product's");
    });
}

pub mod action;
pub mod ahead {
    pub use zikaron_anchor::ahead::*;
}
pub mod deploy;
pub mod endpoints {
    pub use zikaron_anchor::endpoints::*;
    pub use crate::nodes::*;
}
pub mod form;
pub mod input;
pub mod json {
    pub use zikaron_core::json::*;
}
pub mod judge;
pub mod node;
pub mod nonce;
pub mod oneread {
    pub use zikaron_anchor::oneread::*;
}
pub mod patience;
pub mod proofs {
    pub use zikaron_anchor::proofs::*;
}
pub mod rest {
    pub use zikaron_anchor::rest::*;

    pub fn open(url: &str, said: impl Fn(galeed_net::Fail) -> crate::rpc::Trouble + Send + 'static) -> Option<Rest> {
        crate::here();
        Rest::open(url, said)
    }
}
pub mod rlp {
    pub use zikaron_anchor::rlp::*;
}
pub mod rpc {
    pub use crate::body::proxy_asked_last;
    pub use galeed_net::{env, follow_the_terminal};
    pub use zikaron_anchor::rpc::*;
}
pub mod said;
pub mod scan;
pub mod send;
pub mod settled;
pub mod trie {
    pub use zikaron_anchor::trie::*;
}
pub mod trouble {
    pub use zikaron_anchor::trouble::*;
}
pub mod tx {
    pub use zikaron_anchor::tx::*;
}
pub mod wire;

pub mod body;
pub mod book;
pub mod carried;
pub mod chaintime;
pub mod consensus;
pub mod delegation;
pub mod errors;
pub mod fates;
pub mod judge_own;
pub mod known_index;
pub mod logs;
pub mod nodes;
pub mod phase;
pub mod proved;
pub mod runs;
pub mod settle;
pub mod tape_proofs;
pub mod tasks;
