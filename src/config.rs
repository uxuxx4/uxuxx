use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const PROFILES: [&str; 7] = ["auto", "claude", "gpt", "deepseek", "qwen", "gemini", "xml-local"];

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

pub fn dir() -> PathBuf {
    if let Ok(p) = std::env::var("UXUXX_CONFIG_DIR") {
        if !p.is_empty() {
            return PathBuf::from(p);
        }
    }
    #[cfg(windows)]
    if let Ok(p) = std::env::var("APPDATA") {
        if !p.is_empty() {
            return PathBuf::from(p).join("uxuxx");
        }
    }
    if let Ok(p) = std::env::var("XDG_CONFIG_HOME") {
        if !p.is_empty() {
            return PathBuf::from(p).join("uxuxx");
        }
    }
    if let Ok(h) = std::env::var("HOME") {
        return PathBuf::from(h).join(".config").join("uxuxx");
    }
    PathBuf::from(".uxuxx")
}

pub fn config_path() -> PathBuf {
    dir().join("config.json")
}

pub fn sessions_dir() -> PathBuf {
    dir().join("sessions")
}

pub fn prompts_dir() -> PathBuf {
    dir().join("prompts")
}

pub fn lib_art() -> PathBuf {
    dir().join("lib.art")
}

pub fn tmp_dir() -> PathBuf {
    std::env::temp_dir().join("uxuxx")
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Config {
    #[serde(default = "d_url")]
    pub url: String,
    #[serde(default)]
    pub key: String,
    #[serde(default = "d_model")]
    pub model: String,
    #[serde(default = "d_profile")]
    pub profile: String,
    #[serde(default = "d_steps")]
    pub max_steps: u32,
    #[serde(default = "d_true")]
    pub confirm: bool,
    #[serde(default)]
    pub github: String,
    #[serde(default)]
    pub system: String,
    #[serde(flatten)]
    pub extra: serde_json::Map<String, Value>,
}

fn d_url() -> String {
    "https://api.openai.com/v1".into()
}

fn d_model() -> String {
    "gpt-4o-mini".into()
}

fn d_profile() -> String {
    "auto".into()
}

fn d_steps() -> u32 {
    25
}

fn d_true() -> bool {
    true
}

impl Default for Config {
    fn default() -> Self {
        Self {
            url: d_url(),
            key: String::new(),
            model: d_model(),
            profile: d_profile(),
            max_steps: d_steps(),
            confirm: true,
            github: String::new(),
            system: String::new(),
            extra: serde_json::Map::new(),
        }
    }
}

impl Config {
    pub fn load() -> Self {
        let mut c = std::fs::read_to_string(config_path())
            .ok()
            .and_then(|s| serde_json::from_str::<Config>(&s).ok())
            .unwrap_or_default();
        if let Ok(v) = std::env::var("UXUXX_API_URL") {
            if !v.trim().is_empty() {
                c.url = v.trim().to_string();
            }
        }
        if let Ok(v) = std::env::var("UXUXX_API_KEY") {
            if !v.trim().is_empty() {
                c.key = v.trim().to_string();
            }
        }
        if let Ok(v) = std::env::var("UXUXX_MODEL") {
            if !v.trim().is_empty() {
                c.model = v.trim().to_string();
            }
        }
        if let Ok(v) = std::env::var("UXUXX_PROFILE") {
            if validate_profile(v.trim()) {
                c.profile = v.trim().to_string();
            }
        }
        if let Ok(v) = std::env::var("UXUXX_GITHUB") {
            if !v.trim().is_empty() {
                c.github = v.trim().to_string();
            }
        }
        if let Ok(v) = std::env::var("UXUXX_MAX_STEPS") {
            if let Ok(n) = v.parse::<u32>() {
                if n > 0 {
                    c.max_steps = n;
                }
            }
        }
        c
    }

    pub fn save(&self) -> Result<(), String> {
        std::fs::create_dir_all(dir()).map_err(|e| format!("config dir: {e}"))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(dir(), std::fs::Permissions::from_mode(0o700));
        }
        let s = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(config_path(), s).map_err(|e| format!("config write: {e}"))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(config_path(), std::fs::Permissions::from_mode(0o600));
        }
        Ok(())
    }

    pub fn endpoint(&self, path: &str) -> String {
        format!("{}/{}", self.url.trim_end_matches('/'), path.trim_start_matches('/'))
    }

    pub fn profile_for(&self, model: &str) -> String {
        if self.profile == "auto" {
            detect_profile(model).to_string()
        } else {
            self.profile.clone()
        }
    }

    pub fn is_xml(&self) -> bool {
        self.profile_for(&self.model) == "xml-local"
    }
}

