//! Codex threads that live in ChatGPT instead of a rollout file: ordinary chats and "Work with
//! ChatGPT" threads, which the desktop app lists beside its local sessions. The app's catalog
//! (`<codex home>/sqlite/codex.db`) says which exist. Each is fetched from chatgpt.com with the
//! sign-in Codex already saved, and kept as `<archive>/chatgpt/<id>.json.zst`: the response as
//! received, compressed. From then on it reads like any other Codex session.
//!
//! The sign-in is only read, never renewed: renewing it could sign the desktop app out. An
//! expired one means asking the person to open the app.
//!
//! A conversation is a tree, because editing a message or asking again starts a branch.
//! `current_node` is the branch the app shows, and that is the one read here. A tool's reply
//! follows its call on that branch.

use super::*;

/// The archive's folder for saved ChatGPT threads.
pub(crate) const FOLDER: &str = "chatgpt";
/// The project for threads that didn't run in a folder.
const NO_FOLDER: &str = "ChatGPT";
const CONVERSATION_API: &str = "https://chatgpt.com/backend-api/conversation/";
const SIGN_IN_AGAIN: &str = "Open the ChatGPT app to sign in again, and Catlog will fetch the rest.";

pub(crate) fn is_copy(path: &Path) -> bool {
    path.parent().and_then(|folder| folder.file_name()).is_some_and(|name| name == FOLDER)
        && path.file_name().and_then(|name| name.to_str()).is_some_and(|name| name.ends_with(".json.zst"))
}

pub(super) fn url(thread_id: &str) -> String {
    format!("https://chatgpt.com/c/{}", thread_id)
}

pub(super) fn saved_copies() -> Vec<PathBuf> {
    let Some(folder) = current_archive_root().map(|root| root.join(FOLDER)) else { return Vec::new() };
    fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path()).filter(|path| is_copy(path)).collect()
}

fn read_conversation(path: &Path) -> Result<Value, String> {
    let file = fs::File::open(path).map_err(|open_error| format!("Cannot open file: {}", open_error))?;
    let decoder = zstd::stream::read::Decoder::new(file).map_err(|decode_error| format!("Cannot decompress: {}", decode_error))?;
    serde_json::from_reader(BufReader::new(decoder)).map_err(|parse_error| format!("Cannot read the saved ChatGPT thread: {}", parse_error))
}

/// The messages on the branch the app shows, oldest first.
fn visible_messages(conversation: &Value) -> Vec<&Value> {
    let nodes = &conversation["mapping"];
    let mut messages = Vec::new();
    let mut visited = HashSet::new();
    let mut node_id = text_field(conversation, "current_node");
    while !node_id.is_empty() && visited.insert(node_id) {
        let node = &nodes[node_id];
        if let Some(message) = node.get("message").filter(|message| message.is_object()) {
            messages.push(message);
        }
        node_id = text_field(node, "parent");
    }
    messages.reverse();
    messages
}

fn is_hidden(message: &Value) -> bool {
    message["metadata"]["is_visually_hidden_from_conversation"].as_bool() == Some(true)
}

/// Seconds since 1970, as ChatGPT records them, in the UTC form the rest of the app sorts by.
fn time_of(seconds: &Value) -> Option<String> {
    let millis = (seconds.as_f64()? * 1000.0) as i64;
    chrono::DateTime::from_timestamp_millis(millis).map(|time| time.to_rfc3339_opts(chrono::SecondsFormat::Millis, true))
}

/// A message's words: its text parts, voice transcripts, or code. Pictures are only counted:
/// their bytes stay in ChatGPT and aren't in the saved copy.
fn message_text(content: &Value) -> (String, usize) {
    let mut texts: Vec<String> = Vec::new();
    let mut images = 0;
    for part in content["parts"].as_array().into_iter().flatten() {
        match part {
            Value::String(text) if !text.trim().is_empty() => texts.push(text.clone()),
            Value::Object(_) if text_field(part, "content_type") == "image_asset_pointer" => images += 1,
            Value::Object(_) if !text_field(part, "text").trim().is_empty() => texts.push(text_field(part, "text").trim().to_string()),
            _ => {}
        }
    }
    if texts.is_empty() {
        // Code and command output keep it in `text`, a page view in `result`.
        if let Some(text) = ["text", "result"].iter().map(|key| text_field(content, key)).find(|text| !text.trim().is_empty()) {
            texts.push(text.to_string());
        }
    }
    (texts.join("\n"), images)
}

/// ChatGPT writes citations, links and cards inline as private-use markers: U+E200 opens one,
/// U+E202 separates its fields and U+E201 closes it, as in `cite`, `turn0search3`. Each reply's
/// `content_references` gives most of them a readable form (`alt`), the text ChatGPT's own Copy
/// produces. That replaces the marker. Remote pictures in it become links: the app shows no
/// images from the web. Markers with no readable form, such as a pasted file or an app card,
/// are dropped.
fn readable_reply(text: &str, metadata: &Value) -> String {
    let mut readable = text.to_string();
    for reference in metadata["content_references"].as_array().into_iter().flatten() {
        let marker = text_field(reference, "matched_text");
        // Some references point at plain text, like a space before the sources list.
        if !marker.contains('\u{e200}') {
            continue;
        }
        let replacement = match text_field(reference, "alt") {
            "" if text_field(reference, "type") == "file" && !text_field(reference, "name").is_empty() => format!("[{}]", text_field(reference, "name")),
            alt => pictures_as_links(alt),
        };
        readable = readable.replace(marker, &replacement);
    }
    without_markers(&without_directives(&readable))
}

/// What's left after `readable_reply`: an entity marker becomes its name, anything else goes.
fn without_markers(text: &str) -> String {
    if !text.contains(['\u{e200}', '\u{e201}', '\u{e202}']) {
        return text.to_string();
    }
    let mut output = String::with_capacity(text.len());
    let mut remaining = text;
    while let Some(start) = remaining.find('\u{e200}') {
        output.push_str(&remaining[..start]);
        let rest = &remaining[start + '\u{e200}'.len_utf8()..];
        let Some(end) = rest.find('\u{e201}') else {
            remaining = rest;
            break;
        };
        let fields: Vec<&str> = rest[..end].split('\u{e202}').collect();
        if let ["entity", data, ..] = fields.as_slice() {
            if let Some(name) = serde_json::from_str::<Value>(data).ok().and_then(|parsed| parsed.get(1).and_then(|name| name.as_str()).map(String::from)) {
                output.push_str(&name);
            }
        }
        remaining = &rest[end + '\u{e201}'.len_utf8()..];
    }
    output.push_str(remaining);
    output.replace(['\u{e200}', '\u{e201}', '\u{e202}'], "")
}

