<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { getVersion } from "@tauri-apps/api/app";
  import type { TerminalApp } from "./preferences.svelte";
  import { open } from "@tauri-apps/plugin-dialog";
  import {
    preferences,
    setAutoSave,
    setDateFormat,
    setTerminalApp,
    setTheme,
    THEMES,
    type DateFormat,
  } from "./preferences.svelte";
  import { closeDialog, modal } from "./dialog";
  import { COFFEE_URL, formatBytes } from "./format";
  import type { ArchiveInfo, ChatgptStatus } from "./types";

  let {
    onClose,
    onArchiveMoved,
    onCheckUpdates,
    updateNote = "",
    copyProblem = "",
  }: {
    onClose: () => void;
    // Saved sessions' paths changed, so anything holding them needs a reload.
    onArchiveMoved?: () => void;
    onCheckUpdates?: () => void;
    // How the last update check went.
    updateNote?: string;
    // Why sessions aren't being saved automatically.
    copyProblem?: string;
  } = $props();

  let appVersion = $state("");
  getVersion().then((version) => (appVersion = version));

  // ── Threads stored in ChatGPT ───────────────────────────────
  // The app keeps this setting, not the window: fetching runs while the window is hidden.
  let fetchingChatgpt = $state<boolean | null>(null);
  let fetchProgress = $state("");
  let fetchError = $state("");

  invoke<ChatgptStatus>("get_chatgpt_status")
    .then((status) => {
      fetchingChatgpt = status.enabled;
      if (status.known > 0) fetchProgress = `${status.saved} of ${status.known} saved`;
    })
    .catch((readError) => (fetchError = String(readError)));

  async function setFetching(enabled: boolean) {
    fetchError = "";
    try {
      await invoke("set_chatgpt_fetching", { enabled });
      fetchingChatgpt = enabled;
    } catch (saveError) {
      fetchError = String(saveError);
    }
  }

  const dateFormats: { value: DateFormat; label: string; description: string }[] = [
    { value: "relative", label: "Relative", description: "“Yesterday”, “3 days ago”" },
    { value: "absolute", label: "Absolute", description: "A date, such as “Oct 7”" },
  ];

  // Only offered when there's a choice to make.
  const ITERM_APP = "/Applications/iTerm.app";
  const terminals: TerminalApp[] = ["Terminal", "iTerm"];
  let hasIterm = $state(false);
  invoke<string[]>("existing_folders", { paths: [ITERM_APP] })
    .then((found) => (hasIterm = found?.includes(ITERM_APP) ?? false))
    .catch(() => {});

  // Each theme's own colours, for its little window.
  const LOOKS = {
    dark: { rail: "#000000", ground: "#17110e", text: "#fbf3e4" },
    light: { rail: "#f2f0ec", ground: "#fcfbf9", text: "#1c150d" },
    bright: { rail: "#f7f5f1", ground: "#ffffff", text: "#000000" },
  };

  // ── Storage (archived sessions) ───────────────────────────────
  let archive = $state<ArchiveInfo | null>(null);
  let archiveBusy = $state(false);
  let archiveError = $state("");

  async function loadArchiveInfo() {
    try {
      archive = await invoke<ArchiveInfo>("get_archive_info");
    } catch (infoError) {
      archiveError = String(infoError);
    }
  }

  $effect(() => {
    loadArchiveInfo();
  });

  async function changeArchiveLocation() {
    if (archiveBusy) return;
    archiveError = "";
    const chosen = await open({ directory: true, title: "Choose where to keep saved sessions" });
    if (!chosen || typeof chosen !== "string") return;
    archiveBusy = true;
    try {
      archive = await invoke<ArchiveInfo>("set_archive_location", { newParentDir: chosen });
      onArchiveMoved?.();
    } catch (moveError) {
      archiveError = String(moveError);
    } finally {
      archiveBusy = false;
    }
  }

  async function resetArchiveLocation() {
    if (archiveBusy) return;
    archiveBusy = true;
    archiveError = "";
    try {
      archive = await invoke<ArchiveInfo>("reset_archive_location");
      onArchiveMoved?.();
    } catch (resetError) {
      archiveError = String(resetError);
    } finally {
      archiveBusy = false;
    }
  }

  async function openArchiveFolder() {
    try {
      await invoke("open_archive_location");
    } catch (openError) {
      archiveError = String(openError);
    }
  }
</script>

