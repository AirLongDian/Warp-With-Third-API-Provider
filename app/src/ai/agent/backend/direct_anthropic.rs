use std::collections::HashMap;
use std::pin::Pin;
use std::sync::LazyLock;

use ai::anthropic_client::messages::MessagesRequest;
use ai::anthropic_client::AnthropicClient;
use async_trait::async_trait;
use futures::Stream;
use parking_lot::Mutex;
use uuid::Uuid;
use warp_multi_agent_api as api;

use crate::ai::agent::api::{RequestParams, ResponseStream};
use crate::ai::agent::backend::convert::{self, build_finished_event, build_init_event};
use crate::ai::agent::backend::AgentBackend;

/// Maps conversation_token → task_id so subsequent turns in the same
/// conversation use AddMessagesToTask instead of CreateTask.
static TASK_IDS: LazyLock<Mutex<HashMap<String, String>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

pub struct DirectAnthropicBackend {
    client: AnthropicClient,
    model: Option<String>,
    thinking_intensity: Option<u32>,
}

impl DirectAnthropicBackend {
    pub fn from_config() -> Option<Self> {
        let config = ai::anthropic_config::AnthropicConfig::load()?;
        Some(Self {
            client: AnthropicClient::new(config.base_url, config.api_key),
            model: config.model,
            thinking_intensity: config.thinking_intensity,
        })
    }
}

#[async_trait]
impl AgentBackend for DirectAnthropicBackend {
    async fn generate_multi_agent_output(
        &self,
        params: RequestParams,
        cancellation_rx: futures::channel::oneshot::Receiver<()>,
    ) -> Result<ResponseStream, anyhow::Error> {
        let model = self
            .model
            .clone()
            .unwrap_or_else(|| "claude-sonnet-4-6".to_string());

        let messages: Vec<_> = params
            .input
            .iter()
            .map(|input| convert::convert_to_anthropic_message(input))
            .collect();

        let tools = convert::convert_to_anthropic_tools(
            &params
                .supported_tools_override
                .clone()
                .unwrap_or_default(),
        );

        let request = MessagesRequest {
            model,
            messages,
            max_tokens: params.context_window_limit.unwrap_or(4096),
            system: None,
            tools: if tools.is_empty() { None } else { Some(tools) },
            stream: Some(true),
            thinking: self
                .thinking_intensity
                .map(|i| ai::anthropic_client::messages::ThinkingConfig {
                    r#type: "enabled".to_string(),
                    budget_tokens: Some(i),
                }),
            metadata: None,
            stop_sequences: None,
            temperature: None,
            top_p: None,
            top_k: None,
        };

        let request_id = Uuid::new_v4().to_string();

        // Use conversation_token as the stable key for task_id caching.
        // If empty/None (new conversation), generate a new UUID that will
        // be set as the Init event's conversation_id and cached for future turns.
        let conv_key = params
            .conversation_token
            .as_ref()
            .map(|t| t.as_str().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| Uuid::new_v4().to_string());

        let is_first_turn = !TASK_IDS.lock().contains_key(&conv_key);
        let task_id = if is_first_turn {
            let tid = Uuid::new_v4().to_string();
            TASK_IDS.lock().insert(conv_key.clone(), tid.clone());
            tid
        } else {
            TASK_IDS.lock().get(&conv_key).cloned().unwrap()
        };

        let sse_stream = self.client.messages(request).await?;

        let (tx, rx) = async_channel::unbounded::<
            Result<api::ResponseEvent, std::sync::Arc<crate::server::server_api::AIApiError>>,
        >();

        let cid = conv_key.clone();
        let rid = request_id.clone();
        let tid = task_id.clone();
        tokio::spawn(async move {
            // 1. Init — pass conv_key so Init event sets it as server token
            let _ = tx.send(Ok(build_init_event(Some(&cid), &rid))).await;

            // 2. Consume SSE stream, collect text
            let mut all_text = String::new();
            let mut has_error = false;
            futures::pin_mut!(sse_stream);
            use futures::StreamExt;
            while let Some(event_result) = sse_stream.next().await {
                match event_result {
                    Ok(event) => {
                        if let Some(text) = extract_text(&event) {
                            all_text.push_str(&text);
                        }
                    }
                    Err(e) => {
                        let _ = tx
                            .send(Err(std::sync::Arc::new(
                                crate::server::server_api::AIApiError::Other(anyhow::anyhow!("{e}")),
                            )))
                            .await;
                        has_error = true;
                        break;
                    }
                }
            }

            if has_error {
                return;
            }

            // 3. Send text via ClientActions
            if !all_text.is_empty() {
                let msg = api::Message {
                    id: Uuid::new_v4().to_string(),
                    message: Some(api::message::Message::AgentOutput(
                        api::message::AgentOutput {
                            text: all_text,
                            ..Default::default()
                        },
                    )),
                    ..Default::default()
                };

                let action = if is_first_turn {
                    // First turn: CreateTask upgrades the optimistic root
                    api::client_action::Action::CreateTask(api::client_action::CreateTask {
                        task: Some(api::Task {
                            id: tid.clone(),
                            messages: vec![msg],
                            ..Default::default()
                        }),
                    })
                } else {
                    // Subsequent turns: AddMessagesToTask to the existing root
                    api::client_action::Action::AddMessagesToTask(
                        api::client_action::AddMessagesToTask {
                            task_id: tid,
                            messages: vec![msg],
                        },
                    )
                };

                let actions_event = api::ResponseEvent {
                    r#type: Some(api::response_event::Type::ClientActions(
                        api::response_event::ClientActions {
                            actions: vec![api::ClientAction {
                                action: Some(action),
                            }],
                        },
                    )),
                    ..Default::default()
                };
                let _ = tx.send(Ok(actions_event)).await;
            }

            // 4. Finished
            let _ = tx.send(Ok(build_finished_event())).await;
        });

        Ok(Box::pin(futures::stream::StreamExt::take_until(
            rx,
            cancellation_rx,
        )))
    }
}

fn extract_text(event: &ai::anthropic_client::messages::SseEvent) -> Option<String> {
    match event {
        ai::anthropic_client::messages::SseEvent::ContentBlockDelta { delta, .. } => match delta {
            ai::anthropic_client::messages::Delta::TextDelta { text } => Some(text.clone()),
            _ => None,
        },
        _ => None,
    }
}