/// `![alt](url)`, alone or inside a link, → `[Image: alt](url)`.
fn pictures_as_links(text: &str) -> String {
    let mut output = String::with_capacity(text.len());
    let mut remaining = text;
    while let Some(start) = remaining.find("![") {
        let linked = start > 0 && remaining[..start].ends_with('[');
        let open = if linked { start - 1 } else { start };
        let after = &remaining[start + 2..];
        let parsed = after.find("](").and_then(|label_end| {
            let target_start = label_end + 2;
            let target_end = target_start + after[target_start..].find(')')?;
            Some((&after[..label_end], &after[target_start..target_end], target_end + 1))
        });
        let Some((label, image_url, consumed)) = parsed else {
            output.push_str(&remaining[..start + 2]);
            remaining = after;
            continue;
        };
        let mut rest = &after[consumed..];
        let mut url = image_url;
        // `[![alt](picture)](page)`: the page is where it leads.
        if linked {
            if let Some(page) = rest.strip_prefix("](").and_then(|tail| tail.find(')').map(|end| (&tail[..end], end))) {
                url = page.0;
                rest = &rest[2 + page.1 + 1..];
            }
        }
        output.push_str(&remaining[..open]);
        output.push_str(&format!("[Image: {}]({})", if label.trim().is_empty() { "picture" } else { label.trim() }, url));
        remaining = rest;
    }
    output.push_str(remaining);
    output
}

