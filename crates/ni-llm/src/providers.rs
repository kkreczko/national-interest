//! Adaptery: Claude przez oficjalne SDK, reszta przez Chat Completions.
use crate::{config::*, hub::*};
use serde_json::{Value, json};
use std::{collections::BTreeMap, sync::Mutex, time::Duration};

pub struct Raw { pub text: String, pub tokens_in: u64, pub tokens_out: u64 }

pub struct Http {
    rt: tokio::runtime::Runtime,
    agent: ureq::Agent,
    /// Jaki format JSON przyjmuje dostawca: 2 = schemat, 1 = dowolny JSON, 0 = tylko polecenie w tekście.
    json_level: Mutex<BTreeMap<String, u8>>,
}

/// Modele Claude, które przyjmują serwerowe przejście na inny model po odmowie.
const FALLBACK_MODELS: [&str; 7] = ["claude-fable-5-2", "claude-fable-5-1", "claude-opus-5-6", "claude-opus-5-5", "claude-opus-5", "claude-sonnet-5-6", "claude-sonnet-5-5"];

impl Http {
    pub fn new(timeout: Duration) -> Self {
        let cfg = ureq::Agent::config_builder().timeout_global(Some(timeout)).http_status_as_error(false).user_agent("national-interest").build();
        Http { rt: tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().expect("wątki sieciowe"), agent: cfg.into(), json_level: Mutex::default() }
    }

    pub fn models(&self, p: &Provider, key: Option<&str>) -> Result<Vec<String>, LlmError> {
        match p.kind {
            Kind::Claude => {
                let client = claude(p, key)?;
                let page = self.rt.block_on(async { client.models().list(anthropic::types::models::ModelListParams::new()).await }).map_err(claude_error)?;
                Ok(page.data.iter().map(|m| m.id.clone()).collect())
            }
            Kind::OpenAi => {
                let mut r = self.agent.get(format!("{}/models", p.base_url.trim_end_matches('/')));
                if let Some(k) = key { r = r.header("Authorization", format!("Bearer {k}")); }
                let v = read(r.call())?;
                Ok(v["data"].as_array().into_iter().flatten().filter_map(|m| m["id"].as_str()).map(|s| s.trim_start_matches("models/").to_string()).collect())
            }
        }
    }

    pub fn ask(&self, p: &Provider, key: Option<&str>, q: &Request) -> Result<Raw, LlmError> {
        match p.kind { Kind::Claude => self.ask_claude(p, key, q), Kind::OpenAi => self.ask_openai(p, key, q) }
    }

    fn ask_claude(&self, p: &Provider, key: Option<&str>, q: &Request) -> Result<Raw, LlmError> {
        use anthropic::types::beta::messages::*;
        let client = claude(p, key)?;
        let msgs: Vec<BetaMessageParam> = q.turns.iter().map(|t| if t.user { BetaMessageParam::user(t.text.clone()) } else { BetaMessageParam::assistant(t.text.clone()) }).collect();
        let mut out = BetaOutputConfig::new();
        // Najstarsze modele nie znają poziomu wysiłku.
        if !["haiku-4", "sonnet-4-5"].iter().any(|m| p.model.contains(m)) { out = out.effort(if q.hard { BetaEffortLevel::Medium } else { BetaEffortLevel::Low }); }
        if let Some(s) = &q.schema { out = out.format(BetaJsonOutputFormat::new(s.clone())); }
        // Zapas na rozumowanie, które wlicza się w limit wyjścia.
        let mut params = MessageCreateParams::new(p.model.clone(), msgs, q.max_tokens as i64 + 6000).system(q.system.clone()).output_config(out);
        if FALLBACK_MODELS.contains(&p.model.as_str()) { params = params.add_beta("server-side-fallback-2026-07-01").fallbacks(BetaFallbacksParam::Default); }
        let m = self.rt.block_on(async { client.beta().messages().create(params).await }).map_err(claude_error)?;
        match &m.stop_reason {
            Some(BetaStopReason::Refusal) => return Err(LlmError::Refused),
            Some(BetaStopReason::MaxTokens) => return Err(LlmError::BadOutput("odpowiedź ucięta".into())),
            Some(BetaStopReason::EndTurn) | Some(BetaStopReason::StopSequence) | None => {}
            // M.in. `schema_enforcement_failed`: odpowiedzi nie wolno użyć.
            Some(o) => return Err(LlmError::BadOutput(format!("{o:?}"))),
        }
        Ok(Raw { text: m.text().to_string(), tokens_in: m.usage.input_tokens.max(0) as u64, tokens_out: m.usage.output_tokens.max(0) as u64 })
    }

