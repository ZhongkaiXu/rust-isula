use std::time::Duration;

use http_body_util::Full;
use hyper::body::Bytes;
use hyper::client::conn::http1;
use hyper::header::{CONNECTION, CONTENT_TYPE, HOST};
use hyper::Request;
use hyper_util::rt::TokioIo;
use serde::{de::DeserializeOwned, Serialize};
use tokio::net::UnixStream;
use tokio::time::timeout;

use super::response;

const DEFAULT_TIMEOUT: Duration = Duration::from_secs(5);
// get_body() in iSulad's rest_service_common.c rejects lengths >= 128 KiB.
const REQUEST_LIMIT: usize = 128 * 1024;

pub struct Transport<'a> {
    socket: &'a str,
    request_timeout: Option<Duration>,
}

impl<'a> Transport<'a> {
    pub fn new(host: &'a str) -> Result<Self, String> {
        let socket = host
            .strip_prefix("unix://")
            .filter(|path| path.starts_with('/') && path.len() > 1)
            .ok_or_else(|| format!("REST requires an absolute Unix socket address, got {host}"))?;
        Ok(Self {
            socket,
            request_timeout: Some(DEFAULT_TIMEOUT),
        })
    }

    /// Long-running operations can disable the request deadline without
    /// disabling the connection timeout.
    pub fn with_request_timeout(mut self, duration: Option<Duration>) -> Self {
        self.request_timeout = duration;
        self
    }

    /// Send one JSON request. Do not retry an operation after it may have run.
    pub async fn post<T: Serialize + ?Sized, R: DeserializeOwned>(
        &self,
        path: &str,
        body: &T,
    ) -> Result<R, String> {
        self.request(path, body)
            .await?
            .decode()
            .map_err(|error| format!("REST POST {path}: {error}"))
    }

    pub(super) async fn request<T: Serialize + ?Sized>(
        &self,
        path: &str,
        body: &T,
    ) -> Result<response::Reply, String> {
        let request = json_request(path, body)?;
        let stream = timeout(DEFAULT_TIMEOUT, UnixStream::connect(self.socket))
            .await
            .map_err(|_| format!("connection to {} timed out", self.socket))?
            .map_err(|error| format!("cannot connect to {}: {error}", self.socket))?;

        let exchange = send(stream, request);
        let result = match self.request_timeout {
            Some(duration) => timeout(duration, exchange)
                .await
                .map_err(|_| format!("REST POST {path} timed out"))?,
            None => exchange.await,
        };
        result.map_err(|error| format!("REST POST {path}: {error}"))
    }
}

fn json_request<T: Serialize + ?Sized>(
    path: &str,
    body: &T,
) -> Result<Request<Full<Bytes>>, String> {
    if !path.starts_with('/') {
        return Err("REST endpoint must start with '/'".into());
    }
    let mut data =
        serde_json::to_vec(body).map_err(|error| format!("cannot encode REST request: {error}"))?;
    // The native client sends strlen(json) + 1, including the terminating NUL.
    data.push(0);
    if data.len() >= REQUEST_LIMIT {
        return Err(format!(
            "REST request must be smaller than {REQUEST_LIMIT} bytes"
        ));
    }

    Request::post(path)
        .header(HOST, "localhost")
        .header(CONTENT_TYPE, "application/json")
        .header(CONNECTION, "close")
        .body(Full::new(Bytes::from(data)))
        .map_err(|error| format!("invalid REST request: {error}"))
}

async fn send(
    stream: UnixStream,
    request: Request<Full<Bytes>>,
) -> Result<response::Reply, String> {
    let (mut sender, connection) = http1::handshake(TokioIo::new(stream))
        .await
        .map_err(|error| format!("HTTP handshake failed: {error}"))?;
    let exchange = async {
        let reply = sender
            .send_request(request)
            .await
            .map_err(|error| format!("HTTP request failed: {error}"))?;
        response::read(reply).await
    };

    // Drive Hyper in the caller's task so cancellation drops the socket too.
    // The connection can close while the last response bytes are buffered.
    tokio::pin!(exchange);
    tokio::select! {
        result = &mut exchange => result,
        closed = connection => {
            closed.map_err(|error| format!("HTTP connection failed: {error}"))?;
            exchange.await
        }
    }
}
