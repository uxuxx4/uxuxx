mod config;
mod listen;
mod llm;
mod probe;
mod prompts;
mod shell;
mod tools;

use config::{fmt_time, mask, Config, Session};
use llm::Agent;
use serde_json::{json, Value};
use std::io::{self, Write};
use std::path::Path;

#[derive(Default)]
struct Opts {
    task: Option<String>,
    listen: Option<String>,
    model: Option<String>,
    url: Option<String>,
    profile: Option<String>,
    resume: Option<String>,
    yes: bool,
    cont: bool,
    sessions: bool,
    help: bool,
    version: bool,
}

#[tokio::main]
async fn main() {
    if let Err(e) = run().await {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}

async fn run() -> Result<(), String> {
    let o = parse_args()?;
    if o.help {
        print_help();
        return Ok(());
    }
    if o.version {
        println!("uxuxx {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    let mut cfg = Config::load();
    if let Some(u) = &o.url {
        cfg.url = u.trim().trim_end_matches('/').to_string();
    }
    if let Some(m) = &o.model {
        cfg.model = m.clone();
    }
    if let Some(p) = &o.profile {
        if !config::validate_profile(p) {
            return Err(format!("unknown profile {p}"));
        }
        cfg.profile = p.clone();
    }
    if o.yes {
        cfg.confirm = false;
    }
    if o.sessions {
        print_sessions();
        return Ok(());
    }
    if let Some(a) = o.listen {
        return listen::serve(&a, cfg).await;
    }
    let cwd = std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."));
    let mut s = if let Some(id) = o.resume {
        Session::load(&id).ok_or_else(|| format!("session {id} not found"))?
    } else if o.cont {
        Session::latest().ok_or("no saved sessions")?
    } else {
        Session::new(&cfg.model, &cfg.profile, &cwd)
    };
    if o.model.is_none() && !s.model.is_empty() {
        cfg.model = s.model.clone();
    }
    if o.profile.is_none() && !s.profile.is_empty() {
        cfg.profile = s.profile.clone();
    }
    let mut a = Agent::new(cfg.clone());
    a.usage = s.usage.clone();
    if let Some(task) = o.task {
        a.ask = false;
        let r = a.run(&mut s, &task, true).await;
        s.usage = a.usage.clone();
        let _ = s.save();
        println!();
        if let Err(e) = r {
            return Err(e);
        }
        return Ok(());
    }
    repl(&mut cfg, &mut s, &mut a).await
}

fn parse_args() -> Result<Opts, String> {
    let mut o = Opts::default();
    let mut it = std::env::args().skip(1);
    while let Some(a) = it.next() {
        match a.as_str() {
            "-h" | "--help" => o.help = true,
            "-V" | "--version" => o.version = true,
            "-c" | "--continue" => o.cont = true,
            "-y" | "--yes" => o.yes = true,
            "--sessions" => o.sessions = true,
            "-e" | "--exec" => o.task = Some(it.next().ok_or("missing task after -e")?),
            "-m" | "--model" => o.model = Some(it.next().ok_or("missing model after -m")?),
            "--url" => o.url = Some(it.next().ok_or("missing url after --url")?),
            "--profile" => o.profile = Some(it.next().ok_or("missing profile after --profile")?),
            "--resume" => o.resume = Some(it.next().ok_or("missing id after --resume")?),
            "--listen" => o.listen = Some(it.next().ok_or("missing address after --listen")?),
            s if s.starts_with('-') => return Err(format!("unknown option {s}")),
            s => {
                o.task = Some(match o.task.take() {
                    Some(t) => format!("{t} {s}"),
                    None => s.to_string(),
                })
            }
        }
    }
    Ok(o)
}

fn print_help() {
    println!(
        r#"uxuxx - tiny terminal coding agent

usage:
  uxuxx                     start repl
  uxuxx -e "task"           run one task
  uxuxx -c                  continue the last session
  uxuxx --resume <id>       resume a session
  uxuxx --sessions          list saved sessions
  uxuxx --listen <addr>     json api over unix socket or host:port

options:
  -m, --model <name>        model name
  --url <base_url>          openai-compatible api base
  --profile <name>          auto claude gpt deepseek qwen gemini xml-local
  -y, --yes                 skip confirmations
  -h, --help
  -V, --version

config: ~/.config/uxuxx/config.json
env: UXUXX_API_URL UXUXX_API_KEY UXUXX_MODEL UXUXX_PROFILE UXUXX_GITHUB
"#
    );
}

async fn repl(cfg: &mut Config, s: &mut Session, a: &mut Agent) -> Result<(), String> {
    println!("uxuxx | session {} | {} | /help", s.id, cfg.model);
    loop {
        print!("uxuxx> ");
        io::stdout().flush().ok();
        let mut line = String::new();
        if io::stdin().read_line(&mut line).map_err(|e| e.to_string())? == 0 {
            println!();
            break;
        }
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if line == "?" || line == "/h" {
            print_cmds();
            continue;
        }
        if line.starts_with('/') {
            if !command(line, cfg, s, a).await? {
                break;
            }
            a.set_cfg(cfg.clone());
            continue;
        }
        a.set_cfg(cfg.clone());
        a.usage = s.usage.clone();
        let r = a.run(s, line, true).await;
        s.usage = a.usage.clone();
        let _ = s.save();
        println!();
        if let Err(e) = r {
            eprintln!("error: {e}");
        }
    }
    if !s.msgs.is_empty() {
        let _ = s.save();
    }
    Ok(())
}

async fn command(line: &str, cfg: &mut Config, s: &mut Session, a: &mut Agent) -> Result<bool, String> {
    let (cmd, rest) = match line.find(char::is_whitespace) {
        Some(i) => (&line[..i], line[i..].trim()),
        None => (line, ""),
    };
    match cmd {
        "/exit" | "/quit" | "/q" => return Ok(false),
        "/help" | "/h" => print_cmds(),
        "/new" => {
            if !s.msgs.is_empty() {
                let _ = s.save();
            }
            let cwd = std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."));
            *s = Session::new(&cfg.model, &cfg.profile, &cwd);
            a.usage = Default::default();
            println!("new session {}", s.id);
        }
        "/sessions" => print_sessions(),
        "/resume" => {
            if rest.is_empty() {
                print_sessions();
            } else {
                let list = Session::list();
                let found = if let Ok(n) = rest.parse::<usize>() {
                    n.checked_sub(1).and_then(|i| list.get(i)).cloned()
                } else {
                    Session::load(rest)
                };
                match found {
                    Some(ns) => {
                        if !s.msgs.is_empty() {
                            let _ = s.save();
                        }
                        if !ns.model.is_empty() {
                            cfg.model = ns.model.clone();
                        }
                        if !ns.profile.is_empty() {
                            cfg.profile = ns.profile.clone();
                        }
                        a.usage = ns.usage.clone();
                        *s = ns;
                        a.set_cfg(cfg.clone());
                        println!("resumed {} ({} messages)", s.id, s.msgs.len());
                    }
                    None => println!("session not found"),
                }
            }
        }
        "/save" => {
            s.save()?;
            println!("saved {}", s.id);
        }
        "/model" => {
            if rest.is_empty() {
                println!("{}", cfg.model);
            } else {
                if let Some(model) = rest.strip_prefix("openrouter:") {
                    cfg.url = "https://openrouter.ai/api/v1".into();
                    cfg.model = model.to_string();
                    println!("provider openrouter");
                } else {
                    cfg.model = rest.to_string();
                }
                s.model = cfg.model.clone();
                save_cfg(cfg);
                println!("model {}", cfg.model);
            }
        }
        "/provider" => {
            if rest.is_empty() {
                println!("url: {}", cfg.url);
                println!("providers: openai deepseek openrouter groq ollama lmstudio");
            } else {
                let (name, url) = match rest {
                    "openai" => ("openai", "https://api.openai.com/v1"),
                    "deepseek" => ("deepseek", "https://api.deepseek.com/v1"),
                    "openrouter" => ("openrouter", "https://openrouter.ai/api/v1"),
                    "groq" => ("groq", "https://api.groq.com/openai/v1"),
                    "ollama" => ("ollama", "http://127.0.0.1:11434/v1"),
                    "lmstudio" => ("lmstudio", "http://127.0.0.1:1234/v1"),
                    _ => ("custom", rest),
                };
                cfg.url = url.into();
                save_cfg(cfg);
                println!("provider {} ({})", name, cfg.url);
            }
        }
        "/models" => match if rest == "free" { Ok(llm::free_models()) } else { llm::list_models(cfg).await } {
            Ok(v) => {
                if v.is_empty() {
                    println!("no models");
                }
                for m in v {
                    println!("{m}");
                }
            }
            Err(e) => eprintln!("error: {e}"),
        },
        "/url" => {
            if rest.is_empty() {
                println!("{}", cfg.url);
            } else {
                cfg.url = rest.trim_end_matches('/').to_string();
                save_cfg(cfg);
                println!("url {}", cfg.url);
            }
        }
        "/cd" => {
            if rest.is_empty() {
                println!("{}", a.shell.cwd().display());
            } else {
                let cmd = format!("cd -- {}", shell_quote(rest));
                match a.shell.run(&cmd, 15).await {
                    Ok(_) => println!("{}", a.shell.cwd().display()),
                    Err(e) => println!("error: {e}"),
                }
            }
        }
        "/confirm" => {
            match rest {
                "on" | "yes" => cfg.confirm = true,
                "off" | "no" | "never" => cfg.confirm = false,
                _ => {
                    println!("confirm: {} (use /confirm on|off)", if cfg.confirm { "on" } else { "off" });
                    return Ok(true);
                }
            }
            save_cfg(cfg);
            a.ask = cfg.confirm;
            println!("confirm {}", if cfg.confirm { "on" } else { "off" });
        }
        "/key" => {
            if rest.is_empty() {
                println!("{}", mask(&cfg.key));
            } else {
                cfg.key = rest.to_string();
                save_cfg(cfg);
                println!("key {}", mask(&cfg.key));
            }
        }
        "/profile" => {
            if rest.is_empty() {
                println!("{} (resolved: {})", cfg.profile, cfg.profile_for(&cfg.model));
            } else if !config::validate_profile(rest) {
                println!("profiles: {}", config::PROFILES.join(" "));
            } else {
                cfg.profile = rest.to_string();
                s.profile = rest.to_string();
                save_cfg(cfg);
                println!("profile {} ({})", cfg.profile, cfg.profile_for(&cfg.model));
            }
        }
        "/prompt" => {
            if rest.is_empty() {
                if cfg.system.is_empty() {
                    println!("built-in profile {}", cfg.profile_for(&cfg.model));
                } else {
                    println!("{}", cfg.system);
                }
            } else if rest == "reset" {
                cfg.system.clear();
                save_cfg(cfg);
                println!("prompt reset");
            } else {
                cfg.system = rest.to_string();
                save_cfg(cfg);
                println!("prompt {}", cfg.system);
            }
        }
        "/fetch-prompts" => {
            if rest.is_empty() {
                println!("sources:");
                for u in prompts::SOURCES {
                    println!("{u}");
                }
                println!("usage: /fetch-prompts <raw url>");
            } else {
                match prompts::fetch(rest).await {
                    Ok(p) => println!("saved {}", p.display()),
                    Err(e) => eprintln!("error: {e}"),
                }
            }
        }
        "/sys" => println!("{}", prompts::build(cfg, a.arturo.is_some())),
        "/history" => {
            let n = rest.parse::<usize>().unwrap_or(10).clamp(1, 100);
            let start = s.msgs.len().saturating_sub(n);
            for m in &s.msgs[start..] {
                print_msg(m);
            }
        }
        "/clear" => {
            s.msgs.clear();
            let _ = s.save();
            println!("history cleared");
        }
        "/compact" => {
            if s.msgs.is_empty() {
                println!("nothing to compact");
            } else {
                match llm::compact(cfg, &s.msgs).await {
                    Ok(sum) => {
                        let n = s.msgs.len();
                        s.msgs = vec![
                            json!({"role": "user", "content": format!("summary of earlier work:\n{sum}")}),
                            json!({"role": "assistant", "content": "ok"}),
                        ];
                        let _ = s.save();
                        println!("compacted {n} messages");
                    }
                    Err(e) => eprintln!("error: {e}"),
                }
            }
        }
        "/export" => {
            let p = if rest.is_empty() {
                std::path::PathBuf::from(format!("uxuxx-{}.md", s.id))
            } else {
                std::path::PathBuf::from(rest)
            };
            let md = export(s);
            match std::fs::write(&p, md) {
                Ok(_) => println!("exported {}", p.display()),
                Err(e) => eprintln!("error: {e}"),
            }
        }
        "/undo" => match a.undo.pop() {
            Some(u) => {
                let r = if let Some(old) = u.old {
                    std::fs::write(&u.path, old)
                } else {
                    std::fs::remove_file(&u.path)
                };
                match r {
                    Ok(_) => println!("restored {}", u.path.display()),
                    Err(e) => eprintln!("error: {e}"),
                }
            }
            None => println!("nothing to undo"),
        },
        "/git" => {
            let c = if rest.is_empty() || rest == "status" {
                "git status --short --branch".to_string()
            } else if rest == "diff" {
                "git diff --stat".to_string()
            } else if rest == "log" {
                "git log --oneline -10".to_string()
            } else if let Some(msg) = rest.strip_prefix("commit ") {
                let msg = msg.trim();
                if msg.is_empty() {
                    println!("usage: /git commit <message>");
                    return Ok(true);
                }
                format!("git add -A && git commit -m '{}'", msg.replace('\'', "'\\''"))
            } else {
                println!("usage: /git [status|diff|log|commit <msg>]");
                return Ok(true);
            };
            match a.shell.run(&c, 60).await {
                Ok(out) => println!("{out}"),
                Err(e) => eprintln!("error: {e}"),
            }
        }
        "/github" => {
            if rest.is_empty() {
                if cfg.github.is_empty() {
                    println!("github not connected. use /github <token>");
                } else {
                    println!("github connected {}", mask(&cfg.github));
                }
            } else if rest == "off" {
                cfg.github.clear();
                save_cfg(cfg);
                println!("github disconnected");
            } else {
                cfg.github = rest.to_string();
                save_cfg(cfg);
                println!("github connected {}", mask(&cfg.github));
            }
        }
        "/init" => {
            let p = Path::new("AGENTS.md");
            if p.exists() && rest != "force" {
                println!("AGENTS.md exists. use /init force to overwrite");
                return Ok(true);
            }
            let mut files = Vec::new();
            if let Ok(rd) = std::fs::read_dir(".") {
                for e in rd.flatten().take(120) {
                    let n = e.file_name().to_string_lossy().to_string();
                    let d = e.path().is_dir();
                    files.push(format!("{n}{}", if d { "/" } else { "" }));
                }
            }
            files.sort();
            let sys = "you write AGENTS.md for a coding agent. output only the file content, no fences. be concise: project purpose, stack, layout, build/test/lint/run commands, conventions, gotchas. under 120 lines.";
            let user = format!(
                "directory: {}\nfiles:\n{}\n\n{}",
                std::env::current_dir().map(|p| p.display().to_string()).unwrap_or_default(),
                files.join("\n"),
                probe::passport()
            );
            let msgs = vec![
                json!({"role": "system", "content": sys}),
                json!({"role": "user", "content": user}),
            ];
            match llm::complete(cfg, msgs, false).await {
                Ok(text) => {
                    let text = unfence(&text);
                    match std::fs::write(p, text) {
                        Ok(_) => println!("wrote AGENTS.md"),
                        Err(e) => eprintln!("error: {e}"),
                    }
                }
                Err(e) => eprintln!("error: {e}"),
            }
        }
        "/doctor" => {
            println!("config: {}", config::config_path().display());
            println!("config exists: {}", config::config_path().exists());
            println!("api: {}", cfg.url);
            println!("key: {}", mask(&cfg.key));
            println!("model: {} ({})", cfg.model, cfg.profile_for(&cfg.model));
            println!("arturo: {}", a.arturo.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| "not found".into()));
            println!("lib.art: {}", if config::lib_art().exists() { "yes" } else { "no" });
            println!("shell: {}", a.shell.describe());
            println!("prompts: {}", count_files(&config::prompts_dir()));
            println!("sessions: {}", Session::list().len());
            println!("git: {}", git_version());
            match llm::list_models(cfg).await {
                Ok(v) => println!("api check: ok, {} models", v.len()),
                Err(e) => println!("api check: {e}"),
            }
        }
        "/status" => {
            println!("session: {} ({} messages)", s.id, s.msgs.len());
            println!("model: {} ({})", cfg.model, cfg.profile_for(&cfg.model));
            println!("url: {}", cfg.url);
            println!("key: {}", mask(&cfg.key));
            println!("cwd: {}", a.shell.cwd().display());
            println!("arturo: {}", if a.arturo.is_some() { "yes" } else { "no" });
            println!("tokens: {} prompt {} completion", a.usage.prompt, a.usage.completion);
        }
        "/cost" => {
            println!("prompt: {}", a.usage.prompt);
            println!("completion: {}", a.usage.completion);
            println!("total: {}", a.usage.prompt + a.usage.completion);
        }
        _ => println!("unknown command {cmd}. /help"),
    }
    Ok(true)
}

fn save_cfg(cfg: &Config) {
    if let Err(e) = cfg.save() {
        eprintln!("error: {e}");
    }
}

fn shell_quote(s: &str) -> String {
    if cfg!(windows) {
        format!("\"{}\"", s.replace('"', "\\\""))
    } else {
        format!("'{}'", s.replace('\'', "'\\''"))
    }
}

fn print_cmds() {
    println!(
        r#"commands:
  /new                 start a new session
  /sessions            list saved sessions
  /resume <id|n>       resume a session
  /save                save now
  /model [name]        show or set model
  /models              list api models and built-in free routes
  /models free         list only built-in free routes
  /provider [name/url] select api provider
  /url [base]          show or set api base url
  /key [key]           show or set api key
  /cd [dir]            change the persistent working directory
  /confirm on|off      toggle tool confirmations
  /profile [name]      auto claude gpt deepseek qwen gemini xml-local
  /prompt [path|reset] custom system prompt
  /fetch-prompts <url> download a prompt into the prompts dir
  /sys                 print the system prompt
  /history [n]         show recent messages
  /clear               clear session history
  /compact             summarize history with the model
  /export [path]       export session to markdown
  /undo                undo the last write or edit
  /git [status|diff|log|commit <msg>]
  /github [token|off]  connect github
  /init [force]        generate AGENTS.md
  /doctor              check setup and api
  /status              show current state
  /cost                show token usage
   /exit /quit /q"#
    );
}

fn print_sessions() {
    let list = Session::list();
    if list.is_empty() {
        println!("no sessions");
        return;
    }
    for (i, s) in list.iter().enumerate() {
        let cwd = if s.cwd.chars().count() > 50 {
            let mut x: String = s.cwd.chars().take(50).collect();
            x.push_str("...");
            x
        } else {
            s.cwd.clone()
        };
        println!(
            "{}) {}  {}  {} msgs  {}  {}",
            i + 1,
            s.id,
            fmt_time(s.updated),
            s.msgs.len(),
            s.model,
            cwd
        );
    }
}

fn print_msg(m: &Value) {
    let role = m["role"].as_str().unwrap_or("?");
    let c = m["content"].as_str().unwrap_or("");
    let mut line = format!("[{role}] {}", cut(&c.replace('\n', " "), 400));
    if let Some(arr) = m["tool_calls"].as_array() {
        let names: Vec<&str> = arr.iter().filter_map(|t| t["function"]["name"].as_str()).collect();
        if !names.is_empty() {
            line.push_str(&format!(" calls: {}", names.join(",")));
        }
    }
    println!("{line}");
}

fn export(s: &Session) -> String {
    let mut o = format!("# uxuxx session {}\n\nmodel: {}\ncreated: {}\n\n", s.id, s.model, fmt_time(s.created));
    for m in &s.msgs {
        let role = m["role"].as_str().unwrap_or("?");
        let c = m["content"].as_str().unwrap_or("");
        match role {
            "user" => o.push_str(&format!("## user\n\n{c}\n\n")),
            "assistant" => {
                if !c.is_empty() {
                    o.push_str(&format!("## assistant\n\n{c}\n\n"));
                }
                if let Some(arr) = m["tool_calls"].as_array() {
                    let names: Vec<&str> = arr.iter().filter_map(|t| t["function"]["name"].as_str()).collect();
                    if !names.is_empty() {
                        o.push_str(&format!("tools: {}\n\n", names.join(", ")));
                    }
                }
            }
            "tool" => o.push_str(&format!("### tool result\n\n```\n{}\n```\n\n", cut(c, 4000))),
            _ => {}
        }
    }
    o
}

fn count_files(p: &Path) -> usize {
    std::fs::read_dir(p).map(|rd| rd.flatten().count()).unwrap_or(0)
}

fn git_version() -> String {
    std::process::Command::new("git")
        .arg("--version")
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|| "not found".into())
}

fn unfence(s: &str) -> String {
    let t = s.trim();
    if !t.starts_with("```") {
        return t.to_string();
    }
    let mut lines = t.lines();
    lines.next();
    let body = lines.collect::<Vec<_>>().join("\n");
    match body.rfind("```") {
        Some(i) => body[..i].trim().to_string(),
        None => body.trim().to_string(),
    }
}

fn cut(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        let mut r: String = s.chars().take(n).collect();
        r.push_str("...");
        r
    }
}
