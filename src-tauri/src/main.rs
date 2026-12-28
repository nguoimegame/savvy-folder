#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod drag_out;
mod ext_protocol;
mod media;
mod system;
mod gallery;
mod zips;
mod fileops;
mod home;
mod nav;
mod manage;
mod power;
mod search;
mod smart;
mod space;

use std::sync::Arc;

use sfe_core::extension::{ExtensionStore, builtin_dir};
use sfe_core::settings::data_dir;
use sfe_shell::{ShellHost, ThumbHost, host_beside};
use tauri::ipc::Invoke;
use tauri::{Manager, Wry};

fn main() {
    let exe = std::env::current_exe().expect("không biết đường dẫn của app");
    let extensions = Arc::new(ExtensionStore::load(&builtin_dir(&exe), &data_dir().join("extensions")));
    let commands: Box<dyn Fn(Invoke<Wry>) -> bool + Send + Sync> = Box::new(tauri::generate_handler![
        commands::initial_path,
        commands::close_window,
        commands::toggle_fullscreen,
        commands::minimize_window,
        commands::toggle_maximize,
        commands::is_maximized,
        commands::move_pin,
        gallery::gallery,
        gallery::photo_thumb,
        fileops::right_held,
        zips::zip_password,
        zips::zip_progress,
        zips::zip_cancel,
        system::drive_mask,
        commands::missing_dirs,
        commands::new_window,
        commands::pin,
        commands::unpin,
        nav::resolve_address,
        nav::suggest,
        nav::subfolders,
        nav::link_folder,
        home::home,
        home::favorite,
        home::unfavorite,
        home::open_path,
        commands::open_dir,
        commands::rows,
        commands::set_view,
        commands::row_path,
        commands::show_context_menu,
        commands::find_windows,
        smart::find_in_images,
        smart::meaning_search,
        smart::summarize_item,
        smart::related_items,
        smart::model_settings,
        smart::set_model_settings,
        commands::share_items,
        commands::open_with,
        commands::send_targets,
        commands::send_to,
        commands::show_folder_menu,
        commands::drive_command,
        commands::drive_rename,
        commands::menu_load,
        commands::menu_run,
        commands::menu_release,
        commands::file_properties,
        fileops::file_delete,
        fileops::space_delete,
        fileops::file_clipboard,
        fileops::space_clipboard,
        fileops::file_rename,
        fileops::file_new,
        fileops::file_paste,
        fileops::file_paste_into,
        fileops::file_undo,
        commands::start_drag,
        commands::close_dir,
        commands::themes,
        commands::set_theme,
        commands::viewer_for,
        commands::read_range,
        commands::ai_settings,
        commands::open_item,
        commands::thumbnail,
        fileops::file_redo,
        fileops::file_destroy,
        fileops::file_drop,
        fileops::file_rename_many,
        fileops::rename_items,
        fileops::file_rename_list,
        fileops::new_types,
        fileops::file_new_from,
        fileops::new_shortcut,
        fileops::file_paste_at,
        fileops::space_rename,
        fileops::cut_ids,
        fileops::bin_list,
        fileops::bin_restore,
        fileops::bin_empty,
        fileops::cleanup_suggest,
        fileops::cleanup_apply,
        fileops::delete_duplicates,
        fileops::sync_folders,
        manage::labels,
        manage::set_labels,
        manage::labelled,
        manage::file_hashes,
        manage::find_duplicates,
        manage::compare_folders,
        power::user_commands,
        power::set_user_commands,
        power::run_user_command,
        power::queue_state,
        power::queue_control,
        power::queue_paste,
        power::git_status,
        power::convert_images,
        fileops::zip_compress,
        fileops::zip_extract,
        commands::find_prefix,
        commands::size_of,
        commands::folder_size,
        commands::item_details,
        system::shell_list,
        system::shell_open,
        system::shell_copy_to_downloads,
        system::map_drive,
        system::open_terminal,
        system::is_default_explorer,
        system::set_default_explorer,
        commands::item_props,
        commands::set_item_props,
        commands::office_text,
        commands::find_ids,
        commands::ids_in,
        commands::visible_ids,
        commands::names_of,
        commands::places,
        commands::extension_problems,
        commands::set_ai_enabled,
        commands::add_ai_root,
        commands::remove_ai_root,
        search::search_set_view,
        search::search_stop,
        space::space_tiles,
        space::space_row,
        space::space_path,
        space::space_menu,
        space::space_menu_load,
        space::space_menu_run,
        space::space_properties,
        space::space_open_item,
        space::space_stop,
        space::space_close,
    ]);
    tauri::Builder::default()
        .manage(extensions)
        .register_uri_scheme_protocol("sfe-ext", |ctx, request| {
            let store = ctx.app_handle().state::<Arc<ExtensionStore>>();
            ext_protocol::respond(&store, request.uri().path())
        })
        .register_asynchronous_uri_scheme_protocol("sfe-file", |ctx, request, responder| {
            let app = ctx.app_handle().clone();
            std::thread::spawn(move || {
                let mut parts = request.uri().path().trim_start_matches('/').split('/').map(|p| p.parse::<u32>().ok());
                let path = match (parts.next().flatten(), parts.next().flatten()) {
                    (Some(session), Some(id)) => app.state::<commands::Sessions>().shell_paths(session, &[id]).ok().and_then(|mut p| p.pop()),
                    _ => None,
                };
                let asked = request.headers().get("range").and_then(|v| v.to_str().ok());
                responder.respond(match path {
                    Some(path) => media::respond(&path, asked),
                    None => media::respond(std::path::Path::new(""), None),
                });
            });
        })
        .manage(Arc::new(ShellHost::new(host_beside(&exe))))
        .manage(commands::Sessions::default())
        .manage(system::Browsed::default())
        .manage(Arc::new(ThumbHost::new(host_beside(&exe))))
        .manage(fileops::Files::new(host_beside(&exe)))
        .manage(manage::Duplicates::default())
        .manage(power::Queue::default())
        .setup(|app| {
            let shell = app.state::<Arc<ShellHost>>().inner().clone();
            std::thread::spawn(move || shell.start());
            Ok(())
        })
        .manage(space::Spaces::new(space::KEEP))
        // Hai lệnh này cần số thứ tự ngay ở luồng chính nên tự nhận, xem chú thích ở đó.
        .invoke_handler(move |invoke| match invoke.message.command() {
            "space_open" => space::space_open(invoke),
            "search_open" => search::search_open(invoke),
            _ => commands(invoke),
        })
        .run(tauri::generate_context!())
        .expect("không khởi động được ứng dụng");
}
