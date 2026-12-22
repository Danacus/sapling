<!-- The assistant: a chat that can read and change the word list. Nothing keeps it. -->
<script lang="ts">
	import { sendChatMessage, type ChatTurn } from '$lib/llm';
	import ActionNotes from '$lib/ui/chat/ActionNotes.svelte';
	import Bubble from '$lib/ui/chat/Bubble.svelte';
	import Composer from '$lib/ui/chat/Composer.svelte';
	import { Sending } from '$lib/ui/chat/sending.svelte';
	import Transcript from '$lib/ui/chat/Transcript.svelte';
	import Icon from '$lib/ui/Icon.svelte';
	import MockNote from '$lib/ui/MockNote.svelte';
	import PageHeader from '$lib/ui/PageHeader.svelte';

	const EXAMPLE_PROMPTS = [
		'Add the word "hola" meaning "hello" to my list',
		'Which words do I know?',
		'Clean up duplicates in my vocabulary'
	];

	let turns = $state.raw<ChatTurn[]>([]);
	let draft = $state('');
	let composer: Composer;

	const sending = new Sending(async (text) => {
		const reply = await sendChatMessage({ history: turns, text });
		turns = [...turns, { role: 'user', text }, reply];
	});
</script>

<svelte:head>
	<title>Sapling · Assistant</title>
</svelte:head>

<main class="shell shell-broad">
	<PageHeader title="Assistant" back={{ href: '/explore', label: 'Back to explore' }} />
	<MockNote>
		Offline demo — add an API key in <a href="/settings">Settings</a> for real conversations.
	</MockNote>

	<Transcript label="Assistant conversation history" count={turns.length} {sending}>
		{#if turns.length === 0 && !sending.text}
			<div class="empty">
				<span class="mark"><Icon name="chat" size="1.5rem" /></span>
				<p>Ask me to add words, look them up, or tidy your list.</p>
				<div class="examples">
					{#each EXAMPLE_PROMPTS as prompt (prompt)}
						<button
							type="button"
							class="tap"
							onclick={() => {
								draft = prompt;
								composer.focus();
							}}
						>
							<span>{prompt}</span>
							<Icon name="arrow" size="0.95rem" />
						</button>
					{/each}
				</div>
			</div>
		{/if}
		{#each turns as turn, i (i)}
			<Bubble mine={turn.role === 'user'}>
				<span class="text">{turn.text}</span>
				{#if turn.role === 'assistant'}<ActionNotes actions={turn.actions} />{/if}
			</Bubble>
		{/each}
	</Transcript>

	<Composer
		bind:this={composer}
		bind:value={draft}
		label="Message the assistant"
		placeholder="Message the assistant…"
		busy={sending.busy}
		onsend={(text) => void sending.send(text)}
	/>
</main>

<style>
	/* The page fills the space over the navigation; only the transcript scrolls. */
	.shell {
		display: flex;
		flex-direction: column;
		gap: 0.85rem;
		height: calc(100dvh - 4.6rem - env(safe-area-inset-bottom));
		padding-block: 1.25rem 0;
	}

	.text {
		white-space: pre-wrap;
	}

	.empty {
		flex: 1 0 auto;
		display: flex;
		flex-direction: column;
		align-items: center;
		justify-content: center;
		gap: 1rem;
		padding: 1.5rem 0.5rem;
		text-align: center;
	}

	.empty p {
		max-width: 26rem;
		margin: 0;
		color: var(--text-muted);
		text-wrap: balance;
	}

	.mark {
		display: grid;
		place-items: center;
		width: 3rem;
		height: 3rem;
		border: 1px dashed var(--border-strong);
		border-radius: var(--radius);
		background: color-mix(in srgb, var(--primary-soft) 65%, transparent);
		color: var(--primary-strong);
	}

	.examples {
		display: flex;
		flex-direction: column;
		gap: 0.5rem;
		width: 100%;
		max-width: 24rem;
	}

	.examples button {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 0.6rem;
		padding: 0.6rem 0.8rem;
		font-size: 0.88rem;
		text-align: left;
	}

	@media (min-width: 48rem) {
		.shell {
			height: calc(100dvh - 3.55rem);
		}
	}
</style>
