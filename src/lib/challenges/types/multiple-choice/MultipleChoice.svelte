<!--
	Four options, one right. In listening mode the prompt is played and its text hidden until
	asked for, or until audio plainly failed.
-->
<script lang="ts">
	import { choiceKeyAction } from '$lib/challenges/keyboard';
	import type { ChallengeProps } from '$lib/challenges/props';
	import { readingSlot } from '$lib/challenges/readings';
	import { speak } from '$lib/tts';
	import { createAnswerLock } from '$lib/challenges/blocks/answer-lock.svelte.js';
	import CheckButton from '$lib/challenges/blocks/CheckButton.svelte';
	import PromptHeader from '$lib/challenges/blocks/PromptHeader.svelte';
	import TapOption from '$lib/challenges/blocks/TapOption.svelte';
	import TapRow from '$lib/challenges/blocks/TapRow.svelte';

	let {
		challenge,
		screen,
		onanswer,
		targetLanguageTag,
		tokenize = null
	}: ChallengeProps<'multiple-choice'> = $props();

	const readings = $derived({ sentence: screen.readings, byTerm: new Map<string, boolean>() });

	/**
	 * `speak()` resolves quietly on failure, so anything faster than this means nothing was
	 * heard.
	 */
	const MIN_AUDIBLE_MS = 250;

	let selected = $state<number | null>(null);
	let revealed = $state(false);

	// Declared before the audio effect below, so a challenge swap clears
	// `revealed` before the new prompt gets its chance to set it again.
	const lock = createAnswerLock(
		() => challenge.id,
		() => {
			selected = null;
			revealed = false;
		}
	);

	const listening = $derived(screen.listening);

	const hidingPrompt = $derived(listening && !revealed && !lock.locked);

	$effect(() => {
		const prompt = challenge.prompt;
		if (!listening) return;

		let cancelled = false;
		const startedAt = Date.now();
		void speak(prompt, targetLanguageTag).then(() => {
			if (cancelled) return;
			if (Date.now() - startedAt < MIN_AUDIBLE_MS) revealed = true;
		});

		return () => {
			cancelled = true;
		};
	});

	const askedIn = $derived(
		challenge.instruction ??
			(hidingPrompt
				? 'Listen — what does this mean?'
				: challenge.promptIsTarget
					? 'Pick the word that fits'
					: challenge.direction === 'toTarget'
						? 'Pick the translation'
						: 'What does this mean?')
	);

	/**
	 * `context-mc` says so itself: its direction is `toTarget`, but its prompt is target text.
	 */
	const promptIsTarget = $derived(challenge.promptIsTarget ?? challenge.direction === 'toNative');

	const promptSlot = $derived(
		readingSlot(tokenize, readings, challenge.prompt, challenge.promptRomanization)
	);
	const promptTokens = $derived(promptIsTarget ? promptSlot.tokens : null);

	function optionSlot(index: number) {
		const slot = readingSlot(
			tokenize,
			readings,
			challenge.options[index],
			challenge.optionsRomanization?.[index]
		);
		return promptIsTarget ? { tokens: null, reading: slot.reading } : slot;
	}

	function select(index: number): void {
		if (lock.locked) return;
		selected = index;
	}

	function submit(): void {
		if (lock.locked || selected === null) return;
		lock.commit();
		onanswer({ index: selected });
	}

	function onkeydown(event: KeyboardEvent): void {
		const action = choiceKeyAction(event, {
			count: challenge.options.length,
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

<div class="mc">
	<PromptHeader
		kicker={askedIn}
		prompt={challenge.prompt}
		{promptTokens}
		reading={promptSlot.reading}
		hidePrompt={hidingPrompt}
		speakText={promptIsTarget ? challenge.prompt : ''}
		speakLang={targetLanguageTag}
		speakLabel={hidingPrompt ? 'Play again' : ''}
	/>

	{#if listening}
		<button
			type="button"
			class="btn btn-ghost reveal"
			disabled={!hidingPrompt}
			onclick={() => (revealed = true)}
		>
			{hidingPrompt ? 'Show text' : 'Text shown'}
		</button>
	{/if}

	<div class="options">
		<TapRow role="radiogroup" label="Answer options">
			{#each challenge.options as option, index (index)}
				{@const slot = optionSlot(index)}
				<TapOption
					text={option}
					reading={slot.reading}
					tokens={slot.tokens}
					badge={index + 1}
					size="card"
					align="start"
					selection="radio"
					state={selected === index ? 'selected' : 'idle'}
					disabled={lock.locked}
					onclick={() => select(index)}
				/>
			{/each}
		</TapRow>
	</div>

	<CheckButton disabled={selected === null || lock.locked} onclick={submit} />
</div>

<style>
	.mc {
		display: flex;
		flex-direction: column;
	}

	.reveal {
		align-self: flex-start;
		margin: 0 0 1.1rem;
		padding: 0.4rem 0.8rem;
		border-color: var(--border);
		border-radius: var(--radius-sm);
		background: var(--surface);
		font-size: 0.8rem;
		font-weight: 500;
	}

	.reveal:hover:not(:disabled) {
		border-color: var(--border-strong);
		background: var(--surface-alt);
	}

	.reveal:disabled {
		border-style: dashed;
		background: transparent;
		opacity: 0.5;
	}

	.options {
		margin-bottom: 1.5rem;
	}
</style>
