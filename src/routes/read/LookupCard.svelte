<script lang="ts">
	import type { Snippet } from 'svelte';

	import { offersReading } from '$lib/reading';
	import WordCard, { BEDS } from '$lib/ui/WordCard.svelte';

	import type { Vocabulary } from './vocabulary.svelte';
	import type { WordLookup } from './word-lookup.svelte';

	interface Props {
		lookup: WordLookup;
		vocabulary: Vocabulary;
		compact?: boolean;
		context?: Snippet;
	}

	let { lookup, vocabulary, compact = false, context }: Props = $props();

	const word = $derived(lookup.open?.word);
	const statusLine = $derived.by(() => {
		if (word?.status === 'tracked') return `In your garden · ${BEDS[word.maturity ?? 'new']}`;
		return word?.status === 'known' ? 'Marked known' : 'Not in your garden';
	});
</script>

{#if word}
	<WordCard
		term={word.text}
		reading={word.reading ?? word.gloss?.reading ?? lookup.answer?.reading}
		lang={vocabulary.lang}
		status={word.status}
		{statusLine}
		meaning={word.gloss?.meaning}
		explanation={word.gloss ? undefined : lookup.answer?.explanation}
		answered={lookup.answer !== undefined}
		offersReading={offersReading(word.text)}
		bind:meaningDraft={lookup.meaning}
		bind:readingDraft={lookup.reading}
		nativeLanguage={vocabulary.profile?.nativeLanguage}
		lookingUp={lookup.lookingUp}
		writing={lookup.saving}
		error={lookup.error}
		note={lookup.note}
		{compact}
		{context}
		onlookup={() => void lookup.lookUp()}
		onadd={() => void lookup.add()}
		onunmark={() => void lookup.unmark()}
		onclose={() => lookup.close()}
	/>
{/if}
