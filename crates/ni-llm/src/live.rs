use crate::hub::LlmError;
use serde_json::{Value, json};
use std::{io::BufRead, sync::atomic::{AtomicBool, Ordering}};

pub enum Heard<'a> { Asked, Thinking, Text(&'a str) }
pub struct Live<'a> { pub heard: &'a (dyn Fn(Heard<'_>) + Sync), pub stop: &'a AtomicBool }
impl Live<'_> {
    pub fn stopped(&self) -> bool { self.stop.load(Ordering::SeqCst) }
}

pub fn whole_items(text: &str) -> Option<Value> {
    let start = text.find('{')?;
    let (mut open, mut quoted, mut escaped, mut end) = (vec![], false, false, None);
    for (i, c) in text[start..].char_indices() {
        if quoted {
            if escaped { escaped = false; } else if c == '\\' { escaped = true; } else if c == '"' { quoted = false; }
            continue;
        }
        match c {
            '"' => quoted = true,
            '{' | '[' => open.push(c),
            '}' | ']' => {
                open.pop();
                if open.is_empty() { return serde_json::from_str(&text[start..=start + i]).ok(); }
                if c == '}' && open == ['{', '['] { end = Some(start + i); }
            }
            _ => {}
        }
    }
    serde_json::from_str(&format!("{}]}}", &text[start..=end?])).ok()
}

fn piece(content: &Value, kind: &str, field: &str) -> String {
    content.as_array().map_or_else(|| if kind == "text" { content.as_str().unwrap_or_default().to_string() } else { String::new() }, |a| a.iter().filter(|x| x["type"] == kind).map(|x| x[field].as_str().map_or_else(|| piece(&x[field], "text", "text"), str::to_string)).collect())
}
pub fn words(content: &Value) -> String { piece(content, "text", "text") }

pub fn follow(mut lines: impl BufRead, live: &Live, lost: impl Fn(std::io::Error) -> LlmError) -> Result<Value, LlmError> {
    let (mut text, mut refusal, mut end, mut usage, mut line) = (String::new(), String::new(), Value::Null, Value::Null, vec![]);
    let mut done = false;
    loop {
        if live.stopped() { return Err(LlmError::Stopped); }
        line.clear();
        if lines.read_until(b'\n', &mut line).map_err(&lost)? == 0 { break; }
        let said = String::from_utf8_lossy(&line);
        let said = said.trim();
        if said.starts_with('{') && text.is_empty() {
            let mut all = said.to_string();
            lines.read_to_string(&mut all).map_err(&lost)?;
            return serde_json::from_str(&all).map_err(|e| LlmError::BadOutput(e.to_string()));
        }
        let Some(data) = said.strip_prefix("data:").map(str::trim) else { continue };
        if data == "[DONE]" { done = true; break; }
        let Ok(v) = serde_json::from_str::<Value>(data) else { continue };
        if !v["error"].is_null() { return Err(LlmError::Http(v["error"]["code"].as_u64().unwrap_or(500) as u16, v["error"]["message"].as_str().unwrap_or("the answer broke off").chars().take(300).collect())); }
        if v["usage"].is_object() { usage = v["usage"].clone(); }
        let c = &v["choices"][0];
        if !c["finish_reason"].is_null() { end = c["finish_reason"].clone(); }
        let d = &c["delta"];
        refusal += d["refusal"].as_str().unwrap_or_default();
        let new = words(&d["content"]);
        if !new.is_empty() {
            text += &new;
            (live.heard)(Heard::Text(&text));
        } else if ["reasoning_content", "reasoning"].iter().any(|k| d[*k].as_str().is_some_and(|s| !s.is_empty())) || d["content"].is_array() {
            (live.heard)(Heard::Thinking);
        }
    }
    if end.is_null() && !done { return Err(LlmError::Network("the answer broke off".into())); }
    Ok(json!({"choices": [{"finish_reason": end, "message": {"content": text, "refusal": refusal}}], "usage": usage}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    fn hear(said: &str) -> (Result<Value, LlmError>, Vec<String>) {
        let (stop, heard) = (AtomicBool::new(false), Mutex::new(vec![]));
        let r = follow(said.as_bytes(), &Live { stop: &stop, heard: &|h| heard.lock().unwrap().push(match h { Heard::Asked => "asked".into(), Heard::Thinking => "thinking".into(), Heard::Text(t) => t.to_string() }) }, |e| LlmError::Network(e.to_string()));
        (r, heard.into_inner().unwrap())
    }
    #[test]
    fn an_answer_is_heard_as_it_is_written_and_a_broken_one_is_no_answer() {
        let begun = ": keep-alive\n\ndata: {\"choices\":[{\"delta\":{\"content\":null,\"reasoning_content\":\"Hm\"}}]}\n\ndata: {\"choices\":[{\"delta\":{\"content\":\"Dzień \"}}]}\n\ndata: {\"choices\":[{\"delta\":{\"content\":\"dobry\"}}]}\n\n";
        let (r, heard) = hear(&format!("{begun}data: {{\"choices\":[{{\"delta\":{{}},\"finish_reason\":\"stop\"}}],\"usage\":{{\"prompt_tokens\":7}}}}\n\ndata: [DONE]\n"));
        let r = r.unwrap();
        assert_eq!((r["choices"][0]["message"]["content"].as_str(), r["usage"]["prompt_tokens"].as_u64()), (Some("Dzień dobry"), Some(7)));
        assert_eq!(heard, ["thinking", "Dzień ", "Dzień dobry"]);
        assert!(matches!(hear(begun).0, Err(LlmError::Network(_))));
        assert_eq!(hear("\n\n{\"choices\":\n[]}").0.unwrap(), json!({"choices": []}));
        assert_eq!(hear("data: {\"error\":{\"code\":503,\"message\":\"overloaded\"}}\n").0.unwrap_err(), LlmError::Http(503, "overloaded".into()));
    }
    #[test]
    fn only_whole_items_of_an_unfinished_answer_are_read() {
        let all = "Here: {\"parts\": [{\"text\": \"a } ]\", \"rests_on\": [{\"fact\": \"x\"}]}, {\"text\": \"b\", \"rests_on\": []}], \"attitude\": 0.1}";
        let parts = |n: usize| whole_items(&all.chars().take(n).collect::<String>()).map(|v| v["parts"].as_array().map_or(0, Vec::len));
        assert_eq!((parts(20), parts(62), parts(63), parts(75), parts(all.len())), (None, None, Some(1), Some(1), Some(2)));
        assert_eq!(whole_items(all).unwrap()["attitude"], 0.1);
    }
}
