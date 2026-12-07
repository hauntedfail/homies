//! Integration invariants for the hardened Homies Tauri v2 desktop shell.

use std::fs;
use std::path::{Path, PathBuf};

use homies_core::{CoreCommand, CoreEvent};
use homies_desktop::config::{ShellConfig, TelegramCredentials};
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

    let csp = conf["app"]["security"]["csp"]
        .as_str()
        .expect("app.security.csp must be a string");

    assert!(csp.contains("default-src 'self'"), "CSP must enforce default-src 'self'");
    assert!(csp.contains("frame-src 'none'"), "CSP must enforce frame-src 'none'");
    assert!(csp.contains("object-src 'none'"), "CSP must enforce object-src 'none'");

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
    assert!(!icons.is_empty(), "bundle.icon must declare application icons");

    for icon_rel in icons.iter().filter_map(Value::as_str) {
        let icon_path = manifest_dir.join(icon_rel);
        assert!(icon_path.is_file(), "declared icon missing: {}", icon_path.display());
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
}

#[test]
fn chat_window_capability_targets_chat_windows_with_minimal_permissions() {
    let cap_path = crate_dir().join("capabilities/chat-window.json");
    assert!(cap_path.is_file(), "capabilities/chat-window.json must exist");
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

    assert_eq!(homies_desktop::ipc::floating_window_label(1001), "chat-1001");
    assert_eq!(
        homies_desktop::ipc::floating_window_label(-1001892604520),
        "chat-n1001892604520"
    );
}

#[test]
fn telegram_credentials_redacts_api_hash_in_debug() {
    let raw_hash = "synthetic-test-hash-9f8e7d6c5b4a";
    let creds = TelegramCredentials::new(424_242, raw_hash).expect("valid credentials");
    let formatted = format!("{creds:?}");

    assert!(formatted.contains("424242"), "api_id should remain visible in Debug");
    assert!(
        formatted.contains("[REDACTED]"),
        "api_hash must be redacted in Debug output: {formatted}"
    );
    assert!(
        !formatted.contains(raw_hash),
        "raw api_hash must never appear in Debug output: {formatted}"
    );
}

#[test]
fn tdjson_candidate_paths_match_platform_library_name() {
    let expected_name = if cfg!(target_os = "windows") {
        "tdjson.dll"
    } else if cfg!(target_os = "macos") {
        "libtdjson.dylib"
    } else {
        "libtdjson.so"
    };

    assert_eq!(ShellConfig::platform_tdjson_filename(), expected_name);

    let override_path = PathBuf::from("custom-override").join(expected_name);
    let exe_dir = PathBuf::from("runtime-bin");
    let candidates =
        ShellConfig::tdjson_candidate_paths(Some(override_path.as_path()), Some(exe_dir.as_path()));

    assert_eq!(candidates.first(), Some(&override_path));
    assert!(
        candidates.iter().any(|p| p == &exe_dir.join(expected_name)),
        "adjacent executable candidate missing from {candidates:?}"
    );
    assert!(
        candidates.iter().any(|p| p == &exe_dir.join("libs").join(expected_name)),
        "libs subdirectory candidate missing from {candidates:?}"
    );
}

#[test]
fn vibrancy_never_uses_legacy_acrylic_or_blur() {
    let source = fs::read_to_string(crate_dir().join("src/vibrancy.rs"))
        .expect("read src/vibrancy.rs");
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
async fn offline_runtime_handles_snapshot_kill_switch_and_exit_purge() {
    let temp = TempDir::new().expect("create temp shell dir");
    let config = ShellConfig::with_base_dir(temp.path());
    let runtime = EngineRuntime::bootstrap_offline(&config).expect("bootstrap offline runtime");

    assert!(!runtime.is_live());
    assert_eq!(runtime.mode_label(), "offline");

    let mut events_rx = runtime.subscribe();

    let initial_snapshot = runtime.snapshot().await;
    assert!(!initial_snapshot.health.kill_switch_enabled);
    assert!(!initial_snapshot.locked);

    let snap_event = runtime
        .dispatch(CoreCommand::GetSnapshot)
        .await
        .expect("dispatch GetSnapshot");
    match snap_event {
        CoreEvent::StateUpdated { snapshot } => {
            assert!(!snapshot.health.kill_switch_enabled);
        }
        other => panic!("expected StateUpdated for GetSnapshot, got {other:?}"),
    }

    let ks_event = runtime
        .dispatch(CoreCommand::SetKillSwitch { enabled: true })
        .await
        .expect("dispatch SetKillSwitch");
    match ks_event {
        CoreEvent::StateUpdated { snapshot } => {
            assert!(snapshot.health.kill_switch_enabled);
        }
        other => panic!("expected StateUpdated for SetKillSwitch, got {other:?}"),
    }

    let broadcast_ev = events_rx.recv().await.expect("receive broadcast CoreEvent");
    match broadcast_ev {
        CoreEvent::StateUpdated { snapshot } => {
            assert!(snapshot.health.kill_switch_enabled);
        }
        other => panic!("expected broadcast StateUpdated, got {other:?}"),
    }

    let after_ks = runtime.snapshot().await;
    assert!(after_ks.health.kill_switch_enabled);

    let purged = runtime
        .lock_and_purge_on_exit()
        .await
        .expect("lock_and_purge_on_exit succeeds");
    assert_eq!(purged, 0);
    assert!(runtime.snapshot().await.locked);
}
