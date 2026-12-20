mod agent;
mod cli_agent;
pub mod connectors;
mod embed;
mod store;
mod sync;

pub use agent::{
    AgentEvent, AgentResult, AgentSpec, AgentToolbox, ChatClient, ChatTurn, Citation,
    DEFAULT_BASE_URL, Proposal, ToolStep, builtin_agents, extract_citations, web_search,
};
pub use cli_agent::{
    CliBackendInfo, detect_cli_backends, parse_cli_json_line, parse_cli_proposals,
    pick_auto_backend, resolve_binary, run_cli_agent,
};
pub use connectors::{
    ConnectorConfig, ConnectorField, ConnectorSecrets, ConnectorSpec, ConnectorStatus,
    ExternalResource,
};
pub use embed::OpenRouter;
pub use store::{
    Board, BoardNode, ChatMessage, ChatThread, Drawing, Item, MergeReport, NoteRevision, STATUSES,
    Scored, Store, Suggestion, SyncEdge, SyncSnapshot, rrf,
};
pub use sync::{
    DEFAULT_SYNC_KEY, S3RequestParams, SignedS3Request, SyncClient, SyncConfig, SyncSecrets,
    SyncStatus,
};
