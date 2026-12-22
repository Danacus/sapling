<script lang="ts">
	import type { ConversationTeacherTurn } from '$lib/types';
	import ActionNotes from '$lib/ui/chat/ActionNotes.svelte';
	import Bubble from '$lib/ui/chat/Bubble.svelte';
	import SpeakButton from '$lib/ui/SpeakButton.svelte';

	let { turn, tag }: { turn: ConversationTeacherTurn; tag?: string } = $props();

	let translated = $state(false);
</script>

<Bubble>
	<div class="said">
		<span>{turn.reply.text}</span>
		<SpeakButton text={turn.reply.text} lang={tag} size="sm" />
	</div>
	{#if turn.reply.reading}<p class="reading">{turn.reply.reading}</p>{/if}
	{#if turn.translation}
		{#if translated}
			<p>{turn.translation}</p>
		{:else}
			<button type="button" onclick={() => (translated = true)}>Show translation</button>
		{/if}
	{/if}
	<ActionNotes actions={turn.actions} />
</Bubble>

<style>
	.said {
		display: flex;
		align-items: flex-start;
		gap: 0.4rem;
	}

	.said span {
		flex: 1 1 auto;
		min-width: 0;
		white-space: pre-wrap;
	}

	p {
		margin: 0.4rem 0 0;
		color: var(--text-muted);
		font-size: 0.85rem;
	}

	.reading {
		margin-top: 0.2rem;
		font-style: italic;
	}

	button {
		margin-top: 0.4rem;
		padding: 0;
		border: 0;
		background: none;
		color: var(--text-muted);
		font: inherit;
		font-size: 0.8rem;
		text-decoration: underline dotted;
		text-underline-offset: 3px;
		cursor: pointer;
	}

	button:hover {
		color: var(--text);
	}

	button:focus-visible {
		outline: none;
		box-shadow: var(--ring);
	}
</style>
