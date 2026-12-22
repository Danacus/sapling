<script lang="ts">
	import type { ChallengeProps } from '$lib/challenges/props';
	import { readingSlot } from '$lib/challenges/readings';
	import { createAnswerLock } from '$lib/challenges/blocks/answer-lock.svelte.js';
	import CheckButton from '$lib/challenges/blocks/CheckButton.svelte';
	import PromptHeader from '$lib/challenges/blocks/PromptHeader.svelte';

	let {
		challenge,
		screen,
		onanswer,
		targetLanguage = '',
		nativeLanguage = '',
		targetLanguageTag,
		tokenize = null
	}: ChallengeProps<'typed-translation'> = $props();

	const readings = $derived({ sentence: screen.readings, byTerm: new Map<string, boolean>() });

	let typed = $state('');
	let input = $state<HTMLTextAreaElement | null>(null);

	const lock = createAnswerLock(
		() => challenge.id,
		() => {
			typed = '';
		}
	);

	// Kept separate from the reset above: this one depends on the `bind:this`
	// landing, and re-running the reset when it does would clear the field.
	$effect(() => {
		void challenge.id;
		input?.focus();
	});

	const into = $derived(challenge.direction === 'toTarget' ? targetLanguage : nativeLanguage);
	const asked = $derived(into ? `Write this in ${into}` : 'Write the translation');
	const promptIsTarget = $derived(challenge.direction === 'toNative');
	const promptSlot = $derived(
		readingSlot(tokenize, readings, challenge.prompt, challenge.promptRomanization)
	);
	const promptTokens = $derived(promptIsTarget ? promptSlot.tokens : null);
	const ready = $derived(typed.trim().length > 0 && !lock.locked);

	function submit(): void {
		if (!ready) return;
		const answerGiven = typed.trim();
		lock.commit();
		onanswer({ text: answerGiven });
	}

	function onkeydown(event: KeyboardEvent): void {
		if (event.key === 'Enter' && !event.shiftKey) {
			event.preventDefault();
			submit();
		}
	}
</script>

<div class="typed">
	<PromptHeader
		kicker={asked}
		prompt={challenge.prompt}
		{promptTokens}
		reading={promptSlot.reading}
		speakText={promptIsTarget ? challenge.prompt : ''}
		speakLang={targetLanguageTag}
	/>

	<textarea
		bind:this={input}
		bind:value={typed}
		class="input answer"
		rows="2"
		autocomplete="off"
		autocapitalize="sentences"
		spellcheck="false"
		disabled={lock.locked}
		placeholder="Type your answer"
		aria-label="Your translation"
		{onkeydown}></textarea>

	<CheckButton disabled={!ready} onclick={submit} />
</div>

<style>
	.typed {
		display: flex;
		flex-direction: column;
	}

	.answer {
		margin-bottom: 1.5rem;
		font-size: 1.15rem;
		font-weight: 500;
		line-height: 1.5;
		caret-color: var(--accent);
		resize: none;
	}

	.answer::placeholder {
		font-weight: 400;
		font-style: italic;
	}
</style>