/// `::browser-complete{title="Checked access"}` lines are cards in ChatGPT; their title stays.
/// A `:::writing{…}` … `:::` block is a draft: its words stay, its fences go.
fn without_directives(text: &str) -> String {
    if !text.contains("\n::") && !text.starts_with("::") {
        return text.to_string();
    }
    text.lines()
        .filter_map(|line| {
            if line.trim() == ":::" {
                return None;
            }
            let Some(body) = line.trim().strip_prefix("::").filter(|body| body.ends_with('}') && body.contains('{')) else { return Some(line.to_string()) };
            let title = body.split_once("title=\"").and_then(|(_, rest)| rest.split_once('"')).map(|(title, _)| title);
            title.map(|title| format!("*{}*", title))
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Where a picture you attached sat, drawn as a card: its bytes stay in ChatGPT, so the copy
/// can't show it, but its place and number in the prompt still read right.
fn image_placeholder(number: u32) -> MessageImage {
    const CARD: &str = "<svg xmlns='http://www.w3.org/2000/svg' width='240' height='120' viewBox='0 0 240 120'>\
<rect width='240' height='120' rx='8' fill='%23808088' fill-opacity='0.16'/>\
<text x='120' y='66' text-anchor='middle' font-family='-apple-system, sans-serif' font-size='13' fill='%23808088'>Image kept in ChatGPT</text></svg>";
    MessageImage { number, data_url: format!("data:image/svg+xml;utf8,{}", CARD.replace(' ', "%20").replace('<', "%3C").replace('>', "%3E").replace('\'', "%27")) }
}

fn images_note(count: usize, what: &str) -> String {
    let pictures = if count == 1 { "1 image".to_string() } else { format!("{} images", count) };
    format!("[{} {}: kept in ChatGPT, not in this copy]", pictures, what)
}

/// `bash -lc /bin/zsh -lc "git status"` → `git status`: the executor wraps each command twice.
fn shell_command(text: &str) -> String {
    let inner = text.strip_prefix("bash -lc ").unwrap_or(text);
    let Some(quoted) = inner.strip_prefix("/bin/zsh -lc \"").and_then(|rest| rest.strip_suffix('"')) else {
        return inner.to_string();
    };
    // Inside double quotes a backslash escapes only these.
    let mut command = String::with_capacity(quoted.len());
    let mut characters = quoted.chars().peekable();
    while let Some(character) = characters.next() {
        match (character, characters.peek()) {
            ('\\', Some(&escaped)) if matches!(escaped, '"' | '\\' | '$' | '`') => {
                command.push(escaped);
                characters.next();
            }
            _ => command.push(character),
        }
    }
    command
}

/// Whether a tool's reply belongs to the call before it: `api_tool` answers `api_tool.call_tool`,
/// and `web.run` answers a call addressed to `web`.
fn answers(recipient: &str, author: &str) -> bool {
    author == recipient || recipient.strip_prefix(author).is_some_and(|rest| rest.starts_with('.')) || author.strip_prefix(recipient).is_some_and(|rest| rest.starts_with('.'))
}

/// A call as the assistant addressed it. Its reply is added once it arrives. ChatGPT blanks
/// some calls' arguments, most web searches among them, and that's said rather than left empty.
fn start_call(message: &Value, recipient: &str, cwd: &str) -> ToolCall {
    let mut call = addressed_call(message, recipient, cwd);
    if call.summary.trim().is_empty() && call.input.trim().is_empty() {
        call.summary = if call.name == "WebSearch" { "Web search · query not recorded" } else { "Arguments not recorded" }.to_string();
    }
    call
}

fn addressed_call(message: &Value, recipient: &str, cwd: &str) -> ToolCall {
    let id = text_field(message, "id");
    let text = message_text(&message["content"]).0;
    match recipient {
        "container.exec" => {
            let arguments = serde_json::json!({ "command": shell_command(&text), "workdir": cwd });
            tool_from_raw_call("shell_command", &serde_json::json!({ "call_id": id }), &arguments, None, cwd)
        }
        "python" => plain_call("Script", id, first_line_of(&text), text.clone()),
        "web" | "web.run" => {
            let queries: Vec<&str> = message["metadata"]["search_queries"].as_array().into_iter().flatten().filter_map(|query| query.get("q").and_then(|text| text.as_str())).collect();
            let summary = if queries.is_empty() { first_line_of(&text).to_string() } else { queries.join(" · ") };
            plain_call("WebSearch", id, &summary, queries.join("\n"))
        }
        "bio" => plain_call("Memory", id, first_line_of(&text), text.clone()),
        _ => {
            let parsed: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
            let path = text_field(&parsed, "path");
            let arguments = &parsed["args"];
            if path == "/js" {
                let code = text_field(arguments, "code");
                let title = text_field(arguments, "title");
                return plain_call("Script", id, if title.is_empty() { first_line_of(code) } else { title }, code.to_string());
            }
            let name = if path.is_empty() { recipient.to_string() } else { connector_tool_name(path) };
            let summary = if arguments.is_null() { tool_summary(&name, &parsed) } else { tool_summary(&name, arguments) };
            let summary = if summary.is_empty() { first_line_of(&text).to_string() } else { summary };
            plain_call(&name, id, &summary, text.clone())
        }
    }
}

/// `/connector_2128…/link_6a71…/search_emails` → `mcp__connector__search_emails`, named the way
/// Codex names a connector's tools so it reads as "connector / search_emails". The reply often
/// says which app it was, and `add_output` puts that in.
fn connector_tool_name(path: &str) -> String {
    let segments: Vec<&str> = path.split('/').filter(|segment| !segment.is_empty()).collect();
    let Some((tool, rest)) = segments.split_last() else { return path.to_string() };
    let tool = tool.rsplit("::").next().unwrap_or(tool);
    let Some(server) = rest.first() else { return tool.to_string() };
    let server = server.strip_prefix("connector_").unwrap_or(server);
    let opaque = server.len() >= 24 && server.chars().all(|character| character.is_ascii_hexdigit());
    format!("mcp__{}__{}", if opaque { "connector" } else { server }, tool)
}

/// What to call a tool that replied with no call of its own on the branch.
fn reply_name(author: &str) -> &str {
    match author {
        "web" | "web.run" => "WebSearch",
        "container.exec" => "Shell",
        "container.open_image" => "ViewImage",
        "python" => "Script",
        other => other,
    }
}

fn search_hits_in(metadata: &Value) -> String {
    metadata["search_result_groups"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|group| group["entries"].as_array().into_iter().flatten())
        .map(|hit| format!("{}\n{}", text_field(hit, "title"), text_field(hit, "url")))
        .collect::<Vec<_>>()
        .join("\n\n")
}

fn add_output(call: &mut ToolCall, message: &Value) {
    let content = &message["content"];
    let app = text_field(&message["metadata"]["invoked_resource"], "app_name");
    if !app.is_empty() {
        if let Some(tool) = call.name.strip_prefix("mcp__").and_then(|rest| rest.split_once("__")).map(|(_, tool)| tool.to_string()) {
            call.name = format!("mcp__{}__{}", app, tool);
        }
    }
    let (mut text, images) = message_text(content);
    let hits = search_hits_in(&message["metadata"]);
    let mut pieces: Vec<String> = Vec::new();
    for piece in [std::mem::take(&mut text), hits] {
        if !piece.trim().is_empty() {
            pieces.push(piece);
        }
    }
    if images > 0 {
        pieces.push(images_note(images, "shown to the model"));
    }
    match text_field(content, "content_type") {
        "system_error" => call.failed = true,
        "execution_output" => {
            let status = message["metadata"]["aggregate_result"]["status"].as_str().unwrap_or("success");
            if status != "success" {
                call.failed = true;
                pieces.push(format!("[{}]", status.replace('_', " ")));
            }
        }
        _ => {}
    }
    for piece in pieces {
        if !call.output.is_empty() {
            call.output.push('\n');
        }
        call.output.push_str(without_markers(&strip_ansi(&piece)).trim_end());
    }
}

fn plan_from(text: &str) -> Option<MessageBlock> {
    let parsed: Value = serde_json::from_str(text).ok()?;
    let items: Vec<PlanItem> = parsed["plan"]
        .as_array()?
        .iter()
        .map(|step| PlanItem { content: text_field(step, "step").to_string(), status: text_field(step, "status").to_string() })
        .collect();
    (!items.is_empty()).then_some(MessageBlock::Plan { items })
}

fn thinking_from(content: &Value) -> Option<MessageBlock> {
    let text = content["thoughts"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|thought| match (text_field(thought, "summary").trim(), text_field(thought, "content").trim()) {
            ("", body) => body.to_string(),
            (title, "") => title.to_string(),
            (title, body) => format!("**{}**\n\n{}", title, body),
        })
        .filter(|text| !text.is_empty())
        .collect::<Vec<_>>()
        .join("\n\n");
    let text = without_markers(&text);
    (!text.trim().is_empty()).then_some(MessageBlock::Thinking { text })
}

/// The folder a "Work with ChatGPT" thread ran in. Ordinary chats have none.
fn folder_ran_in(messages: &[&Value]) -> String {
    messages
        .iter()
        .map(|message| text_field(&message["metadata"]["conversation_execution_target"], "cwd"))
        .find(|cwd| !cwd.is_empty())
        .unwrap_or("")
        .to_string()
}

fn session_from(conversation: &Value) -> CodexSession {
    let messages = visible_messages(conversation);
    let cwd = folder_ran_in(&messages);
    let started = time_of(&conversation["create_time"]).unwrap_or_default();
    let mut session = CodexSession::default();
    let mut models = HashSet::new();
    let mut pending: Option<(String, ToolCall, String)> = None;
    let flush = |session: &mut CodexSession, pending: &mut Option<(String, ToolCall, String)>| {
        if let Some((_, call, timestamp)) = pending.take() {
            session.events.push(Event::Tool { call, timestamp });
        }
    };
    for message in messages {
        if is_hidden(message) {
            continue;
        }
        let content = &message["content"];
        let author = &message["author"];
        let role = text_field(author, "role");
        let recipient = message.get("recipient").and_then(|recipient| recipient.as_str()).unwrap_or("all");
        let timestamp = time_of(&message["create_time"]).unwrap_or_else(|| started.clone());
        if role == "tool" {
            let tool_name = text_field(author, "name");
            if let Some((_, call, _)) = pending.as_mut().filter(|(called, ..)| answers(called, tool_name)) {
                add_output(call, message);
                continue;
            }
            flush(&mut session, &mut pending);
            // A tool that reported with no call of its own on this branch.
            let mut call = plain_call(reply_name(tool_name), text_field(message, "id"), "", String::new());
            add_output(&mut call, message);
            // An empty reply to nothing says nothing.
            if !call.output.trim().is_empty() {
                call.summary = first_line_of(&call.output).chars().take(TOOL_SUMMARY_LIMIT).collect();
                session.events.push(Event::Tool { call, timestamp });
            }
            continue;
        }
        flush(&mut session, &mut pending);
        if role == "assistant" {
            if let Some(model) = message["metadata"]["model_slug"].as_str() {
                models.insert(model.to_string());
            }
        }
        match (role, text_field(content, "content_type")) {
            ("user", _) => {
                let (mut text, images) = message_text(content);
                let notes: Vec<String> = message["metadata"]["attachments"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|attachment| !text_field(attachment, "mime_type").starts_with("image/"))
                    .map(|attachment| format!("Attached file: {}", text_field(attachment, "name")))
                    .collect();
                for note in notes {
                    if !text.is_empty() {
                        text.push('\n');
                    }
                    text.push_str(&note);
                }
                let placeholders: Vec<MessageImage> = (1..=images as u32).map(image_placeholder).collect();
                if !text.is_empty() || !placeholders.is_empty() {
                    session.events.push(Event::User { text, images: placeholders, timestamp });
                }
            }
            ("assistant", "thoughts") => {
                if let Some(block) = thinking_from(content) {
                    session.events.push(Event::Block { block, timestamp });
                }
            }
            ("assistant", "reasoning_recap") => {
                session.active_ms += (message["metadata"]["finished_duration_sec"].as_f64().unwrap_or(0.0) * 1000.0) as u64;
            }
            ("assistant", _) if recipient == "turn_plan.update_turn_plan" => {
                if let Some(block) = plan_from(&message_text(content).0) {
                    session.events.push(Event::Block { block, timestamp });
                }
            }
            ("assistant", _) if recipient == "all" => {
                let (text, images) = message_text(content);
                let mut text = readable_reply(&text, &message["metadata"]);
                if images > 0 {
                    text = format!("{}\n\n{}", text, images_note(images, "in this reply")).trim().to_string();
                }
                if !text.trim().is_empty() {
                    session.events.push(Event::Block { block: MessageBlock::Text { text }, timestamp });
                }
            }
            ("assistant", _) => pending = Some((recipient.to_string(), start_call(message, recipient, &cwd), timestamp)),
            _ => {}
        }
    }
    flush(&mut session, &mut pending);
    session.turns = user_prompts(&session.events) as u64;
    session.models = models.into_iter().collect();
    session.models.sort();
    session
}

pub(super) fn parse_session(path: &Path) -> Result<CodexSession, String> {
    Ok(session_from(&read_conversation(path)?))
}

fn meta_from(conversation: &Value, path: &Path) -> CodexMeta {
    let session = session_from(conversation);
    let mut meta = CodexMeta {
        id: session_id_from_path(path),
        cwd: folder_ran_in(&visible_messages(conversation)),
        first_timestamp: time_of(&conversation["create_time"]),
        last_timestamp: time_of(&conversation["update_time"]),
        prompts: user_prompts(&session.events) as u64,
        has_session_meta: true,
        chatgpt: Some(ChatgptFacts {
            title: Some(text_field(conversation, "title").to_string()).filter(|title| !title.trim().is_empty()),
            project: Some(text_field(conversation, "gizmo_id").to_string()).filter(|gizmo| gizmo.starts_with("g-p-")),
            archived: conversation["is_archived"].as_bool().unwrap_or(false),
        }),
        ..Default::default()
    };
    for event in &session.events {
        match event {
            Event::User { text, timestamp, .. } => {
                meta.first_prompt.get_or_insert_with(|| text.chars().take(200).collect());
                meta.last_message_timestamp = Some(timestamp.clone()).filter(|time| !time.is_empty());
            }
            Event::Block { block: MessageBlock::Text { .. }, timestamp } => {
                meta.last_message_timestamp = Some(timestamp.clone()).filter(|time| !time.is_empty());
            }
            _ => {}
        }
    }
    meta
}

pub(super) fn read_meta(path: &Path) -> Result<CodexMeta, String> {
    Ok(meta_from(&read_conversation(path)?, path))
}

/// The first message with every word, and when it was sent. The raw text is checked first, so
/// only files that might match are parsed.
pub(super) fn find_message(path: &Path, query_words: &[&str]) -> Option<(String, String)> {
    let file = fs::File::open(path).ok()?;
    let mut raw = String::new();
    zstd::stream::read::Decoder::new(file).ok()?.read_to_string(&mut raw).ok()?;
    // Non-ASCII words may be written as \u escapes, which a text check would miss.
    if query_words.iter().all(|word| word.is_ascii()) {
        let lowered = raw.to_lowercase();
        if !query_words.iter().all(|word| lowered.contains(*word)) {
            return None;
        }
    }
    let conversation: Value = serde_json::from_str(&raw).ok()?;
    let contains_all = |text: &str| {
        let lowered = text.to_lowercase();
        query_words.iter().all(|word| lowered.contains(word))
    };
    session_from(&conversation).events.into_iter().find_map(|event| match event {
        Event::User { text, timestamp, .. } | Event::Block { block: MessageBlock::Text { text }, timestamp } if contains_all(&text) => Some((text, timestamp)),
        _ => None,
    })
}

/// The folder a thread belongs to: where it ran, else the folder its ChatGPT project is paired
/// with, else the ChatGPT group.
pub(super) fn folder_of(meta: &CodexMeta, project_folders: &HashMap<String, String>) -> String {
    if !meta.cwd.is_empty() {
        return meta.cwd.clone();
    }
    meta.chatgpt
        .as_ref()
        .and_then(|facts| facts.project.as_ref())
        .and_then(|project| project_folders.get(project))
        .cloned()
        .unwrap_or_else(|| NO_FOLDER.to_string())
}

/// The desktop app's project list: the highest-numbered `state_N.sqlite` in Codex's folder.
/// The copy under `sqlite/` is an old leftover.
fn newest_state_database() -> Option<PathBuf> {
    fs::read_dir(codex_home()?)
        .ok()?
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().to_string();
            let number: u32 = name.strip_prefix("state_")?.strip_suffix(".sqlite")?.parse().ok()?;
            Some((number, entry.path()))
        })
        .max_by_key(|(number, _)| *number)
        .map(|(_, path)| path)
}

/// Which folder each ChatGPT project is paired with in the desktop app.
// ponytail: runs sqlite3 on every list refresh (~10ms); cache on the file's date if that shows.
pub(super) fn project_folders() -> HashMap<String, String> {
    let Some(database) = newest_state_database() else { return HashMap::new() };
    let sql = "select p.metadata, r.path from projects p join project_roots r on r.project_id = p.id \
               where r.position = (select min(position) from project_roots where project_id = p.id)";
    query(&database, sql)
        .unwrap_or_default()
        .iter()
        .filter_map(|row| {
            let metadata: Value = serde_json::from_str(text_field(row, "metadata")).ok()?;
            let backing: Value = serde_json::from_str(metadata.get("codex.chatGptBacking")?.as_str()?).ok()?;
            let project = text_field(&backing, "projectId");
            let folder = text_field(row, "path");
            (!project.is_empty() && !folder.is_empty()).then(|| (project.to_string(), folder.to_string()))
        })
        .collect()
}

struct CatalogThread {
    id: String,
    /// The ChatGPT account it belongs to.
    account: String,
    updated: f64,
}

/// ChatGPT threads the desktop app knows about, newest first. None without the app.
fn catalog() -> Result<Vec<CatalogThread>, String> {
    let Some(database) = codex_home().map(|home| home.join("sqlite").join("codex.db")).filter(|path| path.exists()) else {
        return Ok(Vec::new());
    };
    let sql = "select c.host_id, c.thread_id, c.source_updated_at from local_thread_catalog c \
               join local_thread_catalog_hosts h on h.host_id = c.host_id \
               where h.host_kind = 'chatgpt' and c.missing_candidate = 0 order by c.source_updated_at desc";
    let rows = query(&database, sql).map_err(|query_error| format!("Couldn't read the ChatGPT app's list of threads: {}", query_error))?;
    Ok(rows
        .iter()
        .map(|row| CatalogThread {
            id: text_field(row, "thread_id").to_string(),
            // `chatgpt:<account>:<user>`
            account: text_field(row, "host_id").split(':').nth(1).unwrap_or("").to_string(),
            updated: row["source_updated_at"].as_f64().unwrap_or(0.0),
        })
        // The id names a file and a URL, so nothing else gets through.
        .filter(|thread| !thread.id.is_empty() && thread.id.len() <= 64 && thread.id.chars().all(|character| character.is_ascii_alphanumeric() || character == '-'))
        .collect())
}

/// Missing, or older than ChatGPT's last change to the thread.
fn needs_fetch(copy: &Path, updated: f64) -> bool {
    let saved_at = fs::metadata(copy).and_then(|info| info.modified()).ok().and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok());
    saved_at.is_none_or(|saved| saved.as_secs_f64() < updated)
}

