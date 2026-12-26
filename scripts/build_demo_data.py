#!/usr/bin/env python3
"""Writes src/demoData.json, the made-up sessions behind the website's clickable demo.

Everything here is invented. The sessions are written as real transcripts in each tool's own
format and read by the app's real parser (the dump_sessions example), so the demo shows what
the app would show. Never paste real transcripts in: this ships to every visitor.

Run: npm run demo:data
"""
import base64
import json
import os
import re
import sqlite3
import subprocess
import tempfile
import uuid
from datetime import datetime, timedelta, timezone
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
# Timestamps are written relative to this, then moved to the visitor's "now" by demoBackend.ts.
ANCHOR = datetime(2026, 11, 2, 10, 0, tzinfo=timezone.utc)
CODE = "/Users/alex/code"
CLAUDE_MODEL = "claude-opus-5-5"
CODEX_MODEL = "gpt-6.1-sol"
SCREENSHOT = base64.b64encode((REPO / "scripts/demo-fixtures/pasted-screenshot.png").read_bytes()).decode()


def stable_id(name):
    return str(uuid.uuid5(uuid.NAMESPACE_URL, name))


def jsonl(entries):
    # Both tools write compact JSON, and the app's fast paths look for it.
    return "".join(json.dumps(entry, separators=(",", ":")) + "\n" for entry in entries)


def iso(moment):
    return moment.strftime("%Y-%m-%dT%H:%M:%S.000Z")


class Claude:
    """One Claude Code session, written line by line as ~/.claude/projects stores it."""

    def __init__(self, name, project, branch, ago, title, forked_from=None):
        self.id, self.project, self.branch, self.clock = stable_id(name), project, branch, ANCHOR - ago
        self.lines, self.calls, self.parent, self.forked_from = [], 0, None, forked_from
        self.agents = []
        self.line({"type": "ai-title", "aiTitle": title, "sessionId": self.id})

    def line(self, entry):
        self.lines.append(entry)

    def stamp(self, seconds):
        self.clock += timedelta(seconds=seconds)
        return iso(self.clock)

    def entry(self, kind, message, seconds, **extra):
        uid = stable_id(f"{self.id}-{len(self.lines)}")
        entry = {"type": kind, "uuid": uid, "parentUuid": self.parent, "sessionId": self.id, "cwd": f"{CODE}/{self.project}",
                 "gitBranch": self.branch, "version": "3.1.0", "timestamp": self.stamp(seconds), "message": message, **extra}
        if self.forked_from:
            entry["forkedFrom"] = {"sessionId": self.forked_from, "messageUuid": uid}
        self.parent = uid
        self.line(entry)
        return self

    def you(self, text, image=False, seconds=40):
        content = [{"type": "text", "text": text}]
        if image:
            content.insert(0, {"type": "image", "source": {"type": "base64", "media_type": "image/png", "data": SCREENSHOT}})
            content[1]["text"] = "[Image #1] " + text
        return self.entry("user", {"role": "user", "content": content}, seconds)

    def says(self, text, seconds=14, thinking=None):
        content = [{"type": "text", "text": text}]
        if thinking:
            content.insert(0, {"type": "thinking", "thinking": thinking, "signature": "demo"})
        return self.assistant(content, seconds)

    def assistant(self, content, seconds):
        self.calls += 1
        usage = {"input_tokens": 900, "output_tokens": 240 + 60 * len(content), "cache_read_input_tokens": 18000 + 2500 * self.calls, "cache_creation_input_tokens": 400}
        return self.entry("assistant", {"role": "assistant", "id": f"msg_{self.id[:8]}_{self.calls}", "model": CLAUDE_MODEL, "content": content, "usage": usage}, seconds, requestId=f"req_{self.id[:8]}_{self.calls}")

    def tool(self, name, tool_input, result, seconds=9, is_error=False, **tool_use_result):
        self.calls += 1
        call_id = f"toolu_{self.id[:8]}_{self.calls}"
        self.assistant([{"type": "tool_use", "id": call_id, "name": name, "input": tool_input}], seconds)
        extra = {"toolUseResult": tool_use_result} if tool_use_result else {}
        return self.entry("user", {"role": "user", "content": [{"type": "tool_result", "tool_use_id": call_id, "content": result, "is_error": is_error}]}, 3, **extra)

    def read(self, path, body):
        return self.tool("Read", {"file_path": f"{CODE}/{self.project}/{path}"}, body)

    def bash(self, command, output, is_error=False):
        return self.tool("Bash", {"command": command, "description": ""}, output, is_error=is_error)

    def edit(self, path, old, new):
        return self.tool("Edit", {"file_path": f"{CODE}/{self.project}/{path}", "old_string": old, "new_string": new}, f"The file {path} has been updated.")

    def write(self, path, body):
        return self.tool("Write", {"file_path": f"{CODE}/{self.project}/{path}", "content": body}, f"File created at {path}.")

    def stopped(self):
        return self.entry("user", {"role": "user", "content": [{"type": "text", "text": "[Request interrupted by user]"}]}, 5)

    def asks(self, question, header, options, chosen, seconds=30):
        offered = [{"label": label, "description": detail} for label, detail in options]
        questions = [{"question": question, "header": header, "multiSelect": False, "options": offered}]
        return self.tool("AskUserQuestion", {"questions": questions}, f'User answered: "{chosen}"', seconds=seconds, questions=questions, answers={question: chosen})

    def agent(self, description, agent_type, prompt, findings, steps):
        agent_id = stable_id(f"{self.id}-agent-{description}")[:17].replace("-", "")
        self.tool("Agent", {"description": description, "subagent_type": agent_type, "prompt": prompt}, findings, seconds=70,
                  agentId=agent_id, status="completed", totalToolUseCount=len(steps), totalTokens=18400, totalDurationMs=64000, content=[{"type": "text", "text": findings}])
        child = Claude(f"{self.id}-child-{agent_id}", self.project, self.branch, ANCHOR - self.clock + timedelta(seconds=70), description)
        child.lines = []
        child.id = self.id
        child.you(prompt, seconds=0)
        for command, output in steps:
            child.bash(command, output)
        child.says(findings)
        for entry in child.lines:
            entry["isSidechain"] = True
            entry["agentId"] = agent_id
        self.agents.append((agent_id, agent_type, description, child.lines))
        return self

    def write_to(self, home):
        folder = home / ".claude/projects" / re.sub(r"[^A-Za-z0-9]", "-", f"{CODE}/{self.project}")
        folder.mkdir(parents=True, exist_ok=True)
        path = folder / f"{self.id}.jsonl"
        path.write_text(jsonl(self.lines))
        for agent_id, agent_type, description, lines in self.agents:
            agents = folder / self.id / "subagents"
            agents.mkdir(parents=True, exist_ok=True)
            (agents / f"agent-{agent_id}.jsonl").write_text(jsonl(lines))
            (agents / f"agent-{agent_id}.meta.json").write_text(json.dumps({"agentType": agent_type, "description": description}))
        return path


