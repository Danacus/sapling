<script lang="ts">
	import type { Snippet } from 'svelte';

	let { label, children }: { label: string; children: Snippet } = $props();
</script>

<div class="sheet" role="dialog" aria-label={label}>{@render children()}</div>

<style>
	.sheet {
		position: fixed;
		z-index: 20;
		left: 0;
		right: 0;
		bottom: 0;
		max-height: 80dvh;
		overflow-y: auto;
		overscroll-behavior: contain;
		padding: 1rem var(--gutter) calc(1.5rem + env(safe-area-inset-bottom));
		border-top: 1px solid var(--border);
		border-radius: 18px 18px 0 0;
		background: var(--surface);
		box-shadow: 0 -8px 30px color-mix(in srgb, var(--text) 18%, transparent);
	}
</style>
