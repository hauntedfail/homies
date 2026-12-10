//! Integration invariants for the hardened Homies Tauri v2 desktop shell.

use std::fs;
use std::path::{Path, PathBuf};

use homies_core::{CoreCommand, CoreEvent};
use homies_desktop::config::ShellConfig;
use homies_desktop::runtime::EngineRuntime;
use serde_json::Value;
use tempfile::TempDir;

fn crate_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn read_json(path: &Path) -> Value {
    let raw = fs::read_to_string(path)
        .unwrap_or_else(|err| panic!("failed to read {}: {err}", path.display()));
    serde_json::from_str(&raw)
        .unwrap_or_else(|err| panic!("failed to parse JSON {}: {err}", path.display()))
}

#[test]
fn tauri_conf_enforces_strict_csp_narrow_asset_scope_and_valid_icons() {
    let manifest_dir = crate_dir();
    let conf = read_json(&manifest_dir.join("tauri.conf.json"));

    assert_eq!(conf["productName"].as_str(), Some("Homies"));
    assert_eq!(conf["identifier"].as_str(), Some("fail.haunted.homies"));
    assert_eq!(conf["app"]["macOSPrivateApi"].as_bool(), Some(true));
    assert_eq!(
        conf["app"]["windows"][0]["titleBarStyle"].as_str(),
        Some("Overlay")
    );
    assert_eq!(
        conf["app"]["windows"][0]["hiddenTitle"].as_bool(),
        Some(true)
    );
    assert!(
        conf["app"]["windows"][0]["trafficLightPosition"]["x"].is_number(),
        "trafficLightPosition.x must be configured for macOS overlay titlebar"
    );

    let csp = conf["app"]["security"]["csp"]
        .as_str()
        .expect("app.security.csp must be a string");

    assert!(
        csp.contains("default-src 'self'"),
        "CSP must enforce default-src 'self'"
    );
    assert!(
        csp.contains("frame-src 'none'"),
        "CSP must enforce frame-src 'none'"
    );
    assert!(
        csp.contains("object-src 'none'"),
        "CSP must enforce object-src 'none'"
    );

    for directive in csp.split(';') {
        for token in directive.split_whitespace() {
            if token.starts_with("http://") || token.starts_with("https://") {
                assert_eq!(
                    token, "https://asset.localhost",
                    "CSP must not allow external HTTP/HTTPS origins, found: {token}"
                );
            }
        }
    }

    let asset_protocol = &conf["app"]["security"]["assetProtocol"];
    assert_eq!(asset_protocol["enable"].as_bool(), Some(true));
    let scope: Vec<&str> = asset_protocol["scope"]
        .as_array()
        .expect("assetProtocol.scope must be an array")
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert_eq!(
        scope,
        vec![
            "$APPLOCALDATA/media-cache/**",
            "$APPLOCALDATA/tdlib-files/**"
        ]
    );

    let icons = conf["bundle"]["icon"]
        .as_array()
        .expect("bundle.icon must be an array");
    assert!(
        !icons.is_empty(),
        "bundle.icon must declare application icons"
    );

    for icon_rel in icons.iter().filter_map(Value::as_str) {
        let icon_path = manifest_dir.join(icon_rel);
        assert!(
            icon_path.is_file(),
            "declared icon missing: {}",
            icon_path.display()
        );
        let bytes = fs::read(&icon_path)
            .unwrap_or_else(|err| panic!("failed to read icon {}: {err}", icon_path.display()));

        if icon_rel.ends_with(".png") {
            assert!(
                bytes.starts_with(b"\x89PNG\r\n\x1a\n"),
                "invalid PNG magic header in {}",
                icon_path.display()
            );
        } else if icon_rel.ends_with(".ico") {
            assert!(
                bytes.starts_with(&[0x00, 0x00, 0x01, 0x00]),
                "invalid ICO magic header in {}",
                icon_path.display()
            );
        } else if icon_rel.ends_with(".icns") {
            assert!(
                bytes.starts_with(b"icns"),
                "invalid ICNS magic header in {}",
                icon_path.display()
            );
        } else {
            panic!("unexpected icon format declared: {icon_rel}");
        }
    }

    let master_png = manifest_dir.join("icons/icon.png");
    assert!(master_png.is_file(), "master 512x512 icon.png must exist");
    let master_bytes = fs::read(&master_png).expect("read icons/icon.png");
    assert!(master_bytes.starts_with(b"\x89PNG\r\n\x1a\n"));
}

#[test]
fn default_capability_targets_main_window_only() {
    let cap_path = crate_dir().join("capabilities/default.json");
    assert!(cap_path.is_file(), "capabilities/default.json must exist");
    let cap = read_json(&cap_path);

    let windows: Vec<&str> = cap["windows"]
        .as_array()
        .expect("capabilities.windows must be an array")
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert_eq!(windows, vec!["main"]);

    let permissions: Vec<&str> = cap["permissions"]
        .as_array()
        .expect("capabilities.permissions must be an array")
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert!(permissions.contains(&"core:default"));
    assert!(permissions.contains(&"core:event:default"));
    assert!(permissions.contains(&"core:window:default"));
    assert!(permissions.contains(&"core:window:allow-start-dragging"));
}

