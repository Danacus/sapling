<!--
	One word in the sentence does not belong. Silent before answering: reading it aloud would
	teach the mistake.
-->
<script lang="ts">
	import { choiceKeyAction } from '$lib/challenges/keyboard';
	import type { ChallengeProps } from '$lib/challenges/props';
	import { readingSlot } from '$lib/challenges/readings';
	import { createAnswerLock } from '$lib/challenges/blocks/answer-lock.svelte.js';
	import CheckButton from '$lib/challenges/blocks/CheckButton.svelte';
	import PromptHeader from '$lib/challenges/blocks/PromptHeader.svelte';
	import TapOption from '$lib/challenges/blocks/TapOption.svelte';
	import TapRow from '$lib/challenges/blocks/TapRow.svelte';

	let { challenge, screen, onanswer, tokenize = null }: ChallengeProps<'spot-error'> = $props();

	const readings = $derived({ sentence: screen.readings, byTerm: new Map<string, boolean>() });
	const showHint = $derived(screen.showHint);

	let selected = $state<number | null>(null);

	const lock = createAnswerLock(
		() => challenge.id,
		() => {
			selected = null;
		}
	);

	/** Each token on its own, so a wrong word gets the reading it really has. */
	function slotFor(index: number) {
		return readingSlot(
			tokenize,
			readings,
			challenge.tokens[index],
			challenge.tokensRomanization?.[index]
		);
	}

	function select(index: number): void {
		if (lock.locked) return;
		selected = selected === index ? null : index;
	}

	function submit(): void {
		if (lock.locked || selected === null) return;
		lock.commit();
		onanswer({ index: selected });
	}

	function onkeydown(event: KeyboardEvent): void {
		const action = choiceKeyAction(event, {
			count: Math.min(9, challenge.tokens.length),
			locked: lock.locked,
			hasSelection: selected !== null
		});
		if (action.kind === 'ignore') return;
		event.preventDefault();
		if (action.kind === 'select') select(action.index);
		else submit();
	}
</script>

<svelte:window {onkeydown} />

<div class="spot">
	<PromptHeader kicker="Tap the word that's wrong" />

	<div class="sentence">
		<TapRow align="end" role="radiogroup" label="Words in the sentence">
			{#each challenge.tokens as token, index (index)}
				{@const slot = slotFor(index)}
				<TapOption
					text={token}
					reading={slot.reading}
					tokens={slot.tokens}
					size="inline"
					selection="radio"
					state={selected === index ? 'selected' : 'idle'}
					disabled={lock.locked}
					onclick={() => select(index)}
				/>
			{/each}
		</TapRow>
	</div>

	{#if showHint && challenge.meaning}
		<p class="hint meaning">It should mean: {challenge.meaning}</p>
	{/if}

	<CheckButton disabled={selected === null || lock.locked} onclick={submit} />
</div>

<style>
	.spot {
		display: flex;
		flex-direction: column;
	}

	.sentence {
		margin-bottom: 1.1rem;
	}

	.meaning {
		margin: 0 0 1.5rem;
		padding-left: 0.7rem;
		border-left: 2px solid color-mix(in srgb, var(--accent) 45%, transparent);
		font-size: 0.98rem;
		font-style: italic;
		overflow-wrap: anywhere;
	}
</style>
