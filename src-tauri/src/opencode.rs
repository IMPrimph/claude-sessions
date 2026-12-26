//! OpenCode sessions, whichever model ran them (DeepSeek, Kimi, GLM and the rest). OpenCode keeps
//! every session in one SQLite database, `<XDG data>/opencode/opencode.db`: a `session_v2` row per
//! session and its `session_message` rows in order (the older `session`/`message` tables were
//! migrated into these). A helper OpenCode starts is a session of its own with a `parent_id`.
//!
//! Newer versions keep an assistant message's parts (its text, reasoning and tool calls) in
//! `session_part` rows and leave the message's own `content` empty; older ones keep them inline.
//!
//! There's no file per session, so a session's path is the database's with `#<session id>` added,
//! and everything that opens a session by path finds it through that. The messages become the
//! same events as a Codex session, so the conversation, changes, stats and export all follow.

use super::*;

/// Between the database's path and the session id in a session's path.
const SESSION_MARK: char = '#';

/// OpenCode's database, where it keeps its data on every platform: XDG's data folder.
fn database() -> Option<PathBuf> {
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| dirs::home_dir().map(|home| home.join(".local").join("share")))
        .map(|data| data.join("opencode").join("opencode.db"))
        .filter(|path| path.exists())
}

/// The id names a row in a query, so nothing else gets through.
fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.chars().all(|character| character.is_ascii_alphanumeric() || character == '_' || character == '-')
}

/// `<…>/opencode.db#ses_…` → the database and the session id.
fn split(path: &Path) -> Option<(PathBuf, &str)> {
    let (database, id) = path.to_str()?.rsplit_once(SESSION_MARK)?;
    (database.ends_with("opencode.db") && valid_id(id)).then(|| (PathBuf::from(database), id))
}

pub(crate) fn is_session(path: &Path) -> bool {
    split(path).is_some_and(|(database, _)| database.exists())
}

fn session_path(database: &Path, id: &str) -> String {
    format!("{}{}{}", database.display(), SESSION_MARK, id)
}

/// When the session's database last changed, and its size, standing in for a transcript file's.
/// Writes land in the write-ahead log first, so it counts too.
pub(super) fn stamp(path: &Path) -> std::io::Result<(SystemTime, u64)> {
    let (database, _) = split(path).ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "not an OpenCode session"))?;
    let main = fs::metadata(&database)?;
    let log = fs::metadata(database.with_extension("db-wal")).ok();
    let modified = log.as_ref().and_then(|log| log.modified().ok()).into_iter().chain(main.modified().ok()).max().unwrap_or(SystemTime::UNIX_EPOCH);
    Ok((modified, main.len() + log.map_or(0, |log| log.len())))
}

/// Milliseconds since 1970, as OpenCode records them, in the UTC form the app sorts by.
fn time_of(millis: &Value) -> Option<String> {
    chrono::DateTime::from_timestamp_millis(millis.as_i64()?).map(|time| time.to_rfc3339_opts(chrono::SecondsFormat::Millis, true))
}

const LIST_SQL: &str = "select s.id, s.title, s.directory, s.time_created, s.time_updated, s.time_archived, \
    (select count(*) from session_message m where m.session_id = s.id and m.type = 'user') prompts, \
    (select substr(json_extract(m.data, '$.text'), 1, 400) from session_message m where m.session_id = s.id and m.type = 'user' order by m.seq limit 1) first_prompt, \
    (select max(m.time_created) from session_message m where m.session_id = s.id and m.type in ('user', 'assistant')) last_message \
    from session_v2 s where s.parent_id is null";

/// Top-level sessions that reached a prompt; helpers belong to their parent.
pub(crate) fn sessions() -> Vec<SessionInfo> {
    database().map(|database| sessions_in(&database)).unwrap_or_default()
}

