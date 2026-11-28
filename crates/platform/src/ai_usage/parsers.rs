use super::{Parsed, Provider, Quota, Record, Tokens};
use chrono::{DateTime, Local, Utc};
use serde_json::Value;
use std::{
    fs::File,
    io::{BufRead, BufReader, Read},
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};

const MAX_LINE: usize = 4 * 1024 * 1024;
fn number(v: &Value, key: &str) -> u64 {
    v.get(key).and_then(Value::as_u64).unwrap_or(0)
}
fn name(v: &Value, key: &str, default: &str) -> String {
    v.get(key)
        .and_then(Value::as_str)
        .unwrap_or(default)
        .chars()
        .filter(|c| !c.is_control())
        .take(100)
        .collect()
}
fn timestamp(v: &Value) -> Option<DateTime<Utc>> {
    if let Some(s) = v.as_str() {
        DateTime::parse_from_rfc3339(s)
            .ok()
            .map(|t| t.with_timezone(&Utc))
    } else {
        v.as_i64().and_then(DateTime::from_timestamp_millis)
    }
}
fn record(
    provider: Provider,
    v: &Value,
    time: DateTime<Utc>,
    id: String,
    session: String,
    tokens: Tokens,
) -> Record {
    Record {
        provider,
        timestamp: time,
        date: time.with_timezone(&Local).date_naive(),
        id,
        session,
        model: name(v, "model", "Unknown model"),
        backend: String::new(),
        tokens,
        cost: None,
    }
}
fn codex_tokens(v: &Value) -> Tokens {
    Tokens {
        input: number(v, "input_tokens"),
        output: number(v, "output_tokens"),
        cached: number(v, "cached_input_tokens"),
        cache_write: number(v, "cache_write_input_tokens"),
        reasoning: number(v, "reasoning_output_tokens"),
    }
}
fn delta(now: Tokens, old: Tokens) -> Tokens {
    Tokens {
        input: now.input.saturating_sub(old.input),
        output: now.output.saturating_sub(old.output),
        cached: now.cached.saturating_sub(old.cached),
        cache_write: now.cache_write.saturating_sub(old.cache_write),
        reasoning: now.reasoning.saturating_sub(old.reasoning),
    }
}
pub(super) fn opencode(v: &Value) -> Option<Record> {
    if v["role"] != "assistant" {
        return None;
    }
    let usage = v.get("tokens")?;
    if !usage.is_object() {
        return None;
    }
    let time = timestamp(&v["time"]["completed"]).or_else(|| timestamp(&v["time"]["created"]))?;
    let cache = &usage["cache"];
    let cached = number(cache, "read");
    let cache_write = number(cache, "write");
    let tokens = Tokens {
        input: number(usage, "input")
            .saturating_add(cached)
            .saturating_add(cache_write),
        output: number(usage, "output").saturating_add(number(usage, "reasoning")),
        cached,
        cache_write,
        reasoning: number(usage, "reasoning"),
    };
    let id = v["id"].as_str()?.to_owned();
    let mut r = record(
        Provider::OpenCode,
        v,
        time,
        id,
        name(v, "sessionID", "unknown"),
        tokens,
    );
    r.model = name(v, "modelID", "Unknown model");
    r.backend = name(v, "providerID", "");
    r.cost = v
        .get("cost")
        .and_then(Value::as_f64)
        .filter(|c| c.is_finite() && *c >= 0.0);
    Some(r)
}

