use crate::config::{self, Config, Session, Usage};
use crate::prompts;
use crate::shell::{self, Shell};
use crate::tools;
use futures_util::{future::join_all, StreamExt};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::PathBuf;
use std::time::Duration;

pub struct Agent {
    pub cfg: Config,
    pub shell: Shell,
    pub arturo: Option<PathBuf>,
    pub lib: Option<PathBuf>,
    pub undo: Vec<tools::Undo>,
    pub usage: Usage,
    pub ask: bool,
    client: reqwest::Client,
}

struct Call {
    id: String,
    name: String,
    args: String,
}

struct Reply {
    content: String,
    calls: Vec<Call>,
    prompt: u64,
    completion: u64,
}

#[derive(Default)]
struct Acc {
    id: String,
    name: String,
    args: String,
}

impl Agent {
    pub fn new(cfg: Config) -> Self {
        let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        let arturo = shell::find_arturo();
        let lib = {
            let p = config::lib_art();
            if p.is_file() {
                Some(p)
            } else {
                None
            }
        };
        let ask = cfg.confirm;
        let client = reqwest::Client::builder()
            .user_agent("uxuxx/0.1")
            .connect_timeout(Duration::from_secs(20))
            .timeout(Duration::from_secs(600))
            .pool_idle_timeout(Duration::from_secs(90))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self {
            cfg,
            shell: Shell::new(cwd),
            arturo,
            lib,
            undo: Vec::new(),
            usage: Usage::default(),
            ask,
            client,
        }
    }

    pub fn set_cfg(&mut self, cfg: Config) {
        self.ask = cfg.confirm;
        self.cfg = cfg;
    }

    pub async fn run(&mut self, s: &mut Session, task: &str, out: bool) -> Result<(String, u32), String> {
        s.msgs.push(json!({"role": "user", "content": task}));
        let _ = s.save();
        let system = prompts::build(&self.cfg, self.arturo.is_some());
        let max = self.cfg.max_steps.max(1);
        let xml = self.cfg.is_xml();
        let mut last = String::new();
        for step in 1..=max {
            let msgs = request_msgs(&system, &s.msgs);
            let reply = self.call(msgs, !xml, out).await?;
            self.usage.prompt += reply.prompt;
            self.usage.completion += reply.completion;
            let content = reply.content.trim().to_string();
            if !content.is_empty() {
                last = content.clone();
            }
            if reply.calls.is_empty() {
                if xml {
                    let tags = parse_xml(&reply.content);
                    if !tags.is_empty() {
                        let nl = !reply.content.is_empty() && !reply.content.ends_with('\n');
                        s.msgs.push(json!({"role": "assistant", "content": reply.content}));
                        if out && nl {
                            println!();
                        }
                        let mut res = String::from("tool results:\n");
                        for (name, code) in tags {
                            let args = if name == "exec" {
                                json!({"cmd": code})
                            } else {
                                json!({"code": code})
                            };
                            if out {
                                println!("> {} {}", name, first_line(&code));
                            }
                            let cwd = self.shell.cwd().to_path_buf();
                            let mut ctx = tools::Ctx {
                                cfg: &self.cfg,
                                cwd: &cwd,
                                shell: &mut self.shell,
                                arturo: self.arturo.as_deref(),
                                lib: self.lib.as_deref(),
                                undo: &mut self.undo,
                                ask: self.ask,
                            };
                            let r = tools::run(&name, &args, &mut ctx).await;
                            res.push_str(&format!("<result tool=\"{name}\">\n{r}\n</result>\n"));
                        }
                        res.push_str("continue. answer without tags if done.");
                        s.msgs.push(json!({"role": "user", "content": res}));
                        let _ = s.save();
                        continue;
                    }
                }
                if !content.is_empty() {
                    s.msgs.push(json!({"role": "assistant", "content": content}));
                    let _ = s.save();
                }
                return Ok((last, step));
            }
            let calls_json: Vec<Value> = reply
                .calls
                .iter()
                .map(|c| {
                    json!({
                        "id": c.id,
                        "type": "function",
                        "function": {"name": c.name, "arguments": c.args}
                    })
                })
                .collect();
            let mut am = json!({"role": "assistant", "content": if content.is_empty() { Value::Null } else { json!(content) }});
            am["tool_calls"] = json!(calls_json);
            s.msgs.push(am);
            if out {
                if !reply.content.is_empty() && !reply.content.ends_with('\n') {
                    println!();
                }
                for c in &reply.calls {
                    let a = parse_args(&c.args);
                    println!("> {} {}", c.name, preview(&c.name, &a));
                }
            }
            let mut results: Vec<String> = vec![String::new(); reply.calls.len()];
            let all_ro = reply.calls.iter().all(|c| tools::is_ro(&c.name));
            if all_ro {
                let cfg = self.cfg.clone();
                let cwd = self.shell.cwd().to_path_buf();
                let futs = reply.calls.iter().map(|c| {
                    let name = c.name.clone();
                    let args = parse_args(&c.args);
                    let cfg = cfg.clone();
                    let cwd = cwd.clone();
                    async move { tools::run_ro(&name, &args, &cfg, &cwd).await }
                });
                let rs = join_all(futs).await;
                for (i, r) in rs.into_iter().enumerate() {
                    results[i] = r;
                }
            } else {
                for (i, c) in reply.calls.iter().enumerate() {
                    let a = parse_args(&c.args);
                    let cwd = self.shell.cwd().to_path_buf();
                    let mut ctx = tools::Ctx {
                        cfg: &self.cfg,
                        cwd: &cwd,
                        shell: &mut self.shell,
                        arturo: self.arturo.as_deref(),
                        lib: self.lib.as_deref(),
                        undo: &mut self.undo,
                        ask: self.ask,
                    };
                    results[i] = tools::run(&c.name, &a, &mut ctx).await;
                }
            }
            if out {
                for (i, c) in reply.calls.iter().enumerate() {
                    if results[i].starts_with("error:") {
                        println!("! {}: {}", c.name, first_line(&results[i]));
                    }
                }
            }
            for (i, c) in reply.calls.iter().enumerate() {
                s.msgs.push(json!({
                    "role": "tool",
                    "tool_call_id": c.id,
                    "content": results[i]
                }));
            }
            let _ = s.save();
        }
        Err(format!("stopped after {max} steps"))
    }

