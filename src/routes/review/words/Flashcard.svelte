<!--
  One card. The core says which faces are on its front and its back; a clip's
  line stands without its recording on a front, and brings it on a back.
-->
<script lang="ts">
	import HeardClip from '$lib/challenges/blocks/HeardClip.svelte';
	import { tokenizeByTerms } from '$lib/reading/tokenize';
	import { itemReadingTokens, type Romanizer } from '$lib/romanize';
	import type { Clip, Face, QueuedCard } from '$lib/types';
	import { motionMs } from '$lib/ui/motion';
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

	let face = $state<HTMLElement>();
	let dealt: QueuedCard | undefined;

	/** A new card is dealt onto the table; its answer is its other side. */
	$effect(() => {
		const turned = revealed;
		const isNew = dealt !== card;
		dealt = card;
		if (!face || (!isNew && !turned)) return;
		face.animate(
			isNew
				? [{ opacity: 0, transform: 'translate(2.5rem, 1.5rem) rotate(4deg)' }, {}]
				: [{ transform: 'rotateY(-88deg)' }, { transform: 'rotateY(7deg)', offset: 0.7 }, {}],
			{ duration: motionMs(isNew ? 320 : 420), easing: 'cubic-bezier(0.2, 0.8, 0.2, 1)' }
		);
	});

	function lineOf(clip: Clip) {
		const tokens = has('reading') ? romanizer?.tokenize(clip.text, [item.term]) : undefined;
		return markTerm(tokens ?? tokenizeByTerms(clip.text, [item.term]), item.term);
	}
</script>

<div class="table">
	<section class="card" class:revealed aria-live="polite" bind:this={face}>
		{#if has('term')}
			<p class="term" {lang}>
				{#if has('reading') && readings}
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
					{#each lineOf(clip) as { token, marked }, index (index)}{#if marked}<mark
								><RubyText tokens={[token]} /></mark
							>{:else}<RubyText tokens={[token]} />{/if}{/each}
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
</div>

<style>
	.table {
		display: flex;
		flex: 1;
		perspective: 70rem;
	}

	.card {
		border-bottom-width: 6px;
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
		font-family: var(--font-display);
		font-size: clamp(2.8rem, 13vw, 4.4rem);
		font-weight: 600;
		line-height: 1.25;
		overflow-wrap: anywhere;
	}

	.reading {
		color: var(--primary-strong);
		font-size: 1.4rem;
		font-weight: 600;
	}

	.meaning,
	.cue {
		font-size: 1.35rem;
	}

	.notes {
		color: var(--text-muted);
		font-size: 0.9rem;
	}

	mark {
		padding: 0 0.1em;
		border-radius: 0.2em;
		background: var(--warn-soft);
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
		.table {
			flex: none;
		}

		.card {
			min-height: 20rem;
		}
	}
</style>