#[test]
fn chat_window_capability_targets_chat_windows_with_minimal_permissions() {
    let cap_path = crate_dir().join("capabilities/chat-window.json");
    assert!(
        cap_path.is_file(),
        "capabilities/chat-window.json must exist"
    );
    let cap = read_json(&cap_path);

    let windows: Vec<&str> = cap["windows"]
        .as_array()
        .expect("capabilities.windows must be an array")
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert_eq!(windows, vec!["chat-*"]);

    let permissions: Vec<&str> = cap["permissions"]
        .as_array()
        .expect("capabilities.permissions must be an array")
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert!(permissions.contains(&"core:default"));
    assert!(permissions.contains(&"core:event:default"));
    assert!(permissions.contains(&"core:window:default"));

    let lbl_room = homies_desktop::ipc::floating_window_label("room:conduit-123");
    assert!(lbl_room.starts_with("chat-"));
    let lbl_dm = homies_desktop::ipc::floating_window_label("dm:m1n1:sess-9");
    assert!(lbl_dm.starts_with("chat-"));
    assert_ne!(lbl_room, lbl_dm);
}

#[test]
fn vibrancy_never_uses_legacy_acrylic_or_blur() {
    let source =
        fs::read_to_string(crate_dir().join("src/vibrancy.rs")).expect("read src/vibrancy.rs");
    assert!(
        source.contains("apply_mica"),
        "Windows vibrancy must apply Mica"
    );
    assert!(
        !source.contains("apply_acrylic"),
        "apply_acrylic is forbidden due to Windows 11 resize lag"
    );
    assert!(
        !source.contains("apply_blur"),
        "apply_blur is forbidden due to Windows 11 resize lag"
    );
}

#[tokio::test]
async fn offline_runtime_handles_snapshot_passcode_lock_and_exit() {
    let temp = TempDir::new().expect("create temp shell dir");
    let config = ShellConfig::with_base_dir(temp.path());
    let runtime = EngineRuntime::bootstrap_offline(&config).expect("bootstrap offline runtime");

    assert_eq!(runtime.mode_label(), "offline");

    let mut events_rx = runtime.subscribe();
    let initial_snapshot = runtime.snapshot().await;
    assert!(!initial_snapshot.locked);
    assert_eq!(initial_snapshot.health.total_gateways, 0);

    let ev = runtime
        .dispatch(CoreCommand::SetPasscode {
            passcode: "test-passcode-42".to_string(),
        })
        .await
        .expect("dispatch SetPasscode");
    assert!(matches!(ev, CoreEvent::StateUpdated { .. }));

    let broadcast_ev = events_rx.recv().await.expect("receive broadcast CoreEvent");
    assert!(matches!(broadcast_ev, CoreEvent::StateUpdated { .. }));

    runtime.lock_on_exit().await.expect("lock_on_exit succeeds");
    assert!(runtime.snapshot().await.locked);

    runtime
        .dispatch(CoreCommand::UnlockWithPasscode {
            passcode: "test-passcode-42".to_string(),
        })
        .await
        .expect("unlock succeeds");
    assert!(!runtime.snapshot().await.locked);
}

#[test]
fn cargo_toml_enables_custom_protocol_by_default() {
    let manifest = fs::read_to_string(crate_dir().join("Cargo.toml")).expect("read Cargo.toml");
    assert!(
        manifest.contains("default = [\"custom-protocol\"]"),
        "default features must enable custom-protocol so standalone builds embed UI dist"
    );
    assert!(
        manifest.contains("custom-protocol = [\"tauri/custom-protocol\"]"),
        "custom-protocol feature must forward tauri/custom-protocol"
    );
}

#[test]
fn liquid_glass_stacks_uncolored_apple_layers_over_window_bed() {
    let glass_src = fs::read_to_string(crate_dir().join("src/macos_glass.rs"))
        .expect("read src/macos_glass.rs");
    let vib_src =
        fs::read_to_string(crate_dir().join("src/vibrancy.rs")).expect("read src/vibrancy.rs");

    for src in [&glass_src, &vib_src] {
        assert!(
            !src.contains("setTintColor(Some("),
            "Apple Liquid Glass views must never receive custom tintColor"
        );
        assert!(
            !src.contains(".tint_color("),
            "window_vibrancy LiquidGlassOptions must never set a custom tint_color"
        );
    }

    for marker in [
        "homies-glass-layer-1",
        "homies-glass-layer-2",
        "homies-glass-layer-3",
        "apply_liquid_glass",
        "setTintColor(None)",
    ] {
        assert!(
            glass_src.contains(marker),
            "macos_glass.rs missing stacked Liquid Glass invariant marker: {marker}"
        );
    }

    let after_native_guard = glass_src
        .split("if !native_mode")
        .nth(1)
        .and_then(|rest| rest.split("if !supports_liquid_glass()").nth(1))
        .expect("native Liquid Glass branch");
    assert!(
        !after_native_guard.contains("clear_liquid_glass"),
        "native Liquid Glass branch must keep Layer-0 window glass active"
    );
}