    async fn call(&mut self, msgs: Vec<Value>, with_tools: bool, out: bool) -> Result<Reply, String> {
        if self.cfg.key.is_empty() {
            return Err("no API key configured. Use /provider to choose a provider, then /key <key>. Free models are shown by /models free; hosted free models still require a provider key.".into());
        }
        let mut body = json!({
            "model": self.cfg.model,
            "messages": msgs,
            "stream": true
        });
        if with_tools {
            body["tools"] = tools::defs();
            body["tool_choice"] = json!("auto");
        }
        body["stream_options"] = json!({"include_usage": true});
        match self.stream(body.clone(), out).await {
            Ok(r) => Ok(r),
            Err(e1) => {
                body["stream"] = json!(false);
                if let Some(m) = body.as_object_mut() {
                    m.remove("stream_options");
                }
                match self.plain(body, out).await {
                    Ok(r) => Ok(r),
                    Err(e2) => Err(format!("provider {}\nmodel {}\n{}\nretry: {}", self.cfg.url, self.cfg.model, e1, e2)),
                }
            }
        }
    }

    async fn send(&self, body: &Value) -> Result<reqwest::Response, String> {
        let url = self.cfg.endpoint("chat/completions");
        let mut req = self
            .client
            .post(&url)
            .header("authorization", format!("Bearer {}", self.cfg.key))
            .header("content-type", "application/json")
            .json(body);
        if self.cfg.url.contains("openrouter") {
            req = req
                .header("http-referer", "https://github.com/uxuxx/uxuxx")
                .header("x-title", "uxuxx");
        }
        let r = req.send().await.map_err(|e| format!("request: {e}"))?;
        let st = r.status();
        if !st.is_success() {
            let t = r.text().await.unwrap_or_default();
            return Err(format!("api {}: {}", st.as_u16(), clip(&t, 500)));
        }
        Ok(r)
    }

