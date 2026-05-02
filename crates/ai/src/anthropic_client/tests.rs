use super::messages::*;
use serde_json::json;

// ── Message serialization ──

#[test]
fn serialize_user_message() {
    let msg = Message {
        role: Role::User,
        content: vec![ContentBlock::Text {
            text: "Hello, Claude!".to_string(),
        }],
    };
    let json = serde_json::to_value(&msg).unwrap();
    assert_eq!(json["role"], "user");
    assert_eq!(json["content"][0]["type"], "text");
    assert_eq!(json["content"][0]["text"], "Hello, Claude!");
}

#[test]
fn deserialize_user_message() {
    let json = json!({
        "role": "user",
        "content": [{"type": "text", "text": "Hello"}]
    });
    let msg: Message = serde_json::from_value(json).unwrap();
    assert_eq!(msg.role, Role::User);
    match &msg.content[0] {
        ContentBlock::Text { text } => assert_eq!(text, "Hello"),
        _ => panic!("expected Text"),
    }
}

#[test]
fn serialize_assistant_message_with_tool_use() {
    let msg = Message {
        role: Role::Assistant,
        content: vec![ContentBlock::ToolUse {
            id: "tool_001".to_string(),
            name: "read_file".to_string(),
            input: json!({"file_path": "/test.txt"}),
        }],
    };
    let json = serde_json::to_value(&msg).unwrap();
    assert_eq!(json["role"], "assistant");
    assert_eq!(json["content"][0]["type"], "tool_use");
    assert_eq!(json["content"][0]["id"], "tool_001");
}

#[test]
fn deserialize_tool_use() {
    let json_str = r#"{"type":"tool_use","id":"tu_1","name":"grep","input":{"pattern":"foo"}}"#;
    let block: ContentBlock = serde_json::from_str(json_str).unwrap();
    match block {
        ContentBlock::ToolUse { id, name, input } => {
            assert_eq!(id, "tu_1");
            assert_eq!(name, "grep");
            assert_eq!(input["pattern"], "foo");
        }
        _ => panic!("expected ToolUse"),
    }
}

#[test]
fn serialize_tool_result() {
    let msg = Message {
        role: Role::User,
        content: vec![ContentBlock::ToolResult {
            tool_use_id: "tu_1".to_string(),
            content: ToolResultContent::Text("file contents".to_string()),
            is_error: Some(false),
        }],
    };
    let json = serde_json::to_value(&msg).unwrap();
    assert_eq!(json["content"][0]["type"], "tool_result");
    assert_eq!(json["content"][0]["tool_use_id"], "tu_1");
}

#[test]
fn deserialize_tool_result() {
    let json_str = r#"{"type":"tool_result","tool_use_id":"tu_1","content":"result text"}"#;
    let block: ContentBlock = serde_json::from_str(json_str).unwrap();
    match block {
        ContentBlock::ToolResult {
            tool_use_id,
            content,
            is_error,
        } => {
            assert_eq!(tool_use_id, "tu_1");
            assert!(is_error.is_none());
            match content {
                ToolResultContent::Text(t) => assert_eq!(t, "result text"),
                _ => panic!("expected Text content"),
            }
        }
        _ => panic!("expected ToolResult"),
    }
}

#[test]
fn serialize_thinking_block() {
    let block = ContentBlock::Thinking {
        thinking: "Let me think...".to_string(),
        signature: "sig_abc".to_string(),
    };
    let json = serde_json::to_value(&block).unwrap();
    assert_eq!(json["type"], "thinking");
    assert_eq!(json["thinking"], "Let me think...");
    assert_eq!(json["signature"], "sig_abc");
}

#[test]
fn deserialize_thinking() {
    let json_str = r#"{"type":"thinking","thinking":"Hmm...","signature":"sig123"}"#;
    let block: ContentBlock = serde_json::from_str(json_str).unwrap();
    match block {
        ContentBlock::Thinking {
            thinking,
            signature,
        } => {
            assert_eq!(thinking, "Hmm...");
            assert_eq!(signature, "sig123");
        }
        _ => panic!("expected Thinking"),
    }
}

// ── SSE event serialization ──

