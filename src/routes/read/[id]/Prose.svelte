<!--
  The lines on screen as one continuous body. No whitespace in the loop: the
  pieces reproduce the text character for character.
-->
<script lang="ts">
	import type { WordLookup } from '../word-lookup.svelte';
	import Words from '../Words.svelte';
	import type { Reader } from './reader.svelte';
	import Translation from './Translation.svelte';
	import type { Translations } from './translations.svelte';

	interface Props {
		reader: Reader;
		lookup: WordLookup;
		translations: Translations;
	}

	let { reader, lookup, translations }: Props = $props();

	const lines = $derived(
		reader.words
			.slice(reader.range.start, reader.range.end)
			.map((words, i) => ({ words, i: reader.range.start + i }))
	);
</script>

{#each lines as { words, i } (i)}{@const join = reader.joinBefore(i)}{@const translation =
		!reader.following && reader.endsSegment(i)
			? translations.shown(reader.pieces[i].segment)
			: undefined}{#if join === 'paragraph'}<span class="break"></span>{:else}{join}{/if}<span
		class="piece"
		><Words {words} line={i} open={lookup.open} onpick={(at) => lookup.pick(at)} /></span
	>{#if translation}<Translation {translation} />{/if}{/each}

<style>
	/* A song or a poem is laid out in its own line breaks. */
	.piece {
		white-space: pre-line;
	}

	.break {
		display: block;
		height: 0.7em;
	}
</style>
