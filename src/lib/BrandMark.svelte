<script lang="ts">
  // Catlog's mark: the ginger cat's head. The name always sits beside it, so it's hidden from
  // screen readers.
  let { size = 20 }: { size?: number } = $props();
</script>

<svg width={size} height={(size * 100) / 92} viewBox="0 0 92 100" aria-hidden="true">
  <path d="M8 100V34L6 8l22 16c10-4 26-4 36 0L86 8l-2 26v66z" fill="#dd8238" />
  <circle cx="30" cy="50" r="12" fill="#fff0a8" />
  <circle cx="62" cy="50" r="12" fill="#fff0a8" />
  <ellipse cx="30" cy="50" rx="5" ry="9" fill="#2a1406" />
  <ellipse cx="62" cy="50" rx="5" ry="9" fill="#2a1406" />
  <path d="M42 66h8l-4 5z" fill="#8a3b2a" />
</svg>

<style>
  svg { flex-shrink: 0; }
</style>
