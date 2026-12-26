mod commands;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .setup(|app| {
            commands::remember_data_dir(app.handle());
            commands::start_chatgpt_fetching();
            commands::allow_archive_images(app.handle());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_projects,
            commands::get_read_problems,
            commands::existing_folders,
            commands::scan_projects,
            commands::get_session_messages,
            commands::get_session_stats,
            commands::export_session_markdown,
            commands::list_subagents,
            commands::get_subagent_messages,
            commands::get_tool_results,
            commands::get_tool_result_images,
            commands::get_session_questions,
            commands::get_session_artifacts,
            commands::archive_session,
            commands::get_archived_session_path,
            commands::get_archived_sessions,
            commands::unarchive_session,
            commands::get_archive_info,
            commands::set_archive_location,
            commands::reset_archive_location,
            commands::open_archive_location,
            commands::open_external_url,
            commands::resume_session,
            commands::read_tool_output_file,
            commands::get_session_file_changes,
            commands::global_search,
            commands::get_image_path,
            commands::get_tool_input,
            commands::read_local_image,
            commands::reveal_in_finder,
            commands::get_chatgpt_status,
            commands::set_chatgpt_fetching,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
