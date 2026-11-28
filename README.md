# uxuxx

tiny terminal coding agent. one rust binary, no node, no electron, no telemetry.
works on linux, macos, windows and termux/android. keys, prompts and sessions stay on your machine.

## what it does

- coding agent with tools: read, write, edit, ls, grep, exec, arturo, github
- persistent shell session, so `cd` and env vars survive between calls
- openai-compatible api: openai, deepseek, openrouter, groq, together, ollama, lm studio, and the openai-compatible endpoints of anthropic and gemini
- streaming sse, parallel tool calls, react loop, history compression
- real arturo integration: `arturo -e`, optional `~/.config/uxuxx/lib.art`
- saved sessions, resume any chat
- github token for repo, issues and prs
- prompt profiles with local overrides
- `--listen` json api over unix socket or tcp

## build

```sh
cargo build --release
```

binary: `target/release/uxuxx`.

linux musl:

```sh
rustup target add x86_64-unknown-linux-musl
cargo build --release --target x86_64-unknown-linux-musl
```

cross builds for macos and windows need their toolchains or ci. android needs the ndk.

## install

linux, macos и termux:

```sh
curl -fsSL https://raw.githubusercontent.com/uxuxx4/uxuxx/main/install.sh | sh
```

для windows powershell:

```powershell
irm https://raw.githubusercontent.com/uxuxx4/uxuxx/main/install.ps1 | iex
```

скрипт скачивает готовый бинарник под текущую систему и добавляет его в пользовательский `PATH`.
для установки в другое место:

```sh
curl -fsSL https://raw.githubusercontent.com/uxuxx4/uxuxx/main/install.sh | UXUXX_BIN="$HOME/.local/bin" sh
```

если релизы лежат в другом репозитории, можно указать его:

```sh
curl -fsSL https://raw.githubusercontent.com/uxuxx4/uxuxx/main/install.sh | UXUXX_REPO=user/repo sh
```

из github можно также поставить через npm или pip:

```sh
npm install -g github:uxuxx4/uxuxx
pip install git+https://github.com/uxuxx4/uxuxx.git
```

обе обёртки скачивают бинарник из github releases при первом запуске.

## setup

put the key in env or config:

```sh
export UXUXX_API_KEY=sk-...
export UXUXX_API_URL=https://api.openai.com/v1
export UXUXX_MODEL=gpt-4o-mini
```

or run `uxuxx` and use `/key`, `/url`, `/model`. config is written to
`~/.config/uxuxx/config.json` with mode 600 on unix.

any openai-compatible base url works:

```
openai      https://api.openai.com/v1
deepseek    https://api.deepseek.com/v1
openrouter  https://openrouter.ai/api/v1
groq        https://api.groq.com/openai/v1
ollama      http://127.0.0.1:11434/v1
anthropic   https://api.anthropic.com/v1
gemini      https://generativelanguage.googleapis.com/v1beta/openai
```

## usage

```sh
uxuxx                       # repl
uxuxx -e "fix the tests"    # one task
uxuxx -c                    # continue the last session
uxuxx --resume <id>         # resume a session
uxuxx --sessions            # list sessions
uxuxx --listen 127.0.0.1:8787
uxuxx --listen /tmp/uxuxx.sock
```

`--listen` accepts json lines:

```json
{"prompt": "list the files"}
```

and answers:

```json
{"response": "...", "steps": 3}
```

it has no auth. bind to loopback unless you know what you are doing.

## repl commands

```
/new                 start a new session
/sessions            list saved sessions
/resume <id|n>       resume a session
/save                save now
/model [name]        show or set model
/models              list models from the api
/url [base]          show or set api base url
/key [key]           show or set api key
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
/exit /quit
```

## prompts

built-in compact profiles: `claude`, `gpt`, `deepseek`, `qwen`, `gemini`, `xml-local`.
`auto` picks one from the model name.

override any profile with a local file:

```
~/.config/uxuxx/prompts/<profile>.txt
```

or set a full custom prompt:

```
/prompt ~/my-prompt.txt
```

`/fetch-prompts` downloads a raw prompt url, strips html, collapses whitespace and saves it into the prompts dir.

`AGENTS.md` in the project root is loaded automatically.

## arturo

if `arturo` is in `$PATH` or next to the `uxuxx` binary, the agent gets an `arturo` tool.
it runs real code with `arturo -e` and loads `~/.config/uxuxx/lib.art` first if the file exists.
the system prompt gets a short real-syntax memo only when arturo is present.

## files

```
~/.config/uxuxx/config.json     config and keys
~/.config/uxuxx/sessions/       saved chats
~/.config/uxuxx/prompts/        local prompt overrides
~/.config/uxuxx/lib.art         optional arturo library
~/.config/uxuxx/AGENTS.md       global project instructions
```

windows uses `%APPDATA%\uxuxx`.

## license

mit
