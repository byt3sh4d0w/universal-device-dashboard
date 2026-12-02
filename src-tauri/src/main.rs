#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    if let Err(error) = universal_device_dashboard::run() {
        eprintln!("Unable to start Universal Device Dashboard: {error}");
        std::process::exit(1);
    }
}
