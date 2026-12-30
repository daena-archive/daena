use super::*;
use crate::app_update::{evaluate_update, GithubRelease, ReleaseAsset};
use serde_json::json;
use std::{
    io::{BufRead, BufReader, Write},
    net::TcpListener,
};
use tauri::test::{mock_builder, mock_context, noop_assets};

// Disposable Tauri signer fixture for "signed fixture\n", --app-version 1.2.3.
const PUBLIC: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IEFGN0JGRTBFQzI4Q0I5RTcKUldUbnVZekNEdjU3cjlKVFZQaGFYVVBZNmlzUjg2WTQ4ZHBpMllDMVRBTXFVNDdUWHBITU9XczAK";
const OTHER: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDFBMzZBQkQyNTJBMEIzNzMKUldSenM2QlMwcXMyR3ZNUmFOS3ZrWnlrcEJSUWhjQWU3VlJKU1VtaEhaL1dnRDYwK1hzZmRiOTMK";
const SIGNATURE: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIHRhdXJpIHNlY3JldCBrZXkKUlVUbnVZekNEdjU3cjRvTStHTTVjMDhpMmh0a2RyUzBlWFJ5RjVkeUtkM0ppU0lnY2ZHcEtWSHZsQk54a3IrNVdQcEFZb2FtbDh2TndZV3VOMjlQa08xOWZKaytzNFZ1TmdRPQp0cnVzdGVkIGNvbW1lbnQ6IHRpbWVzdGFtcDoxNzk4NTk5MjE3CWZpbGU6dXBkYXRlci12MS4yLjMtbWFjb3MtYWFyY2g2NC5hcHAudGFyLmd6CXZlcnNpb246MS4yLjMKV0xmK3Vlek1KNTlEc09yQVJscURzRFdpQjdJSjVKTndZbGZ6c3hhL2lnQ3lSWFRxQSt4ZHhqUHJPbTVpTGdpVGt6R3NHVkpPaVZIdnl2RXR6a3hlQ0E9PQo=";
const TARGET: &str = "darwin-aarch64";
const PAYLOAD: &str = "signed fixture\n";

fn release() -> AppUpdateCheck {
    let asset = |name: &str| ReleaseAsset {
        name: name.into(),
        state: "uploaded".into(),
        size: PAYLOAD.len() as u64,
    };
    let release = GithubRelease {
        tag_name: "v1.2.3".into(),
        html_url: format!("{DOWNLOAD_PAGE}/tag/v1.2.3"),
        draft: false,
        prerelease: false,
        assets: vec![
            asset("updater.json"),
            asset("updater-v1.2.3-macos-aarch64.app.tar.gz"),
        ],
    };
    evaluate_update(
        &"0.1.0".parse().unwrap(),
        &[release],
        Default::default(),
        false,
    )
    .unwrap()
}

fn session() -> (Downloads, Uuid) {
    let downloads = Downloads {
        target: Some(TARGET.into()),
        slot: Mutex::default(),
    };
    let id = downloads.begin_check(UpdateChannelPreference::Auto);
    assert!(matches!(
        downloads.offer(id, &release(), true),
        Some(Availability::Available { .. })
    ));
    (downloads, id)
}

#[test]
#[cfg(any(target_os = "linux", target_os = "macos"))]
fn package_replacement_needs_a_writable_parent_and_a_real_package() {
    use std::os::unix::fs::{symlink, PermissionsExt};
    let root = std::env::temp_dir().join(Uuid::new_v4().to_string());
    let package = root.join("Daena");
    let alias = root.join("alias");
    std::fs::create_dir(&root).unwrap();
    assert!(!replaceable(&package));
    #[cfg(target_os = "macos")]
    std::fs::create_dir(&package).unwrap();
    #[cfg(target_os = "linux")]
    std::fs::write(&package, b"AppImage").unwrap();
    assert!(replaceable(&package));
    symlink(&package, &alias).unwrap();
    assert!(!replaceable(&alias));
    let original = root.metadata().unwrap().permissions();
    std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o555)).unwrap();
    let allowed = replaceable(&package);
    std::fs::set_permissions(&root, original).unwrap();
    std::fs::remove_dir_all(root).unwrap();
    assert!(!allowed);
}

