use crate::{catalogue::{Model, catalogue}, config::*, hub::*};
use serde_json::{Value, json};
use std::{collections::{BTreeMap, BTreeSet}, sync::Mutex, time::Duration};

pub struct Raw { pub text: Result<String, LlmError>, pub tokens: Tokens }

pub struct Http {
    rt: tokio::runtime::Runtime,
    agent: ureq::Agent,
    patient: ureq::Agent,
    timeout: Duration,
    json_level: Mutex<BTreeMap<String, u8>>,
    no_effort: Mutex<BTreeSet<(String, String)>>,
}

pub const CUT: &str = "reply cut off";
const FALLBACK_MODELS: [&str; 7] = ["claude-fable-5-2", "claude-fable-5-1", "claude-opus-5-6", "claude-opus-5-5", "claude-opus-5", "claude-sonnet-5-6", "claude-sonnet-5-5"];

impl Http {
    pub fn new(timeout: Duration) -> Self {
        let cfg = ureq::Agent::config_builder().timeout_global(Some(timeout)).http_status_as_error(false).user_agent("national-interest").build();
        let slow = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(900))).http_status_as_error(false).user_agent("national-interest").build();
        Http { timeout, patient: slow.into(), rt: tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().expect("network threads"), agent: cfg.into(), json_level: Mutex::default(), no_effort: Mutex::default() }
    }

    pub fn models(&self, p: &Provider, key: Option<&str>) -> Result<Vec<Model>, LlmError> {
        match p.kind {
            Kind::Claude => {
                let client = claude(p, key, self.timeout)?;
                let page = self.rt.block_on(async { client.models().list(anthropic::types::models::ModelListParams::new()).await }).map_err(claude_error)?;
                Ok(page.data.iter().map(|m| Model { id: m.id.clone(), ..Model::default() }).collect())
            }
            Kind::OpenAi => {
                let mut r = self.agent.get(format!("{}/models", p.base_url.trim_end_matches('/')));
                if let Some(k) = key { r = r.header("Authorization", format!("Bearer {k}")); }
                let v = read(r.call())?;
                Ok(v["data"].as_array().into_iter().flatten().filter_map(|m| talks(p, m)).collect())
            }
        }
    }

    pub fn ask(&self, p: &Provider, key: Option<&str>, q: &Request, keep: bool, wait: Option<Duration>) -> Result<Raw, LlmError> {
        match p.kind { Kind::Claude => self.ask_claude(p, key, q, keep, wait.unwrap_or(self.timeout)), Kind::OpenAi => self.ask_openai(p, key, q, wait.unwrap_or(self.timeout)) }
    }

    fn ask_claude(&self, p: &Provider, key: Option<&str>, q: &Request, keep: bool, wait: Duration) -> Result<Raw, LlmError> {
        let strict = q.schema.is_some();
        match self.send_claude(p, key, q, strict, keep, wait) {
            Err(LlmError::Http(400, why)) if strict && why.to_lowercase().contains("schema") => self.send_claude(p, key, q, false, keep, wait),
            r => r,
        }
    }

    fn send_claude(&self, p: &Provider, key: Option<&str>, q: &Request, strict: bool, keep: bool, wait: Duration) -> Result<Raw, LlmError> {
        use anthropic::types::beta::messages::*;
        let client = claude(p, key, wait)?;
        let msgs: Vec<BetaMessageParam> = q.turns.iter().map(|t| if t.user { BetaMessageParam::user(t.text.clone()) } else { BetaMessageParam::assistant(t.text.clone()) }).collect();
        let mut out = BetaOutputConfig::new();
        if !["haiku-4", "sonnet-4-5"].iter().any(|m| p.model.contains(m)) { out = out.effort(if q.hard { BetaEffortLevel::Medium } else { BetaEffortLevel::Low }); }
        let mut system = q.system.clone();
        if let Some(s) = &q.schema { if strict { out = out.format(BetaJsonOutputFormat::new(s.clone())); } else { system += &in_words(s); } }
        let mut params = MessageCreateParams::new(p.model.clone(), msgs, q.max_tokens as i64).system(vec![if keep { BetaTextBlockParam::new(system).cache_control(BetaCacheControlEphemeral::new()) } else { BetaTextBlockParam::new(system) }]).output_config(out);
        if FALLBACK_MODELS.contains(&p.model.as_str()) { params = params.add_beta("server-side-fallback-2026-07-01").fallbacks(BetaFallbacksParam::Default); }
        let m = self.rt.block_on(async { client.beta().messages().create(params).await }).map_err(claude_error)?;
        let text = match &m.stop_reason {
            Some(BetaStopReason::Refusal) => Err(LlmError::Refused),
            Some(BetaStopReason::MaxTokens) => Err(LlmError::BadOutput(CUT.into())),
            Some(BetaStopReason::EndTurn) | Some(BetaStopReason::StopSequence) | None => Ok(m.text().to_string()),
            Some(o) => Err(LlmError::BadOutput(format!("{o:?}"))),
        };
        Ok(Raw { text, tokens: { let n = |x: i64| x.max(0) as u64; let (read, written) = (n(m.usage.cache_read_input_tokens.unwrap_or(0)), n(m.usage.cache_creation_input_tokens.unwrap_or(0))); Tokens { input: n(m.usage.input_tokens) + read + written, output: n(m.usage.output_tokens), read, written } } })
    }

    fn ask_openai(&self, p: &Provider, key: Option<&str>, q: &Request, wait: Duration) -> Result<Raw, LlmError> {
        let heavy = p.id == LOCAL_ID && q.schema.as_ref().is_some_and(|s| s.to_string().len() > 3000);
        let mut level = if q.schema.is_some() { (*self.json_level.lock().unwrap().get(&p.id).unwrap_or(&2)).min(if heavy { 1 } else { 2 }) } else { 0 };
        let first = level;
        let model = (p.id.clone(), p.model.clone());
        let mut light = !q.hard && p.id != LOCAL_ID && !self.no_effort.lock().unwrap().contains(&model);
        loop {
            let mut system = q.system.clone();
            if let (Some(s), true) = (&q.schema, level < 2) { system += &in_words(s); }
            let mut msgs = vec![json!({"role": "system", "content": system})];
            msgs.extend(q.turns.iter().map(|t| json!({"role": if t.user { "user" } else { "assistant" }, "content": t.text})));
            let mut body = json!({"model": p.model, "messages": msgs, "stream": false});
            if light { body["reasoning_effort"] = json!("low"); }
            body[if p.base_url.contains("api.openai.com") { "max_completion_tokens" } else { "max_tokens" }] = json!(q.max_tokens);
            match (level, &q.schema) {
                (2, Some(s)) => body["response_format"] = json!({"type": "json_schema", "json_schema": {"name": "answer", "strict": true, "schema": s}}),
                (1, Some(_)) => body["response_format"] = json!({"type": "json_object"}),
                _ => {}
            }
            let mut r = if p.id == LOCAL_ID { &self.patient } else { &self.agent }.post(format!("{}/chat/completions", p.base_url.trim_end_matches('/')));
            if p.id != LOCAL_ID { r = r.config().timeout_global(Some(wait)).build(); }
            if let Some(k) = key { r = r.header("Authorization", format!("Bearer {k}")); }
            match read(r.send_json(&body)) {
                Err(LlmError::Http(400 | 404 | 422, why)) if light && !too_long(&why) && (level == 0 || of_effort(&why)) => {
                    light = false;
                    level = first;
                    self.no_effort.lock().unwrap().insert(model.clone());
                }
                Err(LlmError::Http(400 | 404 | 422, why)) if level > 0 && !too_long(&why) => {
                    level -= 1;
                    self.json_level.lock().unwrap().insert(p.id.clone(), level);
                }
                Err(e) => return Err(e),
                Ok(v) => {
                    let c = &v["choices"][0];
                    let text = if c["finish_reason"] == "content_filter" || c["message"]["refusal"].as_str().is_some_and(|s| !s.is_empty()) { Err(LlmError::Refused) }
                        else if c["finish_reason"] == "length" { Err(LlmError::BadOutput(CUT.into())) }
                        else { Ok(words(&c["message"]["content"])) };
                    let n = |k: &str| v["usage"][k].as_u64().unwrap_or(0);
                    return Ok(Raw { text, tokens: Tokens { input: n("prompt_tokens"), output: n("completion_tokens"), read: v["usage"]["prompt_tokens_details"]["cached_tokens"].as_u64().unwrap_or_else(|| n("prompt_cache_hit_tokens")).min(n("prompt_tokens")), written: 0 } });
                }
            }
        }
    }
}

