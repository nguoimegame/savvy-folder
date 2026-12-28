#![windows_subsystem = "windows"]

mod browse;
mod find;
mod icon;
mod images;
mod menu;
mod ocr;
mod ops;
mod props;
mod thumbs;

fn main() {
    let mode = std::env::args_os().nth(1);
    if mode.as_ref().is_some_and(|a| a == "--op") {
        ops::run();
    } else if mode.as_ref().is_some_and(|a| a == sfe_shell::THUMBS) {
        thumbs::run();
    } else if mode.as_ref().is_some_and(|a| a == sfe_shell::IMAGES) {
        images::run();
    } else if mode.as_ref().is_some_and(|a| a == sfe_shell::OCR) {
        ocr::run();
    } else if mode.as_ref().is_some_and(|a| a == sfe_shell::FIND) {
        find::run();
    } else if mode.as_ref().is_some_and(|a| a == sfe_shell::BROWSE) {
        browse::run();
    } else {
        menu::run(mode.is_none_or(|a| a != sfe_shell::DIRECT));
    }
}
