#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod apps;
mod compare;
mod drag_out;
mod ext_protocol;
mod fileops;
mod found;
mod free_space;
mod gallery;
mod home;
mod index;
mod manage;
mod media;
mod menus;
mod nav;
mod performance;
mod places;
mod power;
mod preferences;
mod preview;
mod rows;
mod search;
mod sessions;
mod smart;
mod space;
mod support;
mod system;
mod update;
mod web;
mod window;
mod zips;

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
        window::initial_path,
        window::missing_dirs,
        window::new_window,
        window::close_window,
        window::minimize_window,
        window::toggle_maximize,
        window::is_maximized,
        window::toggle_fullscreen,
        places::places,
        places::pin,
        places::move_pin,
        places::unpin,
        places::drive_rename,
        free_space::free_space_scan,
        free_space::free_space_clean,
        free_space::free_space_system,
        apps::installed_apps,
        apps::uninstall_app,
        performance::performance_look,
        performance::set_app_sleeping,
        performance::set_startup_app,
        nav::resolve_address,
        nav::suggest,
        nav::subfolders,
        nav::link_folder,
        home::home,
        home::home_thumb,
        home::forget_recent,
        home::favorite,
        home::unfavorite,
        home::open_path,
        rows::open_dir,
        rows::close_dir,
        rows::rows,
        rows::set_view,
        rows::row_path,
        rows::find_prefix,
        rows::folder_size,
        rows::size_of,
        rows::find_ids,
        rows::ids_in,
        rows::visible_ids,
        rows::names_of,
        rows::start_drag,
        preview::viewer_for,
        preview::thumbnail,
        preview::item_details,
        preview::item_props,
        preview::set_item_props,
        preview::office_text,
        preview::read_range,
        menus::show_context_menu,
        menus::show_folder_menu,
        menus::menu_load,
        menus::menu_run,
        menus::menu_release,
        menus::share_items,
        menus::open_with,
        menus::send_targets,
        menus::send_to,
        menus::file_properties,
        menus::open_item,
        menus::drive_command,
        fileops::file_delete,
        fileops::file_destroy,
        fileops::space_delete,
        fileops::file_undo,
        fileops::file_redo,
        fileops::file_clipboard,
        fileops::move_targets,
        fileops::move_to,
        fileops::space_clipboard,
        fileops::cut_ids,
        fileops::file_paste,
        fileops::file_paste_into,
        fileops::file_paste_at,
        fileops::create::file_new,
        fileops::create::new_types,
        fileops::create::file_new_from,
        fileops::create::new_shortcut,
        fileops::rename::file_rename,
        fileops::rename::file_rename_many,
        fileops::rename::rename_items,
        fileops::rename::file_rename_list,
        fileops::rename::space_rename,
        fileops::drop::file_drop,
        fileops::drop::right_held,
        fileops::cleanup::cleanup_suggest,
        fileops::cleanup::cleanup_apply,
        fileops::rules::sort_rules,
        fileops::rules::set_sort_rules,
        fileops::rules::rules_preview,
        fileops::rules::rules_apply,
        fileops::roundup::roundup_look,
        fileops::roundup::roundup_apply,
        fileops::rules::rule_habits,
        fileops::rules::accept_habit,
        fileops::rules::decline_habit,
        fileops::cleanup::delete_duplicates,
        fileops::cleanup::delete_poor_photos,
        fileops::cleanup::sync_folders,
        fileops::zip::zip_compress,
        fileops::zip::zip_extract,
        zips::zip_password,
        zips::zip_progress,
        zips::zip_cancel,
        fileops::bin::bin_list,
        fileops::bin::bin_restore,
        fileops::bin::bin_empty,
        found::find_windows,
        search::search_set_view,
        search::search_stop,
        space::space_tiles,
        space::space_row,
        space::space_growth,
        space::space_types,
        space::space_path,
        space::space_menu,
        space::space_menu_load,
        space::space_menu_run,
        space::space_properties,
        space::space_open_item,
        space::space_stop,
        space::space_close,
        manage::labels,
        manage::set_labels,
        manage::labelled,
        manage::file_hashes,
        manage::find_duplicates,
        manage::find_similar,
        manage::find_poor_photos,
        manage::poor_photo_thumb,
        manage::find_versions,
        manage::file_source,
        manage::same_source,
        manage::diff_versions,
        manage::similar_thumb,
        compare::comparer,
        compare::compare_pair,
        compare::compare_folders,
        compare::compare_stop,
        compare::read_compared,
        gallery::gallery,
        gallery::photo_thumb,
        smart::find_in_images,
        smart::meaning_search,
        smart::summarize_item,
        smart::related_items,
        smart::suggest_names,
        smart::model_settings,
        smart::set_model_settings,
        index::index_settings,
        index::set_index_settings,
        power::user_commands,
        power::set_user_commands,
        power::run_user_command,
        preferences::extension_commands,
        power::queue_state,
        power::queue_control,
        power::queue_paste,
        power::git_status,
        power::convert_images,
        system::open_terminal,
        system::devices,
        system::shell_list,
        system::shell_open,
        system::shell_copy_to_downloads,
        system::shell_paste,
        system::drive_mask,
        system::map_drive,
        system::is_default_explorer,
        system::set_default_explorer,
        update::newer_version,
        update::install_update,
        update::cancel_update,
        web::web_show,
        web::web_hide,
        web::web_close,
        web::web_reload,
        update::open_home_page,
        preferences::extension_problems,
        preferences::themes,
        preferences::set_theme,
        preferences::ai_settings,
        preferences::set_ai_enabled,
        preferences::add_ai_root,
        preferences::remove_ai_root,
    ]);
    tauri::Builder::default()
        .manage(extensions)
        .register_uri_scheme_protocol("sfe-ext", |ctx, request| {
            if !web::is_app(ctx.webview_label()) {
                return web::refused();
            }
            let store = ctx.app_handle().state::<Arc<ExtensionStore>>();
            ext_protocol::respond(&store, request.uri().path())
        })
        .register_asynchronous_uri_scheme_protocol("sfe-file", |ctx, request, responder| {
            // A website must not read files the user has open.
            if !web::is_app(ctx.webview_label()) {
                return responder.respond(web::refused());
            }
            let app = ctx.app_handle().clone();
            std::thread::spawn(move || responder.respond(media::serve(&app.state::<sessions::Sessions>(), &request)));
        })
        .manage(Arc::new(ShellHost::new(host_beside(&exe))))
        .manage(sessions::Sessions::default())
        .manage(system::Browsed::default())
        .manage(home::Listed::default())
        .manage(Arc::new(ThumbHost::new(host_beside(&exe))))
        .manage(fileops::Files::new(host_beside(&exe)))
        .manage(manage::Duplicates::default())
        .manage(manage::PoorPhotos::default())
        .manage(Arc::new(performance::Sleepers::default()))
        .manage(compare::Comparing::default())
        .manage(fileops::roundup::Roundup::default())
        .manage(power::Queue::default())
        .setup(|app| {
            let shell = app.state::<Arc<ShellHost>>().inner().clone();
            std::thread::spawn(move || shell.start());
            index::start();
            performance::start(app.state::<Arc<performance::Sleepers>>().inner().clone());
            Ok(())
        })
        .manage(space::Spaces::new(space::KEEP))
        // These two commands need a sequence number on the main thread, so they handle dispatch
        // themselves; see comments there.
        .invoke_handler(move |invoke| match invoke.message.command() {
            _ if !web::is_app(invoke.message.webview_ref().label()) => false,
            "space_open" => space::space_open(invoke),
            "search_open" => search::search_open(invoke),
            _ => commands(invoke),
        })
        .build(tauri::generate_context!())
        .expect("không khởi động được ứng dụng")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                app.state::<Arc<performance::Sleepers>>().end();
            }
        });
}
