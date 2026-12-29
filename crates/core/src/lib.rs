mod agent;
pub mod calendar;
mod cli_agent;
pub mod connectors;
mod embed;
mod google_oauth;
pub mod reminders;
mod store;
mod sync;
mod text;
mod voice;
mod voxtral;
mod web;

pub use agent::{
    AgentEvent, AgentResult, AgentToolbox, ChatClient, ChatTurn, Citation,
    DEFAULT_BASE_URL, Proposal, ToolStep, extract_citations, web_search,
};
pub use cli_agent::{
    CliBackendInfo, detect_cli_backends, parse_cli_json_line, parse_cli_proposals,
    pick_auto_backend, resolve_binary, run_cli_agent, summarize_with_cli,
};
pub use calendar::{CalendarEvent, GOOGLE_CALENDAR_SCOPE};
pub use connectors::{
    ConnectorConfig, ConnectorField, ConnectorSecrets, ConnectorSpec, ConnectorStatus,
    ExternalResource,
};
pub use embed::OpenRouter;
pub use google_oauth::{GOOGLE_DRIVE_APPDATA_SCOPE, GOOGLE_DRIVE_SCOPE, GoogleAuthRequest, GoogleTokens};
pub use reminders::{
    AlertKind, DailyRitualConfig, ParsedReminderTag, RECURRENCES, Reminder, ScheduledAlert, SyncReminder,
    check_task_line_in_body, extract_open_tasks, format_canonical_tag, french_daily_title,
    is_ritual_due, next_occurrence, normalize_recurrence, parse_inline_reminders,
    parse_reminder_spec, replace_tag_in_body, strip_reminder_tags, upcoming_rituals,
};
pub use store::{
    Attachment, Board, BoardNode, ChatMessage, ChatThread, Drawing, Item, MergeReport, NewLink, NoteHead, NoteRevision, STATUSES,
    Scored, Store, Suggestion, SyncEdge, SyncSnapshot, MAX_ATTACHMENT_BYTES, attachment_ids, attachment_markdown, page_text, rrf,
};
pub use sync::{
    DEFAULT_SYNC_KEY, DetectedSyncTarget, S3RequestParams, SignedS3Request, SyncClient, SyncConfig,
    SyncSecrets, SyncStatus, detect_sync_targets, expand_sync_path,
};
pub use voice::{SpokenCommand, Transcript, VoiceIntent, interpret_voice, route_speech};
pub use voxtral::Voxtral;
pub use web::{download, is_public_page, public_client};