    async fn stream(&self, body: Value, out: bool) -> Result<Reply, String> {
        let r = self.send(&body).await?;
        let ct = r
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");
        if !ct.contains("event-stream") {
            let v: Value = r.json().await.map_err(|e| format!("response json: {e}"))?;
            return parse_plain(v, out);
        }
        let mut st = r.bytes_stream();
        let mut raw: Vec<u8> = Vec::new();
        let mut content = String::new();
        let mut acc: BTreeMap<usize, Acc> = BTreeMap::new();
        let mut usage = (0u64, 0u64);
        let mut err: Option<String> = None;
        while let Some(chunk) = st.next().await {
            let chunk = chunk.map_err(|e| format!("stream: {e}"))?;
            raw.extend_from_slice(&chunk);
            while let Some(pos) = raw.iter().position(|b| *b == b'\n') {
                let line: Vec<u8> = raw.drain(..=pos).collect();
                let s = String::from_utf8_lossy(&line[..line.len().saturating_sub(1)]);
                sse_line(s.trim_end_matches('\r'), &mut content, &mut acc, &mut usage, &mut err, out);
            }
        }
        if !raw.is_empty() {
            let s = String::from_utf8_lossy(&raw);
            sse_line(s.trim_end_matches('\r'), &mut content, &mut acc, &mut usage, &mut err, out);
        }
        if let Some(e) = err {
            return Err(e);
        }
        let calls = finish_calls(acc);
        if content.trim().is_empty() && calls.is_empty() {
            return Err("empty response from api".into());
        }
        Ok(Reply {
            content,
            calls,
            prompt: usage.0,
            completion: usage.1,
        })
    }

    async fn plain(&self, body: Value, out: bool) -> Result<Reply, String> {
        let r = self.send(&body).await?;
        let v: Value = r.json().await.map_err(|e| format!("response json: {e}"))?;
        parse_plain(v, out)
    }
}

fn sse_line(line: &str, content: &mut String, acc: &mut BTreeMap<usize, Acc>, usage: &mut (u64, u64), err: &mut Option<String>, out: bool) {
    let Some(data) = line.strip_prefix("data:") else {
        return;
    };
    let data = data.trim();
    if data.is_empty() || data == "[DONE]" {
        return;
    }
    let Ok(v) = serde_json::from_str::<Value>(data) else {
        return;
    };
    if let Some(e) = v.get("error") {
        if !e.is_null() {
            *err = Some(format!("api: {}", clip(&e.to_string(), 300)));
            return;
        }
    }
    if let Some(u) = v.get("usage") {
        if !u.is_null() {
            usage.0 += u.get("prompt_tokens").and_then(|x| x.as_u64()).unwrap_or(0);
            usage.1 += u.get("completion_tokens").and_then(|x| x.as_u64()).unwrap_or(0);
        }
    }
    let Some(choice) = v.get("choices").and_then(|c| c.get(0)) else {
        return;
    };
    let d = &choice["delta"];
    if let Some(t) = d.get("content").and_then(|x| x.as_str()) {
        if !t.is_empty() {
            content.push_str(t);
            if out {
                print!("{t}");
                let _ = std::io::stdout().flush();
            }
        }
    }
    if let Some(arr) = d.get("tool_calls").and_then(|x| x.as_array()) {
        for tc in arr {
            let i = tc.get("index").and_then(|x| x.as_u64()).unwrap_or(0) as usize;
            let e = acc.entry(i).or_default();
            if let Some(id) = tc.get("id").and_then(|x| x.as_str()) {
                if !id.is_empty() {
                    e.id = id.to_string();
                }
            }
            if let Some(f) = tc.get("function") {
                if let Some(n) = f.get("name").and_then(|x| x.as_str()) {
                    if !n.is_empty() {
                        e.name.push_str(n);
                    }
                }
                if let Some(a) = f.get("arguments").and_then(|x| x.as_str()) {
                    e.args.push_str(a);
                }
            }
        }
    }
}

