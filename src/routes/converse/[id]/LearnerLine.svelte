<!--
  What the learner typed, corrected in place. The target script is under it
  whether or not it needed correcting, so it takes no mistake to see it.
-->
<script lang="ts">
	import { spanGap } from '$lib/text';
	import type { ConversationLearnerTurn } from '$lib/types';
	import Bubble from '$lib/ui/chat/Bubble.svelte';
	import SpeakButton from '$lib/ui/SpeakButton.svelte';

	import { alignedForm, correctionSpans } from './diff';

	let { turn, tag }: { turn: ConversationLearnerTurn; tag?: string } = $props();

	const spans = $derived(turn.correction ? correctionSpans(turn.text, turn.correction) : []);
	const script = $derived.by(() => {
		if (!turn.correction) return turn.heard?.text;
		const { corrected } = turn.correction;
		return alignedForm(turn.text, corrected) === corrected.text ? undefined : corrected.text;
	});
</script>

<Bubble mine>
	{#if turn.correction}
		<!-- Flush: a gap between two spans is the script's, not the template's. -->
		<span
			>{#each spans as span, i (i)}{i > 0 ? spanGap(spans[i - 1].text, span.text) : ''}<span
					class={span.kind}>{span.text}</span
				>{/each}</span
		>
	{:else}
		<span class="typed">{turn.text}</span>
	{/if}
	{#if script}
		<p class="script">
			<span>{script}</span>
			<SpeakButton text={script} lang={tag} size="sm" />
		</p>
	{/if}
	{#if turn.correction?.note}<p class="note">{turn.correction.note}</p>{/if}
</Bubble>

<style>
	.typed {
		white-space: pre-wrap;
	}

	.removed {
		color: var(--danger);
		text-decoration: line-through 1px;
	}

	.added {
		color: var(--primary-strong);
		font-weight: 700;
	}

	.script {
		display: flex;
		align-items: center;
		gap: 0.35rem;
		margin: 0.35rem 0 0;
		color: var(--primary-strong);
		font-weight: 600;
	}

	.note {
		margin: 0.45rem 0 0;
		padding-top: 0.4rem;
		border-top: 1px dashed color-mix(in srgb, var(--accent) 40%, var(--border-strong));
		color: var(--text-muted);
		font-size: 0.8rem;
	}
</style>