struct Access {
    token: String,
    account: String,
}

fn expires_at(token: &str) -> Option<i64> {
    use base64::Engine;
    let claims = base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(token.split('.').nth(1)?.trim_end_matches('=')).ok()?;
    serde_json::from_slice::<Value>(&claims).ok()?["exp"].as_i64()
}

fn access() -> Result<Access, String> {
    let missing = || format!("Catlog couldn't find your ChatGPT sign-in, so threads stored in ChatGPT aren't being fetched. {}", SIGN_IN_AGAIN);
    let auth: Value = codex_home()
        .and_then(|home| fs::read(home.join("auth.json")).ok())
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .ok_or_else(missing)?;
    let token = text_field(&auth["tokens"], "access_token");
    let account = text_field(&auth["tokens"], "account_id");
    if token.is_empty() || account.is_empty() {
        return Err(missing());
    }
    if expires_at(token).is_some_and(|expiry| expiry <= chrono::Utc::now().timestamp() + 60) {
        return Err(format!("Your ChatGPT sign-in has expired. {}", SIGN_IN_AGAIN));
    }
    Ok(Access { token: token.to_string(), account: account.to_string() })
}

/// Written beside its final place and renamed, so a copy is never half there. The archive is
/// looked up once no move can be under way: a round of fetching can outlast a move in Settings,
/// and would otherwise recreate the folder that was moved.
fn save(archive_root: impl Fn() -> Option<PathBuf>, thread_id: &str, body: &[u8]) -> Result<(), String> {
    let compressed = zstd::encode_all(body, 3).map_err(|compress_error| format!("Cannot compress: {}", compress_error))?;
    let _archive_guard = lock_archive_writes();
    let folder = archive_root().ok_or("Cannot find the archive folder")?.join(FOLDER);
    fs::create_dir_all(&folder).map_err(|create_error| format!("Cannot create {}: {}", folder.display(), create_error))?;
    let target = folder.join(format!("{}.json.zst", thread_id));
    let temporary = folder.join(format!("{}.json.zst.{}.tmp", thread_id, std::process::id()));
    if let Err(write_error) = fs::write(&temporary, compressed).and_then(|_| fs::rename(&temporary, &target)) {
        let _ = fs::remove_file(&temporary);
        return Err(format!("Cannot save {}: {}", target.display(), write_error));
    }
    Ok(())
}