pub fn validate_profile(p: &str) -> bool {
    PROFILES.contains(&p)
}

pub fn detect_profile(model: &str) -> &'static str {
    let m = model.to_ascii_lowercase();
    if m.contains("claude") || m.contains("anthropic") {
        "claude"
    } else if m.contains("deepseek") {
        "deepseek"
    } else if m.contains("qwen") {
        "qwen"
    } else if m.contains("gemini") || m.contains("google") {
        "gemini"
    } else {
        "gpt"
    }
}

pub fn mask(key: &str) -> String {
    if key.is_empty() {
        return "not set".into();
    }
    let n = key.len();
    if n <= 8 {
        return "***".into();
    }
    format!("{}...{}", &key[..4], &key[n - 4..])
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Usage {
    #[serde(default)]
    pub prompt: u64,
    #[serde(default)]
    pub completion: u64,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Session {
    pub id: String,
    pub created: u64,
    pub updated: u64,
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub profile: String,
    #[serde(default)]
    pub cwd: String,
    #[serde(default)]
    pub msgs: Vec<Value>,
    #[serde(default)]
    pub usage: Usage,
}

impl Session {
    pub fn new(model: &str, profile: &str, cwd: &Path) -> Self {
        let t = now();
        Self {
            id: new_id(t),
            created: t,
            updated: t,
            model: model.to_string(),
            profile: profile.to_string(),
            cwd: cwd.to_string_lossy().to_string(),
            msgs: Vec::new(),
            usage: Usage::default(),
        }
    }

    pub fn save(&mut self) -> Result<(), String> {
        self.updated = now();
        let d = sessions_dir();
        std::fs::create_dir_all(&d).map_err(|e| format!("sessions dir: {e}"))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o700));
        }
        let s = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        let p = d.join(format!("{}.json", self.id));
        let tmp = d.join(format!("{}.tmp", self.id));
        std::fs::write(&tmp, s).map_err(|e| format!("session write: {e}"))?;
        std::fs::rename(&tmp, &p).map_err(|e| format!("session rename: {e}"))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o600));
        }
        Ok(())
    }

    pub fn list() -> Vec<Session> {
        let mut out = Vec::new();
        let Ok(rd) = std::fs::read_dir(sessions_dir()) else {
            return out;
        };
        for e in rd.flatten() {
            let p = e.path();
            if p.extension().and_then(|x| x.to_str()) != Some("json") {
                continue;
            }
            if let Ok(s) = std::fs::read_to_string(&p) {
                if let Ok(s) = serde_json::from_str::<Session>(&s) {
                    out.push(s);
                }
            }
        }
        out.sort_by(|a, b| b.updated.cmp(&a.updated));
        out
    }

    pub fn load(id: &str) -> Option<Session> {
        Session::list()
            .into_iter()
            .find(|s| s.id == id || s.id.starts_with(id))
    }

    pub fn latest() -> Option<Session> {
        Session::list().into_iter().next()
    }
}

fn new_id(t: u64) -> String {
    let ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.subsec_millis())
        .unwrap_or(0);
    format!("{}-{:03x}", stamp(t), ms)
}

fn stamp(t: u64) -> String {
    let days = (t / 86400) as i64;
    let secs = t % 86400;
    let (y, m, d) = civil(days);
    format!("{:04}{:02}{:02}-{:02}{:02}{:02}", y, m, d, secs / 3600, (secs / 60) % 60, secs % 60)
}

pub fn fmt_time(t: u64) -> String {
    let days = (t / 86400) as i64;
    let secs = t % 86400;
    let (y, m, d) = civil(days);
    format!("{:04}-{:02}-{:02} {:02}:{:02} utc", y, m, d, secs / 3600, (secs / 60) % 60)
}

fn civil(z: i64) -> (i64, u32, u32) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = (z - era * 146097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}
