#[cfg(target_vendor = "apple")]
mod apple_calendar;
mod chat;
mod commands;
#[cfg(desktop)]
mod desktop;
#[cfg(desktop)]
mod google;
#[cfg(target_os = "ios")]
mod ios_alerts;
#[cfg(target_os = "ios")]
mod ios_voice;
mod logging;
mod mcp_client;
mod scheduler;
mod secrets;
mod state;
mod voice;

use brain_core::Store;
use state::{AppState, lock};
use std::sync::{Arc, Mutex};
use tauri::{App, Manager};

fn setup(app: &mut App) -> Result<(), Box<dyn std::error::Error>> {
    logging::start_log(app.path().app_log_dir()?);
    let dir = app.path().app_data_dir()?;
    std::fs::create_dir_all(&dir)?;
    let store = Store::open(dir.join("brain.db"))?;
    if let Err(e) = store.delete_unused_attachments() {
        eprintln!("unused attachments not deleted: {e}");
    }
    let store = Arc::new(Mutex::new(store));
    // Lets a Mac push its sync connection into the iOS container with `devicectl device copy to`.
    let transfer_file = dir.join("sync-transfer.txt");
    if let Ok(code) = std::fs::read_to_string(&transfer_file) {
        if let Err(e) = commands::sync::apply_sync_transfer(&lock(&store), &code) {
            eprintln!("sync transfer import failed: {e}");
        }
        let _ = std::fs::remove_file(&transfer_file);
    }
    app.manage(AppState::new(Arc::clone(&store)));

    app.manage(voice::Voice::default());

    scheduler::spawn_reminder_loop(app.handle().clone(), Arc::clone(&store));
    #[cfg(target_os = "ios")]
    ios_alerts::start(app.handle().clone(), Arc::clone(&store));

    #[cfg(desktop)]
    desktop::setup(app)?;
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default();
    #[cfg(target_os = "ios")]
    ios_alerts::install_delegate();
    #[cfg(not(target_os = "ios"))]
    let builder = builder.plugin(tauri_plugin_notification::init());
    #[cfg(desktop)]
    let builder = builder
        .plugin(tauri_plugin_updater::Builder::new().build())
        .on_window_event(desktop::on_window_event);
    #[cfg(any(target_os = "macos", target_os = "ios"))]
    let builder = builder.on_web_content_process_terminate(|webview| {
        logging::log_line("the web view process was killed, reloading");
        let _ = webview.reload();
    });

    builder
        .setup(setup)
        .invoke_handler(tauri::generate_handler![
            commands::notes::list_items,
            commands::notes::list_trash,
            commands::notes::list_items_without_text,
            commands::notes::item_texts,
            commands::notes::get_item,
            commands::notes::create_note,
            commands::notes::save_item,
            commands::notes::move_item,
            commands::notes::trash_item,
            commands::notes::restore_item,
            commands::notes::delete_item,
            commands::notes::empty_trash,
            commands::notes::discard_blank_note,
            commands::notes::open_daily,
            commands::notes::capture_to_daily,
            commands::notes::hide_capture,
            commands::notes::set_pinned,
            commands::notes::set_status,
            commands::notes::set_private,
            commands::notes::due_for_review,
            commands::notes::set_review,
            commands::notes::mark_reviewed,
            commands::notes::list_revisions,
            commands::notes::restore_revision,
            commands::boards::list_boards,
            commands::boards::create_board,
            commands::boards::rename_board,
            commands::boards::move_board,
            commands::boards::delete_board,
            commands::boards::board_edges,
            commands::boards::list_board_nodes,
            commands::boards::save_board_node,
            commands::boards::delete_board_node,
            commands::links::related,
            commands::links::linked,
            commands::links::link,
            commands::links::unlink,
            commands::links::backlinks,
            commands::links::backlinks_for_title,
            commands::links::unlinked_mentions,
            commands::links::resolve_or_create,
            commands::links::link_mention,
            commands::pages::fetch_page_head,
            commands::browser::summarize_link,
            commands::browser::set_link_summary,
            #[cfg(target_os = "macos")]
            commands::browser::chrome_connected,
            #[cfg(target_os = "macos")]
            commands::browser::connect_chrome,
            commands::links::retarget_links,
            commands::links::dismiss_suggestion,
            commands::links::board_suggestions,
            commands::attachments::add_attachment,
            commands::attachments::get_attachment,
            commands::drawings::create_drawing,
            commands::drawings::get_drawing,
            commands::drawings::save_drawing,
            commands::search::index_item,
            commands::search::index_pending,
            commands::search::search,
            commands::reminders::list_reminders,
            commands::reminders::reminders_for_item,
            commands::reminders::set_note_reminder,
            commands::reminders::clear_note_reminder,
            commands::reminders::complete_reminder,
            commands::reminders::snooze_reminder,
            commands::reminders::dismiss_reminder,
            commands::reminders::parse_reminder_text,
            commands::reminders::interpret_dictation,
            commands::reminders::route_dictation,
            commands::reminders::get_daily_ritual,
            commands::reminders::save_daily_ritual,
            commands::reminders::daily_carry_over_preview,
            commands::reminders::prepare_tomorrow,
            commands::reminders::send_test_notification,
            #[cfg(target_os = "ios")]
            commands::reminders::take_opened_alert,
            commands::chat::list_chat_threads,
            commands::chat::create_chat_thread,
            commands::chat::update_chat_thread,
            commands::chat::delete_chat_thread,
            commands::chat::list_chat_messages,
            commands::chat::stop_chat_stream,
            commands::chat::send_chat_message,
            commands::chat::apply_agent_proposal,
            commands::chat::ignore_agent_proposal,
            commands::mcp::mcp_server_info,
            commands::mcp::mcp_servers,
            commands::mcp::mcp_save_server,
            commands::mcp::mcp_delete_server,
            commands::mcp::mcp_list_tools,
            commands::mcp::mcp_call_tool,
            commands::connectors::connectors_catalog,
            commands::connectors::connector_install,
            commands::connectors::connector_uninstall,
            commands::connectors::connector_test,
            commands::connectors::connector_search,
            commands::calendar::list_events,
            commands::calendar::refresh_calendars,
            commands::calendar::google_calendar_connect,
            commands::sync::get_sync_config,
            commands::sync::save_sync_config,
            commands::sync::google_drive_connect,
            commands::sync::export_sync_transfer,
            commands::sync::import_sync_transfer,
            commands::sync::sync_test,
            commands::sync::sync_now,
            commands::sync::sync_environment,
            commands::sync::set_auto_sync,
            commands::sync::pick_sync_folder,
            commands::sync::reveal_sync_folder,
            commands::backup::export_sync_backup,
            commands::backup::import_sync_backup,
            commands::backup::export_sync_snapshot_json,
            commands::backup::import_sync_snapshot_json,
            commands::settings::get_pref,
            commands::settings::set_pref,
            commands::settings::get_settings,
            commands::settings::save_settings,
            commands::settings::detect_chat_backends,
            commands::system::platform_info,
            commands::system::quit,
            commands::system::open_link,
            commands::system::save_export,
            commands::system::data_version,
            commands::system::check_update,
            commands::system::install_update,
            logging::log_error,
            #[cfg(target_os = "ios")]
            ios_voice::voice_start,
            #[cfg(target_os = "ios")]
            ios_voice::voice_stop,
            #[cfg(target_os = "ios")]
            ios_voice::voice_cancel,
            #[cfg(desktop)]
            voice::voice_engine_install,
            voice::voice_engine_status,
            voice::voice_session_start,
            voice::voice_session_mute,
            voice::voice_session_stop,
            voice::voice_prepare,
            voice::voice_speak,
            voice::voice_hush
        ])
        .build(tauri::generate_context!())
        .expect("impossible de lancer Brain")
        .run(|_app, _event| {
            #[cfg(desktop)]
            if let tauri::RunEvent::Exit = _event {
                _app.state::<voice::Voice>().close();
            }
        });
}