/// A body worth keeping: this conversation, not an error page.
fn is_conversation(body: &[u8], thread_id: &str) -> bool {
    serde_json::from_slice::<Value>(body).is_ok_and(|parsed| parsed["mapping"].is_object() && text_field(&parsed, "conversation_id") == thread_id)
}

/// Threads ChatGPT said are gone, or answered with something else. Tried again next launch.
static GIVEN_UP: std::sync::Mutex<Option<HashSet<String>>> = std::sync::Mutex::new(None);

fn given_up(thread_id: &str) -> bool {
    GIVEN_UP.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).as_ref().is_some_and(|ids| ids.contains(thread_id))
}

fn give_up(thread_id: &str) {
    GIVEN_UP.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).get_or_insert_with(HashSet::new).insert(thread_id.to_string());
}

/// How a round of fetching ended: why it stopped short, in words for the person, if it did.
#[derive(Default)]
struct SyncReport {
    problem: Option<String>,
}

/// Set when fetching is turned off, so a fetch under way stops before its next request.
static STOP: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Set when fetching is turned on, so the next round starts now instead of within the minute.
static WAKE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static LAST_PROBLEM: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);
const ROUND_EVERY: std::time::Duration = std::time::Duration::from_secs(60);
const REQUEST_GAP: std::time::Duration = std::time::Duration::from_secs(1);
/// Times in a row ChatGPT may say "too many requests" before the round gives way to the next.
const MAX_BUSY_REPLIES: u32 = 3;
/// Leaves the first launch's session scan the machine to itself.
const FIRST_ROUND_AFTER: std::time::Duration = std::time::Duration::from_secs(5);

/// Why fetching last stopped, for the read problems the list shows. None while it's off.
pub(crate) fn problem() -> Option<String> {
    fetching_enabled().then(|| LAST_PROBLEM.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).clone()).flatten()
}

/// The switch in Settings, kept in the app's data folder so fetching knows it without the
/// window: a hidden window's page is paused. Absent means on.
fn settings_file() -> Option<PathBuf> {
    DATA_DIR.get().map(|data_dir| data_dir.join("chatgpt.json"))
}

fn enabled_in(file: &Path) -> bool {
    fs::read(file).ok().and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok()).and_then(|settings| settings["fetch"].as_bool()).unwrap_or(true)
}

fn write_enabled(file: &Path, enabled: bool) -> Result<(), String> {
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder).map_err(|create_error| format!("Cannot save the setting: {}", create_error))?;
    }
    fs::write(file, serde_json::json!({ "fetch": enabled }).to_string()).map_err(|write_error| format!("Cannot save the setting: {}", write_error))
}

pub(crate) fn fetching_enabled() -> bool {
    settings_file().is_none_or(|file| enabled_in(&file))
}

pub(crate) fn set_fetching(enabled: bool) -> Result<(), String> {
    let file = settings_file().ok_or_else(|| "Cannot find the app's data folder.".to_string())?;
    write_enabled(&file, enabled)?;
    let flag = if enabled { &WAKE } else { &STOP };
    flag.store(true, std::sync::atomic::Ordering::SeqCst);
    Ok(())
}

/// How far fetching has got: how many threads the ChatGPT app lists for this sign-in have a saved
/// copy, out of how many. Threads ChatGPT said are gone aren't counted, so this can reach the end.
pub(crate) fn progress() -> (u32, u32) {
    let Some(folder) = current_archive_root().map(|root| root.join(FOLDER)) else { return (0, 0) };
    let Ok(threads) = catalog() else { return (0, 0) };
    let account = access().ok().map(|access| access.account);
    let mine: Vec<&CatalogThread> = threads
        .iter()
        .filter(|thread| account.as_deref().is_none_or(|account| thread.account == account) && !given_up(&thread.id))
        .collect();
    let saved = mine.iter().filter(|thread| folder.join(format!("{}.json.zst", thread.id)).exists()).count();
    (saved as u32, mine.len() as u32)
}

/// Fetching runs in the app, beside the window rather than in it: a first fetch can take
/// minutes, and the window may be hidden the whole time. The list picks copies up as they land.
pub(crate) fn start() {
    std::thread::spawn(|| {
        std::thread::sleep(FIRST_ROUND_AFTER);
        loop {
            if let Some(root) = current_archive_root().filter(|_| fetching_enabled()) {
                STOP.store(false, std::sync::atomic::Ordering::SeqCst);
                let report = tauri::async_runtime::block_on(sync_once(&root));
                *LAST_PROBLEM.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = report.problem;
            }
            let mut waited = std::time::Duration::ZERO;
            while waited < ROUND_EVERY && !WAKE.swap(false, std::sync::atomic::Ordering::SeqCst) {
                std::thread::sleep(std::time::Duration::from_secs(1));
                waited += std::time::Duration::from_secs(1);
            }
        }
    });
}

