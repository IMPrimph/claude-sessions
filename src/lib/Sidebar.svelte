<script lang="ts">
  import type { ProjectInfo, SessionInfo } from "./types";
  import BrandMark from "./BrandMark.svelte";
  import { CHATGPT_GROUP, clothClass, COFFEE_URL, formatToolName, isFolderPath, projectLabels, toolOf } from "./format";

  export type Scope = { kind: "all" } | { kind: "saved" } | { kind: "project"; path: string };

  let {
    projects,
    sessionsByProject,
    scope,
    toolFilter,
    totalCount,
    loading,
    savedCount,
    savedDetail = "",
    searching,
    onScope,
    onOpenSettings,
    onOpenShortcuts,
  }: {
    projects: ProjectInfo[];
    // The current filter's sessions in each folder, newest first, for the little books.
    sessionsByProject: Map<string, SessionInfo[]>;
    scope: Scope;
    toolFilter: string;
    // Every session for the current tool filter, including saved copies.
    totalCount: number;
    loading: boolean;
    savedCount: number;
    // What the count adds up, since saved sessions and bookmarks share it.
    savedDetail?: string;
    // Search results span every project, so nothing here is "where you are".
    searching: boolean;
    onScope: (scope: Scope) => void;
    onOpenSettings: () => void;
    onOpenShortcuts: () => void;
  } = $props();

  // Groups that aren't folders (ChatGPT's, saved sessions whose folder is unknown) come after the
  // real projects, under their own label, so they don't read as folders you have.
  let visibleProjects = $derived.by(() => {
    const shown = toolFilter === "all" ? projects : projects.filter((project) => sessionsByProject.has(project.project_path));
    return [...shown.filter((project) => isFolderPath(project.project_path)), ...shown.filter((project) => !isFolderPath(project.project_path))];
  });
  let firstGroupIndex = $derived(visibleProjects.findIndex((project) => !isFolderPath(project.project_path)));

  function projectTitle(project: ProjectInfo): string {
    if (project.project_path === CHATGPT_GROUP) return "Threads stored in ChatGPT that didn't run in a folder";
    return project.folder_exists ? project.project_path : `${project.project_path} (folder no longer on disk)`;
  }

  let labels = $derived(projectLabels(projects));
  let activeProject = $derived(scope.kind === "project" ? scope.path : null);
  // One Tab stop for the whole list: arrow keys move inside it.
  let projectTabStop = $derived(
    visibleProjects.find((project) => project.project_path === activeProject)?.project_path ?? visibleProjects[0]?.project_path
  );

  function handleProjectKeys(event: KeyboardEvent) {
    if (event.key !== "ArrowUp" && event.key !== "ArrowDown") return;
    event.preventDefault();
    const rows = [...(event.currentTarget as HTMLElement).querySelectorAll<HTMLElement>("button.row")];
    rows[rows.indexOf(event.target as HTMLElement) + (event.key === "ArrowDown" ? 1 : -1)]?.focus();
  }

</script>

