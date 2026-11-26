use alloy_sol_types::sol;

pub const PROXY_CODE_HASH: &str = "0xd835290ef8e1e5d59fb0272ad79e6bc1ee710c1dcc1050874678e75a666bde6e";
pub const LOGIC: &str = "0xf02980Fc47AB74c5A2493734242fFE1C55666E8B";
pub const DEPLOYER: &str = "0x4e59b44847b379578588920cA78FbF26c0B4956C";

pub const STRUCTURAL: [&str; 8] = ["setSchedule(uint256,uint256,uint256[40])", "setSuccessor(address)", "appoint(address,string[])", "setRetention(address,uint16,uint256,uint32)", "affirm(uint256)", "transferSeats(address,uint256)", "bindWallet(address,address)", "allow(address,address,uint256)"];

sol! {
    interface Chelek {
        struct Call { address to; uint256 value; bytes data; }
        struct Issue { address holder; address payer; uint256 seats; uint256 amount; }
        function calendarBound() external view returns (uint256);
        function holds(address who) external view returns (bool);
        function managerOf(address who) external view returns (bool active, uint32 epoch, string[] memory tags);
        function ledger() external view returns (address);
        function propose(uint256 window_, Call[] memory calls, address token, uint256 share, Issue[] memory issue, bytes32 fileHash) external returns (uint256 id);
        function executeProposal(uint256 id) external;
        function rescue(address token) external;
        event Proposed(uint256 indexed id, address indexed proposer, bytes32 digest, bytes32 fileHash, uint256 deadline, uint256 expiry, bool structural);
        event Objected(uint256 indexed id, address indexed by);
        event Executed(uint256 indexed id, address indexed by);
        event Dismissed(address indexed manager, address indexed by);
    }
}
