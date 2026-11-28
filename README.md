# uxuxx

<p align="center">
  <img src="https://raw.githubusercontent.com/uxuxx4/uxuxx/main/assets/uxuxx.svg" alt="uxuxx" width="180">
</p>

<p align="center">
  <strong>tiny terminal coding agent</strong><br>
  one small Rust binary for real work in a terminal
</p>

<p align="center">
  <a href="https://github.com/uxuxx4/uxuxx/releases/latest"><img src="https://img.shields.io/github/v/release/uxuxx4/uxuxx?style=for-the-badge&label=release&color=111827" alt="latest release"></a>
  <a href="https://github.com/uxuxx4/uxuxx/releases"><img src="https://img.shields.io/github/downloads/uxuxx4/uxuxx/total?style=for-the-badge&label=downloads&color=2563eb" alt="downloads"></a>
  <a href="LICENSE"><img src="https://img.shields.io/github/license/uxuxx4/uxuxx?style=for-the-badge&color=16a34a" alt="MIT license"></a>
</p>

<p align="center">
  <a href="https://github.com/uxuxx4/uxuxx/actions"><img src="https://img.shields.io/github/actions/workflow/status/uxuxx4/uxuxx/release.yml?style=flat-square&label=build" alt="build status"></a>
  <a href="https://github.com/uxuxx4/uxuxx"><img src="https://img.shields.io/github/stars/uxuxx4/uxuxx?style=flat-square" alt="stars"></a>
  <a href="https://github.com/uxuxx4/uxuxx/issues"><img src="https://img.shields.io/github/issues/uxuxx4/uxuxx?style=flat-square" alt="issues"></a>
  <img src="https://img.shields.io/badge/platforms-Linux%20%7C%20macOS%20%7C%20Windows%20%7C%20Termux-6b7280?style=flat-square" alt="platforms">
  <img src="https://img.shields.io/badge/binary-~2.6%20MB-7c3aed?style=flat-square" alt="binary size">
</p>

<p align="center">
  <a href="https://github.com/uxuxx4/uxuxx/releases/latest"><strong>Download</strong></a> ·
  <a href="README.ru.md"><strong>тык (русский)</strong></a> ·
  <a href="https://github.com/uxuxx4/uxuxx/issues">Report an issue</a>
</p>

<p align="center">
  <code>no node</code> · <code>no electron</code> · <code>no telemetry</code> · <code>rust + rustls</code>
</p>