fn words(content: &Value) -> String {
    content.as_array().map_or_else(|| content.as_str().unwrap_or_default().to_string(), |a| a.iter().filter(|x| x["type"] == "text").filter_map(|x| x["text"].as_str()).collect())
}
fn of_effort(why: &str) -> bool { let w = why.to_lowercase(); ["reasoning", "effort", "thinking"].iter().any(|k| w.contains(k)) }
fn in_words(schema: &Value) -> String { format!("\n\nAnswer only with a JSON object that fits this schema, without comments:\n{schema}") }
fn too_long(why: &str) -> bool { let w = why.to_lowercase(); ["context", "too long", "too many tokens", "maximum"].iter().any(|k| w.contains(k)) }
fn claude(p: &Provider, key: Option<&str>, timeout: Duration) -> Result<anthropic::Client, LlmError> {
    let key = key.ok_or(LlmError::NoKey)?;
    let mut b = anthropic::ClientBuilder::new().api_key(key.to_string()).timeout(timeout);
    if !p.base_url.is_empty() { b = b.base_url(p.base_url.clone()); }
    b.build().map_err(|e| LlmError::Network(e.to_string()))
}
fn claude_error(e: anthropic::CallError) -> LlmError {
    use anthropic::{ApiErrorKind as K, CallError as C};
    match &e {
        C::Api(a) => match a.kind() {
            K::Authentication => LlmError::BadKey,
            K::PaymentRequired => LlmError::NoCredit,
            K::RateLimit => LlmError::RateLimited,
            _ if no_model(a.status().as_u16(), &a.to_string()) => LlmError::NoModel,
            _ => LlmError::Http(a.status().as_u16(), a.to_string()),
        },
        C::Timeout(_) => LlmError::Timeout,
        _ => LlmError::Network(e.to_string()),
    }
}
fn lost(e: ureq::Error) -> LlmError {
    let timed = matches!(&e, ureq::Error::Timeout(_)) || matches!(&e, ureq::Error::Io(x) if x.kind() == std::io::ErrorKind::TimedOut);
    if timed { LlmError::Timeout } else { LlmError::Network(e.to_string()) }
}
fn read(r: Result<ureq::http::Response<ureq::Body>, ureq::Error>) -> Result<Value, LlmError> {
    let mut r = r.map_err(lost)?;
    let code = r.status().as_u16();
    let text = r.body_mut().read_to_string().map_err(lost)?;
    if (200..=299).contains(&code) { return serde_json::from_str(&text).map_err(|e| LlmError::BadOutput(e.to_string())); }
    let v: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
    let error = if v.is_array() { &v[0]["error"] } else { &v["error"] };
    let msg = error["message"].as_str().or(v["message"].as_str()).or(error.as_str()).map(str::to_string).unwrap_or(text);
    Err(match code {
        402 => LlmError::NoCredit,
        429 if ["code", "type"].iter().any(|k| error[*k] == "insufficient_quota") => LlmError::NoCredit,
        429 => LlmError::RateLimited,
        401 => LlmError::BadKey,
        400 if msg.to_lowercase().contains("api key not valid") => LlmError::BadKey,
        _ if no_model(code, &msg) => LlmError::NoModel,
        _ => LlmError::Http(code, msg.chars().take(300).collect()),
    })
}
fn no_model(code: u16, why: &str) -> bool {
    let w = why.to_lowercase();
    [400, 404, 422].contains(&code) && w.contains("model") && ["not exist", "not found", "not_found", "invalid model", "not a valid model", "no endpoints found"].iter().any(|k| w.contains(k))
}
fn talks(p: &Provider, m: &Value) -> Option<Model> {
    let id = m["id"].as_str()?.trim_start_matches("models/").to_string();
    let named = catalogue().of(&p.id).is_some_and(|s| s.leave_out.iter().any(|x| id.contains(x.as_str())));
    let text = m["output_modalities"].as_array().or(m["architecture"]["output_modalities"].as_array()).is_none_or(|a| a.len() == 1 && a[0] == "text");
    if named || !text || m["capabilities"]["completion_chat"] == false { return None; }
    let price = |k: &str| m["pricing"][k].as_str().and_then(|x| x.parse::<f64>().ok()).filter(|x| *x >= 0.0).map(|x| x * 1e6);
    Some(Model { id, name: m["name"].as_str().unwrap_or_default().into(), price_in: price("prompt"), price_out: price("completion"), price_cached: price("input_cache_read") })
}
