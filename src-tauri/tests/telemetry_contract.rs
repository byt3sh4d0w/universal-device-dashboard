use std::thread;
use std::time::{Duration, Instant};
use universal_device_dashboard::core::SamplingWorker;

#[test]
fn snapshot_serializes_the_version_one_wire_shape() {
    let worker = SamplingWorker::start().unwrap();
    let deadline = Instant::now() + Duration::from_secs(15);
    let snapshot = loop {
        if let Some(snapshot) = worker.read_snapshot() {
            break snapshot;
        }
        assert!(
            Instant::now() < deadline,
            "worker did not publish a snapshot"
        );
        thread::sleep(Duration::from_millis(10));
    };
    let snapshot = serde_json::to_value(snapshot).unwrap();
    assert_eq!(snapshot["schemaVersion"], 1);
    assert!(snapshot["sampledAtMs"].as_u64().unwrap() > 0);
    assert!(snapshot["sequence"].as_u64().unwrap() > 0);
    assert_eq!(snapshot["device"]["connection"], "local");
    assert_eq!(snapshot["device"]["status"], "online");
    for id in [
        "cpu",
        "memory",
        "disks",
        "network",
        "processes",
        "uptimeSeconds",
        "hardware",
        "gpu",
    ] {
        let metric = snapshot[id].as_object().unwrap();
        assert_eq!(metric.len(), 3);
        assert!(metric["status"].is_string());
        assert!(metric.contains_key("value"));
        assert!(metric.contains_key("reason"));
    }
    if snapshot["network"]["status"] == "ok" {
        for row in snapshot["network"]["value"].as_array().unwrap() {
            assert!(row["receivedBytes"].is_number());
            assert!(row["transmittedBytes"].is_number());
            if snapshot["sequence"] == 1 {
                assert!(row["receiveBytesPerSecond"].is_null());
                assert!(row["transmitBytesPerSecond"].is_null());
            }
        }
    }
    let capabilities = snapshot["capabilities"].as_array().unwrap();
    let status = |id| {
        capabilities
            .iter()
            .find(|capability| capability["id"] == id)
            .unwrap()["status"]
            .as_str()
            .unwrap()
    };
    let remote = if cfg!(all(
        feature = "desktop",
        any(target_os = "windows", target_os = "linux")
    )) {
        "supported"
    } else {
        "unsupported"
    };
    assert_eq!(status("remote"), remote);
    #[cfg(target_os = "windows")]
    for id in ["services", "applications", "process_actions"] {
        assert_eq!(status(id), "supported");
    }
    #[cfg(target_os = "linux")]
    {
        assert_eq!(status("applications"), "supported");
        assert_eq!(status("process_actions"), "unsupported");
        assert!(matches!(
            status("services"),
            "supported" | "unavailable" | "unsupported"
        ));
    }
    let gpu = capabilities
        .iter()
        .find(|capability| capability["id"] == "gpu")
        .unwrap();
    let expected = match snapshot["gpu"]["status"].as_str().unwrap() {
        "ok" | "warming_up" => "supported",
        "unsupported" => "unsupported",
        _ => "unavailable",
    };
    assert_eq!(gpu["status"], expected);
}