    fn ask_openai(&self, p: &Provider, key: Option<&str>, q: &Request) -> Result<Raw, LlmError> {
        let mut level = if q.schema.is_some() { *self.json_level.lock().unwrap().get(&p.id).unwrap_or(&2) } else { 0 };
        loop {
            let mut system = q.system.clone();
            if let (Some(s), true) = (&q.schema, level < 2) { system += &format!("\n\nOdpowiedz wyłącznie obiektem JSON zgodnym z tym schematem, bez komentarzy:\n{s}"); }
            let mut msgs = vec![json!({"role": "system", "content": system})];
            msgs.extend(q.turns.iter().map(|t| json!({"role": if t.user { "user" } else { "assistant" }, "content": t.text})));
            let mut body = json!({"model": p.model, "messages": msgs, "stream": false});
            // Zapas na modele rozumujące, które liczą myślenie do limitu.
            let limit = if p.id == LOCAL_ID { q.max_tokens } else { q.max_tokens + 6000 };
            body[if p.base_url.contains("api.openai.com") { "max_completion_tokens" } else { "max_tokens" }] = json!(limit);
            match (level, &q.schema) {
                (2, Some(s)) => body["response_format"] = json!({"type": "json_schema", "json_schema": {"name": "answer", "strict": true, "schema": s}}),
                (1, Some(_)) => body["response_format"] = json!({"type": "json_object"}),
                _ => {}
            }
            let mut r = self.agent.post(format!("{}/chat/completions", p.base_url.trim_end_matches('/')));
            if let Some(k) = key { r = r.header("Authorization", format!("Bearer {k}")); }
            match read(r.send_json(&body)) {
                // Dostawca nie zna tego formatu: schodzimy poziom niżej i zapamiętujemy.
                Err(LlmError::Http(400 | 404 | 422, _)) if level > 0 => {
                    level -= 1;
                    self.json_level.lock().unwrap().insert(p.id.clone(), level);
                }
                Err(e) => return Err(e),
                Ok(v) => {
                    let c = &v["choices"][0];
                    if c["finish_reason"] == "content_filter" || c["message"]["refusal"].as_str().is_some_and(|s| !s.is_empty()) { return Err(LlmError::Refused); }
                    if c["finish_reason"] == "length" { return Err(LlmError::BadOutput("odpowiedź ucięta".into())); }
                    let text = c["message"]["content"].as_str().unwrap_or_default().to_string();
                    let n = |k: &str| v["usage"][k].as_u64().unwrap_or(0);
                    return Ok(Raw { text, tokens_in: n("prompt_tokens"), tokens_out: n("completion_tokens") });
                }
            }
        }
    }
}

fn claude(p: &Provider, key: Option<&str>) -> Result<anthropic::Client, LlmError> {
    let key = key.ok_or(LlmError::NoKey)?;
    let mut b = anthropic::ClientBuilder::new().api_key(key.to_string()).timeout(Duration::from_secs(180));
    if !p.base_url.is_empty() { b = b.base_url(p.base_url.clone()); }
    b.build().map_err(|e| LlmError::Network(e.to_string()))
}
fn claude_error(e: anthropic::CallError) -> LlmError {
    use anthropic::{ApiErrorKind as K, CallError as C};
    match &e {
        C::Api(a) => match a.kind() {
            K::Authentication | K::PermissionDenied => LlmError::BadKey,
            K::PaymentRequired => LlmError::NoCredit,
            K::RateLimit => LlmError::RateLimited,
            _ => LlmError::Http(a.status().as_u16(), a.to_string()),
        },
        C::Timeout(_) => LlmError::Timeout,
        _ => LlmError::Network(e.to_string()),
    }
}
fn read(r: Result<ureq::http::Response<ureq::Body>, ureq::Error>) -> Result<Value, LlmError> {
    let mut r = r.map_err(|e| match e { ureq::Error::Timeout(_) => LlmError::Timeout, e => LlmError::Network(e.to_string()) })?;
    let code = r.status().as_u16();
    let text = r.body_mut().read_to_string().map_err(|e| LlmError::Network(e.to_string()))?;
    match code {
        200..=299 => serde_json::from_str(&text).map_err(|e| LlmError::BadOutput(e.to_string())),
        401 | 403 => Err(LlmError::BadKey),
        402 => Err(LlmError::NoCredit),
        429 => Err(LlmError::RateLimited),
        _ => {
            let v: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
            let msg = v["error"]["message"].as_str().map(str::to_string).unwrap_or(text);
            Err(LlmError::Http(code, msg.chars().take(300).collect()))
        }
    }
}
