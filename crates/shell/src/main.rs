#![windows_subsystem = "windows"]

mod menu;
mod ops;

fn main() {
    if std::env::args_os().nth(1).is_some_and(|a| a == "--op") {
        ops::run();
    } else {
        menu::run();
    }
}
