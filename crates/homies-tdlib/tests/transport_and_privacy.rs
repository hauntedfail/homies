//! Integration tests for FFI missing-library handling, concurrent `@extra`
//! correlation, zero-telemetry privacy startup options, and auth flows.

use std::path::Path;
use std::sync::Arc;

use homies_tdlib::{
    build_privacy_startup_requests, AuthorizationState, MockTdTransport, PrivacyStartupConfig,
    ResponseCorrelator, TdClient, TdError, TdJsonLibrary, TdProxyRequest, TdProxyType, TdTransport,
    TdUpdate, TdlibParameters, TDLIB_TARGET_VERSION,
};
use serde_json::json;

#[test]
fn target_version_is_pinned_to_1_8_71() {
    assert_eq!(TDLIB_TARGET_VERSION, "1.8.71");
}

#[test]
fn ffi_load_missing_library_returns_library_load_error() {
    let missing = Path::new("nonexistent_homies_tdjson_library_1871.invalid");
    let err = match TdJsonLibrary::load(missing) {
        Ok(_) => panic!("loading a missing shared library must fail"),
        Err(err) => err,
    };
    assert!(
        matches!(err, TdError::LibraryLoad(_)),
        "expected TdError::LibraryLoad, got {err:?}"
    );
}

#[tokio::test]
async fn correlator_matches_concurrent_extra_requests_out_of_order_and_routes_updates() {
    let correlator = Arc::new(ResponseCorrelator::new(64));
    let mut updates_rx = correlator.subscribe();

    let mut waiters = Vec::new();
    for idx in 0..32u64 {
        let (extra, rx) = correlator.register().expect("register waiter");
        waiters.push((idx, extra, rx));
    }
    assert_eq!(correlator.pending_count(), 32);

    // Push an unmatched asynchronous update before responses arrive.
    correlator.dispatch_frame(json!({
        "@type": "updateConnectionState",
        "state": { "@type": "connectionStateReady" }
    }));

    // Dispatch responses in reverse order across multiple spawned tasks.
    let mut handles = Vec::new();
    for (idx, extra, rx) in waiters.into_iter().rev() {
        let corr = Arc::clone(&correlator);
        handles.push(tokio::spawn(async move {
            corr.dispatch_frame(json!({
                "@type": "ok",
                "@extra": extra,
                "seq": idx,
            }));
            let resp = rx.await.expect("correlated response");
            assert_eq!(resp["seq"], json!(idx));
        }));
    }

    for handle in handles {
        handle.await.expect("task succeeded");
    }

    assert_eq!(correlator.pending_count(), 0);
    let update = updates_rx.recv().await.expect("broadcast update");
    assert!(matches!(update, TdUpdate::ConnectionState { .. }));
}

#[tokio::test]
async fn correlator_cancel_and_fail_all_release_pending_waiters() {
    let correlator = ResponseCorrelator::new(8);
    let (extra_cancel, rx_cancel) = correlator.register().expect("register");
    let (_extra_fail, rx_fail) = correlator.register().expect("register");
    assert_eq!(correlator.pending_count(), 2);

    correlator.cancel(&extra_cancel);
    assert!(rx_cancel.await.is_err());
    assert_eq!(correlator.pending_count(), 1);

    correlator.fail_all();
    assert!(rx_fail.await.is_err());
    assert_eq!(correlator.pending_count(), 0);
}

