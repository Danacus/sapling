<!--
  A phone's Lines view: the page reflowed as text, over the desk so pdf.js keeps
  its place underneath. Only lines with a word in the target's script.
-->
<script lang="ts">
	import Spinner from '$lib/ui/Spinner.svelte';

	import type { WordLookup } from '../word-lookup.svelte';
	import Words from '../Words.svelte';
	import { isUnsure } from './printed-page';
	import type { PageWords } from './page-words.svelte';

	interface Props {
		words: PageWords;
		lookup: WordLookup;
		lang?: string;
		failed: boolean;
	}

	let { words, lookup, lang, failed }: Props = $props();

	const lines = $derived(
		words.shown.flatMap((line, i) => (line.some((word) => word.key) ? [{ line, i }] : []))
	);
	const hasReadings = $derived(lines.some(({ line }) => line.some((word) => word.reading)));
</script>

<div class="layer">
	<div class="lines" class:has-readings={hasReadings} {lang}>
		{#each lines as { line, i } (i)}
			<p class:unsure={isUnsure(words.lines[i])}>
				<Words words={line} line={i} open={lookup.open} onpick={(at) => lookup.pick(at)} />
			</p>
		{:else}
			{#if words.text}No text was found on this page.
			{:else if !failed}<Spinner />{/if}
		{/each}
	</div>
</div>

<style>
	.layer {
		position: absolute;
		inset: 0;
		z-index: 1;
		overflow-y: auto;
		overscroll-behavior: contain;
		padding: 1rem var(--gutter) 2rem;
		background: var(--bg);
	}

	.lines {
		display: grid;
		gap: 0.5rem;
		max-width: var(--measure);
		margin-inline: auto;
		line-height: 1.5;
	}

	.has-readings {
		line-height: 2.2;
	}

	p {
		margin: 0;
		font-size: 1.35rem;
		overflow-wrap: anywhere;
	}

	.unsure {
		padding-inline: 0.35rem;
		border-radius: var(--radius-sm);
		outline: 1.5px dashed var(--accent);
	}
</style>
