use std::process::{Command, Output};

use risula::rest;
use serde_json::{json, Value};

use super::mock;

const LIST: &str = "/ContainerService/List";
const INSPECT: &str = "/ContainerService/Inspect";
const IMAGE: &str = "/ImagesService/Inspect";
const STATS: &str = "/ContainerService/Stats";
const MISSING: &str = "No such image or container or accelerator";

async fn run(host: String, args: &[&str]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_risula"));
    command
        .env("ISULAD_HOST", host)
        .env("RISULA_PROTOCOL", "rest")
        .args(args);
    tokio::task::spawn_blocking(move || command.output().unwrap())
        .await
        .unwrap()
}

async fn query(args: &[&str], path: &'static str, body: Value) -> (String, Value) {
    let (host, server) = mock::serve(path, "200 OK", &body.to_string());
    let out = run(host, args).await;
    assert!(out.status.success(), "{out:?}");
    (
        String::from_utf8(out.stdout).unwrap(),
        server.await.unwrap(),
    )
}

#[tokio::test]
async fn ps_encodes_filter_sets_and_sorts_all_containers() {
    let reply = json!({"containers":[
        {"id":"aaaaaaaaaaaaaa","startat":"2026-01-01T00:00:00Z"},
        {"id":"bbbbbbbbbbbbbb","startat":"2026-02-01T00:00:00Z"}
    ]});
    let (text, request) = query(
        &["ps", "-aq", "-f", "status=exited", "-f", "name=demo"],
        LIST,
        reply,
    )
    .await;
    assert_eq!(text, "bbbbbbbbbbbbbb\naaaaaaaaaaaaaa\n");
    assert_eq!(
        request,
        json!({"all":true,"filters":{"status":{"exited":true},"name":{"demo":true}}})
    );
}

#[tokio::test]
async fn ps_preserves_native_created_and_health_fields() {
    let reply = json!({"containers":[{
        "id":"abc","status":3,"Created":1725000000000000000_i64,
        "HealthState":"healthy","restartcount":2,"ports":"80/tcp"
    }]});
    let (host, server) = mock::serve(LIST, "200 OK", &reply.to_string());
    let rows = rest::list_containers(&host, Default::default())
        .await
        .unwrap();
    assert_eq!(server.await.unwrap(), json!({}));
    assert_eq!(rows[0].created, 1725000000000000000);
    assert_eq!(rows[0].health_state, "healthy");
    assert_eq!(rows[0].restartcount, 2);
    assert_eq!(rows[0].ports, "80/tcp");
}

#[tokio::test]
async fn ps_latest_overrides_other_filters_and_accepts_empty_lists() {
    let (text, request) = query(
        &["ps", "-lq", "-n", "8", "-f", "name=demo"],
        LIST,
        json!({}),
    )
    .await;
    assert!(text.is_empty());
    assert_eq!(request, json!({"filters":{"last_n":{"1":true}}}));
}

