<!--
	The top of a challenge: kicker, prompt, reading, speaker. `hidePrompt` withholds the reading
	too, since it gives the word away as plainly as the script.
-->
<script lang="ts">
	import type { RomanizedToken } from '$lib/romanize';
	import SpeakButton from '$lib/ui/SpeakButton.svelte';

	import StoredReading from './StoredReading.svelte';
	import TargetText from './TargetText.svelte';

	let {
		kicker,
		prompt = '',
		promptTokens = null,
		reading = '',
		hidePrompt = false,
		speakText = '',
		speakLang,
		speakLabel = '',
		size = 'lg'
	}: {
		kicker: string;
		prompt?: string;
		/** Wins over `reading`, which is then dropped. */
		promptTokens?: RomanizedToken[] | null;
		reading?: string;
		hidePrompt?: boolean;
		speakText?: string;
		speakLang?: string;
		speakLabel?: string;
		size?: 'lg' | 'md';
	} = $props();

	const showRuby = $derived(promptTokens !== null && promptTokens.length > 0 && !hidePrompt);
	const showReading = $derived(reading !== '' && !hidePrompt && !showRuby);
	const hasPromptLine = $derived(prompt !== '' || hidePrompt || speakText !== '');
</script>

<p class="asked">{kicker}</p>

{#if hasPromptLine}
	<p class="prompt {size}" class:tight={showReading}>
		{#if hidePrompt}
			<span class="veiled" aria-hidden="true">· · ·</span>
		{:else}
			<TargetText text={prompt} tokens={promptTokens} />
		{/if}
		{#if speakText !== ''}
			<SpeakButton text={speakText} lang={speakLang} label={speakLabel} />
		{/if}
	</p>
{/if}

{#if showReading}
	<StoredReading {reading} variant="loose" />
{/if}

<style>
	.prompt {
		display: flex;
		align-items: center;
		gap: 0.4rem;
		margin: 0 0 1.5rem;
		font-family: var(--font-display);
		font-weight: 700;
		font-variation-settings: 'SOFT' 26;
		line-height: 1.2;
		letter-spacing: -0.012em;
		overflow-wrap: anywhere;
	}

	/*
	 * Lets a long prompt shrink instead of pushing the speaker off. Global because the span
	 * renders inside `TargetText`.
	 */
	.prompt > :global(span) {
		min-width: 0;
	}

	.prompt.lg {
		font-size: 1.5rem;
	}

	.prompt.md {
		font-size: 1.25rem;
	}

	.prompt.tight {
		margin-bottom: 0.2rem;
	}

	.veiled {
		color: var(--border-strong);
		letter-spacing: 0.15em;
	}

	@media (min-width: 48rem) {
		.prompt.lg {
			font-size: 1.9rem;
		}

		.prompt.md {
			font-size: 1.5rem;
		}
	}

	@media (min-width: 72rem) {
		.prompt.lg {
			font-size: 2.15rem;
		}

		.prompt.md {
			font-size: 1.65rem;
		}
	}
</style>
