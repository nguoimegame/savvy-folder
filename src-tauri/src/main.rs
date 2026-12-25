#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod drag_out;
mod ext_protocol;

use std::sync::Arc;

use sfe_core::extension::{ExtensionStore, builtin_dir};
use sfe_core::settings::data_dir;
use sfe_shell::{ShellHost, host_beside};
use tauri::Manager;

fn main() {
    let exe = std::env::current_exe().expect("không biết đường dẫn của app");
    let extensions = Arc::new(ExtensionStore::load(&builtin_dir(&exe), &data_dir().join("extensions")));
    tauri::Builder::default()
        .manage(extensions)
        .register_uri_scheme_protocol("sfe-ext", |ctx, request| {
            let store = ctx.app_handle().state::<Arc<ExtensionStore>>();
            ext_protocol::respond(&store, request.uri().path())
        })
        .manage(Arc::new(ShellHost::new(host_beside(&exe))))
        .manage(commands::Sessions::default())
        .setup(|app| {
            let shell = app.state::<Arc<ShellHost>>().inner().clone();
            std::thread::spawn(move || shell.start());
            Ok(())
        })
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
            commands::viewer_for,
            commands::read_range,
            commands::ai_settings,
            commands::open_item,
            commands::find_ids,
            commands::ids_in,
            commands::visible_ids,
            commands::names_of,
            commands::places,
            commands::extension_problems,
            commands::set_ai_enabled,
            commands::add_ai_root,
            commands::remove_ai_root,
        ])
        .run(tauri::generate_context!())
        .expect("không khởi động được ứng dụng");
}