<nav class="sidebar" aria-label="Library">
  <div class="brand big">
    <BrandMark size={28} />
    <span>Catlog</span>
  </div>

  <div class="views">
    <button class="row" class:active={scope.kind === "all" && !searching} aria-current={scope.kind === "all" && !searching} onclick={() => onScope({ kind: "all" })}>
      <svg class="icon" viewBox="0 0 24 24" aria-hidden="true"><path d="M5 4v16M10 4v16M15 5l4 15" /></svg>
      <span class="name">All sessions</span>
      {#if totalCount > 0}<span class="count">{totalCount}</span>{/if}
    </button>
    <button class="row" class:active={scope.kind === "saved" && !searching} aria-current={scope.kind === "saved" && !searching} onclick={() => onScope({ kind: "saved" })}>
      <svg class="icon" viewBox="0 0 24 24" aria-hidden="true"><path d="m19 21-7-5-7 5V5a2 2 0 0 1 2-2h10a2 2 0 0 1 2 2z" /></svg>
      <span class="name">Saved</span>
      {#if savedCount > 0}<span class="count" title={savedDetail}>{savedCount}</span>{/if}
    </button>
  </div>

  <h2>Projects</h2>
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="projects" onkeydown={handleProjectKeys}>
    {#if loading}
      <!-- Saved sessions' projects show first, so a partial list must say more is coming. -->
      <p class="empty" role="status">Reading projects…</p>
    {/if}
    {#each visibleProjects as project, index (index)}
      {@const isActive = scope.kind === "project" && scope.path === project.project_path && !searching}
      {@const books = sessionsByProject.get(project.project_path) ?? []}
      {#if index === firstGroupIndex}<h3 class="group-label">Not in a folder</h3>{/if}
      <button
        class="row"
        class:active={isActive}
        class:missing={!project.folder_exists}
        aria-current={isActive}
        tabindex={project.project_path === projectTabStop ? 0 : -1}
        title={projectTitle(project)}
        onclick={() => onScope({ kind: "project", path: project.project_path })}
      >
        <i class="little-books" aria-hidden="true">
          {#each { length: 4 } as _, bookIndex (bookIndex)}
            <i class={books[bookIndex] ? clothClass(toolOf(books[bookIndex])) : "no-book"}></i>
          {/each}
        </i>
        <span class="name">{labels.get(project.project_path)}</span>
        {#if !project.folder_exists}
          <span class="tools">gone</span>
        {/if}
        <span class="count">{books.length || project.session_count}</span>
      </button>
    {:else}
      {#if !loading}<p class="empty">No projects{toolFilter === "all" ? "" : ` with ${formatToolName(toolFilter)} sessions`}.</p>{/if}
    {/each}
  </div>

  <div class="footer">
    <button onclick={onOpenSettings} title="Settings (⌘,)">
      <svg class="icon" viewBox="0 0 24 24" aria-hidden="true"><path d="M4 7h10M18 7h2M4 17h2M10 17h10" /><circle cx="16" cy="7" r="2" /><circle cx="8" cy="17" r="2" /></svg>
      Settings
    </button>
    <button onclick={onOpenShortcuts} title="Keyboard shortcuts (?)">
      <svg class="icon" viewBox="0 0 24 24" aria-hidden="true"><rect x="2.500" y="6" width="19" height="12" rx="3" /><path d="M7 10h.01M12 10h.01M17 10h.01M8 14h8" /></svg>
      Shortcuts
    </button>
    <a href={COFFEE_URL} title="Catlog is free. If it saved you some time, you can buy me a coffee.">
      <svg class="icon" viewBox="0 0 24 24" aria-hidden="true"><path d="M4 9h13v6a5 5 0 0 1-5 5H9a5 5 0 0 1-5-5zM17 10h1.5a2.5 2.5 0 0 1 0 5H17M8 3v2.5M12.5 3v2.5" /></svg>
      Buy me a coffee
    </a>
  </div>
</nav>

<style>
  .sidebar {
    display: flex;
    flex-direction: column;
    flex-shrink: 0;
    width: 208px;
    height: 100%;
    min-height: 0;
    padding: 12px 10px;
    background: var(--rail);
    border-right: 1px solid var(--border);
  }

  .brand {
    display: flex;
    align-items: center;
    gap: 9px;
    padding: 0 8px 14px;
    font-size: 21px;
  }

  .icon {
    flex: none;
    width: 16px;
    height: 16px;
    fill: none;
    stroke: currentColor;
    stroke-width: 2;
    stroke-linecap: round;
    stroke-linejoin: round;
  }

  .row,
  .footer button,
  .footer a {
    display: flex;
    align-items: center;
    gap: 9px;
    width: 100%;
    min-height: 32px;
    padding: 0 10px;
    background: transparent;
    border: none;
    border-radius: 9px;
    text-align: left;
    text-decoration: none;
    font: 13.5px var(--font-text);
    color: var(--text-secondary);
    cursor: pointer;
  }

  .row:hover,
  .footer button:hover,
  .footer a:hover { background: var(--bg-hover); }
  /* .projects clips anything outside the row, so the focus ring sits inside it. */
  .row:focus-visible { outline-offset: -2px; }

  .row.active {
    background: var(--bg-selected);
    font-weight: 600;
    color: var(--text-primary);
  }

  .row.active .icon { color: var(--accent); }
  .row.missing .name { color: var(--text-muted); }

  .name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  /* The project's four latest sessions, in their cloths. */
  .little-books {
    flex: none;
    display: flex;
    align-items: flex-end;
    gap: 1.5px;
    width: 18px;
    height: 15px;
    border-bottom: 1.5px solid var(--wood);
  }

  .little-books i {
    flex: 1;
    border-radius: 1px 1px 0 0;
    background: var(--mid);
  }

  .little-books .no-book { background: none; }
  .little-books i:nth-child(1) { height: 78%; }
  .little-books i:nth-child(2) { height: 100%; }
  .little-books i:nth-child(3) { height: 62%; }
  .little-books i:nth-child(4) { height: 88%; }

  .tools {
    flex-shrink: 0;
    font-size: 12px;
    color: var(--text-muted);
  }

  .count {
    flex-shrink: 0;
    font-size: 13px;
    font-weight: 400;
    font-variant-numeric: tabular-nums;
    color: var(--text-muted);
  }

  h2,
  .group-label {
    margin: 18px 10px 6px;
    font-size: 12.5px;
    font-weight: 600;
    color: var(--text-muted);
  }

  .projects {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
  }

  .empty {
    padding: 6px 10px;
    font-size: 12.5px;
    color: var(--text-muted);
  }

  .footer { padding-top: 8px; }

  @media (max-width: 1240px) {
    .sidebar { width: 196px; }
  }
</style>
