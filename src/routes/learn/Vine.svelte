<!--
	Practice has no end to measure against, so it grows instead: a leaf per answer, a blossom every
	fifth. Once the vine fills its trellis the oldest leaves slide out of view.
-->
<script lang="ts">
	let { count }: { count: number } = $props();

	const STEP = 22;
	/** Enough to reach past the left edge at any width. */
	const KEPT = 30;

	const nodes = $derived(
		Array.from({ length: Math.min(count, KEPT) }, (_, back) => count - back).reverse()
	);
	const from = $derived(Math.max(0, count - KEPT));
</script>

<div class="trellis" aria-hidden="true">
	<div class="vine" style:width={`${(count - from) * STEP + 8}px`}>
		{#if count > 0}<span class="stem"></span>{/if}
		{#each nodes as node (node)}
			<span
				class="node"
				class:under={node % 2 === 0}
				class:blossom={node % 5 === 0}
				style:left={`${(node - from) * STEP - 6}px`}
			></span>
		{/each}
	</div>
</div>

<style>
	/* Pinned to its growing tip: what does not fit is lost on the left. */
	.trellis {
		display: flex;
		flex: 1;
		min-width: 0;
		height: 2.25rem;
		justify-content: flex-end;
		overflow: hidden;
	}

	.vine {
		position: relative;
		flex: none;
		max-width: none;
		margin-right: auto;
		transition: width 0.5s var(--ease-out);
	}

	.stem {
		position: absolute;
		inset: calc(50% - 1.5px) 0 auto;
		height: 3px;
		border-radius: 999px;
		background: var(--primary);
	}

	.node {
		position: absolute;
		bottom: 50%;
		width: 0.95rem;
		height: 0.95rem;
		border-radius: 0 80% 0 80%;
		background: var(--primary);
		transform-origin: 0 100%;
		animation: ll-grow 0.6s var(--ease-spring) 0.2s backwards;
	}

	.under {
		top: 50%;
		bottom: auto;
		border-radius: 80% 0 80% 0;
		background: color-mix(in srgb, var(--primary) 62%, var(--warn));
		transform-origin: 0 0;
	}

	.blossom {
		border-radius: 50% 50% 50% 0;
		background: radial-gradient(circle, var(--warn) 28%, var(--accent) 32%);
	}

	.under.blossom {
		border-radius: 0 50% 50% 50%;
	}

	@media (prefers-reduced-motion: reduce) {
		.vine {
			transition: none;
		}

		.node {
			animation: none;
		}
	}
</style>
