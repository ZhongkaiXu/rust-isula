use http_body_util::{BodyExt, LengthLimitError, Limited};
use hyper::body::{Bytes, Incoming};
use hyper::{Response, StatusCode};
use serde::{de::DeserializeOwned, Deserialize};

// Bound buffered JSON, including replies sent without Content-Length.
const RESPONSE_LIMIT: usize = 64 * 1024 * 1024;

#[derive(Deserialize)]
struct ServerStatus {
    // iSulad's simplified JSON encoding can omit zero-valued fields.
    #[serde(default)]
    cc: u32,
    errmsg: Option<String>,
}

pub(super) struct Reply {
    status: StatusCode,
    server: ServerStatus,
    body: Bytes,
}

impl Reply {
    /// Only application errors from a successful HTTP exchange can trigger
    /// a command-specific lookup, such as inspecting an image.
    pub fn daemon_error(&self) -> Option<&str> {
        if self.status == StatusCode::OK && self.server.cc != 0 {
            self.server.errmsg.as_deref()
        } else {
            None
        }
    }

    pub fn decode<R: DeserializeOwned>(self) -> Result<R, String> {
        self.server.check(self.status)?;
        serde_json::from_slice(&self.body)
            .map_err(|error| format!("invalid response fields: {error}"))
    }
}

pub(super) async fn read(reply: Response<Incoming>) -> Result<Reply, String> {
    let status = reply.status();
    let body = Limited::new(reply.into_body(), RESPONSE_LIMIT)
        .collect()
        .await
        .map_err(|error| {
            if error.is::<LengthLimitError>() {
                format!("HTTP {status}: response exceeds {RESPONSE_LIMIT} bytes")
            } else {
                format!("HTTP {status}: cannot read response: {error}")
            }
        })?
        .to_bytes();

    // Check the common fields before decoding the command's success payload.
    // A daemon failure may omit required result fields or have no JSON at all.
    let server = match serde_json::from_slice::<ServerStatus>(&body) {
        Ok(server) => server,
        Err(_) if status != StatusCode::OK => return Err(format!("HTTP {status}")),
        Err(error) => return Err(format!("invalid JSON response: {error}")),
    };
    Ok(Reply {
        status,
        server,
        body,
    })
}

impl ServerStatus {
    fn check(self, status: StatusCode) -> Result<(), String> {
        let mut details = Vec::new();
        if status != StatusCode::OK {
            details.push(format!("HTTP {status}"));
        }
        if self.cc != 0 {
            details.push(format!("server error (code {})", self.cc));
        }
        if details.is_empty() {
            return Ok(());
        }
        if let Some(message) = self.errmsg.filter(|s| !s.is_empty()) {
            details.push(message);
        }
        Err(details.join(": "))
    }
}
