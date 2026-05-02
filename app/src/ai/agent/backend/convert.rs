use ai::anthropic_client::messages::{ContentBlock, Message, Role, Tool};
use warp_multi_agent_api as api;

use crate::ai::agent::AIAgentInput;

/// Convert a Warp AIAgentInput into an Anthropic Messages API `Message`.
pub fn convert_to_anthropic_message(input: &AIAgentInput) -> Message {
    let text = match input {
        AIAgentInput::UserQuery { query, .. } => query.clone(),
        AIAgentInput::AutoCodeDiffQuery { query, .. } => query.clone(),
        AIAgentInput::ResumeConversation { .. } => "(resume)".to_string(),
        AIAgentInput::InitProjectRules { display_query, .. } => {
            display_query
                .clone()
                .unwrap_or_else(|| "Initialize project rules".to_string())
        }
        AIAgentInput::CreateEnvironment {
            display_query, ..
        } => display_query
            .clone()
            .unwrap_or_else(|| "Create environment".to_string()),
        AIAgentInput::TriggerPassiveSuggestion { .. } => "(passive suggestion)".to_string(),
        AIAgentInput::CreateNewProject { query, .. } => query.clone(),
        AIAgentInput::CloneRepository {
            clone_repo_url, ..
        } => format!("Clone repository: {:?}", clone_repo_url),
        AIAgentInput::CodeReview { .. } => "Code review".to_string(),
        AIAgentInput::FetchReviewComments { .. } => "Fetch review comments".to_string(),
        AIAgentInput::SummarizeConversation { prompt } => prompt
            .clone()
            .unwrap_or_else(|| "Summarize conversation".to_string()),
        AIAgentInput::InvokeSkill {
            user_query, skill, ..
        } => {
            if let Some(q) = user_query {
                q.query.clone()
            } else {
                format!("Invoke skill: {}", skill.name)
            }
        }
        AIAgentInput::StartFromAmbientRunPrompt { .. } => "(ambient run)".to_string(),
        AIAgentInput::ActionResult { .. } => "(action result)".to_string(),
        AIAgentInput::MessagesReceivedFromAgents { .. } => {
            "(messages from agents)".to_string()
        }
        AIAgentInput::EventsFromAgents { .. } => "(events from agents)".to_string(),
        AIAgentInput::PassiveSuggestionResult { .. } | _ => "(unknown)".to_string(),
    };

    Message {
        role: Role::User,
        content: vec![ContentBlock::Text { text }],
    }
}

/// Convert Warp `ToolType` values into Anthropic `Tool` definitions.
pub fn convert_to_anthropic_tools(tool_types: &[api::ToolType]) -> Vec<Tool> {
    tool_types
        .iter()
        .filter_map(|tt| match tt {
            api::ToolType::ReadFiles => Some(Tool {
                name: "read_file".to_string(),
                description: Some("Read a file from the local filesystem".to_string()),
                input_schema: tool_input_schema(&[
                    ("file_path", "string", "The absolute path to the file"),
                ]),
            }),
            api::ToolType::ApplyFileDiffs => Some(Tool {
                name: "apply_diff".to_string(),
                description: Some("Apply file diffs to modify files".to_string()),
                input_schema: tool_input_schema(&[
                    ("file_path", "string", "The absolute path to the file"),
                    ("diff", "string", "The diff to apply"),
                ]),
            }),
            api::ToolType::Grep => Some(Tool {
                name: "grep".to_string(),
                description: Some("Search file contents using regex".to_string()),
                input_schema: tool_input_schema(&[
                    ("pattern", "string", "The regex pattern to search for"),
                ]),
            }),
            api::ToolType::FileGlob | api::ToolType::FileGlobV2 => Some(Tool {
                name: "glob".to_string(),
                description: Some("Find files matching a glob pattern".to_string()),
                input_schema: tool_input_schema(&[(
                    "pattern",
                    "string",
                    "The glob pattern",
                )]),
            }),
            api::ToolType::RunShellCommand => Some(Tool {
                name: "run_shell_command".to_string(),
                description: Some("Execute a shell command".to_string()),
                input_schema: tool_input_schema(&[(
                    "command",
                    "string",
                    "The shell command to execute",
                )]),
            }),
            api::ToolType::WriteToLongRunningShellCommand => Some(Tool {
                name: "write_to_shell".to_string(),
                description: Some("Write input to a running shell command".to_string()),
                input_schema: tool_input_schema(&[
                    ("block_id", "string", "The block ID"),
                    ("input", "string", "The input to write"),
                ]),
            }),
            api::ToolType::ReadShellCommandOutput => Some(Tool {
                name: "read_shell_output".to_string(),
                description: Some("Read output from a shell command".to_string()),
                input_schema: tool_input_schema(&[(
                    "block_id",
                    "string",
                    "The block ID",
                )]),
            }),
            api::ToolType::Subagent => Some(Tool {
                name: "subagent".to_string(),
                description: Some("Launch a subagent for complex tasks".to_string()),
                input_schema: tool_input_schema(&[
                    ("description", "string", "Description of the subagent task"),
                    ("prompt", "string", "The prompt for the subagent"),
                ]),
            }),
            api::ToolType::SearchCodebase => Some(Tool {
                name: "search_codebase".to_string(),
                description: Some("Search the codebase semantically".to_string()),
                input_schema: tool_input_schema(&[(
                    "query",
                    "string",
                    "The search query",
                )]),
            }),
            _ => None,
        })
        .collect()
}

fn tool_input_schema(properties: &[(&str, &str, &str)]) -> serde_json::Value {
    let required: Vec<serde_json::Value> = properties
        .iter()
        .map(|(name, _, _)| serde_json::Value::String(name.to_string()))
        .collect();

    let props: serde_json::Map<String, serde_json::Value> = properties
        .iter()
        .map(|(name, typ, desc)| {
            let mut prop = serde_json::Map::new();
            prop.insert("type".to_string(), serde_json::Value::String(typ.to_string()));
            prop.insert(
                "description".to_string(),
                serde_json::Value::String(desc.to_string()),
            );
            (name.to_string(), serde_json::Value::Object(prop))
        })
        .collect();

    let mut schema = serde_json::Map::new();
    schema.insert(
        "type".to_string(),
        serde_json::Value::String("object".to_string()),
    );
    schema.insert("properties".to_string(), serde_json::Value::Object(props));
    schema.insert("required".to_string(), serde_json::Value::Array(required));

    serde_json::Value::Object(schema)
}

/// Build an init response event.
/// When `conversation_id` is None, a new UUID is generated so the Warp
/// conversation system can track the server token across turns.
pub fn build_init_event(conversation_id: Option<&str>, request_id: &str) -> api::ResponseEvent {
    let cid = conversation_id
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
        .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
    api::ResponseEvent {
        r#type: Some(api::response_event::Type::Init(
            api::response_event::StreamInit {
                conversation_id: cid,
                request_id: request_id.to_string(),
                ..Default::default()
            },
        )),
        ..Default::default()
    }
}

/// Build a finished response event.
pub fn build_finished_event() -> api::ResponseEvent {
    api::ResponseEvent {
        r#type: Some(api::response_event::Type::Finished(
            api::response_event::StreamFinished {
                reason: Some(
                    api::response_event::stream_finished::Reason::Done(
                        api::response_event::stream_finished::Done {},
                    ),
                ),
                ..Default::default()
            },
        )),
        ..Default::default()
    }
}