class Codex:
    """One Codex session, written as a rollout under ~/.codex/sessions."""

    def __init__(self, name, project, branch, ago, title=None):
        self.id, self.clock, self.calls, self.tokens = stable_id(name), ANCHOR - ago, 0, 16000
        self.title = title
        self.started = self.clock
        self.lines = []
        self.line("session_meta", {"id": self.id, "cwd": f"{CODE}/{project}", "git": {"branch": branch}, "source": "cli", "cli_version": "0.80.0", "timestamp": iso(self.clock)}, 0)
        self.line("turn_context", {"cwd": f"{CODE}/{project}", "model": CODEX_MODEL}, 0)

    def line(self, kind, payload, seconds):
        self.clock += timedelta(seconds=seconds)
        self.lines.append({"timestamp": iso(self.clock), "type": kind, "payload": payload})
        return self

    def item(self, kind, content, seconds):
        self.calls += 1
        return self.line("event_msg", {"type": "item_completed", "item": {"type": kind, "id": f"item_{self.calls}", "content": content}}, seconds)

    def you(self, text, seconds=30):
        return self.item("UserMessage", [{"type": "text", "text": text}], seconds)

    def says(self, text, seconds=12):
        self.item("AgentMessage", [{"type": "Text", "text": text}], seconds)
        self.tokens += 3100
        return self.line("event_msg", {"type": "token_count", "info": {"total_token_usage": {"input_tokens": self.tokens, "cached_input_tokens": self.tokens // 2, "output_tokens": self.tokens // 12, "reasoning_output_tokens": 400, "total_tokens": self.tokens + self.tokens // 12}}}, 0)

    def shell(self, command, output):
        self.calls += 1
        call_id = f"call_{self.calls}"
        self.line("response_item", {"type": "function_call", "name": "exec_command", "call_id": call_id, "arguments": json.dumps({"cmd": command})}, 8)
        return self.line("response_item", {"type": "function_call_output", "call_id": call_id, "output": output}, 3)

    def patch(self, patch_text):
        self.calls += 1
        call_id = f"call_{self.calls}"
        self.line("response_item", {"type": "custom_tool_call", "name": "apply_patch", "call_id": call_id, "input": patch_text}, 10)
        return self.line("response_item", {"type": "custom_tool_call_output", "call_id": call_id, "output": "Done"}, 2)

    def plan(self, steps):
        self.calls += 1
        call_id = f"call_{self.calls}"
        self.line("response_item", {"type": "function_call", "name": "update_plan", "call_id": call_id, "arguments": json.dumps({"plan": [{"step": step, "status": status} for step, status in steps]})}, 5)
        return self.line("response_item", {"type": "function_call_output", "call_id": call_id, "output": "Plan updated"}, 1)

    def write_to(self, home):
        moment = self.started
        folder = home / ".codex/sessions" / moment.strftime("%Y/%m/%d")
        folder.mkdir(parents=True, exist_ok=True)
        path = folder / f"rollout-{moment.strftime('%Y-%m-%dT%H-%M-%S')}-{self.id}.jsonl"
        path.write_text(jsonl(self.lines))
        if self.title:
            with (home / ".codex/session_index.jsonl").open("a") as index:
                index.write(jsonl([{"id": self.id, "thread_name": self.title}]))
        return path


class ChatGPT(Codex):
    """A thread stored in ChatGPT. The app turns these into the same events as a Codex session, so
    here one is a rollout that `main` marks as ChatGPT's."""


class OpenCode:
    """One OpenCode session, as rows in its database."""

    def __init__(self, name, project, ago, title, model):
        self.id = "ses_" + stable_id(name).replace("-", "")[:20]
        self.project, self.title, self.model, self.clock = project, title, model, ANCHOR - ago
        self.started, self.rows, self.parts = self.clock, [], []

    def millis(self, seconds=0):
        self.clock += timedelta(seconds=seconds)
        return int(self.clock.timestamp() * 1000)

    def you(self, text, seconds=30):
        self.rows.append(("user", self.millis(seconds), {"text": text}))
        return self

    def tool(self, name, tool_input, output):
        self.parts.append({"type": "tool", "id": f"call_{len(self.rows)}_{len(self.parts)}", "name": name,
                           "state": {"status": "completed", "input": tool_input, "content": [{"type": "text", "text": output}], "metadata": {"exit": 0}}})
        return self

    def shell(self, command, output):
        return self.tool("bash", {"command": command}, output)

    def edit(self, path, old, new):
        return self.tool("edit", {"filePath": f"{CODE}/{self.project}/{path}", "oldString": old, "newString": new}, "Edited")

    def says(self, text, seconds=20):
        created = self.millis(seconds)
        content, self.parts = [*self.parts, {"type": "text", "text": text}], []
        self.rows.append(("assistant", created, {"model": {"providerID": "opencode", "id": self.model}, "time": {"created": created, "completed": created + 9000}, "cost": 0.0041 * len(content),
                          "tokens": {"input": 5200, "output": 380 * len(content), "reasoning": 90, "cache": {"read": 9400, "write": 800}}, "content": content}))
        return self

    def write_to(self, home):
        path = home / ".local/share/opencode/opencode.db"
        path.parent.mkdir(parents=True, exist_ok=True)
        with sqlite3.connect(path) as database:
            database.execute("create table if not exists session_v2 (id text primary key, parent_id text, title text, agent text, directory text, time_created integer, time_updated integer, time_archived integer)")
            database.execute("create table if not exists session_message (id text primary key, session_id text, type text, seq integer, time_created integer, data text)")
            database.execute("insert into session_v2 values (?, null, ?, 'build', ?, ?, ?, null)", (self.id, self.title, f"{CODE}/{self.project}", int(self.started.timestamp() * 1000), self.millis()))
            for sequence, (kind, created, data) in enumerate(self.rows):
                database.execute("insert into session_message values (?, ?, ?, ?, ?, ?)", (f"msg_{self.id}_{sequence}", self.id, kind, sequence, created, json.dumps({"time": {"created": created}, **data})))
        return Path(f"{path}#{self.id}")


WEBHOOK = """export async function handlePaymentWebhook(event: PaymentEvent) {
  const order = await orders.findByPaymentId(event.paymentId);
  await ledger.recordCharge(order.id, event.amount);
  await orders.markPaid(order.id);
}
"""
FIXED = """export async function handlePaymentWebhook(event: PaymentEvent) {
  const firstDelivery = await webhookEvents.claim(event.id);
  if (!firstDelivery) return;
  const order = await orders.findByPaymentId(event.paymentId);
  await ledger.recordCharge(order.id, event.amount);
  await orders.markPaid(order.id);
}
"""


def double_charge():
    session = Claude("double-charge", "checkout-api", "fix/double-charge", timedelta(days=1, hours=2), "Fix double charge on webhook retry")
    session.you("Customers are getting charged twice on some orders. This one came in from support. Can you find out why?", image=True)
    session.says("The screenshot shows the same payment recorded again 30 seconds later, on a webhook retry. I'll start with the handler.", thinking="Same amount, 30 seconds apart, on a retry. That points at a webhook handler that isn't idempotent.")
    session.read("src/webhooks/payment.ts", WEBHOOK)
    session.bash("grep -rn 'recordCharge' src/ | head", "src/webhooks/payment.ts:3:  await ledger.recordCharge(order.id, event.amount);\nsrc/ledger/index.ts:18:export async function recordCharge(orderId: string, amount: number) {")
    session.agent("Check how often retries double-charged", "Explore", "Look through the last 90 days of webhook logs in ./logs and count orders with more than one recordCharge for one payment.", "Found 37 orders in 90 days with a duplicate charge. Every one had a retry within 60 seconds of a slow database write.", [
        ("ls logs | wc -l", "90"),
        ("grep -h 'recordCharge' logs/* | sort | uniq -d | wc -l", "37"),
    ])
    session.says("Found it. Nothing stops a retried webhook from recording the charge again: when the handler takes too long, the provider sends the event again and `recordCharge` runs twice. That's 37 orders in the last 90 days.\n\nI'll wrap the charge and the status update in a transaction so a retry...")
    session.stopped()
    session.you("wait, a transaction won't help here. the retry arrives after the first one has committed", seconds=12)
    session.says("You're right. A transaction only protects a single delivery, and these are two separate deliveries. The fix has to recognise an event it has already handled.")
    session.asks("How should the handler recognise an event it has already processed?", "Dedupe", [
        ("Table of processed event IDs (Recommended)", "Insert the event ID first. A unique index rejects a repeat, even when two deliveries race."),
        ("Check the order's status", "Skip if the order is already paid. Simple, but two racing deliveries can both pass the check."),
        ("Redis lock", "Fast, but the record disappears when the key expires."),
    ], "Table of processed event IDs (Recommended)")
    session.write("migrations/0042_webhook_events.sql", "CREATE TABLE webhook_events (\n  id TEXT PRIMARY KEY,\n  received_at TIMESTAMPTZ NOT NULL DEFAULT now()\n);\n")
    session.edit("src/webhooks/payment.ts", "  const order = await orders.findByPaymentId(event.paymentId);", "  const firstDelivery = await webhookEvents.claim(event.id);\n  if (!firstDelivery) return;\n  const order = await orders.findByPaymentId(event.paymentId);")
    session.write("src/webhooks/payment.test.ts", "it('charges once when the same event arrives twice', async () => {\n  await handlePaymentWebhook(event);\n  await handlePaymentWebhook(event);\n  expect(await ledger.chargesFor(order.id)).toHaveLength(1);\n});\n")
    session.bash("npm test -- webhooks", "PASS src/webhooks/payment.test.ts\n  ✓ charges once when the same event arrives twice (41 ms)\n  ✓ still charges a new event (12 ms)\n\nTests: 2 passed, 2 total")
    session.you("nice. write up the refund list so support can work through it", seconds=60)
    session.tool("Artifact", {"file_path": "reports/refunds.html"}, "Published.", url="https://claude.ai/artifact/refund-list-demo", title="Orders to refund", path="reports/refunds.html")
    session.says("Published a page with the 37 orders, what each customer was overcharged, and $1,813 to refund in total.\n\n| What | Result |\n|---|---|\n| Cause | Retried webhooks recorded the charge again |\n| Fix | Each event ID is claimed once, enforced by a unique index |\n| Test | Same event twice charges once: passing |\n| Refunds | 37 orders, $1,813 |\n\nOne thing to watch: the migration has to go out before the code, or the handler will fail on the missing table.")
    return session


def idempotency_fork(parent):
    session = Claude("idempotency-fork", "checkout-api", "fix/double-charge-redis", timedelta(hours=18), "Try the same fix with a Redis lock", forked_from=parent.id)
    session.lines.extend(json.loads(json.dumps(entry)) for entry in parent.lines[1:9])
    for entry in session.lines[1:]:
        entry["forkedFrom"] = {"sessionId": parent.id, "messageUuid": entry["uuid"]}
    session.forked_from = None
    session.parent = session.lines[-1]["uuid"]
    session.clock = ANCHOR - timedelta(hours=18)
    session.you("before we commit to a table, how would this look with a redis lock instead?")
    session.says("It would be less code, but it's a weaker guarantee: once the key expires, a late retry gets through. Providers can retry for up to three days, so the key would have to live that long. I'd stay with the table.")
    return session


def retry_review():
    session = Codex("retry-review", "checkout-api", "fix/double-charge", timedelta(hours=20))
    session.you("Review the double-charge fix on this branch. Tell me anything that could still charge someone twice.")
    session.plan([("Read the diff", "completed"), ("Trace concurrent deliveries", "completed"), ("Run the tests", "completed")])
    session.shell("git diff main --stat", " migrations/0042_webhook_events.sql |  4 ++++\n src/webhooks/payment.test.ts       |  5 +++++\n src/webhooks/payment.ts            |  2 ++\n 3 files changed, 11 insertions(+)")
    session.shell("npm test -- webhooks", "Tests: 2 passed, 2 total")
    session.says("The core fix is sound: the unique index settles a race between two deliveries. There's one real gap. `claim` commits before the charge runs, so if the process dies between them, the retry sees the event as handled and the customer is never charged. Claim and charge should share a transaction.")
    session.you("Fix that")
    session.patch("*** Begin Patch\n*** Update File: src/webhooks/payment.ts\n@@\n-  const firstDelivery = await webhookEvents.claim(event.id);\n-  if (!firstDelivery) return;\n+  await db.transaction(async (transaction) => {\n+    const firstDelivery = await webhookEvents.claim(event.id, transaction);\n+    if (!firstDelivery) return;\n*** End Patch")
    session.shell("npm test -- webhooks", "Tests: 3 passed, 3 total")
    session.says("Done. The claim and the charge now commit together, and I added a test that crashes between them. All 3 tests pass.")
    return session


def pricing_page():
    session = Claude("pricing-page", "marketing-site", "main", timedelta(minutes=48), "Rebuild the pricing page")
    session.you("The pricing page looks dated and the annual toggle is broken on mobile. Rebuild it, keep the same three plans.")
    session.read("src/pages/pricing.astro", "<PricingTable plans={plans} />")
    session.says("The toggle breaks because it relies on hover, which phones don't have. I'll make it a real switch and stack the plans on small screens.")
    session.edit("src/components/PricingTable.astro", '<div class="toggle" onmouseover={showAnnual}>', '<button role="switch" aria-checked={annual} onclick={toggleAnnual}>')
    session.bash("npm run build", "Completed in 2.1s. 14 pages built.")
    session.you("make annual the default", seconds=25)
    session.edit("src/components/PricingTable.astro", "let annual = false;", "let annual = true;")
    session.says("Annual is now the default. The build passes and I checked the switch at phone width.")
    return session


def hero_jump():
    session = Codex("hero-jump", "marketing-site", "main", timedelta(days=3, hours=4))
    session.you("The hero image makes the page jump as it loads. Find out why.")
    session.shell("grep -n '<img' src/components/Hero.astro", '12:  <img src="/hero.webp" alt="" />')
    session.says("The image has no width or height, so the browser leaves no room for it until it loads. Adding its real size fixes the jump.")
    session.patch('*** Begin Patch\n*** Update File: src/components/Hero.astro\n@@\n-  <img src="/hero.webp" alt="" />\n+  <img src="/hero.webp" alt="" width="1600" height="900" />\n*** End Patch')
    session.says("Fixed. The layout shift score on the home page went from 0.21 to 0.01.")
    return session


def flaky_login():
    session = Claude("flaky-login", "mobile-app", "main", timedelta(days=6), "Why does login fail on slow networks")
    session.you("Login fails about one time in five on the train. Works fine at home.")
    session.read("src/auth/session.ts", "const response = await fetch(LOGIN_URL, { signal: AbortSignal.timeout(3000) });")
    session.says("There's a 3 second timeout on login, and a slow connection regularly takes longer than that. On top of that, a timeout shows up as \"wrong password\".")
    session.edit("src/auth/session.ts", "AbortSignal.timeout(3000)", "AbortSignal.timeout(15000)")
    session.says("I raised the timeout to 15 seconds and gave timeouts their own message, so people aren't told their password is wrong.")
    return session


def push_tokens():
    session = Codex("push-tokens", "mobile-app", "release/4.2", timedelta(days=9))
    session.you("Push notifications stopped arriving after the 4.2 update. Why?")
    session.shell("git log --oneline -5 -- src/notifications", "a41f09c Move token storage to secure store\n19be2d1 Bump notification library")
    session.says("Commit a41f09c moved where the device token is stored, but nothing copies the old value across, so upgraded phones have no token and never register again.")
    return session


def shell_aliases():
    session = Claude("shell-aliases", "dotfiles", "main", timedelta(days=12), "Clean up zsh startup time")
    session.you("My terminal takes 2 seconds to open. Fix it.")
    session.bash("zsh -i -c 'zprof' | head -4", "1)  nvm_load   1412.20ms  71%\n2)  compinit    388.02ms  19%")
    session.says("Loading nvm is 71% of it. I'll load it the first time you use node instead of at every startup.")
    session.edit(".zshrc", 'source "$NVM_DIR/nvm.sh"', 'nvm() { unset -f nvm; source "$NVM_DIR/nvm.sh"; nvm "$@"; }')
    session.says("Your terminal now opens in 0.3 seconds.")
    return session


def old_migration():
    """Saved in the demo, and gone from Claude Code's own history: what saving is for."""
    session = Claude("old-migration", "checkout-api", "main", timedelta(days=47), "Move invoices to the new schema without downtime")
    session.you("We need to split invoices into invoices and line_items without taking checkout down. How would you do it?")
    session.says("In four steps, each safe to roll back:\n\n1. Add the new table, and write to both.\n2. Copy old rows across in small batches.\n3. Compare the two for a week, then switch reads.\n4. Stop writing to the old columns and drop them.")
    session.bash("psql -c 'select count(*) from invoices'", " count\n--------\n 412907")
    session.says("At 412,907 rows, batches of 5,000 take about 20 minutes, and checkout won't notice. I've written the backfill script.")
    return session


def nightly_export():
    """The one that's running while you look around."""
    session = Claude("nightly-export", "data-pipeline", "fix/export-memory", timedelta(minutes=6), "Nightly export runs out of memory")
    session.you("The nightly export got killed again at 3am. It's the big customers. Can it stop loading everything at once?")
    session.bash("grep -h 'Killed' logs/export/*.log | tail -3", "03:12:44 export[991] Killed (rss 15.8 GB)\n03:11:02 export[874] Killed (rss 15.7 GB)\n03:14:20 export[902] Killed (rss 15.9 GB)")
    session.read("jobs/export.py", "rows = list(cursor.fetchall())\nwriter.write_table(to_table(rows))")
    session.says("`fetchall` pulls every row into memory before writing any of them. I'll read 50,000 rows at a time and write each batch as it arrives.")
    session.edit("jobs/export.py", "rows = list(cursor.fetchall())\nwriter.write_table(to_table(rows))", "while rows := cursor.fetchmany(50_000):\n    writer.write_table(to_table(rows))")
    session.bash("python -m jobs.export --customer largest --dry-run", "peak rss 412 MB\nrows 48,220,113")
    session.says("Peak memory went from 15.8 GB to 412 MB on the largest customer. I'm running the full set against staging now.")
    return session


def rate_limit():
    session = Claude("rate-limit", "checkout-api", "feat/rate-limit", timedelta(days=5, hours=3), "Rate limit the public API")
    session.you("Someone is hammering /v1/orders. Add a rate limit per API key, and make sure the error tells people when to retry.")
    session.read("src/http/middleware.ts", "export const middleware = [requestId, authenticate, parseBody];")
    session.write("src/http/rate-limit.ts", "export async function rateLimit(request: Request, next: Next) {\n  const { allowed, retryAfter } = await limiter.take(request.apiKey);\n  if (!allowed) return tooManyRequests(retryAfter);\n  return next(request);\n}\n")
    session.edit("src/http/middleware.ts", "authenticate, parseBody", "authenticate, rateLimit, parseBody")
    session.bash("npm test -- rate-limit", "FAIL src/http/rate-limit.test.ts\n  ✕ sends Retry-After in whole seconds (18 ms)\n    Expected: 2, received: 1.62", is_error=True)
    session.edit("src/http/rate-limit.ts", "tooManyRequests(retryAfter)", "tooManyRequests(Math.ceil(retryAfter))")
    session.bash("npm test -- rate-limit", "Tests: 4 passed, 4 total")
    session.says("Each API key now gets 100 requests a minute. Past that, the reply is a 429 with a `Retry-After` header in whole seconds. All 4 tests pass.")
    return session


def offline_drafts():
    session = Claude("offline-drafts", "mobile-app", "fix/drafts", timedelta(days=10, hours=5), "Offline drafts keep disappearing")
    session.you("Two people lost a draft after going through a tunnel. Where do they go?")
    session.bash("grep -rn 'clearDrafts' src", "src/sync/queue.ts:41:    await clearDrafts();")
    session.read("src/sync/queue.ts", "try {\n  await upload(drafts);\n} finally {\n  await clearDrafts();\n}")
    session.says("Drafts are cleared in a `finally`, so they go whether or not the upload worked.")
    session.edit("src/sync/queue.ts", "} finally {\n  await clearDrafts();\n}", "  await clearDrafts();\n} catch (uploadError) {\n  await retryLater(uploadError);\n}")
    session.says("Drafts are only cleared after the server confirms them. A failed upload keeps them and tries again when the connection returns.")
    return session


def focus_rings():
    session = Claude("focus-rings", "design-system", "main", timedelta(days=2, hours=6), "Focus rings vanish in high contrast mode")
    session.you("In Windows high contrast mode you can't see which button is focused.")
    session.read("src/button.css", ".button:focus-visible { outline: none; box-shadow: 0 0 0 2px var(--ring); }")
    session.says("High contrast mode drops shadows, and the ring is a shadow. A transparent outline fixes it: invisible normally, and that mode paints it in.")
    session.edit("src/button.css", "outline: none;", "outline: 2px solid transparent;")
    session.says("Fixed in the button and the seven other components that used the same pattern.")
    return session


def spacing_tokens():
    session = Claude("spacing-tokens", "design-system", "main", timedelta(days=19), "One scale for spacing and type")
    session.you("We have 41 different padding values. Get us to one scale.")
    session.bash("grep -rhoE 'padding: [0-9]+px' src | sort | uniq -c | sort -rn | head -4", "  88 padding: 16px\n  61 padding: 8px\n  40 padding: 12px\n  22 padding: 15px")
    session.says("Eight steps cover 94% of what's there. The rest are one-pixel differences like 15px and 17px, which nobody chose on purpose.")
    session.write("src/tokens/space.css", ":root {\n  --space-1: 4px;\n  --space-2: 8px;\n  --space-3: 12px;\n  --space-4: 16px;\n}\n")
    session.says("The scale is in, and 212 values now use it.")
    return session


def loader_dedupe():
    session = Codex("loader-dedupe", "data-pipeline", "main", timedelta(days=3, hours=1), "Drop duplicate events in the loader")
    session.you("Daily active users jumped 9% overnight and I don't believe it.")
    session.shell("psql -c 'select count(*), count(distinct event_id) from events_today'", "  count  |  count\n---------+---------\n 2180443 | 1998210")
    session.says("Your instinct is right: 182,233 events were loaded twice. The loader restarted at 02:10 and read the last file again.")
    session.patch("*** Begin Patch\n*** Update File: jobs/load.sql\n@@\n-insert into events select * from staging;\n+insert into events select * from staging on conflict (event_id) do nothing;\n*** End Patch")
    session.says("Repeats are now ignored by event ID. Daily active users are up 0.4%, not 9%.")
    return session


def icon_build():
    session = Codex("icon-build", "design-system", "feat/icons", timedelta(days=7, hours=2), "Build every icon from one source file")
    session.you("Designers export 60 icons by hand every time. Can the build do it?")
    session.shell("ls icons | wc -l", "61")
    session.patch("*** Begin Patch\n*** Add File: scripts/icons.mjs\n+import { optimize } from 'svgo';\n+for (const icon of await readSprite('icons.svg')) await writeIcon(icon.name, optimize(icon.svg).data);\n*** End Patch")
    session.shell("node scripts/icons.mjs", "61 icons written, 38% smaller")
    session.says("One command now writes all 61 icons from a single file. They came out 38% smaller too.")
    return session


def vim_theme():
    session = Codex("vim-theme", "dotfiles", "main", timedelta(days=20), "Match the vim and terminal colors")
    session.you("Vim and my terminal have slightly different blacks and it's driving me mad.")
    session.shell("grep -rn 'background' .vimrc .config/ghostty/config", ".vimrc:12:set background=dark\n.config/ghostty/config:3:background = 000000")
    session.patch("*** Begin Patch\n*** Update File: .vimrc\n@@\n-set background=dark\n+set background=dark\n+highlight Normal guibg=NONE ctermbg=NONE\n*** End Patch")
    session.says("Vim no longer paints its own background, so the terminal's black shows through. They can't drift apart now.")
    return session


def support_note():
    session = ChatGPT("support-note", "checkout-api", "main", timedelta(days=1, hours=1), "Explain the double charge to support")
    session.you("Explain to a support team, in four sentences and no jargon, why some customers were charged twice and why it can't happen again.")
    session.says("When someone pays, our payment provider sends us a message to confirm it. If we're slow to answer, they send the same message again, and we were treating the second one as a new payment. We now keep a list of messages we've already handled and ignore repeats. Everyone affected is on the refund list, and nobody needs to contact us to get their money back.")
    session.you("Good. Now a one-line version for the status page")
    session.says("Some customers were charged twice for one order. The cause is fixed, and refunds are on their way.")
    return session


def tier_names():
    session = ChatGPT("tier-names", "marketing-site", "main", timedelta(days=2, hours=2), "Names for the pricing tiers")
    session.you("We have Basic, Pro and Enterprise. Everyone does. Suggest names that say who each plan is for.")
    session.says("Name them after the size of the job:\n\n- **Solo**, for one person\n- **Team**, for a group that shares work\n- **Company**, for when security and billing get involved\n\nPeople can pick theirs without reading the table.")
    return session


def warehouse_plan():
    session = ChatGPT("warehouse-plan", "data-pipeline", "main", timedelta(days=15), "Plan the warehouse move")
    session.you("We're moving 4 TB from Redshift to BigQuery. What order should I do it in, and what usually goes wrong?")
    session.says("Move the tables nothing else reads first, then work inwards.\n\n1. Copy the raw tables and compare row counts.\n2. Run both warehouses side by side for two weeks.\n3. Point dashboards across one team at a time.\n4. Keep the old one read-only for a month.\n\nWhat usually goes wrong is dates: the two treat time zones differently, so compare daily totals and not only counts.")
    return session


def orders_query():
    session = OpenCode("orders-query", "checkout-api", timedelta(days=2, hours=8), "Speed up the orders list", "deepseek-v4.1-flash")
    session.you("The orders page takes 4 seconds for big shops. Which query is it?")
    session.shell("psql -c 'explain analyze select * from orders where shop_id = 88 order by created_at desc limit 50'", "Seq Scan on orders (actual time=0.02..3811.40 rows=50)")
    session.says("There's no index on shop and date together, so it reads the whole table and sorts it.")
    session.you("add it")
    session.tool("write", {"filePath": f"{CODE}/checkout-api/migrations/0043_orders_index.sql", "content": "create index concurrently orders_shop_created on orders (shop_id, created_at desc);\n"}, "Wrote file")
    session.says("The same query now takes 3 ms. The index builds concurrently, so it won't block orders while it runs.")
    return session


def release_notes():
    session = OpenCode("release-notes", "mobile-app", timedelta(days=4, hours=6), "Write the 4.2 release notes", "kimi-k3")
    session.you("Write release notes for 4.2 from the commits. Plain words, nothing internal.")
    session.shell("git log --oneline v4.1..v4.2 | wc -l", "63")
    session.says("**What's new in 4.2**\n\n- Drafts survive a lost connection\n- Sign in with a passkey\n- Photos upload twice as fast\n\nI left out 48 commits that nobody outside the team would notice.")
    return session


def date_library():
    session = OpenCode("date-library", "marketing-site", timedelta(days=8, hours=3), "Remove the date library", "glm-5.2")
    session.you("We ship 70 KB of date library to print one date. Get rid of it.")
    session.shell("grep -rln 'dayjs' src", "src/components/PostDate.astro")
    session.edit("src/components/PostDate.astro", "dayjs(post.date).format('D MMMM YYYY')", "new Intl.DateTimeFormat('en-GB', { dateStyle: 'long' }).format(post.date)")
    session.shell("npm remove dayjs && npm run build", "Completed in 1.9s. 14 pages built.")
    session.says("Gone. The browser formats dates by itself, and it was only used in one place.")
    return session


def august_backfill():
    session = OpenCode("august-backfill", "data-pipeline", timedelta(days=11, hours=2), "Backfill the missing August days", "deepseek-v4.1-flash")
    session.you("August 9 to 12 are empty in the revenue table. Fill them without touching the days around them.")
    session.shell("python -m jobs.revenue --from 2026-08-09 --to 2026-08-12 --dry-run", "4 partitions, 118,402 rows, 0 outside the range")
    session.says("The dry run writes exactly those four days. Running it for real.")
    session.shell("python -m jobs.revenue --from 2026-08-09 --to 2026-08-12", "4 partitions written")
    session.says("All four days are filled, and the totals either side haven't changed.")
    return session


def git_aliases():
    session = OpenCode("git-aliases", "dotfiles", timedelta(days=26), "Keep only the git aliases I use", "kimi-k3")
    session.you("I have about 50 git aliases. Work out which ones I use and delete the rest.")
    session.shell("grep -oE '^git [a-z]+' ~/.zsh_history | sort | uniq -c | sort -rn | head -3", " 812 git st\n 640 git co\n 377 git lg")
    session.says("You use nine. I kept those and moved the rest to `.gitaliases.old` in case one is missed.")
    return session


def main():
    double = double_charge()
    running = nightly_export()
    kept = [double, spacing_tokens(), warehouse_plan()]
    sessions = [*kept, idempotency_fork(double), retry_review(), pricing_page(), hero_jump(), flaky_login(), push_tokens(), shell_aliases(),
                running, rate_limit(), offline_drafts(), focus_rings(), loader_dedupe(), icon_build(), vim_theme(), support_note(), tier_names(),
                orders_query(), release_notes(), date_library(), august_backfill(), git_aliases(), old_migration()]
    saved_only = sessions[-1]
    with tempfile.TemporaryDirectory() as temporary:
        home = Path(temporary).resolve()
        paths = [session.write_to(home) for session in sessions]
        dumps = home / "dumps"
        dumps.mkdir()
        subprocess.run(["cargo", "run", "--quiet", "--example", "dump_sessions", "--", str(dumps), *map(str, paths)],
                       cwd=REPO / "src-tauri", check=True, env={**os.environ, "HOME": str(home), "CODEX_HOME": str(home / ".codex"), "XDG_DATA_HOME": str(home / ".local/share"),
                            "CARGO_HOME": os.environ.get("CARGO_HOME", str(Path.home() / ".cargo")), "RUSTUP_HOME": os.environ.get("RUSTUP_HOME", str(Path.home() / ".rustup"))})
        listed = json.loads((dumps / "_listed.json").read_text())
        projects = json.loads((dumps / "_projects.json").read_text())
        details = {path.as_posix(): json.loads((dumps / f"{path.name.rpartition('#')[2] if '#' in path.name else path.stem}.json").read_text()) for path in paths}
        in_chatgpt = {session.id for session in sessions if isinstance(session, ChatGPT)}
        for session in listed:
            session["last_written"] = session["modified"]
            if session["session_id"] in in_chatgpt:
                session["chatgpt_url"] = f"https://chatgpt.com/c/{session['session_id']}"
        # These folders are made up too, so the check for moved folders must not flag them.
        for project in projects:
            project["folder_exists"] = True
        # The saved-only session isn't in Claude Code's history any more, so it counts for no project.
        saved_project = next(session["project_path"] for session in listed if session["session_id"] == saved_only.id)
        next(project for project in projects if project["project_path"] == saved_project)["session_count"] -= 1
        data = {"anchor": iso(ANCHOR), "sessions": listed, "projects": projects, "details": details, "saved_only": saved_only.id,
                "saved": [session.id for session in kept if not isinstance(session, ChatGPT)], "running": running.id}
        text = json.dumps(data, separators=(",", ":")).replace(str(home), "/Users/alex")
    (REPO / "src/demoData.json").write_text(text + "\n")
    print(f"{len(listed)} sessions, {len(projects)} projects, {len(text) // 1024} KB")


if __name__ == "__main__":
    main()
