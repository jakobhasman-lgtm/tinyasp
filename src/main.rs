// no console window next to the program
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    tiny_dictation::ui::launch();
}
