use super::*;
use serde_json::{json, Value};
use std::io::{Read, Write};

fn binding(endpoint: &str) -> crate::settings::AiProviderSettings {
    let mut p = test_binding(
        "anthropic-compatible",
        endpoint,
        "writer",
        vec!["text.embed".into()],
    );
    p.adapter = "anthropic-compatible".into();
    p
}

#[test]
fn protocol_selects_headers_and_isolates_credentials_and_consent() {
    let client = reqwest::Client::new();
    let url = "https://api.anthropic.com/v1";
    let mut direct = binding(url);
    direct.id = "anthropic".into();
    let openai = test_binding("openai-compatible", url, "writer", vec![]);
    let compatible = binding(url);
    for (profile, version) in [
        (&direct, Some("2026-10-21")),
        (&compatible, Some("2023-06-01")),
        (&openai, None),
    ] {
        let resolved = resolve_profile(profile).unwrap();
        for request in [client.get(url), client.post(url)] {
            let request = resolved
                .protocol
                .headers(request, Some("synthetic"))
                .unwrap()
                .build()
                .unwrap();
            let headers = request.headers();
            if let Some(version) = version {
                assert_eq!(headers["anthropic-version"], version);
                assert_eq!(headers["x-api-key"], "synthetic");
                assert!(headers["x-api-key"].is_sensitive());
                assert!(!headers.contains_key("authorization"));
                assert!(!resolved.embedding_available);
            } else {
                assert_eq!(headers["authorization"], "Bearer synthetic");
                assert!(!headers.contains_key("x-api-key"));
                assert!(!headers.contains_key("anthropic-version"));
            }
        }
    }
    assert_ne!(
        remote_secret_service(&compatible),
        remote_secret_service(&openai)
    );
    let mut config = AppSettings::default();
    config
        .ai
        .project_bindings
        .insert("book".into(), compatible.clone());
    config.ai.consents.push(crate::settings::RemoteConsent {
        project_id: "book".into(),
        provider: openai.id,
        endpoint: url.into(),
    });
    assert!(provider_profile(&config, Some("book"), true).is_err());
    config.ai.consents[0].provider = compatible.id;
    assert!(provider_profile(&config, Some("book"), true).is_ok());
    direct.endpoint = "https://proxy.example.org/v1".into();
    assert!(resolve_profile(&direct).is_err());
    direct.adapter = "openai-compatible".into();
    assert!(resolve_profile(&direct).is_err());
}

const START: &str = r#"event: message_start
data: {"type":"message_start","message":{"role":"assistant","content":[],"usage":{"input_tokens":7,"output_tokens":1,"cache_read_input_tokens":2}}}

event: ping
data: {"type":"ping"}

data: {"type":"content_block_start","index":0,"content_block":{"type":"thinking","thinking":""}}

data: {"type":"content_block_delta","index":0,"delta":{"type":"thinking_delta","thinking":"private thought"}}

data: {"type":"content_block_stop","index":0}

data: {"type":"content_block_start","index":1,"content_block":{"type":"text","text":""}}

data: {"type":"content_block_delta","index":1,"delta":{"type":"text_delta","text":"héllo"}}

"#;
const FINISH: &str = r#"data: {"type":"content_block_stop","index":1}

data: {"type":"content_block_start","index":2,"content_block":{"type":"text","text":" 北"}}

data: {"type":"content_block_stop","index":2}

data: {"type":"message_delta","delta":{"stop_reason":"end_turn"},"usage":{"output_tokens":5}}

"#;
const STOP: &str = "event: message_stop\ndata: {\"type\":\"message_stop\"}\n\n";

#[test]
fn fragmented_messages_hide_thinking_and_require_terminal_stop() {
    let mut decoder = anthropic::Messages::default();
    let mut output = String::new();
    let mut bytes = vec![];
    let mut events = vec![];
    let mut finished = false;
    for byte in format!("{START}{FINISH}{STOP}")
        .replace('\n', "\r\n")
        .bytes()
    {
        bytes.push(byte);
        let (next, done) = drain_remote_sse_lines(
            &mut bytes,
            "call",
            &mut output,
            &mut false,
            &mut false,
            Some(&mut decoder),
        )
        .unwrap();
        events.extend(next);
        finished |= done;
    }
    assert!(finished);
    assert_eq!(output, "héllo 北");
    assert_eq!(events.iter().filter(|e| e.phase == "reasoning").count(), 1);
    assert!(!format!("{events:?}").contains("private thought"));
    let usage = events.last().unwrap();
    assert_eq!(usage.phase, "usage");
    assert_eq!(
        serde_json::from_str::<Value>(usage.output.as_ref().unwrap()).unwrap(),
        json!({"inputTokens":9,"outputTokens":5,"totalTokens":14})
    );
}