pub(super) fn read(path: &Path, provider: Provider, stop: &AtomicBool) -> Parsed {
    let mut result = Parsed::default();
    let Ok(file) = File::open(path) else {
        result.warnings += 1;
        return result;
    };
    let mut reader = BufReader::new(file);
    if provider == Provider::OpenCode {
        let mut bytes = Vec::new();
        if reader
            .take((MAX_LINE + 1) as u64)
            .read_to_end(&mut bytes)
            .is_ok()
            && bytes.len() <= MAX_LINE
        {
            match serde_json::from_slice(&bytes) {
                Ok(v) => {
                    if let Some(r) = opencode(&v) {
                        result.records.push(r);
                    }
                }
                Err(_) => result.warnings += 1,
            }
        } else {
            result.warnings += 1;
        }
        return result;
    }
    let fallback_session = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("unknown")
        .to_owned();
    let mut session = fallback_session;
    let mut model = "Unknown model".to_owned();
    let mut cumulative = Tokens::default();
    let mut old_records = Vec::new();
    let mut line = Vec::new();
    loop {
        if stop.load(Ordering::Relaxed) {
            break;
        }
        line.clear();
        let read = reader
            .by_ref()
            .take((MAX_LINE + 1) as u64)
            .read_until(b'\n', &mut line);
        match read {
            Ok(0) => break,
            Err(_) => {
                result.warnings += 1;
                break;
            }
            _ => {}
        }
        if line.len() > MAX_LINE {
            result.warnings += 1;
            // Drain without allocating an unbounded conversation/tool-output line.
            if line.last() != Some(&b'\n') {
                loop {
                    if stop.load(Ordering::Relaxed) {
                        return result;
                    }
                    let Ok(buf) = reader.fill_buf() else { break };
                    if buf.is_empty() {
                        break;
                    }
                    let end = buf.iter().position(|b| *b == b'\n');
                    let n = end.map_or(buf.len(), |i| i + 1);
                    reader.consume(n);
                    if end.is_some() {
                        break;
                    }
                }
            }
            continue;
        }
        // Avoid parsing conversation bodies unless the record type can carry metrics/context.
        let relevant = match provider {
            Provider::Codex => [
                "token_usage_record",
                "token_count",
                "turn_context",
                "session_meta",
            ]
            .iter()
            .any(|s| line.windows(s.len()).any(|w| w == s.as_bytes())),
            Provider::Claude => line.windows(9).any(|w| w == b"assistant"),
            Provider::Copilot => line.windows(15).any(|w| w == b"assistant.usage"),
            _ => false,
        };
        if !relevant {
            continue;
        }
        let v: Value = match serde_json::from_slice(&line) {
            Ok(v) => v,
            Err(_) => {
                result.warnings += 1;
                continue;
            }
        };
        let p = &v["payload"];
        match provider {
            Provider::Codex => {
                match v["type"].as_str() {
                    Some("session_meta") => {
                        session = name(p, "id", &session);
                    }
                    Some("turn_context") => {
                        model = name(p, "model", &model);
                    }
                    _ => {}
                }
                let Some(time) = timestamp(&v["timestamp"]) else {
                    continue;
                };
                if v["type"] == "token_usage_record" {
                    let Some(usage) = p.get("usage").filter(|u| u.is_object()) else {
                        continue;
                    };
                    let tokens = codex_tokens(usage);
                    let id = p["response_id"]
                        .as_str()
                        .map(str::to_owned)
                        .unwrap_or_else(|| {
                            format!("{session}:{}:{}", time.timestamp_micros(), tokens.total())
                        });
                    let mut r = record(
                        provider,
                        p,
                        time,
                        id,
                        name(p, "thread_id", &session),
                        tokens,
                    );
                    r.model.clone_from(&model);
                    result.records.push(r);
                }
                if v["type"] == "event_msg" && p["type"] == "token_count" {
                    if let Some(limits) = p.get("rate_limits") {
                        for key in ["primary", "secondary"] {
                            let window = &limits[key];
                            if let Some(percent) = window["used_percent"]
                                .as_f64()
                                .filter(|p| p.is_finite() && (0.0..=100.0).contains(p))
                            {
                                let minutes = number(window, "window_minutes");
                                result.quotas.push(Quota {
                                    label: format!("Codex {key} · {minutes} min"),
                                    used_percent: percent,
                                    observed: time,
                                    resets: window["resets_at"]
                                        .as_i64()
                                        .and_then(|t| DateTime::from_timestamp(t, 0)),
                                });
                            }
                        }
                    }
                    if let Some(total) =
                        p["info"].get("total_token_usage").filter(|u| u.is_object())
                    {
                        let now = codex_tokens(total);
                        if now.input < cumulative.input || now.output < cumulative.output {
                            cumulative = now;
                            result.warnings += 1;
                            continue;
                        }
                        let tokens = delta(now, cumulative);
                        cumulative = now;
                        if tokens.total() > 0 {
                            let id = format!("{session}:{}:{}", now.input, now.output);
                            let mut r = record(provider, p, time, id, session.clone(), tokens);
                            r.model.clone_from(&model);
                            old_records.push(r);
                        }
                    }
                }
            }
            Provider::Claude if v["type"] == "assistant" => {
                let message = &v["message"];
                if v["isApiErrorMessage"] == true
                    || message["model"]
                        .as_str()
                        .is_some_and(|m| m.starts_with('<'))
                {
                    continue;
                }
                let Some(usage) = message.get("usage").filter(|u| u.is_object()) else {
                    continue;
                };
                let Some(time) = timestamp(&v["timestamp"]) else {
                    continue;
                };
                let cached = number(usage, "cache_read_input_tokens");
                let cache_write = number(usage, "cache_creation_input_tokens");
                let tokens = Tokens {
                    input: number(usage, "input_tokens")
                        .saturating_add(cached)
                        .saturating_add(cache_write),
                    output: number(usage, "output_tokens"),
                    cached,
                    cache_write,
                    reasoning: 0,
                };
                let id = message["id"].as_str().or_else(|| v["uuid"].as_str());
                if let Some(id) = id {
                    result.records.push(record(
                        provider,
                        message,
                        time,
                        id.into(),
                        name(&v, "sessionId", &session),
                        tokens,
                    ));
                }
            }
            Provider::Copilot if v["type"] == "assistant.usage" => {
                let Some(time) = timestamp(&v["timestamp"]) else {
                    continue;
                };
                let data = &v["data"];
                if data.get("inputTokens").is_none() && data.get("outputTokens").is_none() {
                    continue;
                }
                let tokens = Tokens {
                    input: number(data, "inputTokens"),
                    output: number(data, "outputTokens"),
                    cached: number(data, "cacheReadTokens"),
                    cache_write: number(data, "cacheWriteTokens"),
                    reasoning: number(data, "reasoningTokens"),
                };
                let id = name(&v, "id", &format!("{session}:{}", time.timestamp_micros()));
                result
                    .records
                    .push(record(provider, data, time, id, session.clone(), tokens));
            }
            _ => {}
        }
    }
    // New Codex records are per-response. Old cumulative events can mirror them.
    if provider == Provider::Codex {
        if result.records.is_empty() {
            result.records = old_records;
        } else if !old_records.is_empty() {
            result.warnings += 1;
        }
    }
    // Claude streaming chunks share a message ID; retain the latest metric record.
    let mut unique = std::collections::HashMap::<String, Record>::new();
    for r in result.records {
        if unique
            .get(&r.id)
            .is_none_or(|old| r.timestamp >= old.timestamp)
        {
            unique.insert(r.id.clone(), r);
        }
    }
    result.records = unique.into_values().collect();
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicU64;
    static ID: AtomicU64 = AtomicU64::new(0);
    fn parse(provider: Provider, lines: &str) -> Parsed {
        let dir = std::env::temp_dir().join(format!(
            "kiterm-ai-parser-{}-{}",
            std::process::id(),
            ID.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("session.jsonl");
        std::fs::write(&file, lines).unwrap();
        let result = read(&file, provider, &AtomicBool::new(false));
        std::fs::remove_dir_all(dir).unwrap();
        result
    }
    #[test]
    fn codex_cumulative_events_do_not_repeat_usage_or_add_cached_tokens() {
        let line = r#"{"type":"event_msg","timestamp":"2026-11-20T12:00:00Z","payload":{"type":"token_count","info":{"total_token_usage":{"input_tokens":100,"output_tokens":20,"cached_input_tokens":80,"reasoning_output_tokens":10}}}}"#;
        let result = parse(Provider::Codex, &format!("{line}\n{line}\n"));
        assert_eq!(result.records.len(), 1);
        assert_eq!(result.records[0].tokens.total(), 120);
    }
    #[test]
    fn codex_new_records_deduplicate_and_keep_model() {
        let r = r#"{"type":"token_usage_record","timestamp":"2026-11-20T12:00:00Z","payload":{"response_id":"r1","thread_id":"s1","usage":{"input_tokens":90,"output_tokens":10,"cached_input_tokens":80}}}"#;
        let result = parse(
            Provider::Codex,
            &format!(
                "{{\"type\":\"turn_context\",\"payload\":{{\"model\":\"gpt-test\"}}}}\n{r}\n{r}\n"
            ),
        );
        assert_eq!(result.records.len(), 1);
        assert_eq!(result.records[0].model, "gpt-test");
        assert_eq!(result.records[0].tokens.total(), 100);
    }
    #[test]
    fn claude_counts_cache_once_and_ignores_synthetic_errors() {
        let line = r#"{"type":"assistant","timestamp":"2026-11-20T12:00:00Z","message":{"id":"m1","model":"claude-test","usage":{"input_tokens":10,"output_tokens":20,"cache_read_input_tokens":100,"cache_creation_input_tokens":30}}}"#;
        let error = r#"{"type":"assistant","isApiErrorMessage":true,"timestamp":"2026-11-20T12:00:00Z","message":{"id":"error","model":"<synthetic>","usage":{"input_tokens":0}}}"#;
        let result = parse(Provider::Claude, &format!("{line}\n{line}\n{error}\n"));
        assert_eq!(result.records.len(), 1);
        assert_eq!(result.records[0].tokens.total(), 160);
    }
    #[test]
    fn opencode_preserves_backend_and_real_zero_cost() {
        let v = serde_json::json!({"role":"assistant","id":"m","sessionID":"s","modelID":"model","providerID":"github-copilot","time":{"completed":1795176000000i64},"tokens":{"input":10,"output":20,"reasoning":5,"cache":{"read":100,"write":30}},"cost":0});
        let r = opencode(&v).unwrap();
        assert_eq!(r.tokens.total(), 165);
        assert_eq!(r.cost, Some(0.0));
        assert_eq!(r.backend, "github-copilot");
    }
    #[test]
    fn copilot_only_counts_persisted_usage_events() {
        let result = parse(
            Provider::Copilot,
            r#"{"id":"a","type":"assistant.usage","timestamp":"2026-11-20T12:00:00Z","data":{"model":"model","inputTokens":100,"outputTokens":20,"cacheReadTokens":80}}"#,
        );
        assert_eq!(result.records.len(), 1);
        assert_eq!(result.records[0].tokens.total(), 120);
    }
    #[test]
    fn malformed_and_oversized_lines_are_visible_as_partial_coverage() {
        let mut text = "token_count invalid\n".to_owned();
        text.push_str(&"x".repeat(MAX_LINE + 5));
        text.push('\n');
        let result = parse(Provider::Codex, &text);
        assert_eq!(result.warnings, 2);
        assert!(result.records.is_empty());
    }
    #[test]
    fn cumulative_deltas_and_historical_quotas_remain_separate() {
        let first = serde_json::json!({"type":"event_msg","timestamp":"2026-11-20T12:00:00Z","payload":{"type":"token_count","info":{"total_token_usage":{"input_tokens":100,"output_tokens":20}},"rate_limits":{"primary":{"used_percent":27.0,"window_minutes":300,"resets_at":1795179600}}}});
        let second = serde_json::json!({"type":"event_msg","timestamp":"2026-11-20T12:01:00Z","payload":{"type":"token_count","info":{"total_token_usage":{"input_tokens":150,"output_tokens":30}}}});
        let result = parse(Provider::Codex, &format!("{first}\n{second}\n{second}\n"));
        assert_eq!(result.records.len(), 2);
        assert_eq!(
            result.records.iter().map(|r| r.tokens.total()).sum::<u64>(),
            180
        );
        assert_eq!(result.quotas.len(), 1);
        assert_eq!(result.quotas[0].used_percent, 27.0);
        assert!(result.quotas[0].resets.is_some());
    }
}
