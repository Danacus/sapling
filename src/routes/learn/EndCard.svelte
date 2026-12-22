<script lang="ts">
	import type { Snippet } from 'svelte';
	import { scale } from 'svelte/transition';

	import { motionMs } from '$lib/ui/motion';

	let { children }: { children: Snippet } = $props();
</script>

<div class="end" in:scale={{ duration: motionMs(320), start: 0.94 }}>
	<section class="card">{@render children()}</section>
</div>

<style>
	.end {
		position: relative;
		display: flex;
		flex: 1;
		align-items: center;
		justify-content: center;
	}

	.card {
		position: relative;
		z-index: 1;
		text-align: center;
		background:
			linear-gradient(
				170deg,
				color-mix(in srgb, var(--primary-soft) 65%, var(--surface)),
				var(--surface) 55%
			),
			var(--surface);
	}

	.card :global(h1) {
		margin: 0;
		font-size: clamp(1.7rem, 7.5vw, 2.1rem);
	}

	.card > :global(.btn-block) {
		margin-top: 1.75rem;
		font-size: 1rem;
		padding: 0.95rem 1.4rem;
	}
</style>
