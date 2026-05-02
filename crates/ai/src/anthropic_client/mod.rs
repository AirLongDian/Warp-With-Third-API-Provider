pub mod messages;
pub mod stream;

use std::pin::Pin;

use futures::{Stream, StreamExt};
use messages::{MessagesRequest, SseEvent};

/// Error type for AnthropicClient operations.
#[derive(Debug, thiserror::Error)]
pub enum AnthropicClientError {
    #[error("HTTP error: {0}")]
    Http(#[from] reqwest::Error),
    #[error("API error: status {status}, body: {body}")]
    Api { status: u16, body: String },
    #[error("SSE stream error: {0}")]
    Stream(#[from] stream::SseStreamError),
}

/// Client for the Anthropic Messages API over SSE streaming.
pub struct AnthropicClient {
    http: reqwest::Client,
    base_url: String,
    api_key: String,
}

impl AnthropicClient {
    pub fn new(base_url: String, api_key: String) -> Self {
        Self {
            http: reqwest::Client::new(),
            base_url,
            api_key,
        }
    }

    /// Send a messages request and return a stream of SSE events.
    pub async fn messages(
        &self,
        request: MessagesRequest,
    ) -> Result<
        Pin<Box<dyn Stream<Item = Result<SseEvent, AnthropicClientError>> + Send>>,
        AnthropicClientError,
    > {
        let url = format!("{}/v1/messages", self.base_url.trim_end_matches('/'));
        let response = self
            .http
            .post(&url)
            .header("x-api-key", &self.api_key)
            .header("anthropic-version", "2023-06-01")
            .json(&request)
            .send()
            .await?;

        let status = response.status();
        if !status.is_success() {
            let body = response.text().await.unwrap_or_default();
            return Err(AnthropicClientError::Api {
                status: status.as_u16(),
                body,
            });
        }

        let sse_stream = stream::parse_sse_stream(response);
        Ok(Box::pin(
            sse_stream.map(|result: Result<_, stream::SseStreamError>| {
                result.map_err(AnthropicClientError::Stream)
            }),
        ))
    }
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;

#[cfg(test)]
#[path = "integration_tests.rs"]
mod integration_tests;
