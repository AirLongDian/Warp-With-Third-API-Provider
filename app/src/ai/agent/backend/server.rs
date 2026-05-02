use std::sync::Arc;

use async_trait::async_trait;

use crate::ai::agent::api::{RequestParams, ResponseStream};
use crate::ai::agent::backend::AgentBackend;
use crate::server::server_api::ServerApi;

/// Server-backed agent backend that passes requests through to the Warp server.
pub struct ServerAgentBackend {
    server_api: Arc<ServerApi>,
}

impl ServerAgentBackend {
    pub fn new(server_api: Arc<ServerApi>) -> Self {
        Self { server_api }
    }
}

#[async_trait]
impl AgentBackend for ServerAgentBackend {
    async fn generate_multi_agent_output(
        &self,
        params: RequestParams,
        cancellation_rx: futures::channel::oneshot::Receiver<()>,
    ) -> Result<ResponseStream, anyhow::Error> {
        super::super::api::generate_multi_agent_output(
            self.server_api.clone(),
            params,
            cancellation_rx,
        )
        .await
        .map_err(Into::into)
    }
}
