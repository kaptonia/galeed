use galeed_chain::endpoints::Endpoints;
use galeed_chain::endpoints::Nodes;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct ChainNow(u64);

impl ChainNow {
    pub fn read(rpc: &Nodes, eps: &Endpoints, chain_id: u64) -> Option<ChainNow> {
        Self::reach(rpc, eps, chain_id).0
    }

    pub fn read_said(rpc: &Nodes, eps: &Endpoints, chain_id: u64) -> Result<ChainNow, String> {
        Self::of_said(&galeed_chain::chaintime::chain_time(rpc, eps, chain_id))
    }

    pub fn of_said(t: &galeed_chain::chaintime::ChainTime) -> Result<ChainNow, String> {
        t.seconds.filter(|s| *s > 0).map(ChainNow).ok_or_else(|| crate::publish::reading_failure(&t.reading))
    }

    pub fn reach(rpc: &Nodes, eps: &Endpoints, chain_id: u64) -> (Option<ChainNow>, bool) {
        let t = galeed_chain::chaintime::chain_time(rpc, eps, chain_id);
        let answered = !matches!(t.reading, galeed_chain::consensus::Reading::Unavailable { .. });
        (t.seconds.filter(|s| *s > 0).map(ChainNow), answered)
    }

    pub fn at(seconds: u64) -> ChainNow {
        ChainNow(seconds)
    }

    pub fn secs(self) -> u64 {
        self.0
    }

    pub fn known(self) -> bool {
        self.0 != 0
    }

    pub fn after(self, secs: u64) -> u64 {
        self.0.saturating_add(secs)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct BlockHeight(pub u64);
