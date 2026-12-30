#![windows_subsystem = "windows"]

mod browse;
mod find;
mod gray;
mod icon;
mod images;
mod menu;
mod ocr;
mod ops;
mod phash;
mod props;
mod quality;
mod stdio;
mod thumbs;

fn main() {
    let mode = std::env::args_os().nth(1);
    match mode.as_ref().and_then(|mode| mode.to_str()) {
        Some(sfe_shell::OPS) => ops::run(),
        Some(sfe_shell::THUMBS) => thumbs::run(),
        Some(sfe_shell::IMAGES) => images::run(),
        Some(sfe_shell::OCR) => ocr::run(),
        Some(sfe_shell::PHASH) => phash::run(),
        Some(sfe_shell::QUALITY) => quality::run(),
        Some(sfe_shell::FIND) => find::run(),
        Some(sfe_shell::BROWSE) => browse::run(),
        mode => menu::run(mode != Some(sfe_shell::DIRECT)),
    }
}