fn complete(text: &str) -> Value {
    json!({"type":"message", "role":"assistant","content":[{"type":"text","text":text}],
        "stop_reason":"end_turn", "usage":{"input_tokens":10,"output_tokens":4}})
}

#[test]
fn refused_truncated_tool_and_oversized_messages_fail_closed() {
    for reason in ["refusal", "max_tokens", "tool_use", "pause_turn", "unknown"] {
        let mut response = complete("partial");
        response["stop_reason"] = json!(reason);
        assert!(anthropic::Messages::json(&serde_json::to_vec(&response).unwrap(), "r").is_err());
    }
    let mut response = complete("partial");
    response["content"][0]["type"] = json!("tool_use");
    assert!(anthropic::Messages::json(&serde_json::to_vec(&response).unwrap(), "r").is_err());
    let large = complete(&"x".repeat(DEFAULT_LIMITS.max_output_bytes + 1));
    assert!(anthropic::Messages::json(&serde_json::to_vec(&large).unwrap(), "r").is_err());
    for tail in [
        STOP,
        "data: [DONE]\n",
        "data: {\"type\":\"content_block_stop\",\"index\":0}\n",
    ] {
        let mut bytes = format!("{START}{tail}").into_bytes();
        assert!(drain_remote_sse_lines(
            &mut bytes,
            "r",
            &mut String::new(),
            &mut false,
            &mut false,
            Some(&mut anthropic::Messages::default())
        )
        .is_err());
    }
}

// Capture the actual path, headers and body. No external service or key.
fn server(
    responses: Vec<(u16, String)>,
) -> (
    ResolvedAiProvider,
    std::sync::mpsc::Receiver<(String, Value)>,
) {
    let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let url = format!("http://{}/proxy/v1", listener.local_addr().unwrap());
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for (code, body) in responses {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(4)))
                .unwrap();
            let mut bytes = vec![];
            let mut buf = [0; 4096];
            loop {
                let n = stream.read(&mut buf).unwrap();
                assert_ne!(n, 0);
                bytes.extend_from_slice(&buf[..n]);
                if let Some(end) = bytes.windows(4).position(|w| w == b"\r\n\r\n") {
                    let headers = String::from_utf8_lossy(&bytes[..end]).to_lowercase();
                    let len = headers
                        .lines()
                        .find_map(|l| l.strip_prefix("content-length: "))
                        .unwrap_or("0")
                        .parse::<usize>()
                        .unwrap();
                    if bytes.len() < end + 4 + len {
                        continue;
                    }
                    let data = if len > 0 {
                        serde_json::from_slice(&bytes[end + 4..]).unwrap()
                    } else {
                        Value::Null
                    };
                    tx.send((headers, data)).unwrap();
                    break;
                }
            }
            let mime = if body.starts_with("event:") {
                "text/event-stream"
            } else {
                "application/json"
            };
            let len = body.len() + if code == 0 { 1000 } else { 0 };
            let status = if code == 0 { 200 } else { code };
            write!(stream,"HTTP/1.1 {status} Test\r\nContent-Type: {mime}\r\nContent-Length: {len}\r\nConnection: close\r\n\r\n{body}").unwrap();
            if code == 0 {
                std::thread::sleep(Duration::from_secs(2));
            }
        }
    });
    (resolve_profile(&binding(&url)).unwrap(), rx)
}

#[test]
fn discovery_pages_are_bounded_and_never_follow_a_provider_url() {
    let page =
        json!({"data":[{"id":"writer","capabilities":{"structured_outputs":{"supported":true}}}],
        "has_more":true,"last_id":"x&dest=/other"})
        .to_string();
    let (p, rx) = server(vec![
        (200, page.clone()),
        (200, json!({"data":[{"id":"other"}]}).to_string()),
    ]);
    let result = tauri::async_runtime::block_on(discover(p));
    assert!(result.status.model_available && !result.status.embedding_available);
    assert_eq!(result.models, ["other", "writer"]);
    assert_eq!(result.structured_models, ["writer"]);
    for path in [
        "get /proxy/v1/models http",
        "get /proxy/v1/models?after_id=x%26dest%3d%2fother http",
    ] {
        let (headers, body) = rx.try_recv().unwrap();
        assert!(headers.starts_with(path), "{headers}");
        assert!(headers.contains("anthropic-version: 2023-06-01"));
        assert!(!headers.contains("x-api-key:") && !headers.contains("authorization:"));
        assert!(body.is_null());
    }
    let (p, _rx) = server(vec![(200, page.clone()), (200, page)]);
    let result = tauri::async_runtime::block_on(discover(p));
    assert!(result.models.is_empty() && result.status.error.is_some());
    for (code, expected) in [
        (405, "manually"),
        (401, "AuthenticationFailed"),
        (429, "RateLimited"),
    ] {
        let (p, _rx) = server(vec![(code, "sensitive".into())]);
        let result = tauri::async_runtime::block_on(discover(p));
        assert!(result.status.error.unwrap().contains(expected));
        if code == 401 {
            assert!(!result.status.credential_available);
        }
    }
}

