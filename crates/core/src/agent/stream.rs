use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(super) struct ToolCall {
    pub(super) id: String,
    pub(super) name: String,
    pub(super) arguments: String,
}

/// Incremental SSE parser for OpenAI-compatible chat completion streams.
/// Safely reassembles lines and UTF-8 sequences split across arbitrary TCP chunk boundaries.
#[derive(Debug, Default)]
pub(super) struct SseAccumulator {
    buffer: Vec<u8>,
    content: String,
    tool_calls: BTreeMap<usize, ToolCall>,
    done: bool,
}

impl SseAccumulator {
    pub(super) fn push_chunk(&mut self, bytes: &[u8], on_delta: &mut impl FnMut(String)) {
        if self.done || bytes.is_empty() {
            return;
        }
        self.buffer.extend_from_slice(bytes);

        let mut consumed = 0;
        while let Some(rel_nl) = self.buffer[consumed..].iter().position(|&b| b == b'\n') {
            let line_end = consumed + rel_nl;
            let raw_line = &self.buffer[consumed..line_end];
            let trimmed_bytes = raw_line.strip_suffix(b"\r").unwrap_or(raw_line);
            let line = String::from_utf8_lossy(trimmed_bytes).into_owned();
            consumed = line_end + 1;

            self.process_line(&line, on_delta);
            if self.done {
                break;
            }
        }

        if consumed > 0 {
            self.buffer.drain(..consumed);
        }
    }

    pub(super) fn finish(&mut self, on_delta: &mut impl FnMut(String)) {
        if self.done || self.buffer.is_empty() {
            self.buffer.clear();
            return;
        }
        let tail = String::from_utf8_lossy(&self.buffer).trim().to_string();
        self.buffer.clear();

        if tail.is_empty() {
            return;
        }

        if tail.starts_with("data:") {
            self.process_line(&tail, on_delta);
        } else if tail.starts_with('{') {
            // Graceful fallback when an OpenAI-compatible server returns a non-streamed JSON body.
            self.process_payload(&tail, on_delta);
        }
    }

    fn process_line(&mut self, line: &str, on_delta: &mut impl FnMut(String)) {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with(':') {
            return;
        }
        let Some(data) = trimmed.strip_prefix("data:") else {
            return;
        };
        let payload = data.trim();
        if payload.is_empty() {
            return;
        }
        if payload == "[DONE]" {
            self.done = true;
            return;
        }
        self.process_payload(payload, on_delta);
    }

    fn process_payload(&mut self, payload: &str, on_delta: &mut impl FnMut(String)) {
        let Ok(value) = serde_json::from_str::<Value>(payload) else {
            return;
        };
        let Some(choice) = value
            .get("choices")
            .and_then(Value::as_array)
            .and_then(|arr| arr.first())
        else {
            return;
        };

        let container = choice.get("delta").or_else(|| choice.get("message"));
        let Some(container) = container else {
            return;
        };

        if let Some(text) = container.get("content").and_then(Value::as_str)
            && !text.is_empty()
        {
            self.content.push_str(text);
            on_delta(text.to_string());
        }

        if let Some(calls) = container.get("tool_calls").and_then(Value::as_array) {
            for (pos, call) in calls.iter().enumerate() {
                let index = call
                    .get("index")
                    .and_then(Value::as_u64)
                    .map(|n| n as usize)
                    .unwrap_or(pos);
                let entry = self.tool_calls.entry(index).or_default();

                if let Some(id) = call.get("id").and_then(Value::as_str)
                    && !id.is_empty()
                {
                    entry.id = id.to_string();
                }

                if let Some(function) = call.get("function") {
                    if let Some(name) = function.get("name").and_then(Value::as_str)
                        && !name.is_empty()
                    {
                        entry.name.push_str(name);
                    }
                    if let Some(args) = function.get("arguments").and_then(Value::as_str)
                        && !args.is_empty()
                    {
                        entry.arguments.push_str(args);
                    }
                }
            }
        }
    }

    pub(super) fn into_parts(self) -> (String, Vec<ToolCall>) {
        let calls = self
            .tool_calls
            .into_values()
            .filter(|call| !call.name.is_empty())
            .collect();
        (self.content, calls)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sse_accumulator_handles_arbitrary_byte_splits_and_tool_call_deltas() {
        let stream = concat!(
            ": keep-alive\n\n",
            "data: {\"choices\":[{\"delta\":{\"content\":\"Bonj\"}}]}\n\n",
            "data: {\"choices\":[{\"delta\":{\"content\":\"our été\"}}]}\n\n",
            "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"id\":\"call_1\",\"type\":\"function\",\"function\":{\"name\":\"search_notes\",\"arguments\":\"{\\\"qu\"}}]}}]}\n\n",
            "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"function\":{\"arguments\":\"ery\\\":\\\"mémoire\\\"}\"}}]}}]}\n\n",
            "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":1,\"id\":\"call_2\",\"type\":\"function\",\"function\":{\"name\":\"read_\",\"arguments\":\"{\\\"id\\\":\"}}]}}]}\n\n",
            "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":1,\"function\":{\"name\":\"note\",\"arguments\":\"\\\"n-42\\\"}\"}}]}}]}\n\n",
            "data: [DONE]\n\n"
        );

        // Split every 7 bytes to deliberately slice through UTF-8 characters and JSON lines.
        let mut acc = SseAccumulator::default();
        let mut emitted = Vec::new();
        for chunk in stream.as_bytes().chunks(7) {
            acc.push_chunk(chunk, &mut |delta| emitted.push(delta));
        }
        acc.finish(&mut |delta| emitted.push(delta));

        let (content, calls) = acc.into_parts();
        assert_eq!(content, "Bonjour été");
        assert_eq!(emitted.concat(), "Bonjour été");
        assert_eq!(calls.len(), 2);

        assert_eq!(
            calls[0],
            ToolCall {
                id: "call_1".into(),
                name: "search_notes".into(),
                arguments: r#"{"query":"mémoire"}"#.into(),
            }
        );
        assert_eq!(
            calls[1],
            ToolCall {
                id: "call_2".into(),
                name: "read_note".into(),
                arguments: r#"{"id":"n-42"}"#.into(),
            }
        );
    }
}