<dialog class="app-dialog" aria-labelledby="settings-title" use:modal={onClose}>
  <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
  <div class="dialog-body" tabindex="0">
    <header>
      <h2 id="settings-title" class="big">Settings</h2>
      <button class="close-btn" onclick={closeDialog} title="Close (Esc)" aria-label="Close">
        <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5" aria-hidden="true"><path d="M18 6 6 18M6 6l12 12"/></svg>
      </button>
    </header>

    <div class="looks" role="radiogroup" aria-label="Theme">
      {#each THEMES as option (option.value)}
        {@const look = LOOKS[option.value]}
        <label class="look" class:chosen={preferences.theme === option.value} title={option.description}>
          <input class="sr-only" type="radio" name="theme" value={option.value} checked={preferences.theme === option.value} onchange={() => setTheme(option.value)} />
          <span class="window" aria-hidden="true">
            <i style:background={look.rail}></i>
            <span style:background={look.ground}><i style:background={look.text}></i><i style:background={look.text}></i><i style:background={look.text}></i></span>
          </span>
          {option.label}
        </label>
      {/each}
    </div>

    <div class="setting-row">
      <div class="setting-info">
        <div class="setting-name" id="date-format-label">Dates in the list</div>
        <div class="setting-help">“3 days ago”, or the date itself</div>
      </div>
      <div class="segmented" role="radiogroup" aria-labelledby="date-format-label">
        {#each dateFormats as option (option.value)}
          <label class="segment" class:segment-active={preferences.dateFormat === option.value} title={option.description}>
            <input class="sr-only" type="radio" name="date-format" value={option.value} checked={preferences.dateFormat === option.value} onchange={() => setDateFormat(option.value)} />
            {option.label}
          </label>
        {/each}
      </div>
    </div>

    {#if hasIterm}
      <div class="setting-row">
        <div class="setting-info">
          <div class="setting-name" id="terminal-label">Open Resume in</div>
          <div class="setting-help">Where a session carries on</div>
        </div>
        <div class="segmented" role="radiogroup" aria-labelledby="terminal-label">
          {#each terminals as terminal (terminal)}
            <label class="segment" class:segment-active={preferences.terminalApp === terminal}>
              <input class="sr-only" type="radio" name="terminal" value={terminal} checked={preferences.terminalApp === terminal} onchange={() => setTerminalApp(terminal)} />
              {terminal}
            </label>
          {/each}
        </div>
      </div>
    {/if}

    <div class="setting-row">
      <div class="setting-info">
        <div class="setting-name" id="settings-auto-save">Save every new session</div>
        <div class="setting-help">Copies each one once it goes quiet, so you never have to remember</div>
        {#if copyProblem}<div class="storage-error" role="alert">{copyProblem}</div>{/if}
      </div>
      <button class="switch" role="switch" aria-checked={preferences.autoSaveSince !== null} aria-labelledby="settings-auto-save" onclick={() => setAutoSave(preferences.autoSaveSince === null)}><i></i></button>
    </div>

    <div class="setting-row">
      <div class="setting-info">
        <div class="setting-name" id="chatgpt-fetch-label">Copy my ChatGPT threads</div>
        <div class="setting-help">
          ChatGPT keeps its threads online, not on this Mac. Catlog fetches a copy of each from
          chatgpt.com with the sign-in the ChatGPT app already has, and never renews that sign-in.
          Copies already here stay if you switch this off.
        </div>
        {#if fetchProgress}<div class="setting-help fetch-progress">{fetchProgress}</div>{/if}
        {#if fetchError}<div class="storage-error" role="alert">{fetchError}</div>{/if}
      </div>
      <button class="switch chatgpt-switch" role="switch" aria-checked={fetchingChatgpt === true} disabled={fetchingChatgpt === null} aria-labelledby="chatgpt-fetch-label" onclick={() => setFetching(!fetchingChatgpt)}><i></i></button>
    </div>

    <section>
      <div class="setting-name">Saved sessions</div>
      <div class="setting-help">
        Saving a session, or bookmarking a message in one, keeps a full copy here: the transcript,
        its agents' transcripts, full tool output and pasted images. Nothing is uploaded.
      </div>
      <div class="storage-stat-row">
        <div class="storage-stat">
          <span class="storage-stat-value big">{archive?.session_count ?? 0}</span>
          <span class="storage-stat-label">session{archive?.session_count === 1 ? "" : "s"}</span>
        </div>
        {#if archive?.chatgpt_count}
          <div class="storage-stat">
            <span class="storage-stat-value big">{archive.chatgpt_count}</span>
            <span class="storage-stat-label">ChatGPT thread{archive.chatgpt_count === 1 ? "" : "s"}</span>
          </div>
        {/if}
        <div class="storage-stat">
          <span class="storage-stat-value big">{archive ? formatBytes(archive.total_bytes) : "—"}</span>
          <span class="storage-stat-label">on disk</span>
        </div>
      </div>
      <div class="storage-path">{archive?.path ?? "…"}</div>
      {#if archiveError}
        <div class="storage-error" role="alert">{archiveError}</div>
      {/if}
      <div class="storage-actions">
        <button class="btn" onclick={changeArchiveLocation} disabled={archiveBusy}>{archiveBusy ? "Moving…" : "Change folder…"}</button>
        <button class="btn" onclick={openArchiveFolder}>Open folder</button>
        {#if archive?.is_custom}
          <button class="btn" onclick={resetArchiveLocation} disabled={archiveBusy}>Use the default folder</button>
        {/if}
      </div>
    </section>

    <footer>
      <p>Catlog is free, with nothing locked. <a href={COFFEE_URL}>Buy me a coffee</a></p>
      <button class="btn" onclick={() => onCheckUpdates?.()}>Check for updates</button>
    </footer>
    <p class="update-note" role="status">{updateNote}</p>
    <p class="fine">Version {appVersion}. Not affiliated with Anthropic, OpenAI or OpenCode.</p>
  </div>
</dialog>

<style>
  .dialog-body {
    display: flex;
    flex-direction: column;
    gap: 20px;
    padding: 24px 26px 22px;
  }

  .dialog-body > * { flex-shrink: 0; }

  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  h2 { font-size: 27px; }

  .close-btn {
    display: grid;
    place-items: center;
    width: 32px;
    height: 32px;
    background: none;
    border: none;
    border-radius: 9px;
    color: var(--text-muted);
    cursor: pointer;
  }

  .close-btn:hover { background: var(--bg-hover); color: var(--text-primary); }

  .looks { display: flex; gap: 10px; }

  .look {
    position: relative;
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: 7px;
    font-weight: 500;
    cursor: pointer;
  }

  .look.chosen { font-weight: 600; }

  .window {
    display: flex;
    height: 66px;
    overflow: hidden;
    border: 2px solid var(--border);
    border-radius: 9px;
  }

  .look.chosen .window { border-color: var(--accent); box-shadow: 0 0 0 1px var(--accent); }
  .look:has(input:focus-visible) .window { outline: 2px solid var(--focus); outline-offset: 3px; }
  .window > i { width: 24%; }
  .window > span { flex: 1; padding: 10px; }

  .window > span i {
    display: block;
    width: 60%;
    height: 7px;
    margin-bottom: 6px;
    border-radius: 3px;
  }

  .window > span i:nth-child(2) { width: 86%; opacity: 0.55; }
  .window > span i:nth-child(3) { width: 46%; opacity: 0.55; }

  .setting-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 24px;
  }

  .setting-info { flex: 1; min-width: 0; }
  .setting-name { font-size: 14px; font-weight: 600; }
  .setting-help { max-width: 400px; font-size: 13px; line-height: 1.45; color: var(--text-muted); }

  .fetch-progress {
    margin-top: 4px;
    color: var(--text-secondary);
    font-variant-numeric: tabular-nums;
  }

  .segmented {
    display: inline-flex;
    flex-shrink: 0;
    gap: 2px;
    padding: 3px;
    background: var(--bg-elevated);
    border-radius: 10px;
  }

  .segment {
    position: relative;
    display: flex;
    align-items: center;
    min-height: 27px;
    padding: 0 12px;
    border-radius: 7px;
    font-size: 13px;
    font-weight: 500;
    color: var(--text-secondary);
    cursor: pointer;
  }

  .segment:hover { color: var(--text-primary); }
  .segment-active, .segment-active:hover { background: var(--strong); color: var(--onstrong); }
  .segment:has(input:focus-visible) { outline: 2px solid var(--focus); outline-offset: 1px; }

  section { padding-top: 18px; border-top: 1px solid var(--border); }
  section .setting-help { max-width: none; }

  .storage-stat-row {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 6px 22px;
    margin: 14px 0 10px;
  }

  .storage-stat { display: flex; align-items: baseline; gap: 6px; }
  .storage-stat-value { font-size: 23px; font-variant-numeric: tabular-nums; }
  .storage-stat-label { font-size: 13px; color: var(--text-muted); }

  .storage-path {
    font-family: var(--font-code);
    font-size: 12.5px;
    overflow-wrap: anywhere;
    color: var(--text-secondary);
  }

  .storage-error { margin-top: 8px; font-size: 13px; color: var(--danger); }

  .storage-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin-top: 12px;
  }

  footer {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding-top: 16px;
    border-top: 1px solid var(--border);
    color: var(--text-secondary);
  }

  footer a { color: var(--accent-text); }

  .update-note { overflow-wrap: anywhere; font-size: 13px; color: var(--text-secondary); }
  .update-note:empty { display: none; }
  .fine { font-size: 12.5px; color: var(--text-muted); }
</style>
