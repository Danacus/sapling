<script lang="ts">
	import type { Reader } from './reader.svelte';

	let { reader }: { reader: Reader } = $props();

	const { player } = $derived(reader);
	let list = $state<HTMLOListElement | null>(null);

	$effect(() => {
		list?.children[player.line]?.scrollIntoView({ block: 'nearest' });
	});
</script>

<div class="transcript">
	<p class="title">Transcript</p>
	<ol bind:this={list}>
		{#each reader.segments as segment, i (i)}
			<li>
				<button
					type="button"
					class:is-now={i === player.line}
					disabled={segment.start === undefined}
					onclick={() => player.seekTo(i, true)}
				>
					{segment.text}
				</button>
			</li>
		{/each}
	</ol>
</div>

<style>
	/* No top padding: a sticky title sticks below it, and lines would show above. */
	.transcript {
		flex: 1 1 auto;
		min-height: 0;
		overflow-y: auto;
		padding: 0 0 1.2rem;
		border: 1px solid var(--border);
		border-radius: var(--radius-lg);
		background: var(--surface);
		box-shadow: var(--shadow);
	}

	.title {
		position: sticky;
		top: 0;
		z-index: 1;
		margin: 0;
		padding: 1rem 1.1rem 0.5rem;
		border-bottom: 1px dashed var(--border);
		background: var(--surface);
		font-family: var(--font-display);
		font-size: 1.15rem;
		font-weight: 700;
		line-height: 1.25;
	}

	ol {
		list-style: none;
		margin: 0.5rem 0 0;
		padding: 0 0.6rem;
	}

	li {
		scroll-margin-top: 3.5rem;
	}

	button {
		display: block;
		width: 100%;
		margin: 0;
		padding: 0.3rem 0.5rem;
		border: 0;
		border-left: 2px solid transparent;
		border-radius: 0 var(--radius-sm) var(--radius-sm) 0;
		background: none;
		color: var(--text-muted);
		font: inherit;
		font-size: 0.92rem;
		line-height: 1.5;
		text-align: left;
		cursor: pointer;
		overflow-wrap: anywhere;
	}

	button:hover:not(:disabled) {
		background: var(--surface-alt);
		color: var(--text);
	}

	button:focus-visible {
		outline: none;
		box-shadow: var(--ring);
	}

	/* An untimed segment has nowhere to seek to. */
	button:disabled {
		cursor: default;
		opacity: 0.6;
	}

	button.is-now {
		border-left-color: var(--primary);
		background: var(--primary-soft);
		color: var(--text);
		font-weight: 500;
	}
</style>
