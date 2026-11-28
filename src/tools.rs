use crate::config::Config;
use crate::shell::Shell;
use serde_json::{json, Value};
use std::io::Write;
use std::path::{Path, PathBuf};

pub struct Undo {
    pub path: PathBuf,
    pub old: Option<Vec<u8>>,
}

pub struct Ctx<'a> {
    pub cfg: &'a Config,
    pub cwd: &'a Path,
    pub shell: &'a mut Shell,
    pub arturo: Option<&'a Path>,
    pub lib: Option<&'a Path>,
    pub undo: &'a mut Vec<Undo>,
    pub ask: bool,
}

pub fn is_ro(name: &str) -> bool {
    matches!(name, "read" | "ls" | "grep")
}

pub async fn run(name: &str, args: &Value, ctx: &mut Ctx<'_>) -> String {
    match name {
        "read" | "ls" | "grep" => run_ro(name, args, ctx.cfg, ctx.cwd).await,
        "exec" => {
            let cmd = match need(args, "cmd") {
                Ok(v) => v,
                Err(e) => return e,
            };
            if !allow(ctx, &format!("exec: {}", one_line(&cmd, 160))) {
                return "denied by user".into();
            }
            let t = args.get("timeout").and_then(|v| v.as_u64()).unwrap_or(15).clamp(1, 120);
            match ctx.shell.run(&cmd, t).await {
                Ok(s) => s,
                Err(e) => format!("error: {e}"),
            }
        }
        "arturo" => {
            let code = match need(args, "code") {
                Ok(v) => v,
                Err(e) => return e,
            };
            let Some(ap) = ctx.arturo else {
                return "error: arturo not found. install arturo or put the binary next to uxuxx".into();
            };
            if !allow(ctx, &format!("arturo: {}", one_line(&code, 120))) {
                return "denied by user".into();
            }
            match crate::shell::arturo(ap, ctx.lib, ctx.cwd, &code, 30).await {
                Ok(s) => s,
                Err(e) => format!("error: {e}"),
            }
        }
        "write" => {
            let path = match need(args, "path") {
                Ok(v) => v,
                Err(e) => return e,
            };
            let content = args.get("content").and_then(|v| v.as_str()).unwrap_or("");
            if content.len() > 2_000_000 {
                return "error: content too large (max 2 mb)".into();
            }
            let p = resolve(ctx.cwd, &path);
            if !allow(ctx, &format!("write {} ({} bytes)", p.display(), content.len())) {
                return "denied by user".into();
            }
            let old = std::fs::read(&p).ok();
            if let Some(d) = p.parent() {
                if !d.as_os_str().is_empty() {
                    if let Err(e) = std::fs::create_dir_all(d) {
                        return format!("error: mkdir {}: {e}", d.display());
                    }
                }
            }
            if let Err(e) = std::fs::write(&p, content) {
                return format!("error: write {}: {e}", p.display());
            }
            ctx.undo.push(Undo { path: p.clone(), old });
            format!("wrote {} bytes to {}", content.len(), p.display())
        }
        "edit" => {
            let path = match need(args, "path") {
                Ok(v) => v,
                Err(e) => return e,
            };
            let old = match need(args, "old") {
                Ok(v) => v,
                Err(e) => return e,
            };
            let new = args.get("new").and_then(|v| v.as_str()).unwrap_or("");
            let p = resolve(ctx.cwd, &path);
            let text = match std::fs::read_to_string(&p) {
                Ok(t) => t,
                Err(e) => return format!("error: read {}: {e}", p.display()),
            };
            let n = text.matches(&old).count();
            if n == 0 {
                return format!("error: old text not found in {}\n{}", p.display(), one_line(&old, 200));
            }
            if n > 1 {
                return format!("error: old text occurs {n} times in {}, include more context", p.display());
            }
            if !allow(ctx, &format!("edit {}", p.display())) {
                return "denied by user".into();
            }
            let out = text.replacen(&old, new, 1);
            if let Err(e) = std::fs::write(&p, &out) {
                return format!("error: write {}: {e}", p.display());
            }
            let old_len = text.len();
            ctx.undo.push(Undo { path: p.clone(), old: Some(text.into_bytes()) });
            format!("edited {} ({} -> {} bytes)", p.display(), old_len, out.len())
        }
        "github" => github(ctx.cfg, args).await,
        _ => format!("error: unknown tool {name}"),
    }
}

