//! What the interface can call. One file per domain, each command registered in `lib.rs`.

pub(crate) mod backup;
pub(crate) mod boards;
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