fn sessions_in(database: &Path) -> Vec<SessionInfo> {
    query(database, LIST_SQL)
        .unwrap_or_default()
        .iter()
        .filter(|row| row["prompts"].as_u64().unwrap_or(0) > 0 && valid_id(text_field(row, "id")))
        .map(|row| {
            let id = text_field(row, "id");
            let directory = text_field(row, "directory").to_string();
            SessionInfo {
                session_id: id.to_string(),
                tool: "opencode".to_string(),
                archived_in_tool: !row["time_archived"].is_null(),
                summary: None,
                custom_title: None,
                ai_title: Some(text_field(row, "title").to_string()).filter(|title| !title.trim().is_empty()),
                first_prompt: Some(text_field(row, "first_prompt").chars().take(200).collect::<String>()).filter(|prompt| !prompt.trim().is_empty()),
                project_name: project_name_of(&directory),
                project_path: directory,
                created: time_of(&row["time_created"]),
                modified: time_of(&row["last_message"]).or_else(|| time_of(&row["time_updated"])),
                last_written: time_of(&row["time_updated"]),
                conversation_count: row["prompts"].as_u64().unwrap_or(0),
                git_branch: None,
                forked_from_session_id: None,
                jsonl_path: session_path(database, id),
                chatgpt_url: None,
            }
        })
        .collect()
}

/// A database that's there but won't open would otherwise look like no OpenCode history at all.
pub(crate) fn read_problems() -> Vec<String> {
    let Some(database) = database() else { return Vec::new() };
    match query(&database, "select count(*) n from session_v2") {
        Ok(_) => Vec::new(),
        Err(problem) => vec![format!("Couldn't read OpenCode sessions in {}: {}", database.display(), problem)],
    }
}

/// What the Codex code asks of a session's metadata: its id, folder and parent.
pub(super) fn meta(path: &Path) -> Option<CodexMeta> {
    let (database, id) = split(path)?;
    let rows = query(&database, &format!("select directory, parent_id from session_v2 where id = '{}'", id)).ok()?;
    let row = rows.first()?;
    Some(CodexMeta {
        id: id.to_string(),
        cwd: text_field(row, "directory").to_string(),
        parent_id: row["parent_id"].as_str().map(String::from),
        has_session_meta: true,
        ..Default::default()
    })
}

/// Helpers this session started, oldest first.
fn children(path: &Path) -> Vec<(String, Value)> {
    let Some((database, id)) = split(path) else { return Vec::new() };
    query(&database, &format!("select id, title, agent from session_v2 where parent_id = '{}' order by time_created", id))
        .unwrap_or_default()
        .into_iter()
        .filter(|row| valid_id(text_field(row, "id")))
        .map(|row| (session_path(&database, text_field(&row, "id")), row))
        .collect()
}

pub(super) fn child_paths(path: &Path) -> Vec<PathBuf> {
    children(path).into_iter().map(|(child, _)| PathBuf::from(child)).collect()
}

pub(super) fn subagents(path: &Path) -> Vec<SubagentInfo> {
    children(path)
        .into_iter()
        .map(|(child, row)| SubagentInfo {
            description: Some(text_field(&row, "title").to_string()).filter(|title| !title.is_empty()),
            agent_type: Some(text_field(&row, "agent").to_string()).filter(|agent| !agent.is_empty()),
            agent_id: text_field(&row, "id").to_string(),
            jsonl_path: child,
            tool_use_id: None,
            workflow_run: None,
        })
        .collect()
}

fn messages(path: &Path) -> Result<Vec<(String, Value)>, String> {
    let (database, id) = split(path).ok_or_else(|| "Not an OpenCode session".to_string())?;
    let rows = query(&database, &format!("select id, type, data from session_message where session_id = '{}' order by seq", id))?;
    // Versions without the table have every part inline.
    let part_rows = query(&database, &format!("select message_id, data from session_part where session_id = '{}' order by message_id, ordinal", id)).unwrap_or_default();
    let mut parts: HashMap<String, Vec<Value>> = HashMap::new();
    for row in &part_rows {
        if let Ok(part) = serde_json::from_str(text_field(row, "data")) {
            parts.entry(text_field(row, "message_id").to_string()).or_default().push(part);
        }
    }
    Ok(rows
        .iter()
        .filter_map(|row| {
            let mut data: Value = serde_json::from_str(text_field(row, "data")).ok()?;
            let inline_is_empty = data["content"].as_array().is_none_or(|content| content.is_empty());
            if let (true, Some(own_parts)) = (inline_is_empty, parts.remove(text_field(row, "id"))) {
                data["content"] = Value::Array(own_parts);
            }
            Some((text_field(row, "type").to_string(), data))
        })
        .collect())
}

pub(super) fn parse_session(path: &Path) -> Result<CodexSession, String> {
    Ok(session_from(&messages(path)?))
}

/// A tool's text output: its text blocks, joined.
fn output_text(state: &Value) -> String {
    state["content"].as_array().into_iter().flatten().filter_map(|block| block.get("text").and_then(|text| text.as_str())).collect::<Vec<_>>().join("\n")
}

