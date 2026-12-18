use serde::Deserialize;
use serde_json::{json, Value};

use super::Transport;
use crate::client::{
    container_not_found, Container, ContainerInfo, InfoResponse, ListRequest, StatsRequest,
    VersionResponse,
};
use crate::grpc::proto::{ListResponse, StatsResponse};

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

pub async fn list_containers(host: &str, request: ListRequest) -> Result<Vec<Container>, String> {
    let mut body = json!({});
    if request.all {
        body["all"] = json!(true);
    }
    // REST filters are sets of enabled values, unlike gRPC's string map.
    for (key, value) in request.filters {
        body["filters"][key][value] = json!(true);
    }
    let reply: ListResponse = Transport::new(host)?
        .post("/ContainerService/List", &body)
        .await?;
    Ok(reply.containers)
}

pub async fn stats(host: &str, request: &StatsRequest) -> Result<Vec<ContainerInfo>, String> {
    let mut body = json!({"containers": request.containers});
    if request.all {
        body["all"] = json!(true);
    }
    let reply: StatsResponse = Transport::new(host)?
        .with_request_timeout(None)
        .post("/ContainerService/Stats", &body)
        .await?;
    Ok(reply.containers)
}

fn inspect_request(id: &str, bformat: bool, timeout: i32) -> Value {
    let mut body = json!({"id": id});
    if bformat {
        body["bformat"] = json!(true);
    }
    if timeout != 0 {
        body["timeout"] = json!(timeout);
    }
    body
}

#[derive(Deserialize)]
struct ContainerInspect {
    container_json: String,
}

#[derive(Deserialize)]
struct ImageInspect {
    image_json: String,
}

pub async fn inspect_object(
    host: &str,
    id: &str,
    bformat: bool,
    timeout: i32,
) -> Result<String, String> {
    let transport = Transport::new(host)?.with_request_timeout(None);
    let body = inspect_request(id, bformat, timeout);
    let reply = transport
        .request("/ContainerService/Inspect", &body)
        .await?;
    if reply.daemon_error().is_some_and(container_not_found) {
        let image: ImageInspect = transport.post("/ImagesService/Inspect", &body).await?;
        return Ok(image.image_json);
    }
    Ok(reply.decode::<ContainerInspect>()?.container_json)
}

pub async fn inspect_for_port(host: &str, id: &str) -> Result<String, String> {
    let body = inspect_request(id, false, 120);
    let reply: ContainerInspect = Transport::new(host)?
        .with_request_timeout(None)
        .post("/ContainerService/Inspect", &body)
        .await?;
    Ok(reply.container_json)
}