fn start(
    p: ResolvedAiProvider,
    schema: Option<Value>,
    deadline: Duration,
) -> (SharedAiRuntime, String) {
    let runtime = Arc::new(Mutex::new(AiRuntime::default()));
    let id = start_project_request(
        None,
        None,
        runtime.clone(),
        AiCaller::trusted_shell("project", "pending"),
        p,
        "rewrite".into(),
        "selection".into(),
        schema,
        deadline,
        None,
        None,
    )
    .unwrap();
    (runtime, id)
}

#[test]
fn messages_on_the_wire_and_stream_terminal_states() {
    for (body,expected) in [
        (format!("{START}{FINISH}{STOP}"),None),
        (format!("{START}{FINISH}"), Some("InvalidProviderResponse")),
        (format!("{START}data: {{\"type\":\"error\",\"error\":{{\"type\":\"rate_limit_error\",\"message\":\"sensitive\"}}}}\n"),Some("RateLimited")),
        (format!("{START}{FINISH}{STOP}").replace("end_turn","refusal"), Some("OutputValidationFailed")),
    ] {
        let (p,rx) = server(vec![(200,body)]);
        let (runtime,id) = start(p,None,Duration::from_secs(3));
        let event = await_terminal(&runtime,&id);
        let (headers,body) = rx.try_recv().unwrap();
        assert!(headers.starts_with("post /proxy/v1/messages http"));
        assert!(headers.contains("anthropic-version: 2023-06-01"));
        assert!(!headers.contains("authorization:") && !headers.contains("x-api-key:"));
        assert!(body["system"].as_str().unwrap().contains("[RULES]"));
        assert_eq!(body["messages"][0]["role"], "user");
        assert!(body["messages"][0]["content"].as_str().unwrap().contains("selection"));
        assert_eq!(body["max_tokens"],4096);
        assert!(body.get("stream_options").is_none() && body.get("response_format").is_none());
        assert_eq!(event.error.as_deref(),expected);
        if expected.is_none() {assert_eq!(event.output.as_deref(),Some("héllo 北"));}
        else {assert_eq!(event.phase,"failed");assert!(event.output.is_none());}
        let log = poll_ai_events(&runtime,&id).unwrap();
        assert!(!format!("{log:?}").contains("sensitive"));
        assert_eq!(log.iter().filter(|e|is_terminal_phase(&e.phase)).count(),1);
    }
}