#[test]
fn serialize_message_start_event() {
    let event = SseEvent::MessageStart {
        message: MessageStartData {
            id: "msg_1".to_string(),
            r#type: "message".to_string(),
            role: Role::Assistant,
            model: "claude-sonnet-4-6".to_string(),
            content: vec![],
            usage: None,
        },
    };
    let json = serde_json::to_value(&event).unwrap();
    assert_eq!(json["type"], "message_start");
    assert_eq!(json["message"]["id"], "msg_1");
}

#[test]
fn deserialize_message_start() {
    let json_str = r#"{
        "type": "message_start",
        "message": {
            "id": "msg_1",
            "type": "message",
            "role": "assistant",
            "model": "claude-sonnet-4-6",
            "content": []
        }
    }"#;
    let event: SseEvent = serde_json::from_str(json_str).unwrap();
    match event {
        SseEvent::MessageStart { message } => {
            assert_eq!(message.id, "msg_1");
            assert_eq!(message.role, Role::Assistant);
        }
        _ => panic!("expected MessageStart"),
    }
}

#[test]
fn serialize_text_event() {
    let event = SseEvent::ContentBlockDelta {
        index: 0,
        delta: Delta::TextDelta {
            text: "Hello".to_string(),
        },
    };
    let json = serde_json::to_value(&event).unwrap();
    assert_eq!(json["type"], "content_block_delta");
    assert_eq!(json["delta"]["type"], "text_delta");
    assert_eq!(json["delta"]["text"], "Hello");
}

#[test]
fn deserialize_text() {
    let json_str = r#"{
        "type": "content_block_delta",
        "index": 0,
        "delta": {"type": "text_delta", "text": "World"}
    }"#;
    let event: SseEvent = serde_json::from_str(json_str).unwrap();
    match event {
        SseEvent::ContentBlockDelta { index, delta } => {
            assert_eq!(index, 0);
            match delta {
                Delta::TextDelta { text } => assert_eq!(text, "World"),
                _ => panic!("expected TextDelta"),
            }
        }
        _ => panic!("expected ContentBlockDelta"),
    }
}

#[test]
fn serialize_thinking() {
    let event = SseEvent::ContentBlockDelta {
        index: 1,
        delta: Delta::ThinkingDelta {
            thinking: "thinks...".to_string(),
        },
    };
    let json = serde_json::to_value(&event).unwrap();
    assert_eq!(json["delta"]["type"], "thinking_delta");
    assert_eq!(json["delta"]["thinking"], "thinks...");
}

#[test]
fn deserialize_signature() {
    let json_str = r#"{
        "type": "content_block_delta",
        "index": 1,
        "delta": {"type": "signature_delta", "signature": "sig_xyz"}
    }"#;
    let event: SseEvent = serde_json::from_str(json_str).unwrap();
    match event {
        SseEvent::ContentBlockDelta { index: _, delta } => match delta {
            Delta::SignatureDelta { signature } => assert_eq!(signature, "sig_xyz"),
            _ => panic!("expected SignatureDelta"),
        },
        _ => panic!("expected ContentBlockDelta"),
    }
}

#[test]
fn serialize_message_stop() {
    let event = SseEvent::MessageStop;
    let json = serde_json::to_value(&event).unwrap();
    assert_eq!(json["type"], "message_stop");
}

#[test]
fn deserialize_ping() {
    let json_str = r#"{"type": "ping"}"#;
    let event: SseEvent = serde_json::from_str(json_str).unwrap();
    match event {
        SseEvent::Ping => {}
        _ => panic!("expected Ping"),
    }
}

// ── MessagesRequest ──

#[test]
fn serialize_messages_request() {
    let req = MessagesRequest {
        model: "claude-sonnet-4-6".to_string(),
        messages: vec![Message {
            role: Role::User,
            content: vec![ContentBlock::Text {
                text: "Hi".to_string(),
            }],
        }],
        max_tokens: 1024,
        system: None,
        tools: None,
        stream: Some(true),
        thinking: None,
        metadata: None,
        stop_sequences: None,
        temperature: None,
        top_p: None,
        top_k: None,
    };
    let json = serde_json::to_value(&req).unwrap();
    assert_eq!(json["model"], "claude-sonnet-4-6");
    assert_eq!(json["max_tokens"], 1024);
    assert_eq!(json["stream"], true);
    assert!(json.get("system").is_none());
}
