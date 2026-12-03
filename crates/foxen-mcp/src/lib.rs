pub mod builtin;
pub mod external;
pub mod hub;
pub mod protocol;

pub use builtin::{execute_builtin_tool, McpHostBridge, StandaloneMcpBridge};
pub use external::{call_external_tool, probe_external_tools};
pub use hub::NoctilunMcpHub;
pub use protocol::{
    ExternalMcpServerConfig, JsonRpcRequest, JsonRpcResponse, McpAuditEntry,
    McpExternalTransport, McpServerStatus, McpToolInfo, McpToolRisk, MCP_PROTOCOL_VERSION,
};