#[test]
fn structured_messages_validate_before_publication_with_or_without_native_schema() {
    for (enabled, bounded, answer, phase) in [
        (true, false, r#"{"name":"Ada"}"#, "completed"),
        (false, false, r#"{"name":"Ada"}"#, "completed"),
        (true, true, r#"{"name":"Long"}"#, "failed"),
        (true, false, "not JSON", "failed"),
    ] {
        let (mut p, rx) = server(vec![(200, complete(answer).to_string())]);
        p.structured_available = enabled;
        p.context_window = 8192;
        let mut schema = json!({"type":"object","properties":{"name":{"type":"string"}},"required":["name"],"additionalProperties":false});
        if bounded {
            schema["properties"]["name"]["maxLength"] = json!(3);
        }
        let budget = retrieval_budget(&p, "rewrite", "北の港", Some(&schema)).unwrap();
        let (system, user) = build_generation_prompt("rewrite", "北の港", Some(&schema));
        let native = enabled && !bounded;
        assert_eq!(
            budget + system.len() + user.len() + if native { schema.to_string().len() } else { 0 },
            8192 * 65 / 100
        );
        let (runtime, id) = start(p, Some(schema.clone()), Duration::from_secs(3));
        assert_eq!(await_terminal(&runtime, &id).phase, phase);
        let (_, body) = rx.try_recv().unwrap();
        assert_eq!(body["max_tokens"], 2048);
        assert_eq!(body.get("output_config").is_some(), native);
        if native {
            assert_eq!(body["output_config"]["format"]["schema"], schema);
        }
        assert!(!poll_ai_events(&runtime, &id)
            .unwrap()
            .iter()
            .any(|e| e.phase == "delta"));
    }
}

#[test]
fn stalled_messages_drop_partial_output_on_deadline_or_revocation() {
    for revoke in [true, false] {
        let (p, rx) = server(vec![(0, START.into())]);
        let (runtime, id) = start(
            p,
            None,
            Duration::from_millis(if revoke { 3000 } else { 400 }),
        );
        rx.recv_timeout(Duration::from_secs(2)).unwrap();
        {
            let started = Instant::now();
            while !poll_ai_events(&runtime, &id)
                .unwrap()
                .iter()
                .any(|e| e.phase == "delta")
            {
                assert!(started.elapsed() < Duration::from_secs(2));
                std::thread::sleep(Duration::from_millis(5));
            }
            if revoke {
                cancel_project_work(&runtime);
            }
        }
        let result = await_terminal(&runtime, &id);
        assert_eq!(result.phase, if revoke { "cancelled" } else { "failed" });
        if !revoke {
            assert_eq!(result.error.as_deref(), Some("DeadlineExceeded"));
        }
        assert!(result.output.is_none());
    }
}

#[test]
fn switching_to_messages_keeps_keyword_evidence_and_disables_stale_embedding_preferences() {
    use crate::settings::{
        AiConnection, AiProviderSettingsUpdate, AiSettingsUpdate, AppSettingsUpdate,
    };
    let (profile, rx) = server(vec![(200, complete("Rewritten").to_string())]);
    let root = std::env::temp_dir().join(format!("daena-messages-{}", Uuid::new_v4()));
    let core = crate::new_shared_core();
    let session = crate::current_session(&core).unwrap();
    let (project_id, runtime) = {
        let mut service = session.core.lock().unwrap();
        let info = service
            .open_directory(crate::trusted_shell(), &root)
            .unwrap();
        let project = service.project(crate::trusted_shell()).unwrap();
        project.set_ai_enabled(true).unwrap();
        let id = project
            .create_entity(daena_core::CreateEntity {
                name: "Harbour".into(),
                entity_type: Some("place".into()),
            })
            .unwrap()
            .id;
        project
            .save_document(daena_core::SaveDocument {
                entity_id: id,
                body: "Frozen shoreline".into(),
                format: Some("markdown".into()),
            })
            .unwrap();
        let runtime = indexed_runtime(project);
        runtime.lock().unwrap().index_root = Some(info.root.clone());
        (info.root, runtime)
    };
    let settings_dir =
        std::env::temp_dir().join(format!("daena-messages-settings-{}", Uuid::new_v4()));
    let store = SettingsStore::new(&settings_dir);
    let mut previous = test_binding(
        "openai-compatible",
        &profile.endpoint,
        "writer",
        vec!["text.embed".into()],
    );
    previous.automatic_index = true;
    let mut config = AppSettings::default();
    config
        .ai
        .project_bindings
        .insert(project_id.clone(), previous);
    store.save(&config).unwrap();
    let mut config = store.load().unwrap();
    let connection = AiConnection::from_profile(&binding(&profile.endpoint)).unwrap();
    config.ai.remember(connection.clone()).unwrap();
    config.ai.select(&project_id, &connection).unwrap();
    let current = config.ai.project_bindings.get_mut(&project_id).unwrap();
    current.model = "writer".into();
    current.capabilities = vec!["text.embed".into(), "text.generate.structured".into()];
    current.automatic_index = true;
    current.embedding_model = "old".into();
    store.save(&config).unwrap();
    let reopened = store.load().unwrap();
    let saved = reopened.ai.binding(&project_id);
    assert!(!saved.automatic_index && saved.embedding_model.is_empty());
    assert_eq!(saved.capabilities, ["text.generate.structured"]);
    let provider = resolve_ai_provider(&reopened, Some(&project_id), true).unwrap();
    assert!(!provider.embedding_available && provider.structured_available);
    let request = start_project_request(
        None,
        Some(core.clone()),
        runtime.clone(),
        AiCaller::trusted_shell(&project_id, "pending"),
        provider,
        "Rewrite".into(),
        "harbour".into(),
        None,
        Duration::from_secs(3),
        direct_policy(None, Some("shoreline".into()), None),
        None,
    )
    .unwrap();
    let event = await_terminal(&runtime, &request);
    assert_eq!(event.phase, "completed");
    let review = event.evidence.unwrap();
    assert!(review.lexical_fallback && !review.hybrid);
    assert_eq!(review.excerpts, ["Frozen shoreline"]);
    let (headers, body) = rx.try_recv().unwrap();
    assert!(headers.starts_with("post /proxy/v1/messages http"));
    assert!(body["messages"][0]["content"]
        .as_str()
        .unwrap()
        .contains("Frozen shoreline"));
    let updated = store
        .update(AppSettingsUpdate {
            ai: Some(AiSettingsUpdate {
                project_id: Some(project_id.clone()),
                provider: Some(AiProviderSettingsUpdate {
                    expected: Some(connection),
                    model: Some("new".into()),
                    ..Default::default()
                }),
                ..Default::default()
            }),
            ..Default::default()
        })
        .unwrap();
    assert!(updated.ai.binding(&project_id).capabilities.is_empty());
    drop(session);
    drop(core);
    std::fs::remove_dir_all(root).unwrap();
    std::fs::remove_dir_all(settings_dir).unwrap();
}