fn finish_calls(acc: BTreeMap<usize, Acc>) -> Vec<Call> {
    acc.into_iter()
        .filter(|(_, a)| !a.name.is_empty())
        .map(|(i, mut a)| {
            if a.id.is_empty() {
                a.id = format!("call_{i}");
            }
            Call {
                id: a.id,
                name: a.name,
                args: if a.args.trim().is_empty() { "{}".into() } else { a.args },
            }
        })
        .collect()
}

fn parse_plain(v: Value, out: bool) -> Result<Reply, String> {
    let Some(msg) = v.get("choices").and_then(|c| c.get(0)).map(|c| &c["message"]) else {
        return Err(format!("bad response: {}", clip(&v.to_string(), 500)));
    };
    let content = msg.get("content").and_then(|x| x.as_str()).unwrap_or("").to_string();
    if out && !content.is_empty() {
        print!("{content}");
        let _ = std::io::stdout().flush();
    }
    let mut calls = Vec::new();
    if let Some(arr) = msg.get("tool_calls").and_then(|x| x.as_array()) {
        for (i, tc) in arr.iter().enumerate() {
            let id = tc
                .get("id")
                .and_then(|x| x.as_str())
                .filter(|s| !s.is_empty())
                .map(String::from)
                .unwrap_or_else(|| format!("call_{i}"));
            let name = tc["function"]["name"].as_str().unwrap_or("").to_string();
            let args = tc["function"]["arguments"].as_str().unwrap_or("{}").to_string();
            if !name.is_empty() {
                calls.push(Call { id, name, args });
            }
        }
    }
    let prompt = v.get("usage").and_then(|u| u.get("prompt_tokens")).and_then(|x| x.as_u64()).unwrap_or(0);
    let completion = v
        .get("usage")
        .and_then(|u| u.get("completion_tokens"))
        .and_then(|x| x.as_u64())
        .unwrap_or(0);
    if content.trim().is_empty() && calls.is_empty() {
        return Err(format!("empty response: {}", clip(&v.to_string(), 400)));
    }
    Ok(Reply {
        content,
        calls,
        prompt,
        completion,
    })
}

fn parse_args(s: &str) -> Value {
    serde_json::from_str::<Value>(s).unwrap_or_else(|_| json!({}))
}

fn request_msgs(system: &str, msgs: &[Value]) -> Vec<Value> {
    let mut out = vec![json!({"role": "system", "content": system})];
    if msgs.len() <= 24 {
        out.extend_from_slice(msgs);
        return out;
    }
    let first = msgs.iter().position(|m| m["role"] == "user").unwrap_or(0);
    let mut cut = msgs.len().saturating_sub(6);
    while cut > first + 1 && msgs[cut]["role"].as_str() == Some("tool") {
        cut -= 1;
    }
    let cut = cut.max(first + 1);
    out.push(msgs[first].clone());
    let mut summary = String::from("earlier context collapsed. dropped messages:\n");
    for m in &msgs[first + 1..cut] {
        let role = m["role"].as_str().unwrap_or("?");
        if role == "tool" {
            summary.push_str(&format!("- tool result: {}\n", clip(m["content"].as_str().unwrap_or(""), 140)));
        } else if role == "assistant" {
            if let Some(c) = m["content"].as_str() {
                if !c.is_empty() {
                    summary.push_str(&format!("- assistant: {}\n", clip(c, 140)));
                }
            }
            if let Some(arr) = m["tool_calls"].as_array() {
                let names: Vec<&str> = arr.iter().filter_map(|t| t["function"]["name"].as_str()).collect();
                if !names.is_empty() {
                    summary.push_str(&format!("- called: {}\n", names.join(", ")));
                }
            }
        }
    }
    summary.push_str("[end of collapsed context]");
    out.push(json!({"role": "user", "content": summary}));
    for m in &msgs[cut..] {
        out.push(m.clone());
    }
    out
}

