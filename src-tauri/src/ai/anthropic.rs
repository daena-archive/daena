//! Anthropic Messages wire format. Only normalized text, activity and token
//! counts cross the provider boundary. A closed socket is never a stop event.
use super::*;
use serde_json::{json, Value};

const INVALID: AiError = AiError::InvalidProviderResponse;
const REJECTED: AiError = AiError::OutputValidationFailed;

// Daena's contracts also allow bounds and uniqueness constraints that aren't
// portable to Anthropic's grammar. Keep the whole contract in the prompt and
// validate it locally even when we can additionally send a native schema.
pub(super) fn supports_schema(schema: &Value) -> bool {
    fn supported(node: &Value) -> bool {
        if ["maxLength", "uniqueItems", "maxItems"]
            .iter()
            .any(|k| node.get(k).is_some())
        {
            return false;
        }
        match node["type"].as_str() {
            Some("object") => {
                node["additionalProperties"] == false
                    && node["properties"]
                        .as_object()
                        .is_some_and(|props| props.values().all(supported))
            }
            Some("array") => supported(&node["items"]),
            Some("string" | "boolean" | "number" | "integer") => true,
            _ => false,
        }
    }
    schema["type"] == "object" && supported(schema)
}

pub(super) fn request_body(
    model: &str,
    context_window: u32,
    system: String,
    user: String,
    native_schema: Option<&Value>,
) -> Value {
    // Match the output reserve in retrieval_budget. Messages requires an
    // explicit token ceiling even when the model's context window is unknown.
    let max_tokens = if context_window == 0 {
        4096
    } else {
        (context_window / 4).clamp(1, 4096)
    };
    let mut body = json!({
        "model": model, "system": system, "messages": [{"role": "user", "content": user}],
        "stream": true, "max_tokens": max_tokens,
    });
    if let Some(schema) = native_schema {
        body["output_config"] = json!({"format": {"type": "json_schema", "schema": schema}});
    }
    body
}