#[test]
fn manual_fallback_for_unsupported_builds_and_incompatible_releases() {
    let mut check = release();
    let (mut downloads, _) = session();
    let id = downloads.begin_check(UpdateChannelPreference::Auto);
    assert!(matches!(
        downloads.offer(id, &check, false),
        Some(Availability::Unsupported)
    ));
    assert!(matches!(downloads.start(id), Err(Failure::Stale)));
    downloads.target = None;
    assert!(matches!(
        downloads.offer(id, &check, true),
        Some(Availability::Unsupported)
    ));
    assert!(matches!(
        Offer::new(&check, "darwin-x86_64"),
        Err(Availability::Unsupported)
    ));
    assert!(matches!(
        Offer::new(&check, "windows-aarch64"),
        Err(Availability::Missing)
    ));
    check.assets[1].size = MAX_PAYLOAD + 1;
    assert!(Offer::new(&check, TARGET).is_err());
    check.assets[1].size = 100;
    check.assets[0].state = "new".into();
    assert!(Offer::new(&check, TARGET).is_err());
    check.assets.remove(0);
    assert!(Offer::new(&check, TARGET).is_err());
    let mut check = release();
    check.current = "1.2.3".into();
    assert!(Offer::new(&check, TARGET).is_err());
    check.current = "1.2.2".into();
    check.html_url.push_str("/other");
    assert!(Offer::new(&check, TARGET).is_err());
}

#[test]
fn only_github_https_delivery_hosts() {
    assert!(delivery(
        &"https://release-assets.githubusercontent.com/a?b"
            .parse()
            .unwrap()
    ));
    for url in [
        "http://release-assets.githubusercontent.com/a",
        "https://release-assets.githubusercontent.com.other.test/a",
        "https://user@objects.githubusercontent.com/a",
        "https://objects.githubusercontent.com:444/a",
        "https://github.com/other/repo",
    ] {
        assert!(!delivery(&url.parse().unwrap()));
    }
}

#[test]
fn cancellation_rotation_duplicates_and_stale_completions() {
    let (downloads, id) = session();
    let (_, mut cancelled) = downloads.start(id).unwrap();
    assert!(matches!(downloads.start(id), Err(Failure::Busy)));
    let retry = downloads.cancel(id, true).unwrap().parse().unwrap();
    assert_eq!(cancelled.try_recv(), Ok(()));
    assert!(matches!(downloads.start(id), Err(Failure::Stale)));
    let (_, mut running) = downloads.start(retry).unwrap();
    assert_eq!(
        downloads.finish(id, Err(Failure::Network)),
        Err(Failure::Cancelled)
    );
    assert!(matches!(downloads.start(retry), Err(Failure::Busy)));
    downloads.change_channel(UpdateChannelPreference::Beta);
    downloads.change_channel(UpdateChannelPreference::Auto);
    assert_eq!(
        running.try_recv(),
        Err(oneshot::error::TryRecvError::Closed)
    );
    assert!(matches!(downloads.start(retry), Err(Failure::Stale)));
    let next_channel = downloads.begin_check(UpdateChannelPreference::Beta);
    let back = downloads.begin_check(UpdateChannelPreference::Auto);
    assert!(downloads.offer(next_channel, &release(), true).is_none());
    downloads.offer(back, &release(), true).unwrap();
    assert!(matches!(downloads.start(retry), Err(Failure::Stale)));
    downloads.start(back).unwrap();
    assert_eq!(
        downloads.finish(back, Err(Failure::Network)),
        Err(Failure::Network)
    );
    downloads.start(back).unwrap();
    assert_eq!(
        downloads.finish(back, Err(Failure::Verification)),
        Err(Failure::Verification)
    );
    assert!(matches!(downloads.start(back), Err(Failure::Stale)));
}

#[test]
fn plugin_webview_cannot_use_a_live_handle() {
    let (downloads, id) = session();
    let app = mock_builder()
        .manage(downloads)
        .invoke_handler(tauri::generate_handler![
            app_download_update,
            app_cancel_update,
            crate::app_close::app_prepare_update,
            crate::app_close::app_cancel_install
        ])
        .build(mock_context(noop_assets()))
        .unwrap();
    let plugin = tauri::WebviewWindowBuilder::new(&app, "plugin-example", Default::default())
        .build()
        .unwrap();
    for cmd in [
        "app_download_update",
        "app_cancel_update",
        "app_prepare_update",
        "app_cancel_install",
    ] {
        tauri::test::assert_ipc_response(
            &plugin,
            tauri::webview::InvokeRequest {
                cmd: cmd.into(),
                callback: tauri::ipc::CallbackFn(0),
                error: tauri::ipc::CallbackFn(1),
                url: "tauri://localhost".parse().unwrap(),
                body: tauri::ipc::InvokeBody::Json(
                    json!({"id":id,"ticket":id,"progress":"__CHANNEL__:4","retry":false}),
                ),
                headers: Default::default(),
                invoke_key: tauri::test::INVOKE_KEY.into(),
            },
            Err(
                if cmd == "app_prepare_update" || cmd == "app_cancel_install" {
                    json!({"kind":"stale"})
                } else {
                    json!("stale")
                },
            ),
        );
    }
    assert!(app.state::<Downloads>().start(id).is_ok());
}

