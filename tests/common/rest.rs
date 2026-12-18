use std::time::Duration;

use serde_json::Value;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{UnixListener, UnixStream};
use tokio::task::JoinHandle;
use tokio::time::timeout;

/// Check the wire format independently of the client's HTTP implementation.
async fn read_request(stream: &mut UnixStream, path: &str) -> Value {
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    reader.read_line(&mut line).await.unwrap();
    assert_eq!(line, format!("POST {path} HTTP/1.1\r\n"));

    let mut length = None;
    let mut json = false;
    let mut localhost = false;
    loop {
        line.clear();
        assert_ne!(reader.read_line(&mut line).await.unwrap(), 0);
        if line == "\r\n" {
            break;
        }
        let (name, value) = line.split_once(':').unwrap();
        match name.to_ascii_lowercase().as_str() {
            "host" => localhost = value.trim() == "localhost",
            "content-type" => json = value.trim() == "application/json",
            "content-length" => length = Some(value.trim().parse::<usize>().unwrap()),
            _ => {}
        }
    }
    assert!(localhost && json);
    let mut body = vec![0; length.expect("missing Content-Length")];
    reader.read_exact(&mut body).await.unwrap();
    assert_eq!(body.pop(), Some(0), "missing iSulad request terminator");
    serde_json::from_slice(&body).unwrap()
}

fn listen() -> (String, tempfile::TempDir, UnixListener) {
    let directory = tempfile::tempdir().unwrap();
    let socket = directory.path().join("isulad.sock");
    let listener = UnixListener::bind(&socket).unwrap();
    (format!("unix://{}", socket.display()), directory, listener)
}

async fn respond(listener: &UnixListener, path: &str, status: &str, body: &str) -> Value {
    timeout(Duration::from_secs(5), async {
        let (mut stream, _) = listener.accept().await.unwrap();
        let request = read_request(&mut stream, path).await;
        let reply = format!(
            "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        );
        stream.write_all(reply.as_bytes()).await.unwrap();
        request
    })
    .await
    .expect("REST request timed out")
}

pub fn serve(path: &'static str, status: &str, body: &str) -> (String, JoinHandle<Value>) {
    let (host, directory, listener) = listen();
    let (status, body) = (status.to_owned(), body.to_owned());
    let task = tokio::spawn(async move {
        let _directory = directory;
        respond(&listener, path, &status, &body).await
    });
    (host, task)
}

pub fn sequence(replies: Vec<(&'static str, Value)>) -> (String, JoinHandle<Vec<Value>>) {
    let (host, directory, listener) = listen();
    let task = tokio::spawn(async move {
        let _directory = directory;
        let mut requests = Vec::new();
        for (path, body) in replies {
            requests.push(respond(&listener, path, "200 OK", &body.to_string()).await);
        }
        requests
    });
    (host, task)
}
