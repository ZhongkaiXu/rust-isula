mod protocol;

use crate::{grpc, rest};

// Both transports share the response fields used by the CLI.
pub use crate::grpc::proto::{InfoResponse, VersionResponse};
pub use protocol::Protocol;

pub const REST_UNSUPPORTED: &str = "REST is not supported for this command yet";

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
}
