# Catlog launch kit

Position: **find anything in any coding session, and keep the good ones for life.**

Don't post anything before the first Catlog release is out: the site's download link points to its file.

---

## 1. The one-liner

> **You solved this before. Catlog knows where.**
> Search every Claude Code, Codex, OpenCode and ChatGPT session from one free Mac app.

Short forms:
- Find anything in any coding session.
- Four tools. One shelf.
- Every session you've had with an agent, searchable, on your own disk.

## 2. What to show

A search landing on the exact message. Everyone who uses these tools daily has had the "I know I fixed this in some session" afternoon, so start there and let the search answer it.

1. Type a word you half remember. Results appear from Claude Code, Codex and ChatGPT together.
2. Open one. It lands on the message.
3. Press Resume. The session opens in Terminal, in the right folder.
4. End card: "You solved this before. Catlog knows where."

15 to 20 seconds, silent, captioned, 1200px wide, under 5MB. Record it on the demo sessions, never on real ones.

---

## 3. Show HN

**Title:** `Show HN: Catlog – search every Claude Code, Codex and ChatGPT session on your Mac`

**Body:**
```
I use Claude Code and Codex side by side all day, and I kept losing track of which one I'd
solved something in. So I built a small Mac app (Tauri, Rust, Svelte) that reads all of
them and puts the sessions in one searchable library, grouped by project folder.

- One search across every prompt and reply in Claude Code, Codex, OpenCode and the ChatGPT
  desktop app, opening on the exact message
- Resume: reopens a session in Terminal or iTerm, in the folder it ran in
- The whole session, readable: tool calls, subagents, every file changed, tokens and stats
- Save keeps a full copy in a folder you choose; one switch does it for every new session
- Export to Markdown from any message onward

No account and no server. It goes online to check for updates and to copy your own ChatGPT
threads, which you can switch off. Free, source available under FSL-1.1-MIT. It isn't signed
by Apple yet, so the first launch needs one Terminal command, which is on the page.

There's a working demo in the browser: [site]
Source: https://github.com/IMPrimph/claude-sessions

I'd like to know which tool you'd want on the shelf next.
```

Post Tuesday to Thursday, around 8 to 10am ET. Reply to every comment in the first two hours.

---

## 4. Reddit

**What works in these subs** (researched 2026-08-21):

| | r/ClaudeCode (~391k) | r/ClaudeAI (~1.1M) |
|---|---|---|
| Dominant posts | pain and anger, advice, "Built with Claude" shares | pain and anger, solution requests, self-promo (its own accepted category) |
| What wins | casual stories; "I got tired of X so I built Y" | practical, use-case-first builds; hype gets ignored |
| Self-promo | allowed, with the "Built with Claude" flair | allowed, but specific and practical |

A story beats a feature list. Write each post separately, say it's yours, and read the sub's rules first.

### r/ClaudeCode (flair: Built with Claude)

**Title:** `I kept re-solving things I'd already solved in an old session, so I built a search for all of them`

**Body:**
```
I'd remember fixing something, but not which project, which week, or whether it was Claude
Code or Codex. The answers were all on my disk as JSONL, just not in a form I could look through.

Catlog reads them and gives you one search over every prompt and reply. Open a result and you're
on the message. If you want to carry on, Resume reopens the session in Terminal, in the right folder.

It also shows what the raw logs bury: which files a run changed, what each subagent was asked, the
option you picked in a question, and which sessions were forked from which.

You can save a full copy of a session to your own disk, or export it as Markdown.

Free, no account, nothing uploaded. Mac only for now. There's a demo with made-up sessions you can
click around in before downloading: [site]

What would you want to search for that this doesn't cover?
```

### r/ClaudeAI

**Title:** `Free Mac app: search your Claude Code, Codex and ChatGPT sessions in one place`

**Body:**
```
If you move between Claude Code, Codex and ChatGPT, your history is in three places and none of
them search the others. Catlog puts them in one library on your Mac, grouped by project.

What I use it for most:
- finding the session where I solved something, by any phrase I remember
- checking which files an agent changed before I open a pull request
- exporting a session as Markdown to hand to a teammate or another agent
- keeping full copies of the ones I'll want again

No account, nothing uploaded, free. Demo in the browser: [site]
```

---

## 5. X / Twitter

1/ You solved this before. You just can't remember which session it was in. I built a free Mac app that can. [video]

2/ Catlog searches every prompt and reply in Claude Code, Codex, OpenCode and ChatGPT at once, and opens on the exact message.

3/ Press Resume and the session reopens in your terminal, in the folder it ran in.

4/ Save a full copy to your own disk, or export it as Markdown for a teammate or your next agent.

5/ No account, nothing uploaded, nothing locked. More tools are coming. [site]

---

## 6. Checklist

- [ ] First Catlog release published, and the download link on the site opens it.
- [ ] Site live at its new address, and the old address redirects to it.
- [ ] GitHub description, homepage and topics set: `claude-code`, `codex`, `opencode`, `tauri`, `developer-tools`.
- [ ] README picture shows the new design.
- [ ] Demo video recorded.
- [ ] Directories: AlternativeTo, Product Hunt, awesome lists for Claude Code and Codex, Tauri showcase.
- [ ] Homebrew: its own list has refused apps that aren't notarized since September 2026, so this needs signing first, or our own tap.

## 7. Keeping it honest

- Lead with finding things. The 30-day cleanup in Claude Code is a setting people can change, so it's a detail beside saving and never the headline.
- "Free, with nothing locked." No invented prices, user counts or quotes.
- Command output isn't searched, and cost is shown only for Claude Code and OpenCode. Say so if asked.
- Say "source available", not "open source".
- Don't imply that Anthropic, OpenAI or OpenCode endorse it.
- Other apps do parts of this. Be generous about them in comments.
