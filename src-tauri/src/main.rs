#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod drag_out;

use sfe_shell::{ShellHost, host_beside};

fn main() {
    let exe = std::env::current_exe().expect("không biết đường dẫn của app");
    tauri::Builder::default()
        .manage(ShellHost::new(host_beside(&exe)))
        .manage(commands::Sessions::default())
        .invoke_handler(tauri::generate_handler![
            commands::initial_path,
            commands::open_dir,
            commands::rows,
            commands::set_view,
            commands::row_path,
            commands::show_context_menu,
            commands::start_drag,
            commands::close_dir,
            commands::themes,
            commands::set_theme,
        ])
        .run(tauri::generate_context!())
        .expect("không khởi động được ứng dụng");
}
