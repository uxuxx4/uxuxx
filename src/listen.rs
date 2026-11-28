use crate::config::{Config, Session};
use crate::llm::Agent;
use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;

pub async fn serve(addr: &str, cfg: Config) -> Result<(), String> {
    #[cfg(unix)]
    if addr.starts_with('/') || addr.starts_with("./") || addr.starts_with("~/") || addr.ends_with(".sock") {
        return serve_unix(addr, cfg).await;
    }
    let a = if addr.contains(':') {
        addr.to_string()
    } else {
        format!("127.0.0.1:{addr}")
    };
    if !(a.starts_with("127.") || a.starts_with("localhost") || a.starts_with("[::1]")) {
        eprintln!("warning: listening on {a} without auth");
    }
    let l = TcpListener::bind(&a).await.map_err(|e| format!("bind {a}: {e}"))?;
    println!("listening on tcp {a}");
    loop {
        let (s, _) = l.accept().await.map_err(|e| format!("accept: {e}"))?;
        let c = cfg.clone();
        tokio::spawn(async move {
            if let Err(e) = handle(s, c).await {
                eprintln!("client: {e}");
            }
        });
    }
}

#[cfg(unix)]
async fn serve_unix(path: &str, cfg: Config) -> Result<(), String> {
    use tokio::net::UnixListener;
    let p = if let Some(r) = path.strip_prefix("~/") {
        std::env::var("HOME").map(|h| std::path::PathBuf::from(h).join(r)).unwrap_or_else(|_| std::path::PathBuf::from(path))
    } else {
        std::path::PathBuf::from(path)
    };
    if p.exists() {
        let _ = std::fs::remove_file(&p);
    }
    let l = UnixListener::bind(&p).map_err(|e| format!("bind {}: {e}", p.display()))?;
    println!("listening on unix {}", p.display());
    loop {
        let (s, _) = l.accept().await.map_err(|e| format!("accept: {e}"))?;
        let c = cfg.clone();
        tokio::spawn(async move {
            if let Err(e) = handle(s, c).await {
                eprintln!("client: {e}");
            }
        });
    }
}

async fn handle<S>(stream: S, cfg: Config) -> Result<(), String>
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send + 'static,
{
    let (r, mut w) = tokio::io::split(stream);
    let mut r = BufReader::new(r);
    loop {
        let mut line = String::new();
        let n = r.read_line(&mut line).await.map_err(|e| format!("read: {e}"))?;
        if n == 0 {
            break;
        }
        if line.len() > 1_000_000 {
            let _ = w.write_all(b"{\"error\":\"request too large\"}\n").await;
            break;
        }
        let prompt = parse_prompt(&line);
        if prompt.trim().is_empty() {
            continue;
        }
        let resp = match run_prompt(&cfg, &prompt).await {
            Ok((text, steps)) => json!({"response": text, "steps": steps}),
            Err(e) => json!({"error": e}),
        };
        let mut out = serde_json::to_string(&resp).map_err(|e| e.to_string())?;
        out.push('\n');
        w.write_all(out.as_bytes()).await.map_err(|e| format!("write: {e}"))?;
        w.flush().await.map_err(|e| format!("flush: {e}"))?;
    }
    Ok(())
}

fn parse_prompt(line: &str) -> String {
    if let Ok(v) = serde_json::from_str::<Value>(line) {
        if let Some(p) = v.get("prompt").and_then(|x| x.as_str()) {
            return p.to_string();
        }
    }
    line.trim().to_string()
}

async fn run_prompt(cfg: &Config, prompt: &str) -> Result<(String, u32), String> {
    let cwd = std::env::current_dir().unwrap_or_default();
    let mut s = Session::new(&cfg.model, &cfg.profile, &cwd);
    let mut a = Agent::new(cfg.clone());
    a.ask = false;
    let r = a.run(&mut s, prompt, false).await;
    s.usage = a.usage.clone();
    let _ = s.save();
    r
}
