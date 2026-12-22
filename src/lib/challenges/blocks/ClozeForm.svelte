<!--
	A sentence with one blank, filled from a bank of chips or typed into the sentence itself.
-->
<script lang="ts">
	import type { AnswerOf, Graded, ScreenOf } from '$lib/types';
	import { readingSlot, rubyFor, storedReading } from '$lib/challenges/readings';
	import type { RomanizedToken } from '$lib/romanize';
	import SpeakButton from '$lib/ui/SpeakButton.svelte';
	import { createAnswerLock } from './answer-lock.svelte.js';
	import CheckButton from './CheckButton.svelte';
	import PromptHeader from './PromptHeader.svelte';
	import RubyText from '$lib/ui/RubyText.svelte';
	import StoredReading from './StoredReading.svelte';
	import TapOption from './TapOption.svelte';
	import WordBank from './WordBank.svelte';

	let {
		challenge,
		screen,
		graded,
		onanswer,
		targetLanguageTag,
		tokenize = null
	}: {
		challenge: {
			id: string;
			sentence: string;
			sentenceRomanization?: string;
			wordBank?: string[];
			wordBankRomanization?: string[];
			hint?: string;
		};
		screen: ScreenOf<'cloze'>;
		graded?: Graded;
		onanswer: (answer: AnswerOf<'cloze'>) => void;
		targetLanguageTag?: string;
		tokenize?: ((text: string) => RomanizedToken[]) | null;
	} = $props();

	const showHint = $derived(screen.showHint);
	const readings = $derived({ sentence: screen.readings, byTerm: new Map<string, boolean>() });

	const GAP = '___';

	const parts = $derived.by(() => {
		const index = challenge.sentence.indexOf(GAP);
		if (index < 0) return { before: challenge.sentence, after: '' };
		return {
			before: challenge.sentence.slice(0, index),
			after: challenge.sentence.slice(index + GAP.length)
		};
	});

	const ruby = $derived(rubyFor(tokenize, readings));

	/**
	 * Romanized from the whole sentence and split after, since readings depend on context. The
	 * gap's token may carry neighbouring spaces, hence the slicing.
	 */
	const rubyParts = $derived.by(() => {
		const tokens = ruby(challenge.sentence);
		if (!tokens) return null;

		const before: RomanizedToken[] = [];
		const after: RomanizedToken[] = [];
		let split = false;
		for (const token of tokens) {
			if (split) {
				after.push(token);
				continue;
			}
			const at = token.text.indexOf(GAP);
			if (at < 0) {
				before.push(token);
				continue;
			}
			if (at > 0) before.push({ text: token.text.slice(0, at), reading: null });
			const tail = token.text.slice(at + GAP.length);
			if (tail) after.push({ text: tail, reading: null });
			split = true;
		}
		return { before, after };
	});

	const visibleIndices = $derived(screen.bank);
	const bank = $derived(visibleIndices.map((index) => challenge.wordBank![index]));
	const usesBank = $derived(bank.length > 0);

	let typed = $state('');
	let pickedIndex = $state<number | null>(null);
	let input = $state<HTMLInputElement | null>(null);

	const lock = createAnswerLock(
		() => challenge.id,
		() => {
			typed = '';
			pickedIndex = null;
		}
	);

	// Kept separate from the reset above: this one depends on the `bind:this`
	// landing, and re-running the reset when it does would clear the field.
	$effect(() => {
		void challenge.id;
		if (!usesBank) input?.focus();
	});

	const answer = $derived(
		usesBank ? (pickedIndex === null ? '' : bank[pickedIndex]) : typed.trim()
	);
	const ready = $derived(answer.length > 0 && !lock.locked);

	const completedSentence = $derived(
		graded
			? challenge.sentence.split(GAP).join(graded.feedback.correctAnswerText)
			: challenge.sentence
	);

	/** The gap becomes an ellipsis, which every engine reads as a pause. */
	const spokenSentence = $derived(
		lock.locked ? completedSentence : challenge.sentence.split(GAP).join('…')
	);

	const gapTokens = $derived(pickedIndex === null ? null : ruby(bank[pickedIndex]));

	const sentenceReading = $derived(storedReading(readings, challenge.sentenceRomanization));

	function pick(index: number): void {
		if (lock.locked) return;
		pickedIndex = pickedIndex === index ? null : index;
	}

	function submit(): void {
		if (!ready) return;
		lock.commit();
		onanswer({ text: answer, picked: usesBank });
	}

	function onFormSubmit(event: SubmitEvent): void {
		event.preventDefault();
		submit();
	}
