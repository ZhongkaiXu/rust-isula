#[path = "common/rest.rs"]
mod mock;
#[path = "rest/queries.rs"]
mod queries;

use std::process::Command;
use std::time::Duration;

use risula::client::{Client, Protocol};
use risula::rest;
use serde_json::json;

const VERSION: &str = "/ContainerService/Version";
const INFO: &str = "/ContainerService/Info";

#[tokio::test]
async fn version_reads_native_fields_and_sends_an_empty_object() {
    let (host, server) = mock::serve(
        VERSION,
        "200 OK",
        r#"{"version":"2.1.5","git_commit":"abc","build_time":"today","root_path":"/srv"}"#,
    );
    let version = Client::new(&host, Protocol::Rest).version().await.unwrap();
    assert_eq!(server.await.unwrap(), json!({}));
    assert_eq!(version.version, "2.1.5");
    assert_eq!(version.git_commit, "abc");
    assert_eq!(version.build_time, "today");
    assert_eq!(version.root_path, "/srv");
}

#[tokio::test]
async fn info_accepts_omitted_defaults_and_extra_runtime_fields() {
    let (host, server) = mock::serve(
        INFO,
        "200 OK",
        r#"{"version":"2.1.5","cRunning":1,"runtimes":["runc"],"default_runtime":"runc"}"#,
    );
    let info = Client::new(&host, Protocol::Rest).info().await.unwrap();
    assert_eq!(server.await.unwrap(), json!({}));
    assert_eq!(info.c_running, 1);
    assert_eq!(info.c_paused, 0);
    assert_eq!(info.c_stopped, 0);
    assert!(info.driver_name.is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn version_flag_overrides_grpc_environment_and_uses_selected_socket() {
    let (host, server) = mock::serve(
        VERSION,
        "200 OK",
        r#"{"version":"2.1.5","git_commit":"abc","build_time":"today","cc":0}"#,
    );
    let output = Command::new(env!("CARGO_BIN_EXE_risula"))
        .env("RISULA_PROTOCOL", "grpc")
        .env("ISULAD_HOST", "unix:///unused.sock")
        .args(["version", "--protocol", "rest", "-H", &host])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    assert_eq!(server.await.unwrap(), json!({}));
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        format!(
            "Client:\n  Version:\t{}\n\nServer:\n  Version:\t2.1.5\n  Git commit:\tabc\n  Built:\ttoday\n",
            env!("CARGO_PKG_VERSION")
        )
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn info_from_environment_prints_all_state_counters_and_driver_lines() {
    let (host, server) = mock::serve(
        INFO,
        "200 OK",
        r#"{
            "containers_num":6,"cRunning":1,"cPaused":2,"cStopped":3,"images_num":7,
            "version":"2.1.5","driver_name":"overlay","driver_status":"first\nsecond\n",
            "architecture":"aarch64","cpus":64,"total_mem":124,"isulad_root_dir":"/srv"
        }"#,
    );
    let output = Command::new(env!("CARGO_BIN_EXE_risula"))
        .env("RISULA_PROTOCOL", "rest")
        .env("ISULAD_HOST", host)
        .arg("info")
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    assert_eq!(server.await.unwrap(), json!({}));
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        concat!(
            "Containers: 6\n Running: 1\n Paused: 2\n Stopped: 3\nImages: 7\n",
            "Server Version: 2.1.5\nStorage Driver: overlay\n first\n second\n",
            "Architecture: aarch64\nCPUs: 64\nTotal Memory: 124 GB\niSulad Root Dir: /srv\n"
        )
    );
}

#[tokio::test]
async fn errors_preserve_http_status_and_daemon_details() {
    for (status, body, detail) in [
        (
            "200 OK",
            r#"{"cc":42,"errmsg":"denied"}"#,
            "server error (code 42): denied",
        ),
        (
            "500 Internal Server Error",
            r#"{"cc":7,"errmsg":"bad request"}"#,
            "HTTP 500 Internal Server Error: server error (code 7): bad request",
        ),
        ("501 Not Implemented", "", "HTTP 501 Not Implemented"),
        ("404 Not Found", "missing", "HTTP 404 Not Found"),
        ("200 OK", "{", "invalid JSON response"),
        (
            "200 OK",
            r#"{"cRunning":"not a number"}"#,
            "invalid response fields",
        ),
    ] {
        let (host, server) = mock::serve(INFO, status, body);
        let error = rest::info(&host).await.unwrap_err();
        assert_eq!(server.await.unwrap(), json!({}));
        assert!(error.contains(INFO) && error.contains(detail), "{error}");
    }
}

#[tokio::test]
async fn rest_rejects_tcp_and_reports_missing_sockets() {
    let error = rest::version("tcp://127.0.0.1:1234").await.unwrap_err();
    assert!(error.contains("Unix socket"));
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("missing.sock");
    let error = rest::info(&format!("unix://{}", path.display()))
        .await
        .unwrap_err();
    assert!(error.contains("cannot connect") && error.contains("missing.sock"));
}

#[tokio::test]
async fn deadline_covers_waiting_for_the_http_reply() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("silent.sock");
    let _listener = tokio::net::UnixListener::bind(&path).unwrap();
    let host = format!("unix://{}", path.display());
    let error = rest::Transport::new(&host)
        .unwrap()
        .with_request_timeout(Some(Duration::from_millis(50)))
        .post::<_, serde_json::Value>(VERSION, &json!({}))
        .await
        .unwrap_err();
    assert!(
        error.contains("timed out") && error.contains(VERSION),
        "{error}"
    );
}