pub async fn run_ro(name: &str, args: &Value, _cfg: &Config, cwd: &Path) -> String {
    match name {
        "read" => read(args, cwd),
        "ls" => ls(args, cwd),
        "grep" => grep(args, cwd),
        _ => format!("error: unknown tool {name}"),
    }
}

fn read(args: &Value, cwd: &Path) -> String {
    let path = match need(args, "path") {
        Ok(v) => v,
        Err(e) => return e,
    };
    let p = resolve(cwd, &path);
    let meta = match std::fs::metadata(&p) {
        Ok(m) => m,
        Err(e) => return format!("error: {}: {e}", p.display()),
    };
    if meta.len() > 4_000_000 {
        return format!("error: file too large ({} bytes), use grep or read with offset/limit", meta.len());
    }
    let text = match std::fs::read_to_string(&p) {
        Ok(t) => t,
        Err(e) => return format!("error: read {}: {e}", p.display()),
    };
    if text.is_empty() {
        return "(empty file)".into();
    }
    let lines: Vec<&str> = text.lines().collect();
    let total = lines.len();
    let off = args.get("offset").and_then(|v| v.as_u64()).unwrap_or(1).max(1) as usize;
    let lim = args.get("limit").and_then(|v| v.as_u64()).unwrap_or(2000).clamp(1, 5000) as usize;
    if off > total {
        return format!("error: offset {off} beyond end (file has {total} lines)");
    }
    let start = off - 1;
    let end = (start + lim).min(total);
    let mut out = lines[start..end].join("\n");
    if end < total {
        out.push_str(&format!("\n[lines {}-{} of {}]", off, end, total));
    }
    if out.len() > 120_000 {
        out.truncate(120_000);
        while !out.is_char_boundary(out.len()) {
            out.pop();
        }
        out.push_str("\n[truncated, use offset and limit]");
    }
    out
}

fn ls(args: &Value, cwd: &Path) -> String {
    let path = args.get("path").and_then(|v| v.as_str()).unwrap_or(".");
    let p = resolve(cwd, path);
    let meta = match std::fs::metadata(&p) {
        Ok(m) => m,
        Err(e) => return format!("error: {}: {e}", p.display()),
    };
    if meta.is_file() {
        return format!("{} ({} bytes)", p.display(), meta.len());
    }
    let rd = match std::fs::read_dir(&p) {
        Ok(r) => r,
        Err(e) => return format!("error: {}: {e}", p.display()),
    };
    let mut items: Vec<(String, bool, u64)> = Vec::new();
    for e in rd.flatten() {
        let m = e.metadata().ok();
        let is_dir = m.as_ref().map(|x| x.is_dir()).unwrap_or(false);
        let size = m.as_ref().map(|x| x.len()).unwrap_or(0);
        items.push((e.file_name().to_string_lossy().to_string(), is_dir, size));
    }
    items.sort_by(|a, b| a.0.cmp(&b.0));
    let total = items.len();
    let mut out = format!("{}:", p.display());
    for (n, d, sz) in items.iter().take(300) {
        if *d {
            out.push_str(&format!("\n{n}/"));
        } else {
            out.push_str(&format!("\n{n} ({sz})"));
        }
    }
    if total > 300 {
        out.push_str(&format!("\n[{} more entries]", total - 300));
    }
    if total == 0 {
        out.push_str("\n(empty)");
    }
    out
}

