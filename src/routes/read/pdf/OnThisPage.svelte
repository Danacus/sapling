<script lang="ts">
	import type { WordPosition } from '$lib/reading';
	import IconButton from '$lib/ui/IconButton.svelte';
	import Spinner from '$lib/ui/Spinner.svelte';

	import type { PageWords } from './page-words.svelte';

	interface Props {
		words: PageWords;
		lang?: string;
		failed: boolean;
		onreveal: (at: WordPosition) => void;
	}

	let { words, lang, failed, onreveal }: Props = $props();

	const legend = $derived([
		{ kind: 'solid', label: 'Well known', count: words.legend.solid },
		{ kind: 'young', label: 'Still learning', count: words.legend.young },
		{ kind: 'new', label: 'Just added', count: words.legend.new },
		...(words.unsure ? [{ kind: 'unsure', label: 'May be misread', count: words.unsure }] : [])
	]);
	const empty = $derived.by(() => {
		if (failed) return 'This page could not be read.';
		if (words.text && words.lines.length === 0) return 'No text was found on this page.';
		if (words.text && words.missing.length === 0)
			return 'Every word on this page is in your garden.';
		return undefined;
	});
</script>

<div class="on-page">
	<h2>On this page</h2>
	<p>Tap any word on the page to look it up. Underlined words are already in your garden.</p>
	<ul class="legend">
		{#each legend as { kind, label, count } (kind)}
			<li><span class="swatch {kind}"></span>{label}<span class="count">{count}</span></li>
		{/each}
	</ul>
	<hr />
	{#if empty}
		<p>{empty}</p>
	{:else if !words.text}
		<Spinner />
	{:else}
		<h3>Not in your words yet · {words.missing.length}</h3>
		<ul>
			{#each words.missing as word (word.id)}
				{@const meaning = words.suggest({ text: word.term })}
				<li>
					<span class="term" {lang}>{word.term}</span>
					<span class="about">
						{word.reading ?? ''}
						{#if meaning}<em>{meaning}</em>{/if}
					</span>
					<IconButton
						icon="plus"
						framed
						large
						label={`Add ${word.term}`}
						title="Open the word card"
						onclick={() => onreveal({ line: word.segment, offset: word.offset })}
					/>
				</li>
			{/each}
		</ul>
		{#if words.unglossed.length > 0}
			<button
				type="button"
				class="btn btn-ghost"
				disabled={words.finding}
				onclick={() => void words.findMeanings()}
			>
				{words.finding ? 'Finding meanings…' : `Find meanings for all ${words.unglossed.length}`}
			</button>
		{/if}
		{#if words.error}<p class="error" role="alert">{words.error}</p>{/if}
	{/if}
</div>

<style>
	.on-page {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: 1rem;
	}

	h2,
	h3,
	p,
	hr,
	ul {
		margin: 0;
	}

	h2 {
		font-size: 1.35rem;
	}

	h3 {
		font-family: var(--font);
		font-size: 0.95rem;
	}

	p {
		color: var(--text-muted);
		font-size: 0.95rem;
		line-height: 1.5;
	}

	hr {
		border: 0;
		border-top: 1px solid var(--border);
	}

	ul {
		padding: 0;
		list-style: none;
	}

	li {
		display: flex;
		align-items: center;
		gap: 0.75rem;
		min-height: 3rem;
		border-bottom: 1px solid var(--surface-alt);
	}

	.legend li {
		min-height: 2.1rem;
		border: 0;
		font-size: 0.95rem;
	}

	.count {
		margin-left: auto;
		color: var(--text-muted);
		font-variant-numeric: tabular-nums;
	}

	.swatch {
		flex: none;
		width: 1.75rem;
		border-bottom: 3px solid var(--u-solid);
	}

	.swatch.young {
		border-color: var(--u-young);
	}

	.swatch.new {
		border-color: var(--u-new);
	}

	.swatch.unsure {
		height: 0.8rem;
		border: 1.5px dashed var(--accent);
		border-radius: 3px;
	}

	.term {
		min-width: 3.25rem;
		overflow: hidden;
		font-size: 1.25rem;
		white-space: nowrap;
		text-overflow: ellipsis;
	}

	.about {
		flex: 1;
		min-width: 0;
		color: var(--text-muted);
		font-size: 0.9rem;
		overflow-wrap: anywhere;
	}

	em {
		color: var(--text);
	}
</style>