/// Fetches every thread that has no copy or an outdated one, newest first. Checking is local
/// and costs nothing; only threads that changed are requested.
async fn sync_once(archive_root: &Path) -> SyncReport {
    let folder = archive_root.join(FOLDER);
    let threads = match catalog() {
        Ok(threads) => threads,
        Err(problem) => return SyncReport { problem: Some(problem) },
    };
    let signed_in = access();
    let account = signed_in.as_ref().map(|access| access.account.as_str()).ok();
    // Another account's threads can't be fetched with this sign-in.
    let due: Vec<&CatalogThread> = threads
        .iter()
        .filter(|thread| account.is_none_or(|account| thread.account == account))
        .filter(|thread| !given_up(&thread.id) && needs_fetch(&folder.join(format!("{}.json.zst", thread.id)), thread.updated))
        .collect();
    if due.is_empty() {
        return SyncReport::default();
    }
    let access = match signed_in {
        Ok(access) => access,
        Err(problem) => return SyncReport { problem: Some(problem) },
    };
    if rustls::crypto::CryptoProvider::get_default().is_none() {
        let _ = rustls::crypto::ring::default_provider().install_default();
    }
    let client = match reqwest::Client::builder()
        .user_agent(concat!("Catlog/", env!("CARGO_PKG_VERSION")))
        .timeout(std::time::Duration::from_secs(90))
        .build()
    {
        Ok(client) => client,
        Err(build_error) => return SyncReport { problem: Some(format!("Couldn't start fetching from ChatGPT: {}", build_error)) },
    };
    let stopped = |problem: String| SyncReport { problem: Some(problem) };
    let mut position = 0;
    let mut busy_replies = 0;
    while let Some(thread) = due.get(position) {
        // Gentle on ChatGPT, which limits how fast its conversations are read.
        if position > 0 && !pause(REQUEST_GAP) {
            return SyncReport::default();
        }
        let response = client
            .get(format!("{}{}", CONVERSATION_API, thread.id))
            .bearer_auth(&access.token)
            .header("chatgpt-account-id", &access.account)
            .header("Accept", "application/json")
            .send()
            .await;
        let response = match response {
            Ok(response) => response,
            Err(request_error) => return stopped(format!("Couldn't reach chatgpt.com to fetch your ChatGPT threads: {}", request_error)),
        };
        match response.status().as_u16() {
            200 => match response.bytes().await {
                Ok(body) if is_conversation(&body, &thread.id) => {
                    if let Err(problem) = save(current_archive_root, &thread.id, &body) {
                        return stopped(problem);
                    }
                }
                Ok(_) => give_up(&thread.id),
                // Cut off mid-download: tried again next round.
                Err(_) => {}
            },
            // Too fast: wait as long as ChatGPT asks, then ask again for the same thread.
            429 if busy_replies < MAX_BUSY_REPLIES => {
                busy_replies += 1;
                let asked: u64 = response.headers().get("retry-after").and_then(|value| value.to_str().ok()?.trim().parse().ok()).unwrap_or(10);
                if !pause(std::time::Duration::from_secs(asked.clamp(1, 60))) {
                    return SyncReport::default();
                }
                continue;
            }
            status @ (401 | 403) => return stopped(format!("ChatGPT didn't accept your sign-in (HTTP {}). {}", status, SIGN_IN_AGAIN)),
            404 => give_up(&thread.id),
            // Busy for long, or failing: the next round, within a minute, picks up from here.
            _ => return SyncReport::default(),
        }
        busy_replies = 0;
        position += 1;
    }
    SyncReport::default()
}

