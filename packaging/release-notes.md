First public release of **Referee Forge** — adversarial peer review for your paper: a reviewer agent and an author agent argue over your manuscript and data, round by round, until an editor rules. ([中文说明](https://github.com/moyuwangzi/referee-forge/blob/main/README.zh-CN.md))

### Downloads

- `Referee_Forge-*-x86_64.AppImage` — the desktop app (and the CLI via `--cli`). `chmod +x` and run. x86-64 Linux, glibc ≥ 2.35 (Ubuntu 22.04+, Debian 12+, Fedora 36+, Arch…).
- `referee-forge-*-x86_64-linux.tar.gz` — the two plain binaries.
- `SHA256SUMS`

You also need at least one agent: Claude Code, Codex, Antigravity (agy) or pi installed and logged in — or an LLM API key (DeepSeek, Anthropic, OpenAI, Gemini, OpenRouter, Ollama, …).

### In this release

- Reviewer ⇄ author loop with re-review, issue tracking, diffs/latexdiff, and an editor's decision
- Agents: Claude Code, Codex, Antigravity, pi (sandboxed with bwrap), or any OpenAI-compatible / Anthropic API
- Data checks with Python; no fabricated results or citations
- Pause between rounds and instruct either side; early stop on stalemate or minor-only issues
- Interface in English, 简体中文, Español, Français, Русский; movable database
- Headless CLI
