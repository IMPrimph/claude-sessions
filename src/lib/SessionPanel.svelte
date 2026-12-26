<script lang="ts">
  import type { SessionInfo } from "./types";
  import { formatRowTime, formatToolFullName, sessionTitle, toolOf } from "./format";
  import { preferences } from "./preferences.svelte";
  import ToolIcon from "./ToolIcon.svelte";

  let {
    name,
    sessions,
    rowLimit,
    now,
    onOpen,
    onAll,
  }: {
    name: string;
    sessions: SessionInfo[];
    rowLimit: number;
    now: number;
    onOpen: (session: SessionInfo) => void;
    // Opens the whole group in the list. Without it the list already shows it.
    onAll?: () => void;
  } = $props();
</script>

<section class="panel" aria-label={name}>
  <header>
    <h3 title={name}>{name}</h3>
    {#if onAll}
      <button class="all" onclick={onAll} aria-label="See all {sessions.length} in {name}">{sessions.length === 1 ? "1 session" : `All ${sessions.length}`}</button>
    {:else}
      <span class="amount">{sessions.length}</span>
    {/if}
  </header>
  <ul>
    {#each sessions.slice(0, rowLimit) as session (session.jsonl_path)}
      <li>
        <button class="entry" title={sessionTitle(session)} onclick={() => onOpen(session)}>
          <ToolIcon tool={toolOf(session)} size={16} />
          <span class="title">{sessionTitle(session, 120)}</span>
          <span class="when"><span class="spoken">{formatToolFullName(toolOf(session))}, </span>{formatRowTime(session.modified, now, preferences.dateFormat)}</span>
        </button>
      </li>
    {/each}
  </ul>
</section>

<style>
  .panel {
    min-width: 0;
    padding: 12px 8px 8px;
    background: var(--bg-panel);
    border: 1px solid var(--border);
    border-radius: 12px;
  }

  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    min-width: 0;
    padding: 0 8px 5px 10px;
  }

  h3 {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font: 600 15px/28px var(--font-text);
  }

  .all, .amount { flex-shrink: 0; font: 500 13px var(--font-text); font-variant-numeric: tabular-nums; color: var(--text-muted); }

  .all {
    min-height: 28px;
    padding: 0 10px;
    background: var(--bg-elevated);
    border: none;
    border-radius: 8px;
    color: var(--text-secondary);
    cursor: pointer;
  }

  .all:hover { background: var(--border-strong); color: var(--text-primary); }

  ul { margin: 0; padding: 0; list-style: none; }

  .entry {
    display: flex;
    align-items: flex-start;
    gap: 10px;
    width: 100%;
    padding: 8px 10px;
    background: none;
    border: none;
    border-radius: 8px;
    text-align: left;
    font: 14px/20px var(--font-text);
    color: var(--text-primary);
    cursor: pointer;
  }

  .entry:hover { background: var(--bg-elevated); }
  .entry :global(.tool-icon) { flex-shrink: 0; margin-top: 2px; }

  .title {
    display: -webkit-box;
    flex: 1;
    min-width: 0;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
    overflow-wrap: anywhere;
  }

  .when { flex-shrink: 0; font-size: 13px; font-variant-numeric: tabular-nums; color: var(--text-muted); }
  .spoken { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); }
</style>
