pub mod convert;
pub mod direct_anthropic;
pub mod server;

use async_trait::async_trait;

use crate::ai::agent::api::{RequestParams, ResponseStream};

pub use direct_anthropic::DirectAnthropicBackend;
pub use server::ServerAgentBackend;

#[async_trait]
pub trait AgentBackend: Send + Sync {
    async fn generate_multi_agent_output(
        &self,
        params: RequestParams,
        cancellation_rx: futures::channel::oneshot::Receiver<()>,
    ) -> Result<ResponseStream, anyhow::Error>;
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
