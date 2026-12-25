#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;

fn main() {
    tauri::Builder::default()
        .manage(commands::Sessions::default())
        .invoke_handler(tauri::generate_handler![
            commands::initial_path,
            commands::open_dir,
            commands::rows,
            commands::set_view,
            commands::row_path,
            commands::close_dir,
        ])
        .run(tauri::generate_context!())
        .expect("không khởi động được ứng dụng");
}
