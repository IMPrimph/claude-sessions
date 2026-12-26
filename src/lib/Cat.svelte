<script lang="ts">
  // The Catlog cat. Awake while a session is running, asleep otherwise. It never sits beside a
  // conversation, where it would be in the way of reading.
  let { awake }: { awake: boolean } = $props();

  const EYES = [74, 122];
  const REACH = 6;
  let pupils: SVGGElement[] = $state([]);

  // The eyes follow the pointer.
  function look(event: MouseEvent) {
    for (const pupil of pupils) {
      const box = pupil?.getBoundingClientRect();
      if (!box?.height) continue;
      const across = event.clientX - box.left - box.width / 2;
      const down = event.clientY - box.top - box.height / 2;
      const distance = Math.hypot(across, down) || 1;
      pupil.setAttribute("transform", `translate(${(across / distance) * REACH} ${(down / distance) * REACH})`);
    }
  }
</script>

<svelte:window onmousemove={awake ? look : undefined} />

<svg viewBox="0 0 430 200" role="img" aria-label={awake ? "The Catlog cat is awake, because a session is running" : "The Catlog cat is asleep"}>
  <path class="tail" d="M336 176c58 8 74-40 50-78-18-28-2-58 26-48" fill="none" stroke="#dd8238" stroke-width="24" stroke-linecap="round" />
  <g class="breathe">
    <path d="M52 200C44 112 112 78 200 80c96 0 152 34 154 120z" fill="#dd8238" />
    <path d="M196 88c7 14 7 26 2 38M232 91c8 14 8 28 3 40M268 101c7 12 8 25 4 37M301 119c6 10 8 21 5 32" fill="none" stroke="#b05c22" stroke-width="10" stroke-linecap="round" />
  </g>
  <ellipse cx="92" cy="194" rx="19" ry="8" fill="#ffe6c4" />
  <ellipse cx="134" cy="194" rx="19" ry="8" fill="#ffe6c4" />
  <path d="M42 108 36 20l40 32c12-4 32-4 44 0l40-32-6 88c-4 32-26 50-56 50s-52-18-56-50z" fill="#dd8238" />
  <path d="M84 46v13M98 43v18M112 46v13" fill="none" stroke="#b05c22" stroke-width="7" stroke-linecap="round" />
  <ellipse cx="98" cy="131" rx="25" ry="14" fill="#ffe6c4" />
  <path d="m46 44 20 16-16 12zM150 44l-20 16 16 12z" fill="#f3b09a" />
  {#if awake}
    <g class="blink">
      {#each EYES as eye, index (eye)}
        <circle cx={eye} cy="98" r="19" fill="#fff0a8" />
        <g bind:this={pupils[index]}>
          <ellipse cx={eye} cy="98" rx="8" ry="14" fill="#2a1406" />
          <circle cx={eye + 3} cy="92" r="3" fill="#fff4d6" />
        </g>
      {/each}
    </g>
  {:else}
    <path d="M60 98q14 14 28 0M108 98q14 14 28 0" fill="none" stroke="#4a2008" stroke-width="6" stroke-linecap="round" />
  {/if}
  <path d="m92 122 13 0-6.500 7z" fill="#8a3b2a" />
</svg>

<style>
  svg { display: block; width: 100%; overflow: visible; }

  .blink {
    transform-box: fill-box;
    transform-origin: center;
    animation: blink 5.5s infinite;
  }

  @keyframes blink {
    0%, 94%, 100% { transform: scaleY(1); }
    97% { transform: scaleY(0.06); }
  }

  .tail {
    transform-origin: 338px 172px;
    animation: sway 3.8s ease-in-out infinite;
  }

  @keyframes sway {
    0%, 100% { transform: rotate(5deg); }
    50% { transform: rotate(-8deg); }
  }

  .breathe {
    transform-box: fill-box;
    transform-origin: 50% 100%;
    animation: breathe 4s ease-in-out infinite;
  }

  @keyframes breathe {
    50% { transform: scaleY(1.035); }
  }
</style>