fn output_images(state: &Value) -> Vec<String> {
    state["content"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|block| text_field(block, "type") == "file" && text_field(block, "mime").starts_with("image/") && !text_field(block, "data").is_empty())
        .map(|block| format!("data:{};base64,{}", text_field(block, "mime"), text_field(block, "data")))
        .collect()
}

/// One tool call, named the way the app names other tools' calls so it gets the same treatment.
fn tool_event(part: &Value, timestamp: String) -> Event {
    let state = &part["state"];
    let input = &state["input"];
    let id = text_field(part, "id");
    let name = text_field(part, "name");
    let completed = text_field(state, "status") == "completed";
    // Newer versions call it `filePath`, older ones `path`.
    let file = [text_field(input, "filePath"), text_field(input, "path")].into_iter().find(|path| !path.is_empty()).unwrap_or("").to_string();
    let pretty = || serde_json::to_string_pretty(input).unwrap_or_default();
    let mut call = match name {
        "bash" | "shell" => {
            let command = text_field(input, "command");
            plain_call("Shell", id, command, command.to_string())
        }
        "read" => {
            let mut read = plain_call("Read", id, &file, String::new());
            read.reads = vec![file.clone()];
            read
        }
        "glob" => plain_call("Glob", id, text_field(input, "pattern"), pretty()),
        "grep" => plain_call("Grep", id, text_field(input, "pattern"), pretty()),
        "edit" => {
            let mut edit = plain_call("Edit", id, &file, pretty());
            if completed {
                let text = |key: &str| Some(text_field(input, key).to_string());
                edit.edits = vec![PatchEdit { path: file.clone(), action: "edit", old: text("oldString"), new: text("newString") }];
            }
            edit
        }
        "write" => {
            let mut write = plain_call("Write", id, &file, String::new());
            if completed {
                write.edits = vec![PatchEdit { path: file.clone(), action: "write", old: None, new: Some(text_field(input, "content").to_string()) }];
            }
            write
        }
        "websearch" => plain_call("WebSearch", id, text_field(input, "query"), String::new()),
        "webfetch" => plain_call("WebFetch", id, text_field(input, "url"), String::new()),
        "todowrite" => {
            let items = input["todos"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|todo| PlanItem { content: text_field(todo, "content").to_string(), status: text_field(todo, "status").to_string() })
                .collect();
            return Event::Block { block: MessageBlock::Plan { items }, timestamp };
        }
        "subagent" => {
            let mut agent = plain_call("Agent", id, text_field(input, "description"), text_field(input, "prompt").to_string());
            agent.agent_id = state["metadata"]["sessionID"].as_str().map(String::from);
            agent
        }
        "skill" => plain_call("Skill", id, text_field(input, "id"), String::new()),
        "execute" => {
            let code = text_field(input, "code");
            plain_call("Script", id, first_line_of(code), code.to_string())
        }
        // The model's call didn't parse; this says which tool it meant and why.
        "invalid" => {
            let meant = text_field(input, "tool");
            let mut invalid = plain_call(if meant.is_empty() { "invalid" } else { meant }, id, first_line_of(text_field(input, "error")), String::new());
            invalid.failed = true;
            invalid
        }
        other => plain_call(other, id, &tool_summary(other, input), pretty()),
    };
    call.output = output_text(state);
    call.images = output_images(state);
    if !completed {
        call.failed = true;
        let reason = text_field(&state["error"], "message");
        if call.output.is_empty() {
            call.output = reason.to_string();
        }
    }
    if let Some(exit_code) = state["metadata"]["exit"].as_i64().filter(|code| *code != 0) {
        call.failed = true;
        call.output = format!("{}\n[exit code {}]", call.output.trim_end(), exit_code).trim_start().to_string();
    }
    if call.summary.trim().is_empty() && call.input.trim().is_empty() {
        call.summary = first_line_of(&call.output).chars().take(TOOL_SUMMARY_LIMIT).collect();
    }
    Event::Tool { call, timestamp }
}

