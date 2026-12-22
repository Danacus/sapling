<script lang="ts">
	import { page } from '$app/state';

	import { annotateLines, harvestWords } from '$lib/reading';
	import Loaded from '$lib/ui/Loaded.svelte';
	import PageHeader from '$lib/ui/PageHeader.svelte';
	import WordHarvest, { type HarvestGroup } from '$lib/ui/WordHarvest.svelte';

	import { openText } from '../open-text.svelte';

	const { text, vocabulary } = openText();
	/** The last add's summary, kept here so it outlives the list emptying. */
	let outcome = $state('');

	// 'on': a word is filed with its reading, whatever the learner shows while reading.
	const candidates = $derived.by(() => {
		const segments = text.data?.segments ?? [];
		const words = annotateLines(
			segments.map((segment) => segment.text),
			vocabulary.tokenize,
			vocabulary.context('on')
		);
		return harvestWords(segments.map((segment, i) => ({ text: segment.text, words: words[i] })));
	});

	const groups = $derived<HarvestGroup[]>([
		{
			key: 'text',
			words: candidates.map(({ id, term, reading, sentence, count, known }) => ({
				id,
				term,
				reading,
				sentence,
				tags: [...(count > 1 ? [`×${count}`] : []), ...(known ? ['marked known'] : [])]
			}))
		}
	]);

	async function added(_ids: string[], summary: string) {
		outcome = summary;
		await vocabulary.refresh();
	}
</script>

<main class="shell shell-wide shell-page">
	<PageHeader
		title={text.data?.title ?? 'Words in this text'}
		eyebrow="Words"
		back={{ href: `/read/${page.params.id}`, label: 'Back to the text' }}
	/>
	<Loaded from={text}>
		{#snippet children(text)}
			{#if !text}
				<p class="hint">That text is not in your library.</p>
			{:else if candidates.length === 0}
				<div>
					<p class="hint">Every word in this text is already in your garden.</p>
					{#if outcome}<p class="success" aria-live="polite">{outcome}</p>{/if}
				</div>
			{:else}
				<WordHarvest
					{groups}
					summary={`${candidates.length} word${candidates.length === 1 ? '' : 's'} you don't have yet`}
					onadded={added}
				/>
			{/if}
		{/snippet}
	</Loaded>
</main>
