<!--
	Build the sentence out of shuffled tiles. The tray shows a slot per missing word, so the
	length is visible from the start.
-->
<script lang="ts">
	import type { ChallengeProps } from '$lib/challenges/props';
	import { readingSlot } from '$lib/challenges/readings';
	import { joinTokens } from '$lib/text';
	import { createAnswerLock } from '$lib/challenges/blocks/answer-lock.svelte.js';
	import CheckButton from '$lib/challenges/blocks/CheckButton.svelte';
	import PromptHeader from '$lib/challenges/blocks/PromptHeader.svelte';
	import TapOption from '$lib/challenges/blocks/TapOption.svelte';
	import WordBank from '$lib/challenges/blocks/WordBank.svelte';

	let { challenge, screen, onanswer, tokenize = null }: ChallengeProps<'word-order'> = $props();

	const readings = $derived({ sentence: screen.readings, byTerm: new Map<string, boolean>() });
	const showHint = $derived(screen.showHint);

	/** Positions, not texts, so two tiles reading the same word stay distinct. */
	let placed = $state<number[]>([]);

	const lock = createAnswerLock(
		() => challenge.id,
		() => {
			placed = [];
		}
	);

	const visibleIndices = $derived(screen.tiles);

	const bank = $derived(
		challenge.tiles
			.map((text, index) => ({ index, text }))
			.filter((tile) => visibleIndices.includes(tile.index) && !placed.includes(tile.index))
	);

	const chosen = $derived(placed.map((index) => challenge.tiles[index]));
	const sentence = $derived(joinTokens(chosen));

	const full = $derived(placed.length === challenge.answerTokens.length);
	const ready = $derived(full && !lock.locked);

	const openSlots = $derived(
		Array.from({ length: Math.max(0, challenge.answerTokens.length - placed.length) })
	);

	const askedIn = $derived(challenge.instruction ?? 'Put the words in order');

	function slotFor(index: number) {
		return readingSlot(
			tokenize,
			readings,
			challenge.tiles[index],
			challenge.tilesRomanization?.[index]
		);
	}

	function place(index: number): void {
		if (lock.locked || placed.includes(index)) return;
		placed = [...placed, index];
	}

	function remove(position: number): void {
		if (lock.locked) return;
		placed = placed.filter((_, at) => at !== position);
	}

	/**
	 * Compared by text. Punctuation-only tiles, which older rows carry, are ignored on both
	 * sides.
	 */
	function submit(): void {
		if (!ready) return;
		lock.commit();
		onanswer({ positions: placed });
	}

	function onFormSubmit(event: SubmitEvent): void {
		event.preventDefault();
		submit();
	}
</script>

<form class="word-order" onsubmit={onFormSubmit}>
	<PromptHeader kicker={askedIn} prompt={showHint ? challenge.prompt : undefined} size="md" />

	<div
		class="tray"
		class:filled={placed.length > 0}
		aria-label={`Your sentence, ${placed.length} of ${challenge.answerTokens.length} words placed`}
	>
		{#each placed as index, position (position)}
			{@const slot = slotFor(index)}
			<TapOption
				text={challenge.tiles[index]}
				reading={slot.reading}
				tokens={slot.tokens}
				state="selected"
				disabled={lock.locked}
				label={`Remove ${challenge.tiles[index]}`}
				onclick={() => remove(position)}
			/>
		{/each}
		{#each openSlots as _, position (position)}
			<span class="slot" aria-hidden="true"></span>
		{/each}
	</div>

	<WordBank label="Available words">
		{#each bank as tile (tile.index)}
			{@const slot = slotFor(tile.index)}
			<TapOption
				text={tile.text}
				reading={slot.reading}
				tokens={slot.tokens}
				disabled={lock.locked || full}
				onclick={() => place(tile.index)}
			/>
		{/each}
	</WordBank>

	<CheckButton type="submit" disabled={!ready} />
</form>

<style>
	.word-order {
		display: flex;
		flex-direction: column;
	}

	.tray {
		display: flex;
		flex-wrap: wrap;
		align-content: flex-start;
		gap: 0.55rem;
		min-height: 5.5rem;
		margin-bottom: 1.4rem;
		padding: 0.7rem;
		border: 1px dashed var(--border-strong);
		border-bottom: 3px solid var(--border-strong);
		border-radius: var(--radius) var(--radius) 0 0;
		background: color-mix(in srgb, var(--surface-alt) 60%, transparent);
		transition: border-color 0.2s ease;
	}

	.tray.filled {
		border-bottom-color: var(--accent);
	}

	.slot {
		flex: 0 0 auto;
		width: 2.4rem;
		height: 2.4rem;
		border: 1px dashed var(--border-strong);
		border-radius: var(--radius-sm);
	}

	@media (prefers-reduced-motion: reduce) {
		.tray {
			transition: none;
		}
	}
</style>
