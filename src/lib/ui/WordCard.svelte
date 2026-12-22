<!--
	One word's card, for the reader and the page viewer. It only emits; the surface around it
	focuses the control wearing `data-autofocus`.
-->
<script module lang="ts">
	import type { Maturity } from '$lib/challenges/serve';

	export const BEDS: Record<Maturity, string> = {
		new: 'sprouting',
		young: 'growing',
		solid: 'rooted'
	};
</script>

<script lang="ts">
	import type { Snippet } from 'svelte';

	import IconButton from './IconButton.svelte';
	import SpeakButton from './SpeakButton.svelte';

	interface Props {
		term: string;
		reading?: string;
		lang?: string;
		status: 'tracked' | 'known' | 'plain';
		statusLine: string;
		meaning?: string;
		explanation?: string;
		answered: boolean;
		offersReading: boolean;
		meaningDraft: string;
		readingDraft: string;
		nativeLanguage?: string;
		lookingUp: boolean;
		writing: boolean;
		error?: string;
		note?: string;
		compact?: boolean;
		context?: Snippet;
		onlookup: () => void;
		onadd: () => void;
		onunmark?: () => void;
		onclose: () => void;
	}

	let {
		term,
		reading,
		lang,
		status,
		statusLine,
		meaning,
		explanation,
		answered,
		offersReading,
		meaningDraft = $bindable(),
		readingDraft = $bindable(),
		nativeLanguage,
		lookingUp,
		writing,
		error,
		note,
		compact = false,
		context,
		onlookup,
		onadd,
		onunmark,
		onclose
	}: Props = $props();

	const draft = $derived(meaningDraft.trim());
</script>

{#if context}{@render context()}{/if}

<div class="word-head">
	<div class="word-id">
		<p class="word-term" {lang}>{term}</p>
		{#if reading}<span class="rom">{reading}</span>{/if}
	</div>
	<SpeakButton text={term} {lang} />
	<IconButton
		icon="close"
		label="Close"
		data-autofocus={status === 'tracked' ? '' : undefined}
		onclick={onclose}
	/>
</div>

<p class="word-status">{statusLine}</p>

{#if meaning && status === 'tracked'}
	<p class="word-meaning">{meaning}</p>
{/if}

{#if explanation}
	{#if compact}
		<details class="more">
			<summary>More</summary>
			<p class="word-explanation">{explanation}</p>
		</details>
	{:else}
		<p class="word-explanation">{explanation}</p>
	{/if}
{/if}

{#if status !== 'tracked'}
	<hr class="stitch" />
	<!-- Costs a model call, so only on a press. -->
	{#if !answered}
		<button
			type="button"
			class="btn btn-block ask"
			class:btn-primary={draft === ''}
			class:btn-ghost={draft !== ''}
			data-autofocus={draft === '' ? '' : undefined}
			disabled={lookingUp}
			aria-busy={lookingUp}
			onclick={onlookup}
		>
			{lookingUp ? 'Looking it up…' : 'What does this mean?'}
		</button>
	{/if}
	<!-- Editable whatever the lookup did: its answer is a suggestion. -->
	<div class="word-fields">
		<label class="field">
			<span class="label">Meaning</span>
			<input
				class="input"
				type="text"
				placeholder="In {nativeLanguage ?? 'your language'}"
				disabled={writing}
				bind:value={meaningDraft}
				onkeydown={(event) => {
					if (event.key === 'Enter') onadd();
				}}
			/>
		</label>
		{#if offersReading}
			<label class="field">
				<span class="label">Reading</span>
				<input
					class="input"
					type="text"
					placeholder="In Latin letters"
					disabled={writing}
					bind:value={readingDraft}
					onkeydown={(event) => {
						if (event.key === 'Enter') onadd();
					}}
				/>
			</label>
		{/if}
	</div>
	<div class="word-actions">
		<button
			type="button"
			class="btn"
			class:btn-primary={draft !== ''}
			class:btn-ghost={draft === ''}
			data-autofocus={draft !== '' || answered ? '' : undefined}
			disabled={writing || draft === ''}
			onclick={onadd}
		>
			Add to my words
		</button>
		{#if status === 'known' && onunmark}
			<button type="button" class="btn btn-ghost" disabled={writing} onclick={onunmark}>
				Unmark
			</button>
		{/if}
	</div>
{/if}

{#if error}
	<p class="error" role="alert">{error}</p>
{/if}
{#if note}
	<p class="success" aria-live="polite">{note}</p>
{/if}

<style>
	.word-head {
		display: flex;
		align-items: flex-start;
		gap: 0.5rem;
	}

	.word-id {
		flex: 1 1 auto;
		min-width: 0;
	}

	.word-term {
		margin: 0;
		font-family: var(--font-display);
		font-size: 1.4rem;
		font-weight: 700;
		line-height: 1.2;
		letter-spacing: -0.01em;
		overflow-wrap: anywhere;
	}

	.word-status {
		margin: 0.5rem 0 0;
		font-size: 0.78rem;
		font-weight: 700;
		letter-spacing: 0.06em;
		text-transform: uppercase;
		color: var(--text-muted);
	}

	.word-meaning {
		margin: 0.3rem 0 0;
		font-size: 1.02rem;
		line-height: 1.45;
	}

	.word-explanation {
		margin: 0.5rem 0 0;
		font-size: 0.95rem;
		line-height: 1.5;
		color: var(--text-muted);
	}

	.more {
		margin-top: 0.4rem;
	}

	.more summary {
		width: fit-content;
		color: var(--text-muted);
		font-size: 0.8rem;
		font-weight: 700;
		cursor: pointer;
	}

	.more .word-explanation {
		margin-top: 0.3rem;
		font-size: 0.9rem;
	}

	.ask {
		margin-bottom: 0.85rem;
		padding: 0.7rem 1rem;
	}

	.word-fields {
		display: grid;
		gap: 0.6rem;
		margin-bottom: 0.85rem;
	}

	.word-fields .field {
		margin: 0;
	}

	.word-actions {
		display: flex;
		flex-wrap: wrap;
		gap: 0.5rem;
	}

	.word-actions .btn {
		flex: 1 1 9rem;
		padding: 0.65rem 1rem;
		font-size: 0.88rem;
	}
</style>