#[test]
fn privacy_startup_builder_sets_all_zero_telemetry_options_and_optional_controls() {
    let base = build_privacy_startup_requests(None, false);
    assert_eq!(base.len(), 7);

    let required_options = [
        "disable_network_statistics",
        "disable_persistent_network_statistics",
        "disable_top_chats",
        "ignore_inline_thumbnails",
        "ignore_file_names",
        "use_pfs",
        "use_storage_optimizer",
    ];
    for (idx, name) in required_options.iter().enumerate() {
        assert_eq!(base[idx]["@type"], "setOption");
        assert_eq!(base[idx]["name"], *name);
        assert_eq!(base[idx]["value"]["@type"], "optionValueBoolean");
        assert_eq!(base[idx]["value"]["value"], true);
    }

    let socks = TdProxyRequest {
        server: "127.0.0.1".to_string(),
        port: 1080,
        enable: true,
        proxy_type: TdProxyType::Socks5 {
            username: "u".to_string(),
            password: "p".to_string(),
        },
    };
    let hardened = build_privacy_startup_requests(Some(&socks), true);
    assert_eq!(hardened.len(), 9);
    assert_eq!(hardened[0]["@type"], "setNetworkType");
    assert_eq!(hardened[0]["type"]["@type"], "networkTypeNone");
    assert_eq!(hardened[8]["@type"], "addProxy");
    assert_eq!(hardened[8]["server"], "127.0.0.1");
    assert_eq!(hardened[8]["port"], 1080);
    assert_eq!(hardened[8]["type"]["@type"], "proxyTypeSocks5");

    let http_proxy = TdProxyRequest {
        server: "proxy.local".to_string(),
        port: 8080,
        enable: true,
        proxy_type: TdProxyType::Http {
            username: String::new(),
            password: String::new(),
            http_only: true,
        },
    };
    assert_eq!(http_proxy.to_tdlib_json()["type"]["@type"], "proxyTypeHttp");
    assert_eq!(http_proxy.to_tdlib_json()["type"]["http_only"], true);

    let mtproto = TdProxyRequest {
        server: "mt.local".to_string(),
        port: 443,
        enable: true,
        proxy_type: TdProxyType::Mtproto {
            secret: "deadbeef".to_string(),
        },
    };
    assert_eq!(mtproto.to_tdlib_json()["type"]["@type"], "proxyTypeMtproto");
}

#[tokio::test]
async fn client_applies_privacy_startup_and_auth_methods_with_redacted_debug() {
    let mock = MockTdTransport::new();
    let client = TdClient::new(mock.clone());

    let cfg = PrivacyStartupConfig::new(None, true);
    client.apply_privacy_config(&cfg).await.expect("privacy");

    let params = TdlibParameters {
        database_directory: "db".to_string(),
        files_directory: "files".to_string(),
        database_encryption_key: "super-secret-db-key".to_string(),
        use_file_database: true,
        use_chat_info_database: true,
        use_message_database: true,
        use_secret_chats: true,
        api_id: 12345,
        api_hash: "super-secret-api-hash".to_string(),
        system_language_code: "en".to_string(),
        device_model: "Desktop".to_string(),
        application_version: "0.1.0".to_string(),
    };
    let debug_text = format!("{params:?}");
    assert!(!debug_text.contains("super-secret-db-key"));
    assert!(!debug_text.contains("super-secret-api-hash"));

    client.set_tdlib_parameters(&params).await.expect("params");
    client
        .request_qr_code_authentication(&[42])
        .await
        .expect("qr");
    client
        .set_authentication_phone_number("+15550001111")
        .await
        .expect("phone");
    client
        .check_authentication_code("12345")
        .await
        .expect("code");
    client
        .check_authentication_password("cloud-pass")
        .await
        .expect("password");
    client.log_out().await.expect("logout");

    let recorded = mock.recorded_requests();
    assert_eq!(recorded[0]["@type"], "setNetworkType");
    assert!(recorded.iter().any(|r| r["@type"] == "setTdlibParameters"));
    assert!(recorded
        .iter()
        .any(|r| r["@type"] == "requestQrCodeAuthentication"));
    assert!(recorded
        .iter()
        .any(|r| r["@type"] == "setAuthenticationPhoneNumber"));
    assert!(recorded
        .iter()
        .any(|r| r["@type"] == "checkAuthenticationCode"));
    assert!(recorded
        .iter()
        .any(|r| r["@type"] == "checkAuthenticationPassword"));
    assert!(recorded.iter().any(|r| r["@type"] == "logOut"));

    // Verify execute_sync recording too.
    let sync_resp = mock
        .execute_sync(json!({ "@type": "getOption", "name": "version" }))
        .expect("sync execute");
    assert_eq!(sync_resp["@type"], "ok");
    assert_eq!(mock.recorded_sync_requests().len(), 1);

    // Verify QR / 2FA authorization state parsing.
    let qr_update = TdUpdate::from_json(json!({
        "@type": "updateAuthorizationState",
        "authorization_state": {
            "@type": "authorizationStateWaitOtherDeviceConfirmation",
            "link": "tg://login?token=abc"
        }
    }));
    assert_eq!(
        qr_update,
        TdUpdate::AuthorizationState(AuthorizationState::WaitOtherDeviceConfirmation {
            link: "tg://login?token=abc".to_string()
        })
    );
}
