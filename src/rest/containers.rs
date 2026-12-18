use serde_json::json;

use super::Transport;
use crate::client::{InfoResponse, VersionResponse};

pub async fn version(host: &str) -> Result<VersionResponse, String> {
    Transport::new(host)?
        .post("/ContainerService/Version", &json!({}))
        .await
}

pub async fn info(host: &str) -> Result<InfoResponse, String> {
    Transport::new(host)?
        .post("/ContainerService/Info", &json!({}))
        .await
}
