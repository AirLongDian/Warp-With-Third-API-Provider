use futures::StreamExt;

use super::messages::*;
use super::stream::*;

/// Helper: collect all events from a parser.
fn collect_all(parser: SseParser) -> Vec<Result<SseEvent, SseStreamError>> {
    futures::executor::block_on(async {
        let mut stream = Box::pin(parser);
        let mut events = Vec::new();
        while let Some(event) = stream.next().await {
            events.push(event);
        }
        events
    })
}

#[test]
fn parse_single_text_delta() {
    let data = "event: content_block_delta\ndata: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"text_delta\",\"text\":\"Hello\"}}\n\n";
    let events = collect_all(SseParser::from_bytes(data.as_bytes()));
    assert_eq!(events.len(), 1);
    match &events[0] {
        Ok(SseEvent::ContentBlockDelta { index, delta }) => {
            assert_eq!(*index, 0);
            match delta {
                Delta::TextDelta { text } => assert_eq!(text, "Hello"),
                _ => panic!("expected TextDelta"),
            }
        }
        _ => panic!("expected ContentBlockDelta, got {:?}", events[0]),
    }
}

#[test]
fn parse_multiple_events() {
    let data = "\
event: message_start\ndata: {\"type\":\"message_start\",\"message\":{\"id\":\"m1\",\"type\":\"message\",\"role\":\"assistant\",\"model\":\"test\",\"content\":[]}}\n\n\
event: content_block_start\ndata: {\"type\":\"content_block_start\",\"index\":0,\"content_block\":{\"type\":\"text\",\"text\":\"\"}}\n\n\
event: content_block_delta\ndata: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"text_delta\",\"text\":\"Hi\"}}\n\n\
event: content_block_stop\ndata: {\"type\":\"content_block_stop\",\"index\":0}\n\n\
event: message_stop\ndata: {\"type\":\"message_stop\"}\n\n";
    let events = collect_all(SseParser::from_bytes(data.as_bytes()));
    assert_eq!(events.len(), 5);
    assert!(matches!(&events[0], Ok(SseEvent::MessageStart { .. })));
    assert!(matches!(
        &events[1],
        Ok(SseEvent::ContentBlockStart { .. })
    ));
    assert!(matches!(
        &events[2],
        Ok(SseEvent::ContentBlockDelta { .. })
    ));
    assert!(matches!(
        &events[3],
        Ok(SseEvent::ContentBlockStop { .. })
    ));
    assert!(matches!(&events[4], Ok(SseEvent::MessageStop)));
}

#[test]
fn parse_thinking_delta() {
    let data = "event: content_block_delta\ndata: {\"type\":\"content_block_delta\",\"index\":1,\"delta\":{\"type\":\"thinking_delta\",\"thinking\":\"Let me think...\"}}\n\n";
    let events = collect_all(SseParser::from_bytes(data.as_bytes()));
    match &events[0] {
        Ok(SseEvent::ContentBlockDelta { index, delta }) => {
            assert_eq!(*index, 1);
            match delta {
                Delta::ThinkingDelta { thinking } => {
                    assert_eq!(thinking, "Let me think...")
                }
                _ => panic!("expected ThinkingDelta"),
            }
        }
        _ => panic!("expected ContentBlockDelta"),
    }
}

#[test]
fn parse_message_delta_with_stop_reason() {
    let data = "event: message_delta\ndata: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"end_turn\"},\"usage\":{\"output_tokens\":42}}\n\n";
    let events = collect_all(SseParser::from_bytes(data.as_bytes()));
    match &events[0] {
        Ok(SseEvent::MessageDelta { delta, usage }) => {
            assert_eq!(delta.stop_reason.as_deref(), Some("end_turn"));
            assert_eq!(usage.as_ref().unwrap().output_tokens, Some(42));
        }
        _ => panic!("expected MessageDelta"),
    }
}

#[test]
fn ignore_sse_comments() {
    let data = ": comment line\nevent: content_block_stop\ndata: {\"type\":\"content_block_stop\",\"index\":0}\n\n";
    let events = collect_all(SseParser::from_bytes(data.as_bytes()));
    assert_eq!(events.len(), 1);
    match &events[0] {
        Ok(SseEvent::ContentBlockStop { index }) => assert_eq!(*index, 0),
        _ => panic!("expected ContentBlockStop"),
    }
}

#[test]
fn malformed_json_returns_error() {
    let data = "event: content_block_delta\ndata: {not valid json}\n\n";
    let events = collect_all(SseParser::from_bytes(data.as_bytes()));
    assert_eq!(events.len(), 1);
    assert!(events[0].is_err());
}

#[test]
fn ping_event_parsed() {
    let data = "event: ping\ndata: {\"type\":\"ping\"}\n\n";
    let events = collect_all(SseParser::from_bytes(data.as_bytes()));
    assert_eq!(events.len(), 1);
    assert!(matches!(&events[0], Ok(SseEvent::Ping)));
}

#[test]
fn partial_data_across_chunks() {
    let chunk1 = "event: content_block_delta\ndata: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"text_delta\",\"text\":\"part";
    let chunk2 = "ial\"}}\n\n";
    let full = format!("{}{}", chunk1, chunk2);
    let events = collect_all(SseParser::from_bytes(full.as_bytes()));
    assert_eq!(events.len(), 1);
    match &events[0] {
        Ok(SseEvent::ContentBlockDelta { delta, .. }) => match delta {
            Delta::TextDelta { text } => assert_eq!(text, "partial"),
            _ => panic!("expected TextDelta"),
        },
        _ => panic!("expected event"),
    }
}
