<!--
  One card. The core says which faces are on its front and its back; a clip's
  line stands alone on a front, and on a back brings its reading and recording.
-->
<script lang="ts">
	import HeardClip from '$lib/challenges/blocks/HeardClip.svelte';
	import { tokenizeByTerms } from '$lib/reading/tokenize';
	import { itemReadingTokens, type Romanizer } from '$lib/romanize';
	import type { Clip, Face, QueuedCard } from '$lib/types';
	import RubyText from '$lib/ui/RubyText.svelte';
	import SpeakButton from '$lib/ui/SpeakButton.svelte';

	import { markTerm, shows } from '../review';

	let {
		card,
		revealed,
		clip,
		lang,
		romanizer
	}: {
		card: QueuedCard;
		revealed: boolean;
		clip: Clip | undefined;
		lang: string | undefined;
		romanizer: Romanizer | null;
	} = $props();

	const item = $derived(card.item);
	const has = $derived((face: Face) => shows(card, face, revealed));
	const readings = $derived(itemReadingTokens(item, romanizer));
	const reading = $derived(
		(readings ?? [])
			.map((token) => token.reading ?? '')
			.filter(Boolean)
			.join(' ')
	);

	/** A clip whose player failed keeps its line and loses its recording. */
	let broken = $state.raw<Clip>();

	function lineOf(clip: Clip) {
		const tokens = romanizer?.tokenize(clip.text, [item.term]);
		return markTerm(tokens ?? tokenizeByTerms(clip.text, [item.term]), item.term);
	}
</script>

<section class="card ll-rise" aria-live="polite">
	{#if has('term')}
		<p class="term" {lang}>
			{#if revealed && has('reading') && readings}
				<RubyText tokens={readings} />
			{:else}
				{item.term}
			{/if}
		</p>
	{:else if has('reading') && reading}
		<p class="reading">{reading}</p>
	{/if}
	{#if has('meaning')}<p class="meaning">{item.meaning}</p>{/if}
	{#if has('audio')}<SpeakButton text={item.term} {lang} label="Hear it" />{/if}
	{#if has('notes') && item.notes}<p class="notes">{item.notes}</p>{/if}
	{#if clip && has('context')}
		{#if !revealed || broken === clip}
			<p class="cue" {lang}>
				{#each lineOf(clip) as { text, marked }, index (index)}{#if marked}<mark>{text}</mark
						>{:else}{text}{/if}{/each}
			</p>
		{:else}
			<div class="heard">
				<HeardClip
					{clip}
					showText
					tokens={has('reading') ? romanizer?.tokenize(clip.text, [item.term]) : null}
					{lang}
					onfail={() => (broken = clip)}
				/>
			</div>
		{/if}
	{/if}
</section>

<style>
	.card {
		display: flex;
		flex: 1;
		flex-direction: column;
		align-items: center;
		justify-content: center;
		gap: 0.6rem;
		min-height: 14rem;
		max-width: none;
		text-align: center;
	}

	p {
		max-width: var(--measure);
		margin: 0;
	}

	.term {
		font-size: 2.4rem;
		line-height: 1.3;
	}

	.reading {
		color: var(--accent);
		font-size: 1.2rem;
		font-weight: 600;
	}

	.meaning,
	.cue {
		font-size: 1.15rem;
	}

	.notes {
		color: var(--text-muted);
		font-size: 0.9rem;
	}

	mark {
		padding: 0 0.1em;
		border-radius: 0.2em;
		background: color-mix(in srgb, var(--accent) 22%, transparent);
		color: inherit;
		font-weight: 700;
	}

	/* The stage's width is a share of this column. */
	.heard {
		width: min(100%, 18rem);
		margin-top: 0.4rem;
		padding-top: 0.8rem;
		border-top: 1px solid var(--border);
		text-align: left;
	}

	@media (min-width: 72rem) {
		.card {
			flex: none;
		}
	}
</style>
