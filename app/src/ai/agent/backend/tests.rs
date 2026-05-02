use super::convert::*;
use super::*;
use ai::anthropic_client::messages::{ContentBlock, Message, Role, SseEvent, Tool};
use std::sync::Arc;
use warp_multi_agent_api as api;

// ── Message conversion ──

#[test]
fn convert_user_query_to_message() {
    let input = crate::ai::agent::AIAgentInput::UserQuery {
        query: "Hello, AI!".to_string(),
        context: Arc::from([]),
        static_query_type: None,
        referenced_attachments: Default::default(),
        user_query_mode: crate::ai::agent::UserQueryMode::Normal,
        running_command: None,
        intended_agent: None,
    };
    let msg = convert_to_anthropic_message(&input);
    assert_eq!(msg.role, Role::User);
    assert_eq!(msg.content.len(), 1);
    match &msg.content[0] {
        ContentBlock::Text { text } => assert_eq!(text, "Hello, AI!"),
        _ => panic!("expected Text content block"),
    }
}

#[test]
fn convert_auto_code_diff_query_to_message() {
    let input = crate::ai::agent::AIAgentInput::AutoCodeDiffQuery {
        query: "Fix the bug".to_string(),
        context: Arc::from([]),
    };
    let msg = convert_to_anthropic_message(&input);
    match &msg.content[0] {
        ContentBlock::Text { text } => assert_eq!(text, "Fix the bug"),
        _ => panic!("expected Text"),
    }
}

// ── Tool conversion ──

#[test]
fn convert_read_files_tool() {
    let tools = convert_to_anthropic_tools(&[api::ToolType::ReadFiles]);
    assert_eq!(tools.len(), 1);
    assert_eq!(tools[0].name, "read_file");
    assert!(tools[0].description.is_some());
    let schema = &tools[0].input_schema;
    assert_eq!(schema["type"], "object");
    assert!(schema["properties"].as_object().unwrap().contains_key("file_path"));
}

#[test]
fn convert_grep_tool() {
    let tools = convert_to_anthropic_tools(&[api::ToolType::Grep]);
    assert_eq!(tools.len(), 1);
    assert_eq!(tools[0].name, "grep");
}

#[test]
fn convert_run_shell_command_tool() {
    let tools = convert_to_anthropic_tools(&[api::ToolType::RunShellCommand]);
    assert_eq!(tools.len(), 1);
    assert_eq!(tools[0].name, "run_shell_command");
}

#[test]
fn convert_multiple_tools() {
    let tools = convert_to_anthropic_tools(&[
        api::ToolType::ReadFiles,
        api::ToolType::Grep,
        api::ToolType::RunShellCommand,
    ]);
    assert_eq!(tools.len(), 3);
}

#[test]
fn convert_empty_tools() {
    let tools = convert_to_anthropic_tools(&[]);
    assert!(tools.is_empty());
}

#[test]
fn unknown_tool_type_skipped() {
    // ToolType variants without explicit mappings should be filtered out
    let tools = convert_to_anthropic_tools(&[api::ToolType::CallMcpTool]);
    assert!(tools.is_empty());
}

// ── Event building ──

#[test]
fn build_init_event_has_correct_type() {
    let event = build_init_event(Some("conv_1"), "msg_1");
    match event.r#type {
        Some(api::response_event::Type::Init(init)) => {
            assert_eq!(init.conversation_id, "conv_1");
            assert_eq!(init.request_id, "msg_1");
        }
        _ => panic!("expected Init event"),
    }
}

#[test]
fn build_init_event_empty_conversation_id() {
    let event = build_init_event(None, "msg_2");
    match event.r#type {
        Some(api::response_event::Type::Init(init)) => {
            assert_eq!(init.conversation_id, "");
            assert_eq!(init.request_id, "msg_2");
        }
        _ => panic!("expected Init event"),
    }
}

#[test]
fn build_finished_event_has_done_reason() {
    let event = build_finished_event();
    match event.r#type {
        Some(api::response_event::Type::Finished(finished)) => {
            assert!(finished.reason.is_some());
        }
        _ => panic!("expected Finished event"),
    }
}
