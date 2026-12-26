# Catlog

A lightweight Mac app to browse, search and read your Claude Code, Codex and OpenCode session history across all projects. Find anything in any session, carry it on where you left off, and keep it on your own disk for as long as you like. Free, with nothing locked.

_Catlog was called Evertusk until v1.4. It is an independent project. It is not affiliated with or endorsed by Anthropic, OpenAI or OpenCode._

## Features

- Browse Claude Code, Codex and OpenCode sessions in one list, grouped by project folder, and search them all, including saved sessions that have expired
- Full conversation view: the agent's text, thinking, plans, recaps and every tool call with its input, output and screenshots
- See what the raw logs bury: mid-turn interrupts, the options you picked, published artifacts, fork lineage, `!` shell commands, subagent reports, hook failures and API errors
- Open any subagent or workflow agent's own transcript
- Changes tab with the diffs from every edit, including edits made through Bash and by subagents
- Session stats: tokens, tools, models and hooks, plus cost for Claude Code and OpenCode sessions (Codex records none)
- Save a session from Claude Code, Codex or OpenCode, with its helpers' transcripts, to keep a full copy on your disk. Bookmarking a message saves its session too, and one switch saves every new session for you
- Resume a session in Terminal or iTerm, in the folder it ran in
- Export to Markdown, whole or from any message onward
- Custom session names (from `/rename`), Cmd+F search, keyboard navigation, and night, day and bright themes

## Install

### macOS (pre-built)

Download the latest `.dmg` from [Releases](../../releases), open it, and drag **Catlog** to Applications.

If macOS shows "app is damaged", run this once:
```bash
xattr -cr /Applications/Catlog.app
```

Or use the install script:

```bash
curl -fsSL https://raw.githubusercontent.com/IMPrimph/claude-sessions/main/scripts/install.sh | bash
```

### Build from source

Requires [Node.js](https://nodejs.org/) (v18+) and [Rust](https://rustup.rs/).

```bash
git clone https://github.com/IMPrimph/claude-sessions.git
cd claude-sessions
./scripts/build.sh
```

## Development

```bash
npm install
npx tauri dev
npm run test:ui                        # UI regressions, in headless Chrome
python3 scripts/audit_transcripts.py   # what the app shows and exports vs your real transcripts
```

## How it works

Reads session data from `~/.claude/projects/`, `~/.codex/` and OpenCode's database (`~/.local/share/opencode/opencode.db`) — what Claude Code, Codex and OpenCode write locally. Nothing is uploaded; everything stays on your machine.

ChatGPT chats and Work with ChatGPT threads, which the ChatGPT desktop app lists beside Codex sessions, live on ChatGPT's servers rather than in those files. Catlog fetches your own from chatgpt.com, using the sign-in the ChatGPT app already saved, and keeps a copy in its archive folder. It never renews that sign-in. Turn it off in Settings.

## Support

Catlog is free, with nothing locked. If it saved you some time, you can [buy me a coffee](https://buymeacoffee.com/thehotpath).

## License

[FSL-1.1-MIT](LICENSE.md) (Functional Source License). You can read, run, and modify the code for any purpose except building a competing commercial product. Each release converts to the MIT license two years after it ships.

Bundled fonts and tool marks have their own licenses, listed in [public/licenses.txt](public/licenses.txt).
