use crate::probe;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, ChildStdout, Command};

static SEQ: AtomicU64 = AtomicU64::new(0);

pub struct Shell {
    cwd: PathBuf,
    child: Option<Child>,
    stdin: Option<ChildStdin>,
    out: Option<BufReader<ChildStdout>>,
    end: String,
    pwd: String,
    cmd: String,
    win: bool,
    name: String,
}

enum Read {
    Done { code: i32, cwd: String, text: String },
    Timeout(String),
    Dead(String),
}

impl Shell {
    pub fn new(cwd: PathBuf) -> Self {
        Self {
            cwd,
            child: None,
            stdin: None,
            out: None,
            end: String::new(),
            pwd: String::new(),
            cmd: String::new(),
            win: cfg!(windows),
            name: shell_name(),
        }
    }

    pub fn cwd(&self) -> &Path {
        &self.cwd
    }

    pub fn describe(&self) -> String {
        format!("{} in {}", self.name, self.cwd.display())
    }

    fn spawn(&mut self) -> Result<(), String> {
        let mut c = if self.win {
            let mut c = Command::new("cmd.exe");
            c.args(["/Q", "/K"]);
            c
        } else {
            Command::new(&self.name)
        };
        c.current_dir(&self.cwd)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true);
        let mut ch = c.spawn().map_err(|e| format!("shell spawn: {e}"))?;
        let stdin = ch.stdin.take().ok_or("shell stdin")?;
        let stdout = ch.stdout.take().ok_or("shell stdout")?;
        let n = SEQ.fetch_add(1, Ordering::Relaxed)
            ^ std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.subsec_nanos() as u64)
                .unwrap_or(1);
        self.end = format!("__UXUXX_END_{n:x}_");
        self.pwd = format!("__UXUXX_PWD_{n:x}_");
        self.cmd = format!("__UXUXX_CMD_{n:x}__");
        self.child = Some(ch);
        self.stdin = Some(stdin);
        self.out = Some(BufReader::new(stdout));
        Ok(())
    }

    pub async fn run(&mut self, cmd: &str, timeout: u64) -> Result<String, String> {
        if self.child.is_none() {
            self.spawn()?;
        }
        let script = if self.win {
            format!(
                "{cmd}\r\necho {end}%errorlevel%__\r\necho {pwd}%cd%__\r\n",
                end = self.end,
                pwd = self.pwd
            )
        } else {
            format!(
                "eval \"$(cat <<'{cmd_mark}'\n{cmd}\n{cmd_mark}\n)\" 2>&1\n__uxs=$?\nprintf '\\n{end}%s__\\n' \"$__uxs\"\nprintf '{pwd}%s__\\n' \"$PWD\"\n",
                cmd_mark = self.cmd,
                end = self.end,
                pwd = self.pwd
            )
        };
        {
            let sin = self.stdin.as_mut().ok_or("shell not started")?;
            sin.write_all(script.as_bytes())
                .await
                .map_err(|e| format!("shell write: {e}"))?;
            sin.flush().await.map_err(|e| format!("shell flush: {e}"))?;
        }
        let deadline = Instant::now() + Duration::from_secs(timeout.max(1));
        let r = {
            let end = self.end.clone();
            let pwd = self.pwd.clone();
            let out = self.out.as_mut().ok_or("shell not started")?;
            let mut text = String::new();
            let mut code = 0i32;
            loop {
                let left = deadline.saturating_duration_since(Instant::now());
                if left.is_zero() {
                    break Read::Timeout(text);
                }
                let mut line = String::new();
                let n = match tokio::time::timeout(left, out.read_line(&mut line)).await {
                    Err(_) => break Read::Timeout(text),
                    Ok(Err(e)) => break Read::Dead(format!("{e}\n{text}")),
                    Ok(Ok(n)) => n,
                };
                if n == 0 {
                    break Read::Dead(text);
                }
                if let Some(v) = line.split(&end).nth(1) {
                    code = v.trim().trim_end_matches("__").parse::<i32>().unwrap_or(0);
                    continue;
                }
                if let Some(v) = line.split(&pwd).nth(1) {
                    let cwd = v.trim().trim_end_matches("__").to_string();
                    break Read::Done { code, cwd, text };
                }
                if text.len() < 2_000_000 {
                    text.push_str(&line);
                }
            }
        };
        match r {
            Read::Done { code, cwd, text } => {
                if !cwd.is_empty() {
                    let p = PathBuf::from(&cwd);
                    if p.is_absolute() && p.exists() {
                        self.cwd = p;
                    }
                }
                let mut text = text.trim_matches(['\r', '\n']).to_string();
                if code != 0 {
                    if !text.is_empty() {
                        text.push('\n');
                    }
                    text.push_str(&format!("[exit {code}]"));
                }
                if text.is_empty() {
                    text = "(no output)".into();
                }
                Ok(clip(&text))
            }
            Read::Timeout(text) => {
                self.kill().await;
                let t = clip(&text);
                Err(format!("timed out after {timeout}s\n{t}"))
            }
            Read::Dead(text) => {
                self.kill().await;
                let t = clip(&text);
                Err(format!("shell exited, session restarted\n{t}"))
            }
        }
    }

    async fn kill(&mut self) {
        if let Some(mut c) = self.child.take() {
            let _ = c.kill().await;
        }
        self.stdin = None;
        self.out = None;
    }
}

