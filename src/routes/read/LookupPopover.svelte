<script lang="ts">
	import WordPopover from '$lib/ui/WordPopover.svelte';

	import LookupCard from './LookupCard.svelte';
	import type { Vocabulary } from './vocabulary.svelte';
	import type { WordLookup } from './word-lookup.svelte';

	interface Props {
		lookup: WordLookup;
		vocabulary: Vocabulary;
		/** What the word's `data-word` button stands in, asked when it is needed. */
		root: () => ParentNode | null | undefined;
	}

	let { lookup, vocabulary, root }: Props = $props();

	const open = $derived(lookup.open);
	let anchor = $state.raw<HTMLElement | null>(null);

	// After every render that could have replaced the word's button.
	$effect(() => {
		anchor = open
			? (root()?.querySelector<HTMLElement>(`[data-word="${open.line}:${open.offset}"]`) ?? null)
			: null;
		if (open && !anchor) lookup.close();
	});
</script>

{#if open && anchor}
	{#key `${open.line}:${open.offset}`}
		<WordPopover {anchor} label={`The word ${open.word.text}`} onclose={() => lookup.close()}>
			<LookupCard {lookup} {vocabulary} compact />
		</WordPopover>
	{/key}
{/if}
