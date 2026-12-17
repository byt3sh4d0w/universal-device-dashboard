fn main() {
    #[cfg(feature = "desktop")]
    build_desktop();
}

#[cfg(feature = "desktop")]
fn build_desktop() {
    let mut attributes =
        tauri_build::Attributes::new().app_manifest(tauri_build::AppManifest::new().commands(&[
            "get_snapshot",
            "get_snapshot_if_newer",
            "set_performance_mode",
            "list_devices",
            "list_inventory",
            "request_process_end",
            "execute_process_action",
            "open_process_location",
            "get_process_pss",
            "get_process_icons",
            "list_startup_entries",
            "set_startup_enabled",
            "control_service",
            "set_refresh_interval",
            "remote_sharing",
            "start_remote_sharing",
            "stop_remote_sharing",
            "revoke_remote_viewer",
            "create_remote_invitation",
            "black_box_status",
            "black_box_configure",
            "black_box_sessions",
            "black_box_read",
            "black_box_bookmark",
            "black_box_diagnose",
            "capture_system_change",
            "list_system_changes",
            "compare_system_changes",
        ]));
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        // Every executable linking the desktop code needs Common Controls v6.
        // Tauri 2's resource compiler only attaches its default manifest to application binaries.
        println!("cargo:rerun-if-changed=windows-controls.rc");
        println!("cargo:rerun-if-changed=windows-controls.manifest");
        embed_resource::compile_for_everything("windows-controls.rc", embed_resource::NONE)
            .manifest_required()
            .unwrap_or_else(|error| {
                panic!("Windows test and app manifest configuration failed: {error}")
            });
        attributes = attributes
            .windows_attributes(tauri_build::WindowsAttributes::new_without_app_manifest());
    }
    tauri_build::try_build(attributes)
        .unwrap_or_else(|error| panic!("Tauri build configuration failed: {error}"));
}