fn shell_name() -> String {
    if cfg!(windows) {
        return "cmd.exe".into();
    }
    if cfg!(target_os = "android") {
        if let Ok(p) = std::env::var("PREFIX") {
            let s = Path::new(&p).join("bin/sh");
            if s.exists() {
                return s.to_string_lossy().to_string();
            }
        }
        if Path::new("/system/bin/sh").exists() {
            return "/system/bin/sh".into();
        }
    }
    if let Ok(s) = std::env::var("SHELL") {
        let p = Path::new(&s);
        let ok = p
            .file_name()
            .and_then(|x| x.to_str())
            .map(|x| ["bash", "zsh", "sh", "dash"].contains(&x))
            .unwrap_or(false);
        if ok && p.exists() {
            return s;
        }
    }
    "/bin/sh".into()
}

pub fn find_arturo() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("UXUXX_ARTURO") {
        let p = PathBuf::from(p);
        if p.is_file() {
            return Some(p);
        }
    }
    if let Ok(e) = std::env::current_exe() {
        if let Some(d) = e.parent() {
            for n in ["arturo", "arturo.exe"] {
                let p = d.join(n);
                if p.is_file() {
                    return Some(p);
                }
            }
        }
    }
    probe::which("arturo")
}

pub async fn arturo(path: &Path, lib: Option<&Path>, cwd: &Path, code: &str, timeout: u64) -> Result<String, String> {
    if !path.is_file() {
        return Err(format!("arturo not found at {}", path.display()));
    }
    let mut script = String::new();
    if let Some(l) = lib {
        let p = l.to_string_lossy().replace('\\', "/").replace('"', "\\\"");
        script.push_str(&format!("do \"{p}\"\n"));
    }
    script.push_str(code);
    let mut cmd = Command::new(path);
    cmd.arg("-e")
        .arg(&script)
        .current_dir(cwd)
        .kill_on_drop(true);
    let out = tokio::time::timeout(Duration::from_secs(timeout.max(1)), cmd.output()).await;
    match out {
        Err(_) => Err(format!("arturo timed out after {timeout}s")),
        Ok(Err(e)) => Err(format!("arturo run: {e}")),
        Ok(Ok(o)) => {
            let mut s = String::from_utf8_lossy(&o.stdout).to_string();
            let e = String::from_utf8_lossy(&o.stderr).to_string();
            if !e.trim().is_empty() {
                if !s.is_empty() {
                    s.push('\n');
                }
                s.push_str(&e);
            }
            if s.trim().is_empty() {
                s = "(no output)".into();
            }
            let code = o.status.code().unwrap_or(-1);
            let mut s = clip(&s);
            if code != 0 {
                s.push_str(&format!("\n[exit {code}]"));
            }
            Ok(s)
        }
    }
}

pub fn clip(s: &str) -> String {
    if s.len() <= 8192 {
        return s.to_string();
    }
    let d = crate::config::tmp_dir();
    let _ = std::fs::create_dir_all(&d);
    let n = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|x| x.subsec_nanos())
        .unwrap_or(0);
    let p = d.join(format!("out-{n:x}.txt"));
    if std::fs::write(&p, s).is_err() {
        return s.chars().take(8000).collect();
    }
    let lines: Vec<&str> = s.lines().collect();
    let total = lines.len();
    let mut out = format!(
        "output too large ({total} lines, {} bytes), saved to {}\nfirst 45 lines:\n",
        s.len(),
        p.display()
    );
    for l in lines.iter().take(45) {
        out.push_str(l);
        out.push('\n');
    }
    out.push_str("...\nlast 45 lines:\n");
    for l in lines.iter().skip(total.saturating_sub(45)) {
        out.push_str(l);
        out.push('\n');
    }
    out
}