fn user_event(data: &Value, timestamp: String) -> Option<Event> {
    let images: Vec<MessageImage> = data["files"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|attached| text_field(attached, "mime").starts_with("image/") && !text_field(attached, "data").is_empty())
        .enumerate()
        .map(|(position, attached)| MessageImage { number: position as u32 + 1, data_url: format!("data:{};base64,{}", text_field(attached, "mime"), text_field(attached, "data")) })
        .collect();
    let mut text = text_field(data, "text").trim().to_string();
    for attached in data["files"].as_array().into_iter().flatten().filter(|attached| !text_field(attached, "mime").starts_with("image/")) {
        if !text.is_empty() {
            text.push('\n');
        }
        text.push_str(&format!("Attached file: {}", text_field(attached, "name")));
    }
    (!text.is_empty() || !images.is_empty()).then_some(Event::User { text, images, timestamp })
}

/// Injected context (`synthetic` instructions, `system` notices) and model switches aren't
/// part of the conversation; the models used still show in the stats.
fn session_from(messages: &[(String, Value)]) -> CodexSession {
    let mut session = CodexSession::default();
    let mut models = HashSet::new();
    let mut cost = 0.0;
    for (kind, data) in messages {
        let timestamp = time_of(&data["time"]["created"]).unwrap_or_default();
        match kind.as_str() {
            "user" => session.events.extend(user_event(data, timestamp)),
            "assistant" => {
                let model = &data["model"];
                if !text_field(model, "id").is_empty() {
                    models.insert(format!("{}/{}", text_field(model, "providerID"), text_field(model, "id")).trim_start_matches('/').to_string());
                }
                let tokens = &data["tokens"];
                let number = |value: &Value| value.as_u64().unwrap_or(0);
                session.usage.0 += number(&tokens["input"]);
                session.usage.1 += number(&tokens["output"]) + number(&tokens["reasoning"]);
                session.usage.2 += number(&tokens["cache"]["read"]);
                session.usage.3 += number(&tokens["cache"]["write"]);
                cost += data["cost"].as_f64().unwrap_or(0.0);
                if let (Some(started), Some(finished)) = (data["time"]["created"].as_i64(), data["time"]["completed"].as_i64()) {
                    session.active_ms += finished.saturating_sub(started).max(0) as u64;
                }
                for part in data["content"].as_array().into_iter().flatten() {
                    let text = text_field(part, "text");
                    match text_field(part, "type") {
                        "reasoning" if !text.trim().is_empty() => session.events.push(Event::Block { block: MessageBlock::Thinking { text: text.to_string() }, timestamp: timestamp.clone() }),
                        "text" if !text.trim().is_empty() => session.events.push(Event::Block { block: MessageBlock::Text { text: text.to_string() }, timestamp: timestamp.clone() }),
                        "tool" => session.events.push(tool_event(part, timestamp.clone())),
                        _ => {}
                    }
                }
                match text_field(&data["error"], "type") {
                    "" => {}
                    "aborted" => session.events.push(Event::Aborted { timestamp }),
                    _ => session.events.push(Event::Failure { text: text_field(&data["error"], "message").to_string(), timestamp }),
                }
            }
            "compaction" => {
                let summary = text_field(data, "summary");
                let text = if summary.trim().is_empty() { "OpenCode compacted the conversation here.".to_string() } else { summary.to_string() };
                session.events.push(Event::Compaction { text, timestamp });
            }
            // How a turn ended. A failure the reply already reported isn't repeated.
            "idle" => match text_field(data, "outcome") {
                "interrupted" if !matches!(session.events.last(), Some(Event::Aborted { .. })) => session.events.push(Event::Aborted { timestamp }),
                "failed" => {
                    let text = text_field(&data["error"], "message").to_string();
                    let already_said = matches!(session.events.last(), Some(Event::Failure { text: said, .. }) if *said == text);
                    if !already_said {
                        session.events.push(Event::Failure { text, timestamp });
                    }
                }
                _ => {}
            },
            _ => {}
        }
    }
    session.turns = user_prompts(&session.events) as u64;
    session.cost = Some(cost);
    session.models = models.into_iter().collect();
    session.models.sort();
    session
}

/// The session's copy in its archive folder.
pub(super) fn saved_copy(folder: &Path) -> Option<SessionInfo> {
    let database = folder.join(COPY_NAME);
    database.exists().then(|| sessions_in(&database)).and_then(|sessions| sessions.into_iter().next())
}

/// Named like the original, so everything that opens a session by path opens the copy too.
const COPY_NAME: &str = "opencode.db";

