<script lang="ts">
  import { tick } from "svelte";
  import type { Bookmark, GlobalSearchResult, SessionInfo } from "./types";
  import { preferences } from "./preferences.svelte";
  import ToolIcon from "./ToolIcon.svelte";
  import { CHATGPT_GROUP, clothClass, dateGroup, formatRowTime, formatToolFullName, formatToolName, isRunning, searchWords, sessionTitle, toolOf } from "./format";
  import { dialogIsOpen } from "./dialog";

  let {
    heading,
    sessions,
    allSessions,
    selectedPath,
    labels,
    savedSessionIds,
    loading,
    showProject,
    tools,
    toolCounts,
    searchQuery = $bindable(),
    searchResults,
    searching,
    savedMode,
    bookmarks,
    toolFilter,
    problems,
    notice = "",
    onToolFilter,
    onRevealSearch,
    onSearchDismissed,
    onSelect,
    onOpenResult,
    onOpenBookmark,
    onRemoveBookmark,
  }: {
    heading: string;
    sessions: SessionInfo[];
    // Every session, so a fork can name a parent outside the current filter.
    allSessions: SessionInfo[];
    // The open session's transcript. Ids can repeat across folders; paths can't.
    selectedPath: string | null;
    // Project labels that tell same-name folders apart.
    labels: Map<string, string>;
    savedSessionIds: Set<string>;
    loading: boolean;
    // Across projects, each row needs to say which project it belongs to.
    showProject: boolean;
    // Every tool with sessions on this Mac, and how many each has in the current scope.
    tools: string[];
    toolCounts: Map<string, number>;
    searchQuery: string;
    searchResults: GlobalSearchResult[];
    searching: boolean;
    savedMode: boolean;
    bookmarks: Bookmark[];
    toolFilter: string;
    // Session folders that exist but can't be read.
    problems: string[];
    // Work under way that the list will pick up, such as fetching threads stored in ChatGPT.
    notice?: string;
    onToolFilter: (tool: string) => void;
    onRevealSearch: () => void;
    // Search was dismissed with Esc, so focus and the small-window pane go back where they were.
    onSearchDismissed: () => void;
    // browsing: moved here with the arrow keys, so it's a look rather than a decision to open.
    onSelect: (session: SessionInfo, browsing?: boolean) => void;
    onOpenResult: (result: GlobalSearchResult) => void;
    onOpenBookmark: (bookmark: Bookmark) => void;
    onRemoveBookmark: (bookmarkId: string) => void;
  } = $props();

  // The backend returns at most this many search results.
  const RESULT_LIMIT = 50;

  let newestFirst = $state(true);
  let savedTab = $state<"sessions" | "messages">("sessions");
  // Time moves on while the app stays open, so "running" and relative times need a clock.
  let now = $state(Date.now());

  $effect(() => {
    const timer = setInterval(() => (now = Date.now()), 30000);
    return () => clearInterval(timer);
  });

  let searchInput: HTMLInputElement | undefined = $state();

  // The list may be hidden when this is pressed, so wait for it to come back.
  async function handleWindowKeydown(event: KeyboardEvent) {
    if ((event.metaKey || event.ctrlKey) && event.key === "k" && !dialogIsOpen()) {
      event.preventDefault();
      onRevealSearch();
      await tick();
      searchInput?.focus();
      searchInput?.select();
      return;
    }
    handleKeydown(event);
  }

  function handleSearchKeydown(event: KeyboardEvent) {
    if (event.key === "Escape") {
      searchQuery = "";
      searchInput?.blur();
      onSearchDismissed();
    }
    if (event.key === "ArrowDown") {
      event.preventDefault();
      document.querySelector<HTMLElement>(".board .scroll button.row")?.focus();
    }
  }

  let isSearching = $derived(searchQuery.trim().length > 0);
  let showingMessages = $derived(savedMode && savedTab === "messages");

  let orderedSessions = $derived(newestFirst ? sessions : [...sessions].reverse());

  // Names match the moment you type, while the slower search reads every message. Only the
  // title counts: the search behind it doesn't look at project names either.
  let nameMatches = $derived.by((): GlobalSearchResult[] => {
    const words = searchWords(searchQuery);
    return allSessions
      .filter((session) => toolFilter === "all" || toolOf(session) === toolFilter)
      .filter((session) => {
        const name = sessionTitle(session).toLowerCase();
        return words.every((word) => name.includes(word));
      })
      .slice(0, RESULT_LIMIT)
      .map((session) => ({
        session_id: session.session_id,
        tool: toolOf(session),
        project_name: session.project_name,
        project_path: session.project_path,
        session_name: sessionTitle(session),
        matched_text: "",
        match_source: "session_name",
        timestamp: session.modified,
        jsonl_path: session.jsonl_path,
      }));
  });
  // A name that matched as you typed stays in the results, even if the search worded the
  // title differently and missed it.
  let visibleResults = $derived.by(() => {
    if (searching && searchResults.length === 0) return nameMatches;
    const found = new Set(searchResults.map((result) => result.jsonl_path));
    return [...searchResults, ...nameMatches.filter((result) => !found.has(result.jsonl_path))].slice(0, RESULT_LIMIT);
  });

  let groups = $derived.by(() => {
    const grouped: { label: string; sessions: SessionInfo[] }[] = [];
    for (const session of orderedSessions) {
      const label = dateGroup(session.modified, now);
      const last = grouped[grouped.length - 1];
      if (last?.label === label) last.sessions.push(session);
      else grouped.push({ label, sessions: [session] });
    }
    return grouped;
  });

  let flatSessions = $derived(groups.flatMap((group) => group.sessions));

  // One Tab stop for the whole list: arrow keys move inside it.
  let sessionTabStop = $derived(
    flatSessions.find((session) => session.jsonl_path === selectedPath)?.jsonl_path ?? flatSessions[0]?.jsonl_path
  );
  let resultTabStop = $derived(
    visibleResults.find((result) => result.jsonl_path === selectedPath)?.jsonl_path ?? visibleResults[0]?.jsonl_path
  );

  let knownSessionIds = $derived(new Set(allSessions.map((session) => session.session_id)));

  function projectLabel(path: string, name: string): string {
    return labels.get(path) ?? (name || path);
  }

  function forkParentTitle(session: SessionInfo): string {
    const parent = allSessions.find((entry) => entry.session_id === session.forked_from_session_id);
    return parent ? sessionTitle(parent, 40) : "another session";
  }

  // Text split around the searched words, so a result shows why it matched.
  function matchParts(text: string): { text: string; matched: boolean }[] {
    const words = searchQuery.trim().split(/\s+/).filter(Boolean).map((word) => word.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"));
    if (words.length === 0) return [{ text, matched: false }];
    return text.split(new RegExp(`(${words.join("|")})`, "gi")).map((part, index) => ({ text: part, matched: index % 2 === 1 }));
  }

  // Arrows belong to the list only while focus is in it, so they still scroll a conversation
  // and do nothing behind an open dialog.
  async function handleKeydown(event: KeyboardEvent) {
    if (event.key !== "ArrowUp" && event.key !== "ArrowDown") return;
    if (dialogIsOpen()) return;
    const target = event.target as HTMLElement;
    if (target.tagName === "INPUT" || target.tagName === "TEXTAREA") return;
    const board = target.closest(".board");
    if (!board && !(target === document.body && !selectedPath && !isSearching)) return;
    const step = event.key === "ArrowDown" ? 1 : -1;
    if (isSearching || showingMessages) {
      event.preventDefault();
      const rows = [...(board?.querySelectorAll<HTMLElement>(".scroll button.row, .scroll button.bookmark-open") ?? [])];
      const nextRow = rows[rows.indexOf(target) + step];
      nextRow?.focus();
      nextRow?.scrollIntoView({ block: "nearest" });
      return;
    }
    if (flatSessions.length === 0) return;
    event.preventDefault();
    const currentIndex = flatSessions.findIndex((session) => session.jsonl_path === selectedPath);
    const nextIndex = currentIndex === -1 ? 0 : (currentIndex + step + flatSessions.length) % flatSessions.length;
    onSelect(flatSessions[nextIndex], true);
    await tick();
    const selectedRow = document.querySelector<HTMLElement>(".board .row.selected");
    selectedRow?.scrollIntoView({ block: "nearest" });
    selectedRow?.focus({ preventScroll: true });
  }
</script>

<svelte:window onkeydown={handleWindowKeydown} />

{#snippet highlighted(text: string)}
  {#each matchParts(text) as part}{#if part.matched}<mark>{part.text}</mark>{:else}{part.text}{/if}{/each}
{/snippet}

{#snippet cover(tool: string)}
  <span class="cover tool" title={formatToolFullName(tool)}><ToolIcon {tool} size={14} /><span class="tool-name">{formatToolName(tool)}</span></span>
{/snippet}

<section class="board" class:wide={isSearching} aria-label="Sessions">
  <div class="find">
    <div class="search">
      <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true"><circle cx="11" cy="11" r="7.500" /><path d="m21 21-4.500-4.500" /></svg>
      <input
        type="text"
        placeholder="Find anything"
        aria-label="Search all sessions"
        autocomplete="off"
        spellcheck="false"
        bind:value={searchQuery}
        bind:this={searchInput}
        onkeydown={handleSearchKeydown}
      />
      {#if searchQuery}
        <button class="clear" onclick={() => { searchQuery = ""; searchInput?.focus(); }} aria-label="Clear search" title="Clear search (Esc)">
          <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5" aria-hidden="true"><path d="M18 6 6 18M6 6l12 12" /></svg>
        </button>
      {:else}
        <kbd>⌘K</kbd>
      {/if}
    </div>
    {#if tools.length > 1}
      <div class="tool-filter" role="group" aria-label="Filter by tool">
        <button class:active={toolFilter === "all"} aria-pressed={toolFilter === "all"} onclick={() => onToolFilter("all")}>All</button>
        {#each tools as tool (tool)}
          <button class:active={toolFilter === tool} aria-pressed={toolFilter === tool} title={formatToolFullName(tool)} onclick={() => onToolFilter(tool)}>
            <ToolIcon {tool} size={15} /><span class:tool-name={!isSearching}>{formatToolName(tool)}</span>{#if !isSearching}<span class="tool-count">{toolCounts.get(tool) ?? 0}</span>{/if}
          </button>
        {/each}
      </div>
    {:else if loading}
      <!-- Holds the filter's place, so the list doesn't jump when the second tool turns up. -->
      <div class="tool-filter tool-filter-reserved" aria-hidden="true"></div>
    {/if}
  </div>
  {#each problems as problem, index (index)}
    <p class="problem" role="alert">{problem}</p>
  {/each}
  {#if notice}<p class="reading" role="status">{notice}</p>{/if}
  {#if isSearching}
    <header class="board-head">
      <h2 class="big">Found</h2>
      <span class="head-note" role="status">{searching ? "Searching messages…" : visibleResults.length >= RESULT_LIMIT ? `Newest ${RESULT_LIMIT} sessions` : `${visibleResults.length} session${visibleResults.length === 1 ? "" : "s"}`}</span>
    </header>
    {#if searching}<div class="progress" role="progressbar" aria-label="Searching"></div>{/if}
    <div class="scroll">
      {#if searching && visibleResults.length === 0}
        <p class="empty" role="status">Searching every session. Large histories can take a few seconds.</p>
      {/if}
      {#each visibleResults as result, index (index)}
        <button class="row result {clothClass(result.tool, result.session_id)}" class:selected={selectedPath === result.jsonl_path} aria-current={selectedPath === result.jsonl_path ? "true" : undefined} tabindex={result.jsonl_path === resultTabStop ? 0 : -1} onclick={(event) => { event.currentTarget.focus({ preventScroll: true }); onOpenResult(result); }}>
          {@render cover(result.tool)}
          <span class="body">
            <span class="title">{@render highlighted(result.session_name)}</span>
            {#if result.matched_text}<span class="snippet">{@render highlighted(result.matched_text)}</span>{/if}
            <span class="meta"><span class="time">{formatRowTime(result.timestamp, now, preferences.dateFormat)}</span><span class="project">{projectLabel(result.project_path, result.project_name)}</span></span>
          </span>
        </button>
      {:else}
        {#if !searching}
          <p class="empty"><strong>Nothing matches “{searchQuery.trim()}”.</strong> Catlog looked through every session name, prompt and reply. Command output isn't searched.</p>
        {/if}
      {/each}
    </div>
  {:else}
    <header class="board-head">
      <h2 class="big">{heading}</h2>
      {#if savedMode}
        <div class="saved-tabs" role="group" aria-label="Saved items">
          <button class:active={savedTab === "sessions"} aria-pressed={savedTab === "sessions"} onclick={() => (savedTab = "sessions")}>Sessions</button>
          <button class:active={savedTab === "messages"} aria-pressed={savedTab === "messages"} onclick={() => (savedTab = "messages")}>Messages {bookmarks.length}</button>
        </div>
      {:else}
        <button class="sort" onclick={() => (newestFirst = !newestFirst)} title="Change sort order">{newestFirst ? "Newest first" : "Oldest first"}</button>
      {/if}
    </header>

    {#if showingMessages}
      <div class="scroll">
        {#each bookmarks as bookmark (bookmark.id)}
          {@const isGone = !loading && !knownSessionIds.has(bookmark.session_id)}
          <div class="row bookmark">
            <button class="bookmark-open" disabled={isGone} onclick={() => onOpenBookmark(bookmark)}>
              <span class="title">{bookmark.preview}</span>
              <span class="meta"><span class="time">{formatRowTime(bookmark.timestamp, now, preferences.dateFormat)}</span><span>{bookmark.role === "user" ? "You" : "Agent"}</span><span class="project">{projectLabel(bookmark.project_path, bookmark.project_name)}</span></span>
              {#if isGone}<span class="gone">This session is no longer on this Mac.</span>{/if}
            </button>
            {#if isGone}
              <button class="remove-text" onclick={() => onRemoveBookmark(bookmark.id)}>Remove</button>
            {:else}
              <button class="remove" onclick={() => onRemoveBookmark(bookmark.id)} title="Remove bookmark" aria-label="Remove bookmark">
                <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5" aria-hidden="true"><path d="M18 6 6 18M6 6l12 12" /></svg>
              </button>
            {/if}
          </div>
        {:else}
          <p class="empty"><strong>No saved messages yet.</strong> Click the bookmark icon on a message to keep it here.</p>
        {/each}
      </div>
    {:else}
      {#if loading}<div class="progress" role="progressbar" aria-label="Reading sessions"></div>{/if}
      <div class="scroll">
        {#if loading}
          <!-- Saved sessions appear first, so a partial list must say more is coming. -->
          <p class="reading" role="status">Reading your session history. The first load takes the longest.</p>
          {#if sessions.length === 0}
            {#each { length: 8 } as _, index (index)}
              <div class="skeleton" aria-hidden="true"><i></i><span><i></i><i></i></span></div>
            {/each}
          {/if}
        {/if}
        {#each groups as group, groupIndex (groupIndex)}
          <h3>{group.label}<span>{group.sessions.length}</span></h3>
          {#each group.sessions as session (session.jsonl_path)}
            {@const tool = toolOf(session)}
            <button class="row {clothClass(tool, session.session_id)}" class:selected={selectedPath === session.jsonl_path} aria-current={selectedPath === session.jsonl_path ? "true" : undefined} tabindex={session.jsonl_path === sessionTabStop ? 0 : -1} onclick={(event) => { event.currentTarget.focus({ preventScroll: true }); onSelect(session); }}>
              {@render cover(tool)}
              <span class="body">
                <span class="title" title={sessionTitle(session)}>{sessionTitle(session, 80)}</span>
                <span class="meta">
                  {#if isRunning(session, now)}
                    <span class="time running"><i class="lamp" aria-hidden="true"></i>Running</span>
                  {:else}
                    <span class="time">{formatRowTime(session.modified, now, preferences.dateFormat, group.label === "Yesterday")}</span>
                  {/if}
                  {#if showProject && session.project_path !== CHATGPT_GROUP}<span class="project">{projectLabel(session.project_path, session.project_name)}</span>{/if}
                  <span class="num">{session.conversation_count} prompt{session.conversation_count === 1 ? "" : "s"}</span>
                  {#if savedSessionIds.has(session.session_id) && !savedMode}
                    <span class="flag saved"><svg width="9" height="12" viewBox="0 0 9 12" fill="currentColor" aria-hidden="true"><path d="M0 0h9v12L4.500 8.500 0 12z" /></svg>Saved</span>
                  {/if}
                  {#if session.archived_in_tool}<span class="flag" title="Archived inside {formatToolName(tool)}. Different from Saved, which keeps a copy in Catlog.">Archived</span>{/if}
                  {#if session.forked_from_session_id}<span class="flag" title="Forked from {forkParentTitle(session)}">Forked</span>{/if}
                </span>
              </span>
            </button>
          {/each}
        {:else}
          {#if !loading}
            <p class="empty">
              {#if toolFilter !== "all"}
                <strong>No {formatToolName(toolFilter)} sessions {savedMode ? "saved" : "here"}.</strong>
                <button class="show-all" onclick={() => onToolFilter("all")}>Show all tools</button>
              {:else if savedMode}
                <strong>Nothing saved yet.</strong> Press Save on a session to keep a full copy of it here.
              {:else}
                <strong>No sessions here.</strong> Sessions appear once Claude Code, Codex or OpenCode has run on this Mac.
              {/if}
            </p>
          {/if}
        {/each}
      </div>
    {/if}
  {/if}
</section>

<style>
  .board {
    display: flex;
    flex-direction: column;
    flex-shrink: 0;
    width: 352px;
    height: 100%;
    min-height: 0;
    background: var(--ground);
    border-right: 1px solid var(--border);
    transition: width 0.25s;
  }

  .board.wide { width: 492px; }

  .find { padding: 12px 12px 0; }

  .search {
    display: flex;
    align-items: center;
    gap: 10px;
    height: 40px;
    padding: 0 8px 0 13px;
    background: var(--bg-panel);
    border: 1px solid var(--border);
    border-radius: 11px;
    color: var(--text-muted);
  }

  .search:focus-within,
  .wide .search { border-color: var(--focus); }
  .search > svg { flex-shrink: 0; }

  .search input {
    flex: 1;
    min-width: 0;
    height: 100%;
    background: transparent;
    border: none;
    outline: none;
    font: 500 15px var(--font-text);
    color: var(--text-primary);
  }

  .search input::placeholder { color: var(--text-muted); }

  .search kbd {
    padding: 2px 7px;
    background: var(--bg-elevated);
    border-radius: 6px;
    font: 12.5px var(--font-text);
    color: var(--text-secondary);
  }

  .clear {
    flex-shrink: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    width: 26px;
    height: 26px;
    background: none;
    border: none;
    border-radius: 7px;
    color: var(--text-muted);
    cursor: pointer;
  }

  .clear:hover { background: var(--bg-hover); color: var(--text-primary); }

  .tool-filter {
    display: flex;
    flex-wrap: wrap;
    gap: 2px;
    padding-top: 9px;
  }

  .tool-filter-reserved { height: 37px; }

  .tool-filter button {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    min-height: 28px;
    padding: 0 9px;
    background: transparent;
    border: none;
    border-radius: 99px;
    font: 500 12.5px var(--font-text);
    color: var(--text-secondary);
    cursor: pointer;
  }

  .tool-filter button:hover { background: var(--bg-hover); }

  .tool-filter button.active {
    background: var(--strong);
    color: var(--onstrong);
  }

  .tool-filter button.active :global(.tool-icon) { color: inherit; }
  .tool-count { font-variant-numeric: tabular-nums; }

  .reading {
    padding: 8px 14px;
    font-size: 12.5px;
    line-height: 1.45;
    color: var(--text-muted);
  }

  /* Same columns as a real row, so nothing jumps when the sessions arrive. */
  .skeleton {
    display: flex;
    gap: 13px;
    padding: 9px 10px;
  }

  .skeleton i {
    display: block;
    height: 9px;
    border-radius: 3px;
    background: var(--bg-hover);
    animation: skeleton-pulse 1.4s ease-in-out infinite;
  }

  .skeleton > i { width: 27px; height: 36px; }
  .skeleton span { flex: 1; padding-top: 5px; }
  .skeleton span i:first-child { width: 85%; margin-bottom: 8px; }
  .skeleton span i:last-child { width: 55%; }

  @keyframes skeleton-pulse {
    50% { opacity: 0.45; }
  }

  .problem {
    padding: 8px 14px;
    margin-top: 10px;
    background: var(--danger-soft);
    font-size: 12.5px;
    line-height: 1.45;
    overflow-wrap: anywhere;
    color: var(--danger);
  }

  .board-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    min-height: 46px;
    padding: 12px 14px 4px;
  }

  h2 {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 18px;
    line-height: 1.3;
    color: var(--text-primary);
  }

  .head-note {
    flex-shrink: 0;
    font-size: 13px;
    font-variant-numeric: tabular-nums;
    color: var(--text-muted);
  }

  .sort,
  .saved-tabs button {
    flex-shrink: 0;
    min-height: 26px;
    padding: 0 8px;
    background: transparent;
    border: none;
    border-radius: 7px;
    font: 13px var(--font-text);
    color: var(--text-muted);
    cursor: pointer;
  }

  .sort:hover,
  .saved-tabs button:hover { background: var(--bg-hover); color: var(--text-primary); }

  .saved-tabs {
    display: flex;
    gap: 2px;
  }

  .saved-tabs button.active {
    background: var(--bg-selected);
    font-weight: 600;
    color: var(--text-primary);
  }

  .scroll {
    flex: 1;
    min-height: 0;
    padding: 0 8px 12px;
    overflow-y: auto;
  }

  h3 {
    position: sticky;
    top: 0;
    z-index: 1;
    display: flex;
    gap: 6px;
    padding: 12px 8px 5px;
    background: var(--ground);
    font-size: 12.5px;
    font-weight: 600;
    color: var(--text-muted);
  }

  h3 span {
    font-weight: 400;
    font-variant-numeric: tabular-nums;
  }

  .row {
    display: flex;
    gap: 13px;
    width: 100%;
    padding: 9px 10px;
    background: transparent;
    border: none;
    border-radius: 10px;
    text-align: left;
    font: 13.5px/1.4 var(--font-text);
    color: var(--text-secondary);
    cursor: pointer;
  }

  .row:hover { background: var(--bg-hover); }
  /* .scroll clips anything outside the row, so the focus ring sits inside it. */
  .row:focus-visible { outline-offset: -2px; }
  .row.selected { background: var(--tint); }

  .cover { transition: transform 0.25s cubic-bezier(0.3, 1.5, 0.5, 1); margin-top: 1px; }
  .row:hover .cover { transform: translateY(-2px) rotate(-4deg); }

  .show-all {
    padding: 0;
    background: none;
    border: none;
    font: 13.5px var(--font-text);
    color: var(--text-secondary);
    text-decoration: underline;
    cursor: pointer;
  }

  .time {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-variant-numeric: tabular-nums;
  }

  .time.running { font-weight: 600; color: var(--ok); }

  mark {
    padding: 0 2px;
    background: var(--glow);
    border-radius: 4px;
    color: var(--text-primary);
  }

  .lamp {
    flex-shrink: 0;
    width: 7px;
    height: 7px;
    background: currentColor;
    border-radius: 50%;
    animation: lamp 1.8s ease-in-out infinite;
  }

  @keyframes lamp {
    50% { opacity: 0.35; }
  }

  /* The mark is what you scan; screen readers still get the name. */
  .tool-name {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }

  .body {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .title {
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
    overflow-wrap: anywhere;
    font-size: 14px;
    font-weight: 600;
    line-height: 1.35;
    color: var(--text-primary);
  }

  /* Whatever doesn't fit wraps onto a hidden second line, so the least important detail
     drops out whole instead of being cut mid-word. Tokens are always in the session header. */
  .meta {
    display: flex;
    flex-wrap: wrap;
    gap: 0 9px;
    height: 1.45em;
    line-height: 1.45;
    overflow: hidden;
    white-space: nowrap;
    font-size: 12.5px;
    color: var(--text-muted);
  }

  .row.selected .meta { color: var(--text-secondary); }

  .project {
    max-width: 150px;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .num { font-variant-numeric: tabular-nums; }
  .flag { font-weight: 500; }

  .flag.saved {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-weight: 600;
    color: var(--accent-text);
  }

  .snippet {
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
    overflow-wrap: anywhere;
    line-height: 1.45;
    color: var(--text-secondary);
  }

  .row.bookmark { cursor: default; }

  .bookmark-open {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
    padding: 0;
    background: none;
    border: none;
    text-align: left;
    font: inherit;
    cursor: pointer;
  }

  .bookmark-open:disabled { cursor: default; }
  .bookmark-open:disabled .title { color: var(--text-muted); }

  .gone { font-size: 12.5px; color: var(--danger); }

  .remove-text {
    align-self: start;
    min-height: 26px;
    padding: 0 10px;
    background: var(--bg-elevated);
    border: none;
    border-radius: 7px;
    font: 500 12.5px var(--font-text);
    color: var(--text-primary);
    cursor: pointer;
  }

  .remove {
    display: flex;
    flex-shrink: 0;
    align-items: center;
    justify-content: center;
    width: 26px;
    height: 26px;
    background: none;
    border: none;
    border-radius: 7px;
    color: var(--text-muted);
    cursor: pointer;
  }

  .remove:hover { color: var(--danger); }

  .empty {
    padding: 28px 14px;
    font-size: 13.5px;
    line-height: 1.5;
    color: var(--text-muted);
  }

  .empty strong {
    display: block;
    margin-bottom: 3px;
    font-size: 16px;
    font-weight: 600;
    color: var(--text-primary);
    overflow-wrap: anywhere;
  }

  @media (max-width: 1240px) {
    .board { width: 326px; }
    .board.wide { width: 400px; }
  }

  @media (max-width: 1000px) {
    .board, .board.wide { flex: 1; width: auto; min-width: 0; transition: none; }
  }
</style>
