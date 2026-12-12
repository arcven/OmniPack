#![cfg_attr(windows, windows_subsystem = "windows")]
mod ui;
fn main() {
    if omnipack_core::worker::dispatch() {
        return;
    }
    ui::run();
}