fn grep(args: &Value, cwd: &Path) -> String {
    let pat = match need(args, "pattern") {
        Ok(v) => v,
        Err(e) => return e,
    };
    let path = args.get("path").and_then(|v| v.as_str()).unwrap_or(".");
    let root = resolve(cwd, path);
    let include = args.get("include").and_then(|v| v.as_str());
    let ic = args.get("ignore_case").and_then(|v| v.as_bool()).unwrap_or(false);
    let mut hits: Vec<String> = Vec::new();
    let mut files = 0usize;
    if root.is_file() {
        scan_file(&root, &root, &pat, include, ic, &mut hits, &mut files);
    } else {
        walk(&root, &root, &pat, include, ic, &mut hits, &mut files, 0);
    }
    if hits.is_empty() {
        format!("no matches for {pat}")
    } else {
        let n = hits.len();
        let mut out = hits.join("\n");
        if n >= 200 {
            out.push_str("\n[stopped at 200 matches]");
        }
        out
    }
}

#[allow(clippy::too_many_arguments)]
fn walk(root: &Path, dir: &Path, pat: &str, include: Option<&str>, ic: bool, hits: &mut Vec<String>, files: &mut usize, depth: usize) {
    if depth > 12 || hits.len() >= 200 || *files >= 2000 {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    let mut items: Vec<_> = rd.flatten().collect();
    items.sort_by_key(|e| e.file_name());
    for e in items {
        if hits.len() >= 200 || *files >= 2000 {
            return;
        }
        let p = e.path();
        let name = e.file_name().to_string_lossy().to_string();
        if p.is_dir() {
            if matches!(name.as_str(), ".git" | "target" | "node_modules" | "dist" | "build" | ".venv" | "venv" | "__pycache__" | ".next" | ".cache" | "vendor") {
                continue;
            }
            walk(root, &p, pat, include, ic, hits, files, depth + 1);
        } else {
            scan_file(root, &p, pat, include, ic, hits, files);
        }
    }
}

fn scan_file(root: &Path, p: &Path, pat: &str, include: Option<&str>, ic: bool, hits: &mut Vec<String>, files: &mut usize) {
    let name = p.file_name().and_then(|x| x.to_str()).unwrap_or("");
    if let Some(inc) = include {
        if !wild(inc, name) {
            return;
        }
    }
    let Ok(meta) = std::fs::metadata(p) else {
        return;
    };
    if meta.len() > 1_000_000 {
        return;
    }
    let Ok(bytes) = std::fs::read(p) else {
        return;
    };
    let Ok(text) = String::from_utf8(bytes) else {
        return;
    };
    *files += 1;
    let needle = if ic { pat.to_ascii_lowercase() } else { pat.to_string() };
    let rel = p.strip_prefix(root).unwrap_or(p);
    for (i, line) in text.lines().enumerate() {
        let hit = if ic {
            line.to_ascii_lowercase().contains(&needle)
        } else {
            line.contains(&needle)
        };
        if hit {
            hits.push(format!("{}:{}: {}", rel.display(), i + 1, one_line(line.trim(), 400)));
            if hits.len() >= 200 {
                return;
            }
        }
    }
}

fn wild(p: &str, s: &str) -> bool {
    let p = p.as_bytes();
    let s = s.as_bytes();
    let (mut pi, mut si) = (0usize, 0usize);
    let (mut star, mut mark) = (None, 0usize);
    while si < s.len() {
        if pi < p.len() && (p[pi] == b'?' || p[pi] == s[si]) {
            pi += 1;
            si += 1;
        } else if pi < p.len() && p[pi] == b'*' {
            star = Some(pi);
            mark = si;
            pi += 1;
        } else if let Some(st) = star {
            pi = st + 1;
            mark += 1;
            si = mark;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == b'*' {
        pi += 1;
    }
    pi == p.len()
}

async fn github(cfg: &Config, args: &Value) -> String {
    if cfg.github.is_empty() {
        return "error: github token not set. use /github <token>".into();
    }
    let op = args.get("op").and_then(|v| v.as_str()).unwrap_or("repo");
    let repo = args.get("repo").and_then(|v| v.as_str()).unwrap_or("");
    if repo.is_empty() || !repo.chars().all(|c| c.is_ascii_alphanumeric() || "._-/".contains(c)) {
        return "error: repo must be owner/name".into();
    }
    let c = match reqwest::Client::builder()
        .user_agent("uxuxx/0.1")
        .timeout(std::time::Duration::from_secs(30))
        .build()
    {
        Ok(c) => c,
        Err(e) => return format!("error: {e}"),
    };
    let base = format!("https://api.github.com/repos/{repo}");
    let num = args.get("number").and_then(|v| v.as_u64()).unwrap_or(0);
    let (method, url, body) = match op {
        "repo" => ("GET", base.clone(), None),
        "issues" => ("GET", format!("{base}/issues?state=open&per_page=20"), None),
        "prs" => ("GET", format!("{base}/pulls?state=open&per_page=20"), None),
        "issue" | "pr" => {
            if num == 0 {
                return "error: number required".into();
            }
            let k = if op == "issue" { "issues" } else { "pulls" };
            ("GET", format!("{base}/{k}/{num}"), None)
        }
        "create_issue" => {
            let title = args.get("title").and_then(|v| v.as_str()).unwrap_or("");
            if title.is_empty() {
                return "error: title required".into();
            }
            let body = args.get("body").and_then(|v| v.as_str()).unwrap_or("");
            ("POST", format!("{base}/issues"), Some(json!({"title": title, "body": body})))
        }
        "comment" => {
            if num == 0 {
                return "error: number required".into();
            }
            let body = args.get("body").and_then(|v| v.as_str()).unwrap_or("");
            if body.is_empty() {
                return "error: body required".into();
            }
            ("POST", format!("{base}/issues/{num}/comments"), Some(json!({"body": body})))
        }
        _ => return format!("error: unknown github op {op}"),
    };
    let mut req = c
        .request(method.parse().unwrap_or(reqwest::Method::GET), &url)
        .header("authorization", format!("Bearer {}", cfg.github))
        .header("accept", "application/vnd.github+json")
        .header("x-github-api-version", "2022-11-28");
    if let Some(b) = body {
        req = req.json(&b);
    }
    let r = match req.send().await {
        Ok(r) => r,
        Err(e) => return format!("error: github: {e}"),
    };
    let st = r.status();
    let text = r.text().await.unwrap_or_default();
    if !st.is_success() {
        return format!("error: github {}: {}", st.as_u16(), one_line(&text, 300));
    }
    let v: Value = match serde_json::from_str(&text) {
        Ok(v) => v,
        Err(e) => return format!("error: github json: {e}"),
    };
    match op {
        "repo" => format!(
            "{}: {}\nbranch: {} stars: {} open issues: {}",
            v["full_name"].as_str().unwrap_or(repo),
            one_line(v["description"].as_str().unwrap_or(""), 300),
            v["default_branch"].as_str().unwrap_or("?"),
            v["stargazers_count"].as_u64().unwrap_or(0),
            v["open_issues_count"].as_u64().unwrap_or(0)
        ),
        "issues" | "prs" => {
            let Some(arr) = v.as_array() else {
                return "error: unexpected github response".into();
            };
            let mut out = String::new();
            for it in arr {
                if op == "issues" && !it["pull_request"].is_null() {
                    continue;
                }
                out.push_str(&format!(
                    "#{} {} [{}]\n",
                    it["number"].as_u64().unwrap_or(0),
                    one_line(it["title"].as_str().unwrap_or(""), 160),
                    it["state"].as_str().unwrap_or("?")
                ));
            }
            if out.is_empty() {
                format!("no open {op}")
            } else {
                out.trim_end().to_string()
            }
        }
        "issue" | "pr" => format!(
            "#{} {} [{}]\n{}",
            v["number"].as_u64().unwrap_or(num),
            one_line(v["title"].as_str().unwrap_or(""), 200),
            v["state"].as_str().unwrap_or("?"),
            one_line(v["body"].as_str().unwrap_or(""), 3000)
        ),
        "create_issue" | "comment" => format!("ok {}", v["html_url"].as_str().unwrap_or(url.as_str())),
        _ => "ok".into(),
    }
}

fn resolve(cwd: &Path, p: &str) -> PathBuf {
    let p = if let Some(r) = p.strip_prefix("~/") {
        std::env::var("HOME").map(|h| PathBuf::from(h).join(r)).unwrap_or_else(|_| PathBuf::from(p))
    } else {
        PathBuf::from(p)
    };
    if p.is_absolute() {
        p
    } else {
        cwd.join(p)
    }
}

fn need(args: &Value, k: &str) -> Result<String, String> {
    match args.get(k).and_then(|v| v.as_str()) {
        Some(v) if !v.trim().is_empty() => Ok(v.to_string()),
        _ => Err(format!("error: {k} required")),
    }
}

fn one_line(s: &str, n: usize) -> String {
    let s = s.replace('\n', " ").replace('\r', " ");
    let s = s.trim();
    if s.chars().count() <= n {
        s.to_string()
    } else {
        let mut r: String = s.chars().take(n).collect();
        r.push_str("...");
        r
    }
}

fn allow(ctx: &Ctx<'_>, action: &str) -> bool {
    if !ctx.ask {
        return true;
    }
    print!("allow {action}? [y/N] ");
    let _ = std::io::stdout().flush();
    let mut l = String::new();
    if std::io::stdin().read_line(&mut l).is_err() {
        return false;
    }
    matches!(l.trim().to_ascii_lowercase().as_str(), "y" | "yes")
}

pub fn defs() -> Value {
    json!([
        {"type":"function","function":{
            "name":"read",
            "description":"read a text file. returns raw content. use offset and limit for big files",
            "parameters":{"type":"object","properties":{
                "path":{"type":"string"},
                "offset":{"type":"integer","description":"1-based first line"},
                "limit":{"type":"integer","description":"max lines, default 2000"}
            },"required":["path"]}
        }},
        {"type":"function","function":{
            "name":"write",
            "description":"write a complete file, creating parent dirs. use edit for small changes",
            "parameters":{"type":"object","properties":{
                "path":{"type":"string"},
                "content":{"type":"string"}
            },"required":["path","content"]}
        }},
        {"type":"function","function":{
            "name":"edit",
            "description":"replace one exact unique string in a file. old must occur exactly once",
            "parameters":{"type":"object","properties":{
                "path":{"type":"string"},
                "old":{"type":"string"},
                "new":{"type":"string"}
            },"required":["path","old","new"]}
        }},
        {"type":"function","function":{
            "name":"ls",
            "description":"list a directory",
            "parameters":{"type":"object","properties":{
                "path":{"type":"string","description":"default ."}
            }}
        }},
        {"type":"function","function":{
            "name":"grep",
            "description":"search text files recursively. returns path:line: text",
            "parameters":{"type":"object","properties":{
                "pattern":{"type":"string"},
                "path":{"type":"string","description":"default ."},
                "include":{"type":"string","description":"filename glob like *.rs"},
                "ignore_case":{"type":"boolean"}
            },"required":["pattern"]}
        }},
        {"type":"function","function":{
            "name":"exec",
            "description":"run a shell command in the persistent shell. cwd is kept between calls",
            "parameters":{"type":"object","properties":{
                "cmd":{"type":"string"},
                "timeout":{"type":"integer","description":"seconds, default 15, max 120"}
            },"required":["cmd"]}
        }},
        {"type":"function","function":{
            "name":"arturo",
            "description":"run real arturo code with arturo -e. best for json, csv, http and data work",
            "parameters":{"type":"object","properties":{
                "code":{"type":"string","description":"arturo source code"}
            },"required":["code"]}
        }},
        {"type":"function","function":{
            "name":"github",
            "description":"github api. ops: repo, issues, prs, issue, pr, create_issue, comment",
            "parameters":{"type":"object","properties":{
                "op":{"type":"string","enum":["repo","issues","prs","issue","pr","create_issue","comment"]},
                "repo":{"type":"string","description":"owner/name"},
                "number":{"type":"integer"},
                "title":{"type":"string"},
                "body":{"type":"string"}
            },"required":["op","repo"]}
        }}
    ])
}
