//! Window for trying the server.
//! Tiles are drawn under a high camera, and actors slide between ticks.

// A game opened by double-clicking should not bring a console window with it.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    barrow_client::run(&args);
}
