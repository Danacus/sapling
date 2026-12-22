<script lang="ts">
	import type { TextProgress } from '$lib/reading';
	import type { ReadingText } from '$lib/types';

	import { isVideo } from './library';

	let { text, progress }: { text: ReadingText; progress: TextProgress } = $props();

	const left = $derived.by(() => {
		const { unknownUnique, queuedUnique } = progress;
		if (unknownUnique > 0) return ` · ${unknownUnique} new word${unknownUnique === 1 ? '' : 's'}`;
		return queuedUnique > 0 ? ` · ${queuedUnique} waiting in review` : '';
	});
</script>

<div class="pick">
	<div class="copy">
		<p class="eyebrow">
			{progress.band === 'ready' ? 'Good fit right now' : 'Best match on this shelf'}
		</p>
		<a class="title" href="/read/{text.id}">{text.title}</a>
		<p class="meta">{progress.percent}% known{left}</p>
	</div>
	<div class="actions-row">
		<a class="btn btn-primary btn-small" href="/read/{text.id}">
			{isVideo(text) ? 'Watch' : 'Read'}
		</a>
		{#if progress.unknownUnique > 0}
			<a class="btn btn-ghost btn-small" href="/read/{text.id}/words">Prep words</a>
		{/if}
	</div>
</div>

<style>
	.pick {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		justify-content: space-between;
		gap: 0.75rem 1.25rem;
		margin-bottom: 1rem;
		padding: 0.85rem 1rem;
		border: 1px solid var(--border);
		border-left: 3px solid var(--primary);
		border-radius: var(--radius);
		background: var(--surface);
	}

	.copy {
		flex: 1 1 16rem;
		min-width: 0;
	}

	.eyebrow {
		color: var(--primary-strong);
	}

	.title {
		color: var(--text);
		font-family: var(--font-display);
		font-size: 1.05rem;
		line-height: 1.25;
		text-decoration: none;
		overflow-wrap: anywhere;
	}

	.title:hover {
		color: var(--primary-strong);
	}

	.meta {
		margin: 0.25rem 0 0;
		color: var(--text-muted);
		font-size: 0.8rem;
		font-variant-numeric: tabular-nums;
	}

	.btn {
		text-decoration: none;
	}
</style>
