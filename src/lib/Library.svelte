<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import type { ArchiveInfo, Bookmark, SessionInfo } from "./types";
  import type { Scope } from "./Sidebar.svelte";
  import { preferences, resumeLabel, setAutoSave } from "./preferences.svelte";
  import { clothClass, formatBytes, formatRowTime, formatToolFullName, isFolderPath, isRunning, openingPrompt, sessionTitle, timeMs, toolOf } from "./format";
  import Cat from "./Cat.svelte";
  import SessionPanel from "./SessionPanel.svelte";
  import ToolIcon from "./ToolIcon.svelte";

  let {
    scope,
    sessions,
    allSessions,
    labels,
    savedSessionIds,
    bookmarks,
    resumeError = "",
    resumeProblem,
    onOpen,
    onResume,
    onOpenBookmark,
    onScope,
  }: {
    scope: Scope;
    // Newest first, already narrowed to the scope and the tool filter.
    sessions: SessionInfo[];
    allSessions: SessionInfo[];
    labels: Map<string, string>;
    savedSessionIds: Set<string>;
    bookmarks: Bookmark[];
    // Why the last Resume didn't open.
    resumeError?: string;
    // Why a session can't be resumed, or nothing when it can.
    resumeProblem: (session: SessionInfo) => string;
    onOpen: (session: SessionInfo) => void;
    onResume: (session: SessionInfo) => void;
    onOpenBookmark: (bookmark: Bookmark) => void;
    onScope: (scope: Scope) => void;
  } = $props();

  const HOME_PROJECTS = 6;
  const PROJECT_ROWS = 3;
  const SAVED_ROWS = 6;
  const FIRST_BOOKMARKS = 6;

  let now = $state(Date.now());
  $effect(() => {
    const timer = setInterval(() => (now = Date.now()), 30000);
    return () => clearInterval(timer);
  });

  let runningSessions = $derived(allSessions.filter((session) => isRunning(session, now)));

  function placeName(session: SessionInfo): string {
    return labels.get(session.project_path) ?? (session.project_name || session.project_path);
  }

  let status = $derived.by(() => {
    if (runningSessions.length === 0) return "Nothing is running.";
    if (runningSessions.length === 1) return `1 session is running in ${placeName(runningSessions[0])}.`;
    return `${runningSessions.length} sessions are running.`;
  });

  // A running session is already open somewhere, so these are ones you left. A session with a single
  // prompt is often a script's, so ones you went back and forth in come first. One that can't be
  // resumed isn't something to pick up again.
  let leftOff = $derived.by(() => {
    const idle = sessions.filter((session) => !isRunning(session, now) && !resumeProblem(session));
    return [...idle.filter((session) => session.conversation_count > 1), ...idle.filter((session) => session.conversation_count <= 1)].slice(0, 2);
  });

  let recentProjects = $derived.by(() => {
    const groups = new Map<string, SessionInfo[]>();
    if (scope.kind !== "all") return [];
    for (const session of sessions) {
      const group = groups.get(session.project_path);
      if (group) group.push(session);
      else groups.set(session.project_path, [session]);
    }
    return [...groups].slice(0, HOME_PROJECTS);
  });

  let projectFacts = $derived.by((): [string, string][] => {
    if (scope.kind !== "project") return [];
    // The whole project, whichever tool the list is narrowed to.
    const path = scope.path;
    const projectSessions = allSessions.filter((session) => session.project_path === path);
    if (projectSessions.length === 0) return [];
    const perTool = new Map<string, number>();
    for (const session of projectSessions) perTool.set(toolOf(session), (perTool.get(toolOf(session)) ?? 0) + 1);
    const dated = projectSessions.filter((session) => timeMs(session.created) > 0);
    const oldest = dated.length > 0 ? dated.reduce((earliest, session) => (timeMs(session.created) < timeMs(earliest.created) ? session : earliest)) : null;
    return [
      ...[...perTool].map(([tool, amount]): [string, string] => [`${formatToolFullName(tool)} sessions`, amount.toLocaleString()]),
      ["Prompts you wrote", projectSessions.reduce((total, session) => total + session.conversation_count, 0).toLocaleString()],
      ["Saved", projectSessions.filter((session) => savedSessionIds.has(session.session_id)).length.toLocaleString()],
      ...(oldest ? [["First session", formatRowTime(oldest.created, now, preferences.dateFormat)] as [string, string]] : []),
      ["Last active", formatRowTime(projectSessions[0].modified, now, preferences.dateFormat)],
    ];
  });

  // ── Saved ──
  let archive = $state<ArchiveInfo | null>(null);
  let folderError = $state("");
  let showAllBookmarks = $state(false);
  let sessionsById = $derived(new Map(allSessions.map((session) => [session.session_id, session])));

  $effect(() => {
    void savedSessionIds;
    if (scope.kind === "saved") invoke<ArchiveInfo>("get_archive_info").then((info) => (archive = info)).catch(() => (archive = null));
  });

  let keptLine = $derived.by(() => {
    const amounts = [`${savedSessionIds.size} session${savedSessionIds.size === 1 ? "" : "s"}`];
    if (bookmarks.length > 0) amounts.push(`${bookmarks.length} message${bookmarks.length === 1 ? "" : "s"}`);
    return `${amounts.join(" and ")}${archive ? `, ${formatBytes(archive.total_bytes)} on this Mac` : ""}.`;
  });

  function openFolder() {
    folderError = "";
    invoke("open_archive_location").catch((openError) => (folderError = String(openError)));
  }