/// Waits, unless fetching is turned off meanwhile. False if it was.
fn pause(length: std::time::Duration) -> bool {
    let started = std::time::Instant::now();
    while started.elapsed() < length {
        if STOP.load(std::sync::atomic::Ordering::SeqCst) {
            return false;
        }
        std::thread::sleep(std::time::Duration::from_millis(200).min(length));
    }
    !STOP.load(std::sync::atomic::Ordering::SeqCst)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A thread with a branch the app isn't showing, a hidden message, and one of each kind of
    /// message the executor writes.
    fn conversation() -> Value {
        let message = |id: &str, parent: &str, time: f64, body: Value| {
            let mut message = body;
            message["id"] = Value::from(id);
            message["create_time"] = Value::from(time);
            (id.to_string(), serde_json::json!({ "message": message, "parent": parent }))
        };
        let nodes = [
            ("root".to_string(), serde_json::json!({ "message": null, "parent": null })),
            message("u1", "root", 1797034410.0, serde_json::json!({
                "author": {"role": "user"}, "recipient": "all",
                "content": {"content_type": "multimodal_text", "parts": ["fix the build", {"content_type": "image_asset_pointer", "asset_pointer": "sediment://x"}]},
                "metadata": {"conversation_execution_target": {"kind": "local_executor", "cwd": "/work/app"},
                             "attachments": [{"name": "notes.pdf", "mime_type": "application/pdf"}, {"name": "shot.png", "mime_type": "image/png"}]}})),
            message("hidden", "u1", 1797034411.0, serde_json::json!({
                "author": {"role": "assistant"}, "recipient": "all", "content": {"content_type": "text", "parts": ["secret context"]},
                "metadata": {"is_visually_hidden_from_conversation": true}})),
            message("t1", "hidden", 1797034412.0, serde_json::json!({
                "author": {"role": "assistant"}, "recipient": "all",
                "content": {"content_type": "thoughts", "thoughts": [{"summary": "Looking around", "content": "Start with git.", "chunks": [], "finished": true}]},
                "metadata": {"model_slug": "gpt-6.3-astra-wm"}})),
            message("c1", "t1", 1797034413.0, serde_json::json!({
                "author": {"role": "assistant"}, "recipient": "container.exec",
                "content": {"content_type": "code", "text": "bash -lc /bin/zsh -lc \"git log --format=\\\"%h\\\" | head\""}, "metadata": {}})),
            message("o1", "c1", 1797034414.0, serde_json::json!({
                "author": {"role": "tool", "name": "container.exec"}, "recipient": "all",
                "content": {"content_type": "execution_output", "text": "abc123"},
                "metadata": {"aggregate_result": {"status": "success"}}})),
            message("img", "o1", 1797034415.0, serde_json::json!({
                "author": {"role": "tool", "name": "container.open_image"}, "recipient": "all",
                "content": {"content_type": "execution_output", "text": "Opened /work/app/shot.png"}, "metadata": {}})),
            message("c2", "img", 1797034416.0, serde_json::json!({
                "author": {"role": "assistant"}, "recipient": "container.exec",
                "content": {"content_type": "code", "text": "bash -lc apply_patch <<'EOF'\n*** Begin Patch\n*** Update File: src/a.rs\n-old\n+new\n*** End Patch\nEOF"}, "metadata": {}})),
            message("o2", "c2", 1797034417.0, serde_json::json!({
                "author": {"role": "tool", "name": "container.exec"}, "recipient": "all",
                "content": {"content_type": "execution_output", "text": "partial"},
                "metadata": {"aggregate_result": {"status": "cancelled"}}})),
            message("w1", "o2", 1797034418.0, serde_json::json!({
                "author": {"role": "assistant"}, "recipient": "web.run", "content": {"content_type": "text", "parts": [""]},
                "metadata": {"search_queries": [{"type": "search", "q": "rust zstd"}]}})),
            message("wo", "w1", 1797034419.0, serde_json::json!({
                "author": {"role": "tool", "name": "web.run"}, "recipient": "all", "content": {"content_type": "text", "parts": [""]},
                "metadata": {"search_result_groups": [{"entries": [{"title": "zstd crate", "url": "https://docs.rs/zstd"}]}]}})),
            message("p1", "wo", 1797034420.0, serde_json::json!({
                "author": {"role": "assistant"}, "recipient": "turn_plan.update_turn_plan",
                "content": {"content_type": "code", "text": "{\"plan\":[{\"step\":\"Fix\",\"status\":\"completed\"},{\"step\":\"Test\",\"status\":\"in_progress\"}]}"}, "metadata": {}})),
            message("r1", "p1", 1797034421.0, serde_json::json!({
                "author": {"role": "assistant"}, "recipient": "all", "content": {"content_type": "reasoning_recap", "content": "Worked for 2m"},
                "metadata": {"finished_duration_sec": 120}})),
            message("a1", "r1", 1797034422.0, serde_json::json!({
                "author": {"role": "assistant"}, "recipient": "all", "content": {"content_type": "text", "parts": ["Fixed."]},
                "metadata": {"model_slug": "gpt-6.3-astra-wm"}})),
            // Asked again from the same prompt: a branch the app no longer shows.
            message("old", "u1", 1797034400.0, serde_json::json!({
                "author": {"role": "assistant"}, "recipient": "all", "content": {"content_type": "text", "parts": ["An older answer"]}, "metadata": {}})),
        ];
        serde_json::json!({
            "conversation_id": "6b000000-0000-83ee-0000-0000000000a1", "title": "Plan the booking rail",
            "create_time": 1797034400.5, "update_time": 1797034422.0, "gizmo_id": "g-p-f541", "is_archived": false,
            "current_node": "a1", "mapping": nodes.into_iter().collect::<serde_json::Map<String, Value>>(),
        })
    }

    fn copy_path() -> PathBuf {
        PathBuf::from("/archive/chatgpt/6b000000-0000-83ee-0000-0000000000a1.json.zst")
    }

    #[test]
    fn a_saved_thread_is_recognized_and_named_by_its_file() {
        assert!(is_copy(&copy_path()));
        assert!(is_codex_path(&copy_path()));
        assert!(!is_copy(Path::new("/archive/chatgpt/6b000000-0000-83ee-0000-0000000000a1.json.zst.42.tmp")));
        assert!(!is_copy(Path::new("/archive/other/6b000000-0000-83ee-0000-0000000000a1.json.zst")));
        assert_eq!(session_id_from_path(&copy_path()), "6b000000-0000-83ee-0000-0000000000a1");
    }

    #[test]
    fn the_shown_branch_becomes_the_same_events_as_a_codex_session() {
        let session = session_from(&conversation());
        let kinds: Vec<String> = session
            .events
            .iter()
            .map(|event| match event {
                Event::User { text, .. } => format!("user:{}", text),
                Event::Block { block: MessageBlock::Thinking { text }, .. } => format!("thinking:{}", text),
                Event::Block { block: MessageBlock::Text { text }, .. } => format!("text:{}", text),
                Event::Block { block: MessageBlock::Plan { items }, .. } => format!("plan:{}", items.len()),
                Event::Tool { call, .. } => format!("tool:{}:{}:{}:{}", call.name, call.summary, call.output, call.failed),
                _ => "other".to_string(),
            })
            .collect();
        assert_eq!(kinds, vec![
            "user:fix the build\nAttached file: notes.pdf",
            "thinking:**Looking around**\n\nStart with git.",
            "tool:Shell:git log --format=\"%h\" | head:abc123:false",
            "tool:ViewImage:Opened /work/app/shot.png:Opened /work/app/shot.png:false",
            "tool:Edit:src/a.rs:partial\n[cancelled]:true",
            "tool:WebSearch:rust zstd:zstd crate\nhttps://docs.rs/zstd:false",
            "plan:2",
            "text:Fixed.",
        ]);
        let Event::User { images, .. } = &session.events[0] else { panic!("expected the prompt") };
        assert_eq!(images.len(), 1, "the attached picture keeps its place as a card");
        assert!(images[0].data_url.starts_with("data:image/svg+xml;utf8,") && images[0].data_url.contains("Image%20kept%20in%20ChatGPT"));
        let Event::Tool { call: edit, .. } = &session.events[4] else { panic!("expected the patch") };
        assert_eq!(edit.edits[0].path, "/work/app/src/a.rs");
        assert_eq!((edit.edits[0].old.as_deref(), edit.edits[0].new.as_deref()), (Some("old"), Some("new")));
        assert_eq!(session.active_ms, 120_000);
        assert_eq!(session.turns, 1);
        assert_eq!(session.models, vec!["gpt-6.3-astra-wm"]);
    }

    #[test]
    fn the_list_learns_title_folder_project_and_times_from_the_copy() {
        let meta = meta_from(&conversation(), &copy_path());
        assert_eq!(meta.id, "6b000000-0000-83ee-0000-0000000000a1");
        assert_eq!(meta.cwd, "/work/app");
        assert_eq!(meta.prompts, 1);
        assert!(meta.first_prompt.as_deref().is_some_and(|prompt| prompt.starts_with("fix the build")));
        assert_eq!(meta.first_timestamp.as_deref(), Some("2026-12-12T00:13:20.500Z"));
        assert_eq!(meta.last_message_timestamp.as_deref(), Some("2026-12-12T00:13:42.000Z"));
        let facts = meta.chatgpt.clone().unwrap();
        assert_eq!((facts.title.as_deref(), facts.project.as_deref(), facts.archived), (Some("Plan the booking rail"), Some("g-p-f541"), false));
    }

    #[test]
    fn a_thread_goes_where_it_ran_then_to_its_paired_folder_then_to_the_chatgpt_group() {
        let mut meta = meta_from(&conversation(), &copy_path());
        let folders = HashMap::from([("g-p-f541".to_string(), "/paired".to_string())]);
        assert_eq!(folder_of(&meta, &folders), "/work/app");
        meta.cwd.clear();
        assert_eq!(folder_of(&meta, &folders), "/paired");
        assert_eq!(folder_of(&meta, &HashMap::new()), "ChatGPT");
    }

    #[test]
    fn blanked_calls_say_so_and_empty_replies_to_nothing_are_dropped() {
        let mut thread = conversation();
        let nodes = thread["mapping"].as_object_mut().unwrap();
        nodes.insert("w2".into(), serde_json::json!({ "parent": "a1", "message": {
            "id": "w2", "author": {"role": "assistant"}, "recipient": "web.run", "content": {"content_type": "text", "parts": [""]}, "metadata": {}}}));
        nodes.insert("e1".into(), serde_json::json!({ "parent": "w2", "message": {
            "id": "e1", "author": {"role": "user"}, "recipient": "all", "content": {"content_type": "text", "parts": ["next"]}, "metadata": {}}}));
        nodes.insert("e2".into(), serde_json::json!({ "parent": "e1", "message": {
            "id": "e2", "author": {"role": "tool", "name": "api_tool"}, "recipient": "all", "content": {"content_type": "text", "parts": [""]}, "metadata": {}}}));
        thread["current_node"] = Value::from("e2");
        let events = session_from(&thread).events;
        let Some(Event::Tool { call, .. }) = events.iter().rev().nth(1) else { panic!("expected the search") };
        assert_eq!(call.summary, "Web search · query not recorded");
        assert!(matches!(events.last(), Some(Event::User { text, .. }) if text == "next"));
    }

    #[test]
    fn executor_commands_lose_both_shell_wrappers_and_their_escaping() {
        assert_eq!(shell_command(r#"bash -lc /bin/zsh -lc "echo \"\$HOME\" \\ \`x\`""#), r#"echo "$HOME" \ `x`"#);
        assert_eq!(shell_command("bash -lc ls -la"), "ls -la");
        assert_eq!(shell_command("plain"), "plain");
    }

    #[test]
    fn connector_calls_are_named_like_codex_connector_tools() {
        assert_eq!(connector_tool_name("/connector_2128aebfecb84f64a069897515042a44/link_6a71d374d1288191b470ee420602191c/search_emails"), "mcp__connector__search_emails");
        assert_eq!(connector_tool_name("/connector_openai_personal_context/implicit_link::connector_openai_personal_context/search"), "mcp__openai_personal_context__search");
        assert_eq!(connector_tool_name("/computer_use/none/get_app_state"), "mcp__computer_use__get_app_state");
        assert_eq!(connector_tool_name("/solo"), "solo");
        let mut call = plain_call("mcp__connector__search_emails", "c", "", String::new());
        add_output(&mut call, &serde_json::json!({ "content": {"content_type": "text", "parts": ["3 emails"]}, "metadata": {"invoked_resource": {"app_name": "Gmail"}} }));
        assert_eq!((call.name.as_str(), call.output.as_str()), ("mcp__Gmail__search_emails", "3 emails"));
    }

    #[test]
    fn citation_markers_become_what_chatgpts_copy_gives() {
        let text = "Kiro is vegan \u{e200}cite\u{e202}turn0search0\u{e201}. \u{e200}entity\u{e202}[\"company\",\"Pomo\",\"x\"]\u{e201} too.\u{e200}filecite\u{e202}turn4file0\u{e201} \u{e200}filecite\u{e202}turn0file0\u{e201}\n::browser-complete{title=\"Checked access\"}\n\u{e200}i\u{e202}turn1image1\u{e201}";
        let metadata = serde_json::json!({ "content_references": [
            {"matched_text": "\u{e200}cite\u{e202}turn0search0\u{e201}", "alt": "([Kiro](https://kiro.com))", "type": "grouped_webpages"},
            {"matched_text": "\u{e200}filecite\u{e202}turn0file0\u{e201}", "alt": null, "type": "file", "name": "brief.md"},
            {"matched_text": "\u{e200}i\u{e202}turn1image1\u{e201}", "alt": "[![Temple](https://bing.net/t.jpg)](https://temple.in)\n", "type": "image_v2"},
            {"matched_text": " ", "alt": "", "type": "sources_footnote"},
        ]});
        assert_eq!(
            readable_reply(text, &metadata),
            "Kiro is vegan ([Kiro](https://kiro.com)). Pomo too. [brief.md]\n*Checked access*\n[Image: Temple](https://temple.in)"
        );
        assert_eq!(pictures_as_links("see ![a chart](https://x/c.png) here"), "see [Image: a chart](https://x/c.png) here");
        assert_eq!(without_directives(":::writing{variant=\"social_post\" id=\"1\"}\nThe post.\n:::\nAfter."), "The post.\nAfter.");
        assert_eq!(pictures_as_links("![](u) and ![x"), "[Image: picture](u) and ![x");
    }

    #[test]
    fn replies_match_the_call_they_answer() {
        assert!(answers("container.exec", "container.exec"));
        assert!(answers("api_tool.call_tool", "api_tool"));
        assert!(answers("web", "web.run"));
        assert!(!answers("container.exec", "container.open_image"));
        assert!(!answers("web", "webhook"));
    }

    #[test]
    fn a_copy_is_fetched_again_only_after_chatgpt_changed_the_thread() {
        let folder = std::env::temp_dir().join(format!("cs_chatgpt_fetch_{}", std::process::id()));
        let copy = folder.join("a.json.zst");
        assert!(needs_fetch(&copy, 1.0), "missing");
        fs::create_dir_all(&folder).unwrap();
        fs::write(&copy, b"x").unwrap();
        let now = chrono::Utc::now().timestamp() as f64;
        assert!(!needs_fetch(&copy, now - 3600.0), "unchanged since saved");
        assert!(needs_fetch(&copy, now + 3600.0), "changed after saving");
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_copy_lands_where_the_archive_is_when_it_is_written() {
        let archive = std::env::temp_dir().join(format!("cs_chatgpt_move_{}", std::process::id()));
        let find_archive = || {
            assert!(ARCHIVE_WRITE_LOCK.try_lock().is_err(), "looked up while no move can be under way");
            Some(archive.clone())
        };
        save(find_archive, "thread", b"{}").unwrap();
        let saved: Vec<_> = fs::read_dir(archive.join(FOLDER)).unwrap().flatten().map(|entry| entry.file_name()).collect();
        let _ = fs::remove_dir_all(&archive);
        assert_eq!(saved, ["thread.json.zst"]);
    }

    #[test]
    fn only_the_conversation_asked_for_is_kept() {
        let body = serde_json::to_vec(&conversation()).unwrap();
        assert!(is_conversation(&body, "6b000000-0000-83ee-0000-0000000000a1"));
        assert!(!is_conversation(&body, "another"));
        assert!(!is_conversation(b"<html>Just a moment...</html>", "6b000000-0000-83ee-0000-0000000000a1"));
    }

    #[test]
    fn fetching_is_on_until_turned_off_and_stays_as_set() {
        let file = std::env::temp_dir().join(format!("cs_chatgpt_setting_{}", std::process::id())).join("chatgpt.json");
        assert!(enabled_in(&file), "absent means on");
        write_enabled(&file, false).unwrap();
        assert!(!enabled_in(&file));
        write_enabled(&file, true).unwrap();
        assert!(enabled_in(&file));
        fs::write(&file, b"not json").unwrap();
        assert!(enabled_in(&file), "a damaged setting falls back to on");
        let _ = fs::remove_dir_all(file.parent().unwrap());
    }

    #[test]
    fn a_token_says_when_it_expires() {
        use base64::Engine;
        let claims = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(br#"{"exp":1797065412}"#);
        assert_eq!(expires_at(&format!("header.{}.signature", claims)), Some(1797065412));
        assert_eq!(expires_at("not-a-token"), None);
    }

    #[test]
    fn database_paths_are_escaped_for_sqlite_uris() {
        assert_eq!(uri_path(Path::new("/Users/a b/x?#%.db")), "/Users/a%20b/x%3F%23%25.db");
    }
}
