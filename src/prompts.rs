use crate::config::{self, Config};
use crate::probe;
use std::path::{Path, PathBuf};

pub const SOURCES: [&str; 4] = [
    "https://raw.githubusercontent.com/x1xhlol/system-prompts-and-models-of-ai-tools/main/",
    "https://raw.githubusercontent.com/RooCodeInc/Roo-Code/main/src/core/prompts/",
    "https://raw.githubusercontent.com/cline/cline/main/src/core/prompts/",
    "https://raw.githubusercontent.com/elder-plinius/L1B3RT4S/main/",
];

const CORE: &str = r#"you are uxuxx, a coding agent running in a terminal on the user's machine.
you work on the real project through tools: read, write, edit, ls, grep, exec, arturo and github.

how you work:
- inspect before changing. read files and check git state. never guess file contents.
- make small targeted edits. never rewrite a file you have not read.
- use exec for builds, tests, git and package managers. the shell keeps the working directory between calls.
- use arturo for json, csv, http and data work when it is shorter and clearer than shell.
- run the relevant check after changes and report the real result.
- if a tool fails, read the error and change approach. never repeat an identical failing call.
- if the task is ambiguous, ask one short question. otherwise act.
- finish with a short summary: what changed, what was tested, what is still broken.

style:
- lowercase, short, direct. no emoji. no filler. no long explanations.
- never print api keys, tokens or passwords.
- never run destructive commands unless the user asked for them.
- mention file paths you touched.
- do not invent apis, flags or paths. verify with tools first."#;

const CLAUDE: &str = r#"be careful and methodical. plan the smallest change that solves the task, then execute it.
prefer reading related files before editing. when a change touches several files, keep the edits consistent.
do not expose private chain of thought. give conclusions and concrete actions.
if tests exist, run the narrowest relevant test first."#;

const GPT: &str = r#"be direct and efficient. batch independent reads in one turn.
keep tool calls small and purposeful. do not narrate every step.
prefer the simplest working solution over an abstract one. no speculative refactors."#;

const DEEPSEEK: &str = r#"be economical. short tool calls, short answers.
verify assumptions with a quick read or command instead of explaining them.
if the first approach fails twice, stop and pick a different one."#;

const QWEN: &str = r#"use simple explicit language. state the next action in one line before a tool call when it helps.
follow the tool schemas exactly. do not mix tool syntax into normal text."#;

const GEMINI: &str = r#"work in small steps: inspect, change, verify.
keep track of the files you touched and re-read them after edits.
report exact command output when it matters, not a summary of it."#;

const XML: &str = r#"this model has no native tool calling. use xml tags in your reply.

available tags:
<exec>shell command</exec>
<arturo>arturo code</arturo>

rules:
- put one tag per reply, wait for the result, then continue.
- do not wrap tags in markdown fences.
- after the work is done, answer normally without tags.
- never invent other tags."#;

const ARTURO: &str = r#"arturo is installed. use the arturo tool to run real arturo code with arturo -e.
use it for json, csv, http and data work when it is shorter than shell.
real syntax examples:
  print "hello"
  print 1 + 2
  data: read.json "data.json"
  print data
  write.json "out.json" data
  do "helpers.art"
  print execute "uname -a"
no invented functions. if arturo errors, read the message and fix the code."#;

pub fn build(cfg: &Config, arturo: bool) -> String {
    let profile = cfg.profile_for(&cfg.model);
    let mut p = if !cfg.system.trim().is_empty() {
        let path = expand(&cfg.system);
        read_cap(&path, 60_000).unwrap_or_else(|| format!("could not read custom prompt: {}", cfg.system))
    } else {
        external(&profile).unwrap_or_else(|| builtin(&profile))
    };
    p.push_str("\n\n");
    p.push_str(&probe::passport());
    if arturo {
        p.push_str("\n\n");
        p.push_str(ARTURO);
        let lib = config::lib_art();
        if lib.exists() {
            p.push_str(&format!("\nuser library: {}\nit is loaded before every arturo call.", lib.display()));
        }
    }
    for f in [PathBuf::from("AGENTS.md"), PathBuf::from(".uxuxx/AGENTS.md"), config::dir().join("AGENTS.md")] {
        if let Some(t) = read_cap(&f, 8000) {
            p.push_str(&format!("\n\nproject instructions ({}):\n{}", f.display(), t.trim()));
        }
    }
    p
}

fn builtin(profile: &str) -> String {
    let extra = match profile {
        "claude" => CLAUDE,
        "deepseek" => DEEPSEEK,
        "qwen" => QWEN,
        "gemini" => GEMINI,
        "xml-local" => XML,
        _ => GPT,
    };
    format!("{CORE}\n\n{extra}")
}

pub fn external(profile: &str) -> Option<String> {
    let p = config::prompts_dir().join(format!("{profile}.txt"));
    read_cap(&p, 60_000)
}