/// Copy one session, its helpers and theirs into a small database of the same shape. Built under
/// another name and moved into place, so an interrupted save leaves the last good copy.
pub(super) fn save_copy(source: &Path, folder: &Path) -> Result<(), String> {
    let (database, id) = split(source).ok_or_else(|| "Not an OpenCode session".to_string())?;
    let updated = |database: &Path| -> Option<i64> {
        query(database, &format!("select time_updated from session_v2 where id = '{}'", id)).ok()?.first()?["time_updated"].as_i64()
    };
    let destination = folder.join(COPY_NAME);
    let live_update = updated(&database).ok_or_else(|| "OpenCode no longer has this session".to_string())?;
    if destination.exists() && updated(&destination) == Some(live_update) {
        return Ok(());
    }
    let has_parts = !query(&database, "select 1 from sqlite_master where type = 'table' and name = 'session_part'")?.is_empty();
    let building = folder.join("opencode-copy.tmp");
    // A database OpenCode has closed can only be opened as a file nothing will change; see `query`.
    let mut problem = String::new();
    for mode in ["mode=ro", "immutable=1"] {
        let _ = fs::remove_file(&building);
        let family = format!(
            "with recursive family(id) as (select '{}' union select s.id from live.session_v2 s join family on s.parent_id = family.id)",
            id
        );
        let mut sql = format!(
            "attach 'file:{}?{}' as live; begin; \
             create table session_v2 as {family} select * from live.session_v2 where id in (select id from family); \
             create table session_message as {family} select * from live.session_message where session_id in (select id from family);",
            uri_path(&database).replace('\'', "''"),
            mode
        );
        if has_parts {
            sql.push_str(&format!(" create table session_part as {family} select * from live.session_part where session_id in (select id from family);"));
        }
        sql.push_str(" commit;");
        // An empty URI query is enough to have sqlite3 read the attached name as one too.
        let output = std::process::Command::new("/usr/bin/sqlite3")
            .arg("-bail")
            .arg(format!("file:{}?mode=rwc", uri_path(&building)))
            .arg(&sql)
            .output()
            .map_err(|run_error| format!("Couldn't run sqlite3: {}", run_error))?;
        if output.status.success() && updated(&building).is_some() {
            return fs::rename(&building, &destination).map_err(|move_error| format!("Couldn't keep the copy: {}", move_error));
        }
        problem = String::from_utf8_lossy(&output.stderr).trim().to_string();
    }
    let _ = fs::remove_file(&building);
    Err(format!("Couldn't copy this session out of OpenCode: {}", problem))
}

/// Sessions with every word in their name, folder or messages, newest first. Saved copies are
/// searched when OpenCode no longer has the session.
pub(crate) fn search(query_words: &[&str], archived: &[SessionInfo], is_stale: &(dyn Fn() -> bool + Sync)) -> Vec<GlobalSearchResult> {
    let live = database();
    let mut results = live.as_deref().map(|database| search_in(database, query_words, is_stale)).unwrap_or_default();
    let live_ids: HashSet<String> = live.as_deref().map(sessions_in).unwrap_or_default().into_iter().map(|session| session.session_id).collect();
    for session in archived.iter().filter(|session| session.tool == "opencode" && !live_ids.contains(&session.session_id)) {
        if let Some((database, _)) = split(Path::new(&session.jsonl_path)) {
            results.extend(search_in(&database, query_words, is_stale));
        }
    }
    results
}

