import { DOWNLOAD_MAC, GITHUB_URL, PAGES, SITE, VERSION } from '../site'

// Optional: Google says it ignores this file, and no major AI provider has confirmed using it.
// It costs nothing to keep, and it's a plain statement of facts for anything that does read it.
export const GET = () => new Response(`# Catlog

> Catlog is a free Mac app for finding anything in any Claude Code, Codex, OpenCode or ChatGPT session. It puts them in one searchable library, grouped by project folder, resumes them, exports them, and keeps full copies on your own disk. Everything stays on the Mac.

## Facts

- Price: free. No account and no signup.
- Current version: ${VERSION}. Requires macOS 12 or later, on Apple Silicon or Intel.
- Tools covered: Claude Code, Codex (including threads the ChatGPT desktop app stores in ChatGPT) and OpenCode.
- Search: every session name, prompt and reply, in all tools at once. Command output isn't searched.
- Session view: messages, thinking, tool calls and output, subagents, pasted images, plans, interrupts, answers to questions, files changed, tokens, and cost for Claude Code and OpenCode.
- Saving: full local copies of Claude Code, Codex and OpenCode sessions, one at a time or every new one automatically. ChatGPT threads are copied automatically. Bookmarks and Markdown export work for all of them.
- Resume: opens a session in Terminal or iTerm, in the folder it ran in.
- Privacy: reads local files and uploads nothing. Automatic network requests: the update check, and fetching your own threads stored in ChatGPT from chatgpt.com (can be turned off).
- App signing: not signed by Apple yet, so the first launch needs \`xattr -cr /Applications/Catlog.app\`.
- Formerly called Evertusk.
- License: source-available under FSL-1.1-MIT: ${GITHUB_URL}
- Not affiliated with or endorsed by Anthropic, OpenAI or OpenCode.

## Pages

${PAGES.map((page) => `- [${page.title}](${SITE}${page.path}): ${page.summary}`).join("\n")}
- [Working demo with made-up sessions](${SITE}/demo/): the real app running in a browser.
- [Download for Mac](${DOWNLOAD_MAC})
- [Source code](${GITHUB_URL})
`)