</script>

{#snippet lamp()}
  <svg class="lamp" viewBox="0 0 124 104" aria-hidden="true">
    <path d="M62 0v44" stroke="var(--border-strong)" stroke-width="2.500" />
    <path d="M54 40h16v8H54z" fill="#b98a3d" />
    <path d="M14 88C14 60 34 47 62 47s48 13 48 41z" fill="#d9a544" />
    <path d="M26 84c2-18 14-28 30-30" fill="none" stroke="#ffe2a0" stroke-width="3" stroke-linecap="round" opacity=".7" />
    <path d="M44 88a18 12 0 0 0 36 0z" fill="#fff3cf" />
  </svg>
{/snippet}

<div class="library">
  {@render lamp()}
  {#if scope.kind !== "saved" && leftOff.length > 0}<div class="cat"><Cat awake={runningSessions.length > 0} /></div>{/if}
  {#if scope.kind === "saved"}
    <header>
      <h1 class="big">Yours to keep</h1>
      <p>{keptLine}</p>
    </header>

    {#if bookmarks.length > 0}
      <section class="stack">
        <h2 class="big">Messages you marked</h2>
        <div class="quotes">
          {#each showAllBookmarks ? bookmarks : bookmarks.slice(0, FIRST_BOOKMARKS) as bookmark (bookmark.id)}
            {@const session = sessionsById.get(bookmark.session_id)}
            <button class="quote {session ? clothClass(toolOf(session), session.session_id) : 'cloth-other'}" disabled={!session} onclick={() => onOpenBookmark(bookmark)}>
              <span class="words">{bookmark.preview}</span>
              <span class="from">{session ? sessionTitle(session, 60) : "This session is no longer on this Mac"}, {formatRowTime(bookmark.timestamp, now, preferences.dateFormat)}</span>
            </button>
          {/each}
        </div>
        {#if bookmarks.length > FIRST_BOOKMARKS}
          <button class="btn more-quotes" onclick={() => (showAllBookmarks = !showAllBookmarks)}>{showAllBookmarks ? "Show fewer" : `Show all ${bookmarks.length}`}</button>
        {/if}
      </section>
    {/if}

    {#if sessions.length > 0}
      <SessionPanel name="Sessions you saved" {sessions} rowLimit={SAVED_ROWS} {now} {onOpen} />
    {:else}
      <p class="quiet">Nothing saved yet. Press Save on a session, or bookmark a message, and a full copy is kept here.</p>
    {/if}

    <section class="settings-card">
      <div class="setting">
        <div>
          <strong id="auto-save-label">Save every new session</strong>
          <p>Copies each one once it goes quiet, so you never have to remember.</p>
        </div>
        <button class="switch" role="switch" aria-checked={preferences.autoSaveSince !== null} aria-labelledby="auto-save-label" onclick={() => setAutoSave(preferences.autoSaveSince === null)}><i></i></button>
      </div>
      <div class="setting">
        <div>
          <strong>Where they live</strong>
          <p class="path">{archive?.path ?? "…"}</p>
          {#if folderError}<p class="problem" role="alert">{folderError}</p>{/if}
        </div>
        <button class="btn" onclick={openFolder}>Open folder</button>
      </div>
    </section>
    <p class="quiet">Claude Code clears its own copies after 30 days unless you change that setting. Copies saved here aren't touched by it.</p>
  {:else}
    <header>
      {#if scope.kind === "project"}
        <h1 class="big">{labels.get(scope.path) ?? "Project"}</h1>
        {#if isFolderPath(scope.path)}<p class="path">{scope.path}</p>{/if}
        {#if sessions.length > 0 && sessions.every((session) => resumeProblem(session))}<p>You can read these sessions, but not resume them: their folder or their originals are gone.</p>{/if}
      {:else}
        <h1 class="big">Pick up where you left off</h1>
        <p>{status}</p>
      {/if}
    </header>

    {#if resumeError}<p class="problem" role="alert">{resumeError}</p>{/if}

    {#if leftOff.length > 0}
      <div class="pair">
        {#each leftOff as session (session.jsonl_path)}
          {@const asked = openingPrompt(session)}
          <article class="card {clothClass(toolOf(session), session.session_id)}">
            <p class="source"><ToolIcon tool={toolOf(session)} size={16} />{formatToolFullName(toolOf(session))}<span>{formatRowTime(session.modified, now, preferences.dateFormat)}</span></p>
            <h2 class="big">{sessionTitle(session, 90)}</h2>
            {#if scope.kind !== "project"}<p>in {placeName(session)}</p>{/if}
            {#if asked}<p class="asked">You asked: “{asked}”</p>{/if}
            <div class="actions">
              <button class="btn lit" onclick={() => onResume(session)}>{resumeLabel(session)}</button>
              <button class="btn" onclick={() => onOpen(session)}>Read it</button>
            </div>
          </article>
        {/each}
      </div>
    {/if}

    {#if projectFacts.length > 0}
      <section class="stack">
        <h2 class="big">This project so far</h2>
        <dl class="facts">
          {#each projectFacts as [label, amount] (label)}<div><dt>{label}</dt><dd>{amount}</dd></div>{/each}
        </dl>
      </section>
    {/if}

    {#if recentProjects.length > 0}
      <section class="stack">
        <h2 class="big">Recent projects</h2>
        <div class="projects">
          {#each recentProjects as [path, group] (path)}
            <SessionPanel
              name={labels.get(path) ?? (group[0].project_name || path)}
              sessions={group}
              rowLimit={PROJECT_ROWS}
              {now}
              {onOpen}
              onAll={() => onScope({ kind: "project", path })}
            />
          {/each}
        </div>
      </section>
    {/if}
    {#if sessions.length === 0}<p class="quiet">No sessions here with this filter.</p>{/if}
  {/if}
</div>

<style>
  .library {
    position: relative;
    display: flex;
    flex-direction: column;
    gap: 26px;
    height: 100%;
    padding: 30px 34px 34px;
    overflow: hidden auto;
    background: radial-gradient(620px 460px at calc(100% - 150px) 60px, var(--lamplight), transparent 72%) var(--ground);
  }

  .library > :global(*) { flex-shrink: 0; }

  .lamp {
    position: absolute;
    top: 0;
    right: 88px;
    width: 124px;
    height: 104px;
    pointer-events: none;
  }

  /* On the edge of the second card, under the lamp. Awake while a session is running. */
  .cat { position: absolute; top: 133px; right: 82px; width: 140px; pointer-events: none; }

  header { max-width: calc(100% - 200px); min-height: 90px; }
  .cat ~ header { min-height: 142px; }

  h1 { font-size: 40px; overflow-wrap: anywhere; }

  header p {
    margin-top: 5px;
    font-size: 15px;
    color: var(--text-muted);
  }

  .stack { display: flex; flex-direction: column; gap: 10px; }
  .stack h2 { font-size: 19px; }

  /* ── Where you left off ── */
  .pair, .projects {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 14px;
  }

  .projects { align-items: start; }

  .card {
    display: flex;
    flex-direction: column;
    gap: 7px;
    min-height: 200px;
    padding: 17px 18px 18px;
    border-radius: 14px;
    background: radial-gradient(120% 120% at 90% 0, rgba(255, 214, 140, 0.18), transparent 60%) var(--cloth);
    color: #fff3de;
  }

  .card h2, .card .asked {
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
    overflow-wrap: anywhere;
  }

  .card h2 { font-size: 21px; }
  .card p { font-size: 13.5px; line-height: 1.45; color: #ffe9cc; overflow-wrap: anywhere; }
  .card .source { display: flex; align-items: center; gap: 7px; font-weight: 600; }
  .card .source span { margin-left: auto; font-weight: 400; }
  .card .source :global(.tool-icon) { color: inherit; }

  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 7px;
    margin-top: auto;
    padding-top: 8px;
  }

  .card .btn { background: rgba(20, 8, 0, 0.42); color: #fff3de; }
  .card .btn:hover { background: rgba(20, 8, 0, 0.62); }
  .card .btn.lit { background: #f8c65c; color: #231502; }
  .card .btn.lit:hover { background: #ffd983; }
  .card .btn:focus-visible { outline-color: #ffe3ae; }

  /* ── One project ── */
  .facts {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(150px, 1fr));
    gap: 16px 20px;
    margin: 0;
    padding: 16px 18px;
    background: var(--bg-panel);
    border: 1px solid var(--border);
    border-radius: 12px;
  }

  .facts dt { font-size: 13px; color: var(--text-muted); }
  .facts dd { margin: 2px 0 0; font-size: 17px; font-weight: 600; font-variant-numeric: tabular-nums; }

  /* ── Saved ── */
  .quotes {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 10px;
  }

  .quote {
    position: relative;
    padding: 15px 44px 15px 20px;
    background: var(--tint);
    border: none;
    border-radius: 11px;
    text-align: left;
    font: 14.5px/1.5 var(--font-text);
    color: var(--text-primary);
    cursor: pointer;
  }

  .quote:hover:not(:disabled) { background: var(--low); }
  .quote:disabled { cursor: default; }

  .quote::before {
    content: "";
    position: absolute;
    top: 0;
    right: 16px;
    width: 12px;
    height: 25px;
    background: var(--accent);
    clip-path: polygon(0 0, 100% 0, 100% 100%, 50% 76%, 0 100%);
  }

  .words {
    display: -webkit-box;
    -webkit-line-clamp: 3;
    line-clamp: 3;
    -webkit-box-orient: vertical;
    overflow: hidden;
    overflow-wrap: anywhere;
  }

  .from { display: block; margin-top: 6px; font-size: 12.5px; color: var(--text-secondary); }
  .more-quotes { align-self: flex-start; }

  .settings-card {
    display: flex;
    flex-direction: column;
    gap: 16px;
    padding: 16px 18px;
    background: var(--bg-panel);
    border: 1px solid var(--border);
    border-radius: 12px;
  }

  .setting {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 24px;
  }

  .setting > div { min-width: 0; }
  .setting strong { font-size: 14px; font-weight: 600; }
  .setting p { font-size: 13px; line-height: 1.5; color: var(--text-muted); }

  .library .path { font-family: var(--font-code); font-size: 12.5px; overflow-wrap: anywhere; }
  .library .problem { font-size: 13px; color: var(--danger); }
  .quiet { max-width: 620px; font-size: 13.5px; line-height: 1.5; color: var(--text-muted); }

  @media (max-width: 1240px) {
    .library { padding-inline: 26px; }
    h1 { font-size: 34px; }
    .card h2 { font-size: 19px; }
    .lamp { right: 40px; }
    .cat { right: 32px; }
  }
</style>
