<!--
  Why the answer was graded as it was: opening asks the default question, which
  includes whether the answer should have counted, and the box asks a follow-up.
-->
<script lang="ts">
	import { onMount } from 'svelte';
	import { slide } from 'svelte/transition';

	import { escalate } from '$lib/llm';
	import type { Graded, PracticeChallenge } from '$lib/types';
	import { motionMs } from '$lib/ui/motion';
	import Spinner from '$lib/ui/Spinner.svelte';

	let {
		step,
		graded,
		overturned,
		onoverturn
	}: {
		step: PracticeChallenge;
		graded: Graded;
		overturned: boolean;
		onoverturn: (step: PracticeChallenge) => void;
	} = $props();

	let question = $state('');
	let asking = $state(false);
	let answer = $state('');
	let error = $state('');

	const disputable = $derived(step.reviews && graded.verdict === 'wrong' && !overturned);

	async function ask(): Promise<void> {
		if (asking) return;
		asking = true;
		error = '';
		answer = '';
		const about = step;
		try {
			const reply = await escalate({ question });
			answer = reply.answer;
			question = '';
			if (reply.overturned) onoverturn(about);
		} catch (cause) {
			error = cause instanceof Error ? cause.message : 'Could not fetch an explanation.';
		} finally {
			asking = false;
		}
	}

	onMount(() => void ask());

	function onsubmit(event: SubmitEvent): void {
		event.preventDefault();
		void ask();
	}
</script>

<div class="explain" transition:slide={{ duration: motionMs(180) }}>
	{#if asking}
		<div class="asking"><Spinner /></div>
	{:else}
		{#if error}
			<p class="ask-error" role="alert">{error}</p>
		{:else if answer}
			<p class="answer">{answer}</p>
		{/if}
		<form class="ask" {onsubmit}>
			<input
				bind:value={question}
				class="input"
				type="text"
				placeholder={disputable ? 'Think you were right? Say why…' : 'Ask a follow-up…'}
				aria-label="Ask about this answer"
			/>
			<button type="submit" class="btn btn-ghost ask-btn" disabled={!question.trim() && !error}>
				{error ? 'Try again' : 'Ask'}
			</button>
		</form>
	{/if}
</div>

<style>
	.explain {
		margin-top: 0.85rem;
		padding: 0.8rem;
		border: 1px solid var(--border);
		border-radius: var(--radius-sm);
		background: color-mix(in srgb, var(--surface) 80%, transparent);
	}

	.ask {
		display: flex;
		gap: 0.5rem;
	}

	.answer + .ask,
	.ask-error + .ask {
		margin-top: 0.7rem;
	}

	.ask .input {
		padding: 0.55rem 0.75rem;
		font-size: 0.9rem;
	}

	.ask-btn {
		flex: 0 0 auto;
		padding: 0.55rem 0.9rem;
	}

	.asking {
		--spinner-tone: var(--tone-strong);
		padding: 0.8rem 0;
	}

	.answer,
	.ask-error {
		margin: 0;
		font-size: 0.92rem;
		line-height: 1.5;
	}

	.ask-error {
		margin: 0;
		font-size: 0.92rem;
		line-height: 1.5;
	}
</style>
