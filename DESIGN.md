---
name: Catlog
description: A library at night for your AI coding sessions.
colors:
  rail: "#000000"
  ground: "#000000"
  strong: "#f0b647"
  strong-hover: "#ffd983"
  onstrong: "#1c1202"
  focus: "#f0b647"
  glow: "#7d5714"
  mint: "#6fae7b"
  red: "#f08a78"
  wood: "#7a4d2a"
  wood-dark: "#472a14"
  lamplight: "rgba(255, 183, 82, 0.2)"
  case: "rgba(255, 170, 70, 0.13)"
  bg-app: "#000000"
  bg-sidebar: "#17110e"
  bg-panel: "#17110e"
  bg-elevated: "#2a1f19"
  bg-hover: "#211813"
  bg-selected: "#2a1f19"
  border: "#2d221c"
  border-strong: "#513f34"
  text-primary: "#fbf3e4"
  text-secondary: "#d3c8b6"
  text-muted: "#a39785"
  text-faint: "#a39785"
  accent: "#f0b647"
  accent-hover: "#ffd983"
  accent-bright: "#ffd983"
  accent-text: "#f5c362"
  accent-soft: "#33240c"
  on-accent: "#1c1202"
  accent-border: "rgba(240, 182, 71, 0.45)"
  tool-claude: "#f0946a"
  tool-codex: "#a9b3f7"
  tool-opencode: "#f09dbf"
  tool-chatgpt: "#74d2c4"
  danger: "#f08a78"
  danger-soft: "#331510"
  danger-border: "rgba(240, 138, 120, 0.4)"
  ok: "#8fd09b"
  ok-soft: "rgba(111, 174, 123, 0.15)"
  ok-border: "rgba(143, 208, 155, 0.4)"
  teal-text: "#74d2c4"
  inline-code-bg: "#2a1f19"
  inline-code-text: "#f3d3ae"
  interject-bg: "#33240c"
  bubble-user: "#33210f"
  overlay-scrim: "rgba(0, 0, 0, 0.72)"
  mark-bg: "#f0b647"
  mark-text: "#1c1202"
  code-bg: "#0d0a07"
  code-header-bg: "#1b1610"
  code-text: "#e6dccb"
  code-muted: "#9b8f7d"
  code-border: "#2d221c"
  code-hover: "rgba(255, 243, 222, 0.06)"
  code-danger: "#f39c8b"
  code-add: "#8fd09b"
  code-del: "#f39c8b"
  code-add-bg: "rgba(111, 174, 123, 0.15)"
  code-del-bg: "rgba(240, 120, 100, 0.15)"
  syn-keyword: "#f0946a"
  syn-string: "#8fd09b"
  syn-comment: "#9b8f7d"
  day-rail: "#f2f0ec"
  day-ground: "#fcfbf9"
  day-strong: "#1c150d"
  day-strong-hover: "#4a4136"
  day-onstrong: "#ffffff"
  day-focus: "#b8780f"
  day-glow: "#ffdb8a"
  day-mint: "#4f9661"
  day-red: "#b03a28"
  day-wood: "#c69260"
  day-wood-dark: "#a06f40"
  day-lamplight: "rgba(255, 190, 80, 0.3)"
  day-case: "rgba(240, 190, 110, 0.2)"
  day-bg-app: "#fcfbf9"
  day-bg-sidebar: "#f4f1eb"
  day-bg-panel: "#ffffff"
  day-bg-elevated: "#e9e5de"
  day-bg-hover: "#efece6"
  day-bg-selected: "#e9e5de"
  day-border: "#e4dfd6"
  day-border-strong: "#cbc3b6"
  day-text-primary: "#1c150d"
  day-text-secondary: "#4a4136"
  day-text-muted: "#6b6154"
  day-text-faint: "#6b6154"
  day-accent: "#dd9a1f"
  day-accent-hover: "#8a5200"
  day-accent-bright: "#8a5200"
  day-accent-text: "#7d5200"
  day-accent-soft: "#fbe9c4"
  day-accent-border: "rgba(184, 120, 15, 0.5)"
  day-tool-claude: "#a04420"
  day-tool-codex: "#434d9b"
  day-tool-opencode: "#8a3a5e"
  day-tool-chatgpt: "#1a665d"
  day-danger: "#b03a28"
  day-danger-soft: "#fbe6e1"
  day-danger-border: "rgba(176, 58, 40, 0.35)"
  day-ok: "#28693a"
  day-ok-soft: "rgba(79, 150, 97, 0.14)"
  day-ok-border: "rgba(40, 105, 58, 0.4)"
  day-teal-text: "#1a665d"
  day-inline-code-bg: "#efe9de"
  day-inline-code-text: "#6b3a12"
  day-interject-bg: "#fbe9c4"
  day-bubble-user: "#fdf0d3"
  day-overlay-scrim: "rgba(40, 28, 12, 0.45)"
  bright-rail: "#ffffff"
  bright-ground: "#ffffff"
  bright-bg-app: "#ffffff"
  bright-bg-sidebar: "#f7f5f1"
  bright-bg-panel: "#ffffff"
  bright-text-primary: "#000000"
  bright-text-secondary: "#2a241c"
  bright-text-muted: "#4d453a"
  bright-text-faint: "#4d453a"
  cloth-claude: "#a94a28"
  cloth-codex: "#38428a"
  cloth-opencode: "#8a3a5e"
  cloth-chatgpt: "#1d6f65"
