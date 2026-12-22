<script lang="ts">
	import { recommendText, type TextProgress } from '$lib/reading';
	import type { ReadingText } from '$lib/types';

	import { isVideo, libraryHref, shown, sortTexts, type LibraryView, type Sort } from './library';
	import LinkTabs from './LinkTabs.svelte';
	import MediaCard from './MediaCard.svelte';
	import Pick from './Pick.svelte';

	interface Props {
		texts: readonly ReadingText[];
		progress: ReadonlyMap<string, TextProgress>;
		view: LibraryView;
	}

	let { texts, progress, view }: Props = $props();

	const SORTS: readonly { value: Sort; label: string }[] = [
		{ value: 'recent', label: 'Recent' },
		{ value: 'recommended', label: 'Best fit' },
		{ value: 'easiest', label: 'Easiest' },
		{ value: 'hardest', label: 'Hardest' }
	];

	const videos = $derived(texts.filter(isVideo).length);
	const filtered = $derived(shown(texts, view.show));
	const comparable = $derived(filtered.length > 1);
	const pick = $derived(comparable ? recommendText(filtered, progress) : undefined);
	const mastered = $derived(comparable && !pick && filtered.some(({ id }) => progress.has(id)));
	const empty = $derived.by(() => {
		if (texts.length === 0)
			return 'Nothing here yet. Add a video or a text, or have one written, with the buttons above.';
		if (filtered.length > 0) return undefined;
		return view.show === 'videos'
			? 'No videos yet. Add one with Video above.'
			: 'No texts yet. Add one with Text above, or have one written.';
	});
</script>

<section class="ll-rise" style:animation-delay="120ms" aria-labelledby="shelf-head">
	<div class="bar">
		<h2 id="shelf-head">Your media <span>{texts.length}</span></h2>
		{#if texts.length > 0}
			<div class="controls">
				<LinkTabs
					label="Show"
					options={[
						{ value: 'all', label: 'All', count: texts.length },
						{ value: 'videos', label: 'Videos', count: videos },
						{ value: 'texts', label: 'Texts', count: texts.length - videos }
					]}
					value={view.show}
					href={(show) => libraryHref({ ...view, show })}
				/>
				{#if texts.length > 1}
					<LinkTabs
						label="Sort"
						options={SORTS}
						value={view.sort}
						href={(sort) => libraryHref({ ...view, sort })}
					/>
				{/if}
			</div>
		{/if}
	</div>

	{#if pick}
		<Pick {...pick} />
	{:else if mastered}
		<p class="hint">You already know almost every word here. Time to import something harder.</p>
	{/if}

	{#if empty}
		<p class="hint">{empty}</p>
	{:else}
		<ul>
			{#each sortTexts(filtered, progress, view.sort) as text (text.id)}
				<li><MediaCard {text} progress={progress.get(text.id)} /></li>
			{/each}
		</ul>
	{/if}
</section>

<style>
	.bar,
	.controls {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: 0.5rem;
	}

	.bar {
		justify-content: space-between;
		margin-bottom: 1rem;
	}

	h2 {
		margin: 0;
		font-size: 1.05rem;
	}

	h2 span {
		margin-left: 0.2rem;
		color: var(--text-muted);
		font-family: var(--font);
		font-size: 0.85rem;
		font-variant-numeric: tabular-nums;
	}

	.hint {
		max-width: var(--measure);
		margin: 0 0 1rem;
	}

	ul {
		display: grid;
		grid-template-columns: repeat(2, minmax(0, 1fr));
		gap: 1rem 0.75rem;
		margin: 0;
		padding: 0;
		list-style: none;
	}

	@media (min-width: 48rem) {
		ul {
			grid-template-columns: repeat(3, minmax(0, 1fr));
			gap: var(--gap);
		}
	}

	@media (min-width: 72rem) {
		ul {
			grid-template-columns: repeat(4, minmax(0, 1fr));
		}
	}
</style>