fn error(value: &Value) -> AiError {
    match value["error"]["type"].as_str() {
        Some("authentication_error" | "permission_error") => AiError::AuthenticationFailed,
        Some("rate_limit_error") => AiError::RateLimited,
        Some("overloaded_error" | "api_error") => AiError::ProviderUnavailable,
        Some("not_found_error") => AiError::ModelNotFound,
        Some("timeout_error") => AiError::DeadlineExceeded,
        Some("request_too_large") => AiError::ContextTooLarge,
        _ => INVALID,
    }
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Usage {
    input_tokens: Option<usize>,
    cache_read_input_tokens: Option<usize>,
    cache_creation_input_tokens: Option<usize>,
    output_tokens: Option<usize>,
}

impl Usage {
    fn update(&mut self, value: &Value) -> Result<(), AiError> {
        if value.is_null() {
            return Ok(());
        }
        let next: Self = serde_json::from_value(value.clone()).map_err(|_| INVALID)?;
        // message_delta counters are cumulative, not increments.
        self.input_tokens = next.input_tokens.or(self.input_tokens);
        self.cache_read_input_tokens = next
            .cache_read_input_tokens
            .or(self.cache_read_input_tokens);
        self.cache_creation_input_tokens = next
            .cache_creation_input_tokens
            .or(self.cache_creation_input_tokens);
        self.output_tokens = next.output_tokens.or(self.output_tokens);
        Ok(())
    }

    fn event(&self, id: &str) -> Option<AiStreamEvent> {
        if self.input_tokens.is_none() && self.output_tokens.is_none() {
            return None;
        }
        let prompt_tokens = self
            .input_tokens
            .unwrap_or_default()
            .saturating_add(self.cache_read_input_tokens.unwrap_or_default())
            .saturating_add(self.cache_creation_input_tokens.unwrap_or_default());
        let completion_tokens = self.output_tokens.unwrap_or_default();
        Some(usage_event(
            id,
            RemoteUsage {
                prompt_tokens,
                completion_tokens,
                total_tokens: prompt_tokens.saturating_add(completion_tokens),
            },
        ))
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Block {
    Text,
    Thinking,
}

#[derive(Default)]
pub(super) struct Messages {
    started: bool,
    next: u64,
    block: Option<Block>,
    reasoning: bool,
    stopped: bool,
    usage: Usage,
}

fn append(
    text: &Value,
    id: &str,
    output: &mut String,
    events: &mut Vec<AiStreamEvent>,
) -> Result<(), AiError> {
    let text = text.as_str().ok_or(INVALID)?;
    if output.len().saturating_add(text.len()) > DEFAULT_LIMITS.max_output_bytes {
        return Err(REJECTED);
    }
    if !text.is_empty() {
        output.push_str(text);
        let mut event = ai_event(id, "delta", None);
        event.delta = Some(text.into());
        events.push(event);
    }
    Ok(())
}

impl Messages {
    fn begin_block(
        &mut self,
        block: &Value,
        id: &str,
        output: &mut String,
        events: &mut Vec<AiStreamEvent>,
    ) -> Result<(), AiError> {
        self.block = Some(match block["type"].as_str() {
            Some("text") => {
                append(&block["text"], id, output, events)?;
                Block::Text
            }
            Some("thinking" | "redacted_thinking") => {
                if !self.reasoning {
                    events.push(ai_event(id, "reasoning", None));
                }
                self.reasoning = true;
                Block::Thinking
            }
            // Includes tools, server-side tools and refusals.
            _ => return Err(REJECTED),
        });
        Ok(())
    }

    fn stop(&mut self, reason: &Value) -> Result<(), AiError> {
        if !matches!(reason.as_str(), Some("end_turn" | "stop_sequence")) {
            return Err(REJECTED);
        }
        self.stopped = true;
        Ok(())
    }

    pub(super) fn json(bytes: &[u8], id: &str) -> Result<Vec<AiStreamEvent>, AiError> {
        let value: Value = serde_json::from_slice(bytes).map_err(|_| INVALID)?;
        if !value["error"].is_null() || value["type"] == "error" {
            return Err(error(&value));
        }
        if value["type"] != "message" || value["role"] != "assistant" {
            return Err(INVALID);
        }
        let mut message = Self::default();
        message.stop(&value["stop_reason"])?;
        let mut output = String::new();
        let mut events = Vec::new();
        for block in value["content"].as_array().ok_or(INVALID)? {
            message.begin_block(block, id, &mut output, &mut events)?;
        }
        message.usage.update(&value["usage"])?;
        events.extend(message.usage.event(id));
        events.push(completed_event(id, output));
        Ok(events)
    }

    pub(super) fn frame(
        &mut self,
        data: &str,
        id: &str,
        output: &mut String,
        events: &mut Vec<AiStreamEvent>,
    ) -> Result<bool, AiError> {
        let v: Value = serde_json::from_str(data).map_err(|_| INVALID)?;
        let kind = v["type"].as_str().ok_or(INVALID)?;
        if kind == "error" || !v["error"].is_null() {
            return Err(error(&v));
        }
        if kind == "ping" {
            return Ok(false);
        }
        if !self.started {
            let message = &v["message"];
            if kind != "message_start"
                || message["role"] != "assistant"
                || !message["content"].as_array().is_some_and(Vec::is_empty)
                || !message["stop_reason"].is_null()
            {
                return Err(INVALID);
            }
            self.started = true;
            self.usage.update(&message["usage"])?;
            return Ok(false);
        }
        let current = v["index"].as_u64() == Some(self.next);
        match kind {
            "content_block_start" if current && !self.stopped && self.block.is_none() => {
                self.begin_block(&v["content_block"], id, output, events)?;
            }
            "content_block_delta" if current => match (self.block, v["delta"]["type"].as_str()) {
                (Some(Block::Text), Some("text_delta")) => {
                    append(&v["delta"]["text"], id, output, events)?
                }
                (Some(Block::Thinking), Some("thinking_delta" | "signature_delta")) => (),
                _ => return Err(INVALID),
            },
            "content_block_stop" if current && self.block.is_some() => {
                self.block = None;
                self.next += 1;
            }
            "message_delta" if self.block.is_none() && self.next > 0 => {
                if !v["delta"]["stop_reason"].is_null() {
                    if self.stopped {
                        return Err(INVALID);
                    }
                    self.stop(&v["delta"]["stop_reason"])?;
                }
                self.usage.update(&v["usage"])?;
            }
            "message_stop" if self.stopped => {
                events.extend(self.usage.event(id));
                return Ok(true);
            }
            _ => return Err(INVALID),
        }
        Ok(false)
    }
}