---

# Design system: Catlog

The values above come from `src/theme.css`, which is the source of truth. Unprefixed is Night, the default; `day-` and `bright-` are the other two themes.

## The idea

A library at night. The room is true black, never grey-blue, and the life is in what stands in it: coloured cards and covers, a brass lamp, a ginger cat.

The metaphor stops where reading starts. **Every title is set left to right.** An earlier version drew sessions as book spines on shelves, with the titles sideways. It looked good and nobody could read it, so it's gone. Don't bring it back.

## What colour means

| Colour | Means |
|---|---|
| Clay, blue, plum, green cloth | Which tool: Claude Code, Codex, OpenCode, ChatGPT. Always beside the tool's logo or name |
| Amber | The lamp: the main button, where you are, your prompts, bookmarks, saved sessions, words a search matched |
| Green | It worked, or it's running |
| Red | It failed. Nothing else |

Colour never carries a meaning alone. Code keeps a dark surface in every theme.

## Type

- **Bricolage Grotesque 800** (`.big`) for page headings, card titles and names. Its width is pinned with `"opsz" 14`, because left alone it narrows as it grows.
- **Instrument Sans** for everything you read.
- **JetBrains Mono** for code, paths and commands.
- Nothing below 12px. Numbers that line up use tabular figures. Sentence case everywhere.

## Layout

Three panes under a title bar: the sidebar, the list, and the page. Side panes hide with ⌘1 and ⌘2. At 1000px and below the list and page share one space. Windows open at 1200×800 and go down to 800×600.

**The page with nothing open** answers "what was I doing?":
1. *Pick up where you left off*: two sessions, with the tool, the title, the project, your opening prompt, Resume and Read it. Sessions with more than one prompt come first, since a single prompt is often a script's.
2. *Recent projects*: one panel each, with its three latest sessions and a button for all of them.

A project's page swaps the second part for *This project so far*, because the list beside it already shows its sessions. *Saved* shows marked messages, saved sessions, and where the copies live.

**A session** opens with its name on the tool's tint and a strip of its steps, then tabs. Your prompts are amber-tinted and on the right; replies run plain on the left. Tool activity folds to one line, with the full record a click away. The column is at most 880px wide.

## Shapes and depth

Buttons 9px, panels and quotes 11 to 12px, coloured cards 14px, pills for filters. Panels are a warm near-black with a hairline. Shadows belong only to things that float: dialogs, tooltips, the update banner.

## The cat

Awake while a session is running, asleep otherwise. It sits on the edge of a card under the lamp, on Home and on a project's page. Never beside a conversation, where it would be in the way.

## Motion and access

The cat's eyes, the running dot and the 2px amber progress line are the only things that move on their own, and all stop under reduced motion. Loading always says in words what's happening, and an area never claims to be empty until the read has finished. Every control shows a visible focus ring.

## Browser limits

The app runs in the system's web view back to macOS 12, so no `color-mix`, container queries or popover API.