</script>

<form class="cloze" onsubmit={onFormSubmit}>
	<PromptHeader kicker="Fill in the blank" />

	<p class="sentence">
		{#if rubyParts}<RubyText tokens={rubyParts.before} />{:else}<span>{parts.before}</span>{/if}
		{#if usesBank}
			<button
				type="button"
				class="gap"
				class:filled={pickedIndex !== null}
				disabled={lock.locked}
				aria-label={pickedIndex === null ? 'Empty blank' : `Blank filled with ${answer}`}
				onclick={() => (pickedIndex = null)}
			>
				{#if pickedIndex === null}{GAP}{:else if gapTokens}<RubyText
						tokens={gapTokens}
					/>{:else}{answer}{/if}
			</button>
		{:else}
			<input
				bind:this={input}
				bind:value={typed}
				class="gap gap-input"
				type="text"
				size={Math.max(6, answer.length + 1)}
				autocomplete="off"
				autocapitalize="off"
				autocorrect="off"
				spellcheck="false"
				disabled={lock.locked}
				aria-label="Your answer for the blank"
				placeholder="…"
			/>
		{/if}
		{#if rubyParts}<RubyText tokens={rubyParts.after} />{:else}<span>{parts.after}</span>{/if}
		<SpeakButton text={spokenSentence} lang={targetLanguageTag} />
	</p>
	{#if !rubyParts && sentenceReading !== ''}
		<StoredReading reading={sentenceReading} variant="tight" />
	{/if}

	{#if showHint && challenge.hint}
		<p class="hint translation">{challenge.hint}</p>
	{/if}

	{#if usesBank}
		<WordBank>
			{#each bank as word, index (index)}
				{@const slot = readingSlot(
					tokenize,
					readings,
					word,
					challenge.wordBankRomanization?.[visibleIndices[index]]
				)}
				<TapOption
					text={word}
					reading={slot.reading}
					tokens={slot.tokens}
					state={pickedIndex === index ? 'spent' : 'idle'}
					disabled={lock.locked}
					onclick={() => pick(index)}
				/>
			{/each}
		</WordBank>
	{/if}

	<CheckButton type="submit" disabled={!ready} />
</form>

<style>
	.cloze {
		display: flex;
		flex-direction: column;
	}

	.sentence {
		display: flex;
		flex-wrap: wrap;
		align-items: baseline;
		gap: 0.15rem 0;
		margin: 0 0 0.6rem;
		font-family: var(--font-display);
		font-size: 1.22rem;
		font-weight: 700;
		font-variation-settings: 'SOFT' 26;
		line-height: 1.5;
		letter-spacing: -0.01em;
		overflow-wrap: anywhere;
		white-space: pre-wrap;
	}

	.sentence :global(.speak) {
		align-self: center;
	}

	.gap {
		display: inline-block;
		min-width: 5.5rem;
		margin: 0 0.15rem;
		padding: 0.1rem 0.55rem;
		border: 0;
		border-bottom: 3px dashed var(--border-strong);
		border-radius: var(--radius-sm) var(--radius-sm) 0 0;
		background: var(--surface-alt);
		color: var(--text-muted);
		font: inherit;
		text-align: center;
		cursor: pointer;
	}

	.gap.filled {
		border-bottom-style: solid;
		border-bottom-color: var(--accent);
		background: var(--accent-soft);
		color: var(--text);
	}

	.gap:focus-visible {
		outline: none;
		box-shadow: var(--ring);
	}

	.gap-input {
		cursor: text;
		color: var(--text);
		caret-color: var(--accent);
		max-width: 100%;
	}

	.gap-input:focus {
		outline: none;
		border-bottom-color: var(--accent);
		background: var(--accent-soft);
	}

	.gap:disabled {
		cursor: default;
		opacity: 0.75;
	}

	.translation {
		margin: 0 0 1.4rem;
		padding-left: 0.7rem;
		border-left: 2px solid color-mix(in srgb, var(--accent) 45%, transparent);
		font-size: 0.98rem;
		font-style: italic;
	}

	@media (min-width: 48rem) {
		.sentence {
			font-size: 1.5rem;
		}
	}

	@media (min-width: 72rem) {
		.sentence {
			font-size: 1.65rem;
		}
	}
</style>
