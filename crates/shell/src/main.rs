#![windows_subsystem = "windows"]

mod icon;
mod menu;
mod ops;
mod thumbs;

fn main() {
    let mode = std::env::args_os().nth(1);
    if mode.as_ref().is_some_and(|a| a == "--op") {
        ops::run();
    } else if mode.as_ref().is_some_and(|a| a == sfe_shell::THUMBS) {
        thumbs::run();
    } else {
        menu::run(mode.is_none_or(|a| a != sfe_shell::DIRECT));
    }
}
