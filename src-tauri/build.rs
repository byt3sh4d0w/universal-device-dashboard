fn main() {
    #[cfg(feature = "desktop")]
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(
        tauri_build::AppManifest::new().commands(&[
            "get_snapshot",
            "list_devices",
            "set_refresh_interval",
        ]),
    ))
    .unwrap_or_else(|error| panic!("Tauri build configuration failed: {error}"));
}