// Serve exactly one local response. A short body with a larger advertised
// length models a connection dropping before the final chunk.
fn response(body: &str, length: Option<usize>) -> reqwest::Url {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/", listener.local_addr().unwrap());
    let header = length
        .map(|n| format!("Content-Length: {n}\r\n"))
        .unwrap_or_default();
    let wire = format!("HTTP/1.1 200 OK\r\n{header}Connection: close\r\n\r\n{body}");
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut request = BufReader::new(&stream);
        let mut line = String::new();
        loop {
            line.clear();
            assert_ne!(
                request.read_line(&mut line).unwrap(),
                0,
                "incomplete request"
            );
            if line == "\r\n" {
                break;
            }
        }
        stream.write_all(wire.as_bytes()).unwrap();
    });
    url.parse().unwrap()
}

async fn fixture(offer: &Offer, key: &str) -> Update {
    let mut context = mock_context(noop_assets());
    context.config_mut().plugins.0.insert(
        "updater".into(),
        json!({
            "pubkey": key, "requireSignedVersion": true
        }),
    );
    let app = mock_builder()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .build(context)
        .unwrap();
    let manifest = json!({"version":"1.2.3","platforms":{(TARGET):{
        "url":offer.url(&offer.filename),"signature":SIGNATURE
    }}})
    .to_string();
    app.updater_builder()
        .target(TARGET)
        .no_proxy()
        .endpoints(vec![response(&manifest, Some(manifest.len()))])
        .unwrap()
        .build()
        .unwrap()
        .check()
        .await
        .unwrap()
        .unwrap()
}

#[tokio::test]
async fn signed_download_and_manifest_binding() {
    let (downloads, id) = session();
    let (offer, _cancel) = downloads.start(id).unwrap();
    let mut update = fixture(&offer, PUBLIC).await;
    offer.validate(&update).unwrap();
    let mut bad = update.clone();
    bad.raw_json["version"] = json!("1.2.4");
    assert!(offer.validate(&bad).is_err());
    let mut bad = update.clone();
    bad.download_url.set_host(Some("other.example")).unwrap();
    assert!(offer.validate(&bad).is_err());
    let mut other = offer.clone();
    other.filename = "updater-v1.2.3-linux-aarch64.AppImage".into();
    let bad = fixture(&other, PUBLIC).await;
    assert!(other.validate(&bad).is_err());

    // Only test code substitutes a loopback payload after the URL checks.
    update.download_url = response(PAYLOAD, None);
    let events = Mutex::new(Vec::new());
    let bytes = download(&update, offer.size, |p| events.lock().unwrap().push(p))
        .await
        .unwrap();
    let events = events.into_inner().unwrap();
    assert_eq!(events[0].total, None);
    assert!(events.last().unwrap().verifying);
    assert_eq!(bytes, PAYLOAD.as_bytes());
    assert_eq!(downloads.finish(id, Ok((update, bytes))).unwrap(), "v1.2.3");
    assert!(matches!(downloads.start(id), Err(Failure::Busy)));
    assert!(downloads.verified(id));
    assert!(downloads.take_verified(Uuid::new_v4()).is_none());
    let package = downloads.take_verified(id).unwrap();
    assert_eq!(package.version(), "1.2.3");
    assert!(downloads.take_verified(id).is_none());
    assert!(matches!(downloads.start(id), Err(Failure::Stale)));
}

#[tokio::test]
async fn failed_transfers_never_return_bytes() {
    let offer = Offer::new(&release(), TARGET).unwrap();
    for (key, body, error) in [
        (PUBLIC, "short", Failure::Network),
        (PUBLIC, "edited fixture\n", Failure::Verification),
        (OTHER, PAYLOAD, Failure::Verification),
    ] {
        let mut update = fixture(&offer, key).await;
        update.download_url = response(body, Some(PAYLOAD.len()));
        assert_eq!(download(&update, offer.size, |_| {}).await, Err(error));
    }
}
