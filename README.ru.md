# uxuxx — русский

<p align="center"><a href="README.md">English</a></p>

маленький терминальный coding agent на Rust. один нативный бинарник, без Node, Electron, GUI, базы данных и telemetry.

| | |
|---|---|
| **Последний релиз** | [v0.1.0](https://github.com/uxuxx4/uxuxx/releases/tag/v0.1.0) |
| **Скачать** | [GitHub Releases](https://github.com/uxuxx4/uxuxx/releases) |
| **Версия** | `0.1.0` |
| **Платформы** | Linux · macOS · Windows · Termux/Android |
| **Размер** | около 2.6 MB для Linux release-сборки |
| **Лицензия** | [MIT](LICENSE) |
| **Поддержка** | [Issues](https://github.com/uxuxx4/uxuxx/issues) · [Discussions](https://github.com/uxuxx4/uxuxx/discussions) |

## установка одной командой

### linux, macOS, termux

```sh
curl -fsSL https://raw.githubusercontent.com/uxuxx4/uxuxx/main/install.sh | sh
```

### windows powershell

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

## быстрый старт

```sh
uxuxx
```

внутри чата:

```text
/provider openrouter
/key <твой_ключ>
/model openrouter:deepseek/deepseek-r1:free
```

или через окружение:

```sh
export UXUXX_API_KEY=sk-...
export UXUXX_API_URL=https://api.openai.com/v1
export UXUXX_MODEL=gpt-4o-mini
uxuxx
```

ключи, промпты, настройки и сессии остаются локально.

## что умеет

- читать, создавать и точечно редактировать файлы
- искать код и просматривать каталоги
- выполнять команды в постоянном shell
- сохранять и продолжать чаты
- работать с Git и GitHub
- запускать Arturo через настоящий `arturo -e`
- использовать OpenAI-compatible API и локальные модели
- работать через JSON-lines API
- загружать `AGENTS.md` с правилами проекта
- параллельно выполнять безопасные read-only операции
- откатывать последнее изменение через `/undo`

## провайдеры и бесплатные модели

```text
/provider openai
/provider deepseek
/provider openrouter
/provider groq
/provider ollama
/provider lmstudio
/provider <свой-url>
/models free
```

облачные бесплатные модели могут требовать бесплатный ключ провайдера. локальные Ollama и LM Studio работают без облачного ключа:

```text
/provider ollama
/model llama3.2
```

## полезные команды

```text
/h                 помощь
?                  помощь
/q                 выход
/status            состояние сессии
/doctor            диагностика
/models free       бесплатные маршруты
/model <name>      сменить модель
/provider <name>   сменить провайдера
/cd <dir>          сменить рабочую директорию
/confirm on|off    подтверждения
/undo              отменить последнее изменение
/compact           сжать историю
/export [path]     экспортировать чат
/init              создать AGENTS.md
```

## запуск задач

```sh
uxuxx -e "исправь тесты"
uxuxx -c
uxuxx --resume <id>
uxuxx --sessions
uxuxx --listen 127.0.0.1:8787
```

## данные

```text
~/.config/uxuxx/config.json       настройки и ключ провайдера
~/.config/uxuxx/sessions/         сохранённые чаты
~/.config/uxuxx/prompts/          локальные профили промптов
~/.config/uxuxx/lib.art           необязательная библиотека Arturo
~/.config/uxuxx/AGENTS.md          глобальные инструкции
```

Windows использует `%APPDATA%\\uxuxx`.

## сборка

```sh
git clone https://github.com/uxuxx4/uxuxx.git
cd uxuxx
cargo build --release
./target/release/uxuxx --version
```

используются Rust, Tokio, Reqwest с rustls, Serde, Serde JSON и Futures Util. системный OpenSSL не нужен.

## безопасность

- telemetry и аналитики нет
- аккаунта uxuxx нет
- запросы идут напрямую на настроенный URL провайдера
- не отправляй ключи в issues и commits
- проверяй команды перед отключением подтверждений через `-y`

## помощь и лицензия

[GitHub Issues](https://github.com/uxuxx4/uxuxx/issues) · [Discussions](https://github.com/uxuxx4/uxuxx/discussions) · [MIT](LICENSE)