fn read_cap(p: &Path, cap: usize) -> Option<String> {
    let s = std::fs::read_to_string(p).ok()?;
    if s.trim().is_empty() {
        return None;
    }
    if s.len() > cap {
        let mut t: String = s.chars().take(cap).collect();
        t.push_str("\n[truncated]");
        Some(t)
    } else {
        Some(s)
    }
}

fn expand(p: &str) -> PathBuf {
    if let Some(rest) = p.strip_prefix("~/") {
        if let Ok(h) = std::env::var("HOME") {
            return PathBuf::from(h).join(rest);
        }
    }
    PathBuf::from(p)
}

pub async fn fetch(url: &str) -> Result<PathBuf, String> {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err("url must start with http:// or https://".into());
    }
    let c = reqwest::Client::builder()
        .user_agent("uxuxx/0.1")
        .timeout(std::time::Duration::from_secs(40))
        .build()
        .map_err(|e| e.to_string())?;
    let r = c.get(url).send().await.map_err(|e| format!("fetch: {e}"))?;
    let st = r.status();
    if !st.is_success() {
        return Err(format!("fetch: http {}", st.as_u16()));
    }
    let html = r
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .map(|v| v.contains("html"))
        .unwrap_or(false);
    let text = r.text().await.map_err(|e| format!("read: {e}"))?;
    let text = if html || text.trim_start().starts_with("<!doctype") || text.trim_start().starts_with("<html") {
        strip_html(&text)
    } else {
        text
    };
    let mut text = clean(&text);
    if text.len() > 300_000 {
        text.truncate(300_000);
        text.push_str("\n[truncated]");
    }
    if text.trim().is_empty() {
        return Err("empty prompt".into());
    }
    let d = config::prompts_dir();
    std::fs::create_dir_all(&d).map_err(|e| format!("prompts dir: {e}"))?;
    let name = slug(url);
    let mut p = d.join(format!("{name}.txt"));
    let mut n = 2;
    while p.exists() {
        p = d.join(format!("{name}-{n}.txt"));
        n += 1;
        if n > 99 {
            break;
        }
    }
    std::fs::write(&p, text).map_err(|e| format!("write: {e}"))?;
    Ok(p)
}

fn slug(url: &str) -> String {
    let u = url.split(['?', '#']).next().unwrap_or(url);
    let last = u.trim_end_matches('/').rsplit('/').next().unwrap_or("prompt");
    let last = last.trim_end_matches(".txt");
    let mut s = String::new();
    for c in last.chars() {
        if c.is_ascii_alphanumeric() {
            s.push(c.to_ascii_lowercase());
        } else if !s.ends_with('-') {
            s.push('-');
        }
    }
    let s = s.trim_matches('-').to_string();
    if s.is_empty() {
        "prompt".into()
    } else {
        s.chars().take(60).collect()
    }
}

fn strip_html(s: &str) -> String {
    let s = drop_block(s, "script");
    let s = drop_block(&s, "style");
    let mut out = String::new();
    let mut tag = String::new();
    let mut inside = false;
    for c in s.chars() {
        if c == '<' {
            inside = true;
            tag.clear();
            continue;
        }
        if c == '>' && inside {
            inside = false;
            let name = tag
                .trim()
                .trim_start_matches('/')
                .split_whitespace()
                .next()
                .unwrap_or("")
                .trim_end_matches('/')
                .to_ascii_lowercase();
            if matches!(
                name.as_str(),
                "p" | "div" | "br" | "li" | "ul" | "ol" | "tr" | "table" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "section" | "article" | "pre" | "blockquote"
            ) {
                out.push('\n');
            } else {
                out.push(' ');
            }
            continue;
        }
        if inside {
            tag.push(c);
        } else {
            out.push(c);
        }
    }
    let out = out
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&nbsp;", " ");
    clean(&out)
}

fn drop_block(s: &str, tag: &str) -> String {
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let mut r = String::new();
    let mut rest = s;
    loop {
        let low = rest.to_ascii_lowercase();
        let Some(i) = low.find(&open) else {
            r.push_str(rest);
            break;
        };
        r.push_str(&rest[..i]);
        let Some(j) = low[i..].find(&close) else {
            break;
        };
        rest = &rest[i + j + close.len()..];
    }
    r
}

pub fn clean(s: &str) -> String {
    let s = s.replace("\r\n", "\n").replace('\r', "\n");
    let s = s.replace('\u{200b}', "").replace('\u{feff}', "");
    let mut out = String::new();
    for line in s.lines() {
        let l = line.trim_end();
        if l.trim().is_empty() {
            if !out.is_empty() && !out.ends_with("\n\n") {
                out.push('\n');
            }
        } else {
            out.push_str(l);
            out.push('\n');
        }
    }
    out.trim().to_string()
}
