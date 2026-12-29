//! What the interface can call. One file per domain, each command registered in `lib.rs`.
//!
//! A command that uses the store is `async`, to wait for its lock away from the main thread. Such commands can
//! overtake each other, so the ones whose last call has to win, like `set_pref`, stay on the main thread.

pub(crate) mod attachments;
pub(crate) mod backup;
pub(crate) mod boards;
pub(crate) mod browser;
pub(crate) mod calendar;
pub(crate) mod chat;
pub(crate) mod connectors;
pub(crate) mod drawings;
pub(crate) mod links;
pub(crate) mod mcp;
pub(crate) mod notes;
pub(crate) mod pages;
pub(crate) mod reminders;
pub(crate) mod search;
pub(crate) mod settings;
pub(crate) mod sync;
pub(crate) mod system;
