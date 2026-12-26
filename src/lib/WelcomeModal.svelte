<script lang="ts">
  import Cat from "./Cat.svelte";
  import { closeDialog, modal } from "./dialog";
  import { formatToolFullName } from "./format";

  let {
    sessionCount,
    tools,
    projectCount,
    onDismiss,
    onFind,
  }: {
    sessionCount: number;
    // The tools those sessions came from.
    tools: string[];
    projectCount: number;
    onDismiss: () => void;
    // Closing with "Find something" puts the cursor in the search box.
    onFind: () => void;
  } = $props();

  let finding = false;
  let sources = $derived(new Intl.ListFormat("en").format(tools.map(formatToolFullName)));

  function handleClosed() {
    onDismiss();
    if (finding) onFind();
  }
</script>

<dialog class="app-dialog welcome" style="--dialog-width: 560px" aria-labelledby="welcome-title" use:modal={handleClosed}>
  <div class="cat"><Cat awake /></div>
  <div class="dialog-body">
    {#if sessionCount > 0}
      <h2 id="welcome-title" class="big">Found {sessionCount.toLocaleString()} session{sessionCount === 1 ? "" : "s"}.</h2>
      <p class="lead">
        {sessionCount === 1 ? "It's" : "They're"} from {sources}, across {projectCount} project{projectCount === 1 ? "" : "s"}.
        All of it is on your shelf now, and you can search everything you and your agents wrote.
      </p>
    {:else}
      <h2 id="welcome-title" class="big">Nothing on the shelf yet.</h2>
      <p class="lead">Run Claude Code, Codex or OpenCode, or sign in to the ChatGPT app, and your sessions appear here.</p>
    {/if}
    <p class="fine">
      Nothing is uploaded and there's no account. Catlog only goes online for updates and to copy
      your ChatGPT threads, which you can switch off in Settings. It isn't affiliated with
      Anthropic, OpenAI or OpenCode.
    </p>
    <div class="actions">
      <!-- svelte-ignore a11y_autofocus -->
      <button class="btn main-action" onclick={(event) => { finding = true; closeDialog(event); }} autofocus>Find something</button>
      <button class="btn" onclick={closeDialog}>Look around</button>
    </div>
  </div>
</dialog>

<style>
  /* The cat sits on the top edge, so the dialog can't clip what's outside it. */
  dialog { overflow: visible; }

  .cat {
    position: absolute;
    right: 44px;
    bottom: calc(100% - 5px);
    width: 206px;
    pointer-events: none;
  }

  .dialog-body {
    display: flex;
    flex-direction: column;
    gap: 18px;
    padding: 32px 34px 30px;
  }

  h2 { font-size: 38px; }
  .lead { font-size: 16px; line-height: 1.5; color: var(--text-secondary); }
  .fine { font-size: 14px; line-height: 1.5; color: var(--text-muted); }

  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    padding-top: 4px;
  }

  .actions .btn { min-height: 44px; padding: 0 20px; font-size: 15px; }

  @media (max-height: 640px) {
    .cat { display: none; }
  }
</style>