#[tokio::test]
async fn inspect_preserves_format_and_timeout_across_image_lookup() {
    for reason in [MISSING, "Inspect invalid name"] {
        let (host, server) = mock::sequence(vec![
            (INSPECT, json!({"container_json":r#"{"Name":"first"}"#})),
            (INSPECT, json!({"cc":1,"errmsg":reason})),
            (IMAGE, json!({"image_json":r#"{"Name":"second"}"#})),
        ]);
        let out = run(
            host,
            &["inspect", "-t", "0x10", "-f", "{{.Name}}", "a", "b"],
        )
        .await;
        assert!(out.status.success(), "{out:?}");
        assert_eq!(out.stdout, b"first\nsecond\n");
        let requests = server.await.unwrap();
        assert_eq!(requests[0], json!({"id":"a","bformat":true,"timeout":16}));
        assert_eq!(requests[1], json!({"id":"b","bformat":true,"timeout":16}));
        assert_eq!(requests[2], requests[1]);
    }
}

#[tokio::test]
async fn inspect_denial_has_no_partial_output_or_image_lookup() {
    let (host, server) = mock::sequence(vec![
        (INSPECT, json!({"container_json":"{}"})),
        (INSPECT, json!({"cc":42,"errmsg":"denied"})),
    ]);
    let out = run(host, &["inspect", "-t", "0", "a", "b"]).await;
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    assert!(String::from_utf8_lossy(&out.stderr).contains("denied"));
    assert_eq!(
        server.await.unwrap(),
        [json!({"id":"a"}), json!({"id":"b"})]
    );
}

#[tokio::test]
async fn inspect_http_failure_is_not_a_missing_container() {
    let body = json!({"cc":1,"errmsg":MISSING});
    let (host, server) = mock::serve(INSPECT, "500 Internal Server Error", &body.to_string());
    let out = run(host, &["inspect", "obj"]).await;
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("HTTP 500"));
    assert_eq!(server.await.unwrap(), json!({"id":"obj","timeout":120}));
}

#[tokio::test]
async fn port_uses_container_inspect_and_normalizes_filters() {
    let data = json!({"NetworkSettings":{"Ports":{
        "80/tcp":{"Element":{"host":[{"HostPort":"8080"}]}},
        "53/udp":{"Element":{"host":[{"HostIP":"::1","HostPort":"5353"}]}}
    }}});
    let (text, request) = query(
        &["port", "demo", "0x50"],
        INSPECT,
        json!({"container_json":data.to_string()}),
    )
    .await;
    assert_eq!(request, json!({"id":"demo","timeout":120}));
    assert_eq!(text, "80/tcp -> 0.0.0.0:8080\n");
}

#[tokio::test]
async fn port_never_inspects_an_image() {
    let (host, server) = mock::serve(
        INSPECT,
        "200 OK",
        &json!({"cc":1,"errmsg":MISSING}).to_string(),
    );
    let out = run(host, &["port", "missing"]).await;
    assert_eq!(out.status.code(), Some(255));
    assert!(String::from_utf8_lossy(&out.stderr).contains(MISSING));
    assert_eq!(server.await.unwrap(), json!({"id":"missing","timeout":120}));
}

#[tokio::test]
async fn stats_original_requests_all_in_one_sample() {
    let reply = json!({"container_stats":[{
        "id":"abc","name":"demo","status":"running","cpu_use_nanos":100,
        "cpu_system_use":1000,"online_cpus":4,"pids_current":2,"mem_used":900,
        "mem_limit":1024,"cache":123,"blkio_read":1024,"blkio_write":2048
    }]});
    let (text, request) = query(&["stats", "-a", "--original"], STATS, reply).await;
    assert_eq!(request, json!({"all":true,"containers":[]}));
    assert_eq!(
        text.lines()
            .nth(1)
            .unwrap()
            .split_whitespace()
            .collect::<Vec<_>>(),
        [
            "abc", "2", "running", "100", "1000", "4", "1024", "2048", "900", "1024", "0", "123",
            "demo"
        ]
    );
}

#[tokio::test]
async fn stats_no_stream_uses_two_samples_and_working_set_memory() {
    let sample = |cpu, system| {
        json!({"container_stats":[{
            "id":"abc","cpu_use_nanos":cpu,"cpu_system_use":system,"online_cpus":4,
            "mem_used":900,"mem_limit":1024,"workingset_bytes":512
        }]})
    };
    let (host, server) =
        mock::sequence(vec![(STATS, sample(100, 1000)), (STATS, sample(150, 1200))]);
    let out = run(host, &["stats", "--no-stream", "one", "two"]).await;
    assert!(out.status.success(), "{out:?}");
    assert_eq!(
        server.await.unwrap(),
        vec![json!({"containers":["one","two"]}); 2]
    );
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(text.contains("100.00"));
    assert!(text.contains("512.00 B / 1024.00 B"));
    assert!(text.contains("50.00"));
}
