mod protocol;

use crate::{grpc, rest};

// Both transports share the response fields used by the CLI.
pub use crate::grpc::proto::{
    Container, ContainerInfo, InfoResponse, ListRequest, StatsRequest, VersionResponse,
};
pub use protocol::Protocol;

pub const REST_UNSUPPORTED: &str = "REST is not supported for this command yet";

pub(crate) fn container_not_found(message: &str) -> bool {
    message.contains("Inspect invalid name")
        || message.contains("No such image or container or accelerator")
}

pub struct Client<'a> {
    host: &'a str,
    protocol: Protocol,
}

impl<'a> Client<'a> {
    pub fn new(host: &'a str, protocol: Protocol) -> Self {
        Self { host, protocol }
    }

    pub async fn version(&self) -> Result<VersionResponse, String> {
        match self.protocol {
            Protocol::Grpc => grpc::version(self.host).await,
            Protocol::Rest => rest::version(self.host).await,
        }
    }

    pub async fn info(&self) -> Result<InfoResponse, String> {
        match self.protocol {
            Protocol::Grpc => grpc::info(self.host).await,
            Protocol::Rest => rest::info(self.host).await,
        }
    }

    pub async fn list_containers(&self, request: ListRequest) -> Result<Vec<Container>, String> {
        match self.protocol {
            Protocol::Grpc => grpc::list_containers(request, self.host).await,
            Protocol::Rest => rest::list_containers(self.host, request).await,
        }
    }

    pub async fn stats(&self, request: &StatsRequest) -> Result<Vec<ContainerInfo>, String> {
        match self.protocol {
            Protocol::Grpc => grpc::stats(self.host, request.clone()).await,
            Protocol::Rest => rest::stats(self.host, request).await,
        }
    }

    pub async fn inspect_object(
        &self,
        id: &str,
        bformat: bool,
        timeout: i32,
    ) -> Result<String, String> {
        match self.protocol {
            Protocol::Grpc => grpc::inspect_object(self.host, id, bformat, timeout).await,
            Protocol::Rest => rest::inspect_object(self.host, id, bformat, timeout).await,
        }
    }

    pub async fn inspect_for_port(&self, id: &str) -> Result<String, String> {
        match self.protocol {
            Protocol::Grpc => grpc::port::inspect(self.host, id).await,
            Protocol::Rest => rest::inspect_for_port(self.host, id).await,
        }
    }
}