/// The database narrows it to sessions whose text holds the words; only those are read.
fn search_in(database: &Path, query_words: &[&str], is_stale: &(dyn Fn() -> bool + Sync)) -> Vec<GlobalSearchResult> {
    let contains_all = |text: &str| {
        let lowered = text.to_lowercase();
        query_words.iter().all(|word| lowered.contains(word))
    };
    // Words a JSON string would write differently can't be looked for in its raw text.
    let plain = query_words.iter().all(|word| word.chars().all(|character| character.is_ascii() && !matches!(character, '"' | '\\')));
    // A database too old for the parts table can't be narrowed this way, so every session is read.
    let may_match: Option<HashSet<String>> = plain
        .then(|| {
            let conditions = query_words
                .iter()
                .map(|word| format!("lower(data) like '%{}%' escape '\\'", word.replace('\'', "''").replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_")))
                .collect::<Vec<_>>()
                .join(" and ");
            let sql = format!(
                "select distinct session_id from session_message where type in ('user', 'assistant') and {conditions} \
                 union select distinct session_id from session_part where type = 'text' and {conditions}"
            );
            query(database, &sql).ok().map(|rows| rows.iter().map(|row| text_field(row, "session_id").to_string()).collect())
        })
        .flatten();
    let mut results = Vec::new();
    for session in sessions_in(database) {
        if is_stale() {
            return Vec::new();
        }
        let session_name = session.ai_title.clone().or(session.first_prompt.clone()).unwrap_or_else(|| session.session_id.clone());
        let result = |matched_text: String, match_source: &str, timestamp: Option<String>| GlobalSearchResult {
            session_id: session.session_id.clone(),
            tool: "opencode".to_string(),
            project_name: session.project_name.clone(),
            project_path: session.project_path.clone(),
            session_name: session_name.chars().take(120).collect(),
            matched_text,
            match_source: match_source.to_string(),
            timestamp,
            jsonl_path: session.jsonl_path.clone(),
        };
        if contains_all(&format!("{} {}", session_name, session.project_name)) {
            results.push(result(session.first_prompt.clone().filter(|prompt| prompt != &session_name).unwrap_or_default(), "session_name", session.created.clone()));
            continue;
        }
        if may_match.as_ref().is_some_and(|ids| !ids.contains(&session.session_id)) {
            continue;
        }
        let Ok(parsed) = parse_session(Path::new(&session.jsonl_path)) else { continue };
        let found = parsed.events.into_iter().find_map(|event| match event {
            Event::User { text, timestamp, .. } | Event::Block { block: MessageBlock::Text { text }, timestamp } if contains_all(&text) => Some((text, timestamp)),
            _ => None,
        });
        if let Some((text, timestamp)) = found {
            results.push(result(match_snippet(&text, query_words), "message", Some(timestamp)));
        }
    }
    results
}

#[cfg(test)]
mod tests {
    use super::*;

    fn message(kind: &str, data: Value) -> (String, Value) {
        (kind.to_string(), data)
    }

    fn thread() -> Vec<(String, Value)> {
        vec![
            message("synthetic", serde_json::json!({ "time": {"created": 1}, "text": "Instructions from AGENTS.md" })),
            message("user", serde_json::json!({ "time": {"created": 1795996400000_i64}, "text": "fix the parser",
                "files": [{"data": "iVBOR", "mime": "image/png", "name": "clipboard"}, {"data": "x", "mime": "application/pdf", "name": "spec.pdf"}] })),
            message("assistant", serde_json::json!({ "model": {"providerID": "opencode-go", "id": "deepseek-v4.1-flash"},
                "time": {"created": 1795996401000_i64, "completed": 1795996411000_i64}, "cost": 0.0125,
                "tokens": {"input": 100, "output": 20, "reasoning": 5, "cache": {"read": 50, "write": 7}},
                "content": [
                    {"type": "reasoning", "text": "Look at the parser first."},
                    {"type": "tool", "id": "c1", "name": "bash", "state": {"status": "completed", "input": {"command": "cargo test"}, "content": [{"type": "text", "text": "1 failed"}], "metadata": {"exit": 101}}},
                    {"type": "tool", "id": "c2", "name": "edit", "state": {"status": "completed", "input": {"filePath": "/work/a.rs", "oldString": "old", "newString": "new"}, "content": [{"type": "text", "text": "Edited"}]}},
                    {"type": "tool", "id": "c3", "name": "edit", "state": {"status": "error", "input": {"filePath": "/work/a.rs", "oldString": "same", "newString": "same"}, "error": {"type": "tool.execution", "message": "No changes to apply"}}},
                    {"type": "tool", "id": "c4", "name": "todowrite", "state": {"status": "completed", "input": {"todos": [{"content": "Fix", "status": "completed"}, {"content": "Test", "status": "pending"}]}}},
                    {"type": "tool", "id": "c5", "name": "subagent", "state": {"status": "completed", "input": {"agent": "explore", "description": "Map the scripts", "prompt": "Explore scripts/"}, "content": [{"type": "text", "text": "Done"}], "metadata": {"sessionID": "ses_child"}}},
                    {"type": "tool", "id": "c6", "name": "invalid", "state": {"status": "completed", "input": {"tool": "read", "error": "JSON parsing failed"}, "content": [{"type": "text", "text": "The arguments provided to the tool are invalid"}]}},
                    {"type": "text", "text": "Fixed it."},
                ] })),
            message("model-switched", serde_json::json!({ "time": {"created": 1795996412000_i64}, "model": {"id": "gemini-4-neon"} })),
            message("assistant", serde_json::json!({ "model": {"providerID": "opencode", "id": "gemini-4-neon"}, "time": {"created": 1795996413000_i64},
                "content": [], "error": {"type": "provider.quota", "message": "Insufficient balance"} })),
            message("idle", serde_json::json!({ "time": {"created": 1795996414000_i64}, "outcome": "failed", "error": {"message": "Insufficient balance"} })),
            message("compaction", serde_json::json!({ "time": {"created": 1795996415000_i64}, "status": "completed", "summary": "## Objective\n- fix" })),
            message("assistant", serde_json::json!({ "model": {"providerID": "opencode", "id": "gemini-4-neon"}, "time": {"created": 1795996416000_i64},
                "content": [{"type": "text", "text": "Stopping"}], "error": {"type": "aborted", "message": "Aborted"} })),
            message("idle", serde_json::json!({ "time": {"created": 1795996417000_i64}, "outcome": "interrupted" })),
        ]
    }

    /// A real database in both layouts: one session with its parts inline, one with them in
    /// `session_part`, which also started a helper.
    #[test]
    fn sessions_read_the_same_whichever_table_holds_their_parts() {
        let folder = std::env::temp_dir().join(format!("cs_opencode_{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let database = folder.join("opencode.db");
        let _ = fs::remove_file(&database);
        let sql = r#"
            create table session_v2 (id text primary key, parent_id text, title text, agent text, directory text, time_created integer, time_updated integer, time_archived integer);
            create table session_message (id text primary key, session_id text, type text, seq integer, time_created integer, data text);
            create table session_part (message_id text, session_id text, ordinal integer, type text, data text);
            insert into session_v2 values ('ses_old', null, 'Old style', 'build', '/work', 1, 2, null), ('ses_new', null, 'New style', 'build', '/work', 1, 2, null), ('ses_kid', 'ses_new', 'Map it', 'explore', '/work', 3, 4, null);
            insert into session_message values
              ('m1', 'ses_old', 'user', 1, 1, '{"time":{"created":1},"text":"hi"}'),
              ('m2', 'ses_old', 'assistant', 2, 2, '{"time":{"created":2},"content":[{"type":"text","text":"inline reply"}]}'),
              ('m3', 'ses_new', 'user', 1, 1, '{"time":{"created":1},"text":"go"}'),
              ('m4', 'ses_new', 'assistant', 2, 2, '{"time":{"created":2},"content":[]}');
            insert into session_part values
              ('m4', 'ses_new', 1, 'tool', '{"type":"tool","id":"c1","name":"shell","state":{"status":"completed","input":{"command":"ls"},"content":[{"type":"text","text":"a.rs"}]}}'),
              ('m4', 'ses_new', 0, 'text', '{"type":"text","text":"from the parts table"}');
        "#;
        let created = std::process::Command::new("/usr/bin/sqlite3").arg(&database).arg(sql).status().unwrap();
        assert!(created.success());
        let texts = |id: &str| -> Vec<String> {
            parse_session(Path::new(&session_path(&database, id)))
                .unwrap()
                .events
                .iter()
                .map(|event| match event {
                    Event::User { text, .. } => format!("user:{}", text),
                    Event::Block { block: MessageBlock::Text { text }, .. } => format!("text:{}", text),
                    Event::Tool { call, .. } => format!("tool:{}:{}", call.name, call.output),
                    _ => "other".to_string(),
                })
                .collect()
        };
        assert_eq!(texts("ses_old"), vec!["user:hi", "text:inline reply"]);
        assert_eq!(texts("ses_new"), vec!["user:go", "text:from the parts table", "tool:Shell:a.rs"], "parts in their order, not the table's");
        let helpers = subagents(Path::new(&session_path(&database, "ses_new")));
        assert_eq!(helpers.len(), 1);
        assert_eq!((helpers[0].agent_id.as_str(), helpers[0].agent_type.as_deref(), helpers[0].description.as_deref()), ("ses_kid", Some("explore"), Some("Map it")));
        // A copy holds the session and its helper, and nothing else.
        let archive = folder.join("archive 'quoted'");
        fs::create_dir_all(&archive).unwrap();
        save_copy(Path::new(&session_path(&database, "ses_new")), &archive).unwrap();
        let copy = saved_copy(&archive).unwrap();
        assert_eq!((copy.session_id.as_str(), copy.ai_title.as_deref(), copy.conversation_count), ("ses_new", Some("New style"), 1));
        assert_eq!(parse_session(Path::new(&copy.jsonl_path)).unwrap().events.len(), 3);
        assert_eq!(subagents(Path::new(&copy.jsonl_path)).len(), 1);
        assert_eq!(sessions_in(&archive.join(COPY_NAME)).len(), 1, "another session came along");
        // Working on the session makes the copy stale, and saving again refreshes it.
        let more = "insert into session_message values ('m5', 'ses_new', 'user', 3, 3, '{\"text\":\"and again\"}'); update session_v2 set time_updated = 9 where id = 'ses_new';";
        assert!(std::process::Command::new("/usr/bin/sqlite3").arg(&database).arg(more).status().unwrap().success());
        save_copy(Path::new(&session_path(&database, "ses_new")), &archive).unwrap();
        assert_eq!(saved_copy(&archive).unwrap().conversation_count, 2);
        assert_eq!(search_in(&archive.join(COPY_NAME), &["again"], &|| false).len(), 1);
        let meta = meta(Path::new(&session_path(&database, "ses_kid"))).unwrap();
        assert_eq!((meta.cwd.as_str(), meta.parent_id.as_deref()), ("/work", Some("ses_new")));
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_session_path_names_the_database_and_the_session() {
        let path = Path::new("/home/me/.local/share/opencode/opencode.db#ses_example0001abcdEFGH");
        let (database, id) = split(path).unwrap();
        assert_eq!((database, id), (PathBuf::from("/home/me/.local/share/opencode/opencode.db"), "ses_example0001abcdEFGH"));
        assert!(split(Path::new("/x/other.db#ses_1")).is_none());
        assert!(split(Path::new("/x/opencode.db#ses_1' or 1=1")).is_none(), "an id that isn't one never reaches a query");
        assert_eq!(session_path(Path::new("/d/opencode.db"), "ses_1"), "/d/opencode.db#ses_1");
    }

    #[test]
    fn messages_become_the_same_events_as_a_codex_session() {
        let session = session_from(&thread());
        let kinds: Vec<String> = session
            .events
            .iter()
            .map(|event| match event {
                Event::User { text, images, .. } => format!("user:{}:{}", text, images.len()),
                Event::Block { block: MessageBlock::Thinking { text }, .. } => format!("thinking:{}", text),
                Event::Block { block: MessageBlock::Text { text }, .. } => format!("text:{}", text),
                Event::Block { block: MessageBlock::Plan { items }, .. } => format!("plan:{}", items.len()),
                Event::Tool { call, .. } => format!("tool:{}:{}:{}:{}", call.name, call.summary, call.output, call.failed),
                Event::Failure { text, .. } => format!("failure:{}", text),
                Event::Compaction { text, .. } => format!("compaction:{}", text),
                Event::Aborted { .. } => "aborted".to_string(),
                _ => "other".to_string(),
            })
            .collect();
        assert_eq!(kinds, vec![
            "user:fix the parser\nAttached file: spec.pdf:1",
            "thinking:Look at the parser first.",
            "tool:Shell:cargo test:1 failed\n[exit code 101]:true",
            "tool:Edit:/work/a.rs:Edited:false",
            "tool:Edit:/work/a.rs:No changes to apply:true",
            "plan:2",
            "tool:Agent:Map the scripts:Done:false",
            "tool:read:JSON parsing failed:The arguments provided to the tool are invalid:true",
            "text:Fixed it.",
            "failure:Insufficient balance",
            "compaction:## Objective\n- fix",
            "text:Stopping",
            "aborted",
        ]);
        let edits: Vec<&PatchEdit> = session.events.iter().filter_map(|event| match event { Event::Tool { call, .. } => Some(&call.edits), _ => None }).flatten().collect();
        assert_eq!(edits.len(), 1, "only the edit that applied changed anything");
        assert_eq!((edits[0].old.as_deref(), edits[0].new.as_deref()), (Some("old"), Some("new")));
        let agent = session.events.iter().find_map(|event| match event { Event::Tool { call, .. } if call.name == "Agent" => call.agent_id.clone(), _ => None });
        assert_eq!(agent.as_deref(), Some("ses_child"));
        assert_eq!(session.usage, (100, 25, 50, 7));
        assert_eq!(session.active_ms, 10_000);
        assert_eq!(session.cost, Some(0.0125));
        assert_eq!(session.turns, 1);
        assert_eq!(session.models, vec!["opencode-go/deepseek-v4.1-flash", "opencode/gemini-4-neon"]);
    }
}