| | |
|---|---|
| **Latest release** | [v0.1.0](https://github.com/uxuxx4/uxuxx/releases/tag/v0.1.0) |
| **Downloads** | [GitHub Releases](https://github.com/uxuxx4/uxuxx/releases) |
| **Version** | `0.1.0` |
| **Platforms** | Linux · macOS · Windows · Termux/Android |
| **Runtime** | one native binary · no Node · no Electron · no telemetry |
| **License** | [MIT](LICENSE) |
| **Support** | [Issues](https://github.com/uxuxx4/uxuxx/issues) · [Discussions](https://github.com/uxuxx4/uxuxx/discussions) |

> small, direct and hackable. bring your own provider, key or local model.

## install

### linux, macOS and Termux

```sh
curl -fsSL https://raw.githubusercontent.com/uxuxx4/uxuxx/main/install.sh | sh
```

### Windows PowerShell

```powershell
irm https://raw.githubusercontent.com/uxuxx4/uxuxx/main/install.ps1 | iex
```

### npm

```sh
npm install -g github:uxuxx4/uxuxx
uxuxx
```

### pip

```sh
pip install git+https://github.com/uxuxx4/uxuxx.git
uxuxx
```

The shell installer detects the platform, downloads a release archive and puts `uxuxx` in `/usr/local/bin` or `~/.local/bin`. npm and pip are lightweight launchers that cache the native binary on first run.

## quick start

```sh
uxuxx
```

Inside the REPL:

```text
/provider openrouter
/key <your-key>
/model openrouter:deepseek/deepseek-r1:free
```

Or configure it with environment variables:

```sh
export UXUXX_API_KEY=sk-...
export UXUXX_API_URL=https://api.openai.com/v1
export UXUXX_MODEL=gpt-4o-mini
uxuxx
```

Keys, prompts, configuration and sessions stay on your machine.

## why uxuxx

- **small:** about 2.6 MB for the Linux release binary
- **low overhead:** no JavaScript runtime, GUI, database or background service
- **real coding tools:** inspect, edit, run, test and review a project
- **persistent shell:** `cd` and environment variables survive tool calls
- **resumable work:** chats are saved locally and can be continued later
- **provider freedom:** any OpenAI-compatible API, hosted or local
- **safe by default:** writes and shell actions ask before running in the REPL
- **scriptable:** one-shot tasks and a JSON-lines API
- **Arturo aware:** optional real `arturo -e` integration

## capabilities

| Tool | Purpose |
|---|---|
| `read` | Read files with offsets and line limits |
| `write` | Create or replace files |
| `edit` | Apply one precise text replacement |
| `ls` | List project directories |
| `grep` | Search project files |
| `exec` | Run commands in a persistent shell |
| `arturo` | Run real Arturo code when installed |
| `github` | Work with repositories, issues and pull requests |

Read-only calls can run in parallel. Changes and commands remain ordered.

## providers and models

OpenAI-compatible providers:

```text
openai      https://api.openai.com/v1
deepseek    https://api.deepseek.com/v1
groq        https://api.groq.com/openai/v1
openrouter  https://openrouter.ai/api/v1
ollama      http://127.0.0.1:11434/v1
lmstudio    http://127.0.0.1:1234/v1
```

Other compatible gateways can be selected with `/url`.

Built-in free routes:

```text
/models free
```

Hosted free models may still require a free provider key. Local models do not:

```text
/provider ollama
/model llama3.2
```

If a provider or model fails, uxuxx reports the provider URL, selected model and actual API error instead of silently changing configuration.

## usage

```sh
uxuxx                         # interactive REPL
uxuxx -e "fix the tests"      # one task
uxuxx -c                      # continue latest session
uxuxx --resume <id>           # resume a session
uxuxx --sessions              # list sessions
uxuxx --listen 127.0.0.1:8787 # JSON-lines API
```

Short commands:

```text
/h                 help
?                  help
/q                 exit
/status            session and provider status
/doctor            setup diagnostics
/models free       built-in free routes
/provider ollama   local provider
/model <name>      switch model
/cd <directory>    persistent working directory
/confirm on|off    toggle confirmations
/undo              undo the last file change
```

## command reference

```text
/new                         new session
/sessions                    list saved sessions
/resume <id|n>               resume a session
/save                        save now
/model [name]                show or set model
/models [free]               list API or free models
/provider [name|url]         select provider
/url [base]                  show or set API base URL
/key [key]                   show or set API key
/profile [name]              select prompt profile
/prompt [path|reset]         custom system prompt
/fetch-prompts <url>         download prompt override
/sys                         print active system prompt
/history [n]                 show recent messages
/clear                       clear current history
/compact                     compress conversation
/export [path]               export session as Markdown
/undo                        undo last write or edit
/cd [directory]              persistent shell directory
/confirm on|off              toggle confirmations
/git status|diff|log|commit   common Git helpers
/github [token|off]          connect GitHub
/init [force]                generate project AGENTS.md
/doctor                      check setup and API
/status                      show current state
/cost                        show token counters
/exit /quit /q               leave the REPL
```

## sessions and local files

```text
~/.config/uxuxx/config.json       configuration and provider key
~/.config/uxuxx/sessions/         saved chats
~/.config/uxuxx/prompts/          local prompt overrides
~/.config/uxuxx/lib.art           optional Arturo library
~/.config/uxuxx/AGENTS.md         global instructions
```

Windows uses `%APPDATA%\\uxuxx`. Unix config files use restrictive permissions.

## project instructions

Put `AGENTS.md` in the project root for local rules, architecture, commands and conventions. `/init` can generate a starting file. uxuxx also reads `.uxuxx/AGENTS.md` and the global config instruction file.

## Arturo

If `arturo` is in `PATH` or next to uxuxx, the agent exposes an `arturo` tool and runs real code through `arturo -e`. An optional `~/.config/uxuxx/lib.art` is loaded before calls.

## JSON API

```sh
uxuxx --listen 127.0.0.1:8787
```

```json
{"prompt":"list the files and explain the project"}
```

```json
{"response":"...","steps":3}
```

The listener has no authentication. Bind it to loopback unless protected by your own network layer.

## build from source

Requirements: Rust 1.85+.

```sh
git clone https://github.com/uxuxx4/uxuxx.git
cd uxuxx
cargo build --release
./target/release/uxuxx --version
```

Runtime dependencies are Tokio, Reqwest with rustls, Serde, Serde JSON and Futures Util. No system OpenSSL is required.

```sh
rustup target add x86_64-unknown-linux-musl
cargo build --release --target x86_64-unknown-linux-musl
```

Releases are built by GitHub Actions for Linux, macOS, Windows and Android targets.

## privacy and safety

- no telemetry, analytics or hosted uxuxx account
- provider traffic goes directly to the configured URL
- prompts and sessions are local
- never commit API keys, GitHub tokens or passwords
- review commands before using `-y`

## support

Open a focused [GitHub issue](https://github.com/uxuxx4/uxuxx/issues) with OS, version, provider and a redacted error. Do not include secrets.

## license

MIT. See [LICENSE](LICENSE).
