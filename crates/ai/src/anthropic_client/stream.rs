use std::pin::Pin;
use std::task::{Context, Poll};

use bytes::Bytes;
use futures::Stream;

use super::messages::SseEvent;

/// An error that occurred during SSE stream parsing.
#[derive(Debug, thiserror::Error)]
pub enum SseStreamError {
    #[error("HTTP error: {0}")]
    Http(#[from] reqwest::Error),
    #[error("SSE parse error: {0}")]
    Parse(String),
}

/// Parse a streaming HTTP response body as Anthropic SSE events.
pub fn parse_sse_stream(
    response: reqwest::Response,
) -> Pin<Box<dyn Stream<Item = Result<SseEvent, SseStreamError>> + Send>> {
    Box::pin(SseParser {
        byte_stream: Box::pin(response.bytes_stream()),
        buffer: String::new(),
        event_line: String::new(),
        data_line: String::new(),
        done: false,
    })
}

impl SseParser {
    /// Create an SseParser from a byte slice. For testing.
    pub fn from_bytes(data: &[u8]) -> Self {
        let bytes = Bytes::copy_from_slice(data);
        SseParser {
            byte_stream: Box::pin(futures::stream::once(async move { Ok(bytes) })),
            buffer: String::new(),
            event_line: String::new(),
            data_line: String::new(),
            done: false,
        }
    }
}

pub(crate) struct SseParser {
    byte_stream: Pin<Box<dyn Stream<Item = Result<Bytes, reqwest::Error>> + Send>>,
    buffer: String,
    event_line: String,
    data_line: String,
    done: bool,
}

impl Stream for SseParser {
    type Item = Result<SseEvent, SseStreamError>;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        loop {
            if self.done {
                return Poll::Ready(None);
            }

            // Process any complete lines already in the buffer
            if let Some(pos) = self.buffer.find('\n') {
                let line = self.buffer[..pos].trim_end_matches('\r').to_string();
                self.buffer = self.buffer[pos + 1..].to_owned();

                if line.starts_with("event: ") {
                    self.event_line = line[7..].to_string();
                    continue;
                } else if line.starts_with("data: ") {
                    self.data_line = line[6..].to_string();
                    continue;
                } else if line.is_empty() {
                    if !self.data_line.is_empty() {
                        let data = std::mem::take(&mut self.data_line);
                        let _ = std::mem::take(&mut self.event_line);
                        match serde_json::from_str::<SseEvent>(&data) {
                            Ok(event) => return Poll::Ready(Some(Ok(event))),
                            Err(e) => {
                                return Poll::Ready(Some(Err(SseStreamError::Parse(
                                    e.to_string(),
                                ))))
                            }
                        }
                    }
                    continue;
                }
                // Lines starting with ':' are comments; skip
                continue;
            }

            // Need more data from upstream
            match self.byte_stream.as_mut().poll_next(cx) {
                Poll::Ready(Some(Ok(bytes))) => {
                    self.buffer.push_str(&String::from_utf8_lossy(&bytes));
                    // Continue loop to process newly buffered data
                }
                Poll::Ready(Some(Err(e))) => {
                    self.done = true;
                    return Poll::Ready(Some(Err(SseStreamError::Http(e))));
                }
                Poll::Ready(None) => {
                    self.done = true;
                    return Poll::Ready(None);
                }
                Poll::Pending => return Poll::Pending,
            }
        }
    }
}
