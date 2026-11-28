use std::env;
use std::path::{Path, PathBuf};

pub fn passport() -> String {
    let mut v: Vec<String> = Vec::new();
    v.push(format!("os: {} {}", env::consts::OS, env::consts::ARCH));
    if let Some(d) = distro() {
        v.push(format!("distro: {d}"));
    }
    if termux() {
        v.push("env: termux".into());
    }
    if let Some(k) = kernel() {
        v.push(format!("kernel: {k}"));
    }
    v.push(format!("shell: {}", shell()));
    if let Ok(c) = env::current_dir() {
        v.push(format!("cwd: {}", c.display()));
    }
    v.push(format!("user: {}", user()));
    let tools: Vec<&str> = ["git", "rg", "arturo", "python3", "node", "curl", "gh", "docker"]
        .into_iter()
        .filter(|t| which(t).is_some())
        .collect();
    if !tools.is_empty() {
        v.push(format!("tools: {}", tools.join(" ")));
    }
    if let Some(b) = git_branch() {
        v.push(format!("git: {b}"));
    }
    format!("environment:\n{}", v.join("\n"))
}

fn distro() -> Option<String> {
    let s = std::fs::read_to_string("/etc/os-release").ok()?;
    for l in s.lines() {
        if let Some(r) = l.strip_prefix("PRETTY_NAME=") {
            let r = r.trim().trim_matches('"');
            if !r.is_empty() {
                return Some(short(r, 70));
            }
        }
    }
    None
}

fn kernel() -> Option<String> {
    let s = std::fs::read_to_string("/proc/sys/kernel/osrelease").ok()?;
    let s = s.trim();
    if s.is_empty() {
        None
    } else {
        Some(short(s, 40))
    }
}

fn termux() -> bool {
    env::var("PREFIX").map(|p| p.contains("com.termux")).unwrap_or(false)
}

fn shell() -> String {
    if let Ok(s) = env::var("SHELL") {
        if !s.is_empty() {
            return s;
        }
    }
    if let Ok(s) = env::var("COMSPEC") {
        if !s.is_empty() {
            return s;
        }
    }
    if cfg!(windows) {
        "cmd.exe".into()
    } else {
        "/bin/sh".into()
    }
}

fn user() -> String {
    env::var("USER")
        .or_else(|_| env::var("USERNAME"))
        .unwrap_or_else(|_| "?".into())
}

fn git_branch() -> Option<String> {
    let out = std::process::Command::new("git")
        .args(["rev-parse", "--abbrev-ref", "HEAD"])
        .stderr(std::process::Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if s.is_empty() {
        None
    } else {
        Some(short(&s, 60))
    }
}

fn short(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        let mut r: String = s.chars().take(n).collect();
        r.push_str("...");
        r
    }
}

pub fn which(name: &str) -> Option<PathBuf> {
    let path = env::var_os("PATH")?;
    for d in env::split_paths(&path) {
        let p = d.join(name);
        if is_exe(&p) {
            return Some(p);
        }
        #[cfg(windows)]
        for ext in ["exe", "cmd", "bat"] {
            let p = d.join(format!("{name}.{ext}"));
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}

pub fn is_exe(p: &Path) -> bool {
    if !p.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        p.metadata().map(|m| m.permissions().mode() & 0o111 != 0).unwrap_or(false)
    }
    #[cfg(not(unix))]
    {
        true
    }
}