fn parse_xml(s: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < s.len() {
        let rest = &s[i..];
        let e = rest.find("<exec>");
        let a = rest.find("<arturo>");
        let (pos, tag, open) = match (e, a) {
            (None, None) => break,
            (Some(x), None) => (x, "exec", "<exec>"),
            (None, Some(x)) => (x, "arturo", "<arturo>"),
            (Some(x), Some(y)) if x <= y => (x, "exec", "<exec>"),
            (Some(_), Some(y)) => (y, "arturo", "<arturo>"),
        };
        let after = &rest[pos + open.len()..];
        let close = format!("</{tag}>");
        let Some(j) = after.find(&close) else {
            break;
        };
        let code = after[..j].trim();
        if !code.is_empty() {
            out.push((tag.to_string(), code.to_string()));
        }
        i += pos + open.len() + j + close.len();
    }
    out
}

fn preview(name: &str, args: &Value) -> String {
    let key = match name {
        "exec" => "cmd",
        "arturo" => "code",
        "grep" => "pattern",
        "github" => "op",
        _ => "path",
    };
    let mut s = args.get(key).and_then(|x| x.as_str()).unwrap_or("").replace('\n', "\\n").replace('\r', "");
    if name == "github" {
        if let Some(r) = args.get("repo").and_then(|x| x.as_str()) {
            s = format!("{s} {r}");
        }
    }
    if s.chars().count() > 110 {
        s = s.chars().take(110).collect::<String>() + "...";
    }
    s
}

fn first_line(s: &str) -> String {
    clip(s.lines().next().unwrap_or(""), 200)
}

fn clip(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        let mut r: String = s.chars().take(n).collect();
        r.push_str("...");
        r
    }
}

pub async fn list_models(cfg: &Config) -> Result<Vec<String>, String> {
    let mut out = free_models();
    if cfg.key.is_empty() {
        return Ok(out);
    }
    let c = reqwest::Client::builder()
        .user_agent("uxuxx/0.1")
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|e| e.to_string())?;
    let mut req = c.get(cfg.endpoint("models")).header("authorization", format!("Bearer {}", cfg.key));
    if cfg.url.contains("openrouter") {
        req = req
            .header("http-referer", "https://github.com/uxuxx/uxuxx")
            .header("x-title", "uxuxx");
    }
    let r = req.send().await.map_err(|e| format!("request: {e}"))?;
    let st = r.status();
    let text = r.text().await.unwrap_or_default();
    if !st.is_success() {
        return Err(format!("api {}: {}", st.as_u16(), clip(&text, 300)));
    }
    let v: Value = serde_json::from_str(&text).map_err(|e| format!("json: {e}"))?;
    let api: Vec<String> = v["data"]
        .as_array()
        .map(|a| a.iter().filter_map(|x| x["id"].as_str().map(String::from)).collect())
        .unwrap_or_default();
    out.extend(api);
    out.sort();
    out.dedup();
    Ok(out)
}

pub fn free_models() -> Vec<String> {
    [
        "openrouter:meta-llama/llama-3.3-70b-instruct:free",
        "openrouter:google/gemini-2.0-flash-exp:free",
        "openrouter:deepseek/deepseek-r1:free",
        "openrouter:qwen/qwen3-4b:free",
        "openrouter:mistralai/mistral-small-3.1-24b-instruct:free",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect()
}

pub async fn complete(cfg: &Config, msgs: Vec<Value>, out: bool) -> Result<String, String> {
    let mut a = Agent::new(cfg.clone());
    a.ask = false;
    let r = a.call(msgs, false, out).await?;
    Ok(r.content)
}

pub async fn compact(cfg: &Config, msgs: &[Value]) -> Result<String, String> {
    let mut t = String::new();
    for m in msgs {
        let role = m["role"].as_str().unwrap_or("?");
        let content = m["content"].as_str().unwrap_or("");
        if content.is_empty() {
            continue;
        }
        t.push_str(&format!("{role}: {}\n", clip(content, 1500)));
        if t.len() > 60_000 {
            break;
        }
    }
    let sys = "summarize this coding session for continuation. keep the task, decisions, files changed, commands run, errors and next steps. plain text, compact, no markdown headers.";
    complete(
        cfg,
        vec![
            json!({"role": "system", "content": sys}),
            json!({"role": "user", "content": t}),
        ],
        false,
    )
    .await
}
