<script lang="ts">
	import type { Snippet } from 'svelte';

	import Bubble from './Bubble.svelte';
	import type { Sending } from './sending.svelte';

	let {
		label,
		count,
		sending,
		children,
		after
	}: {
		label: string;
		count: number;
		sending: Sending;
		children: Snippet;
		after?: Snippet;
	} = $props();

	let list: HTMLDivElement;

	$effect(() => {
		void [count, sending.busy, sending.error];
		list.scrollTop = list.scrollHeight;
	});
</script>

<div class="messages" bind:this={list} role="log" aria-label={label} aria-relevant="additions text">
	{@render children()}
	{#if sending.text}
		<Bubble mine><span class="text">{sending.text}</span></Bubble>
	{/if}
	{#if sending.busy}
		<Bubble>
			<span class="typing" role="status" aria-label="A reply is being written">
				<span class="dot"></span><span class="dot"></span><span class="dot"></span>
			</span>
		</Bubble>
	{:else if sending.error}
		<div class="failed" role="alert">
			<p>{sending.error}</p>
			<button
				type="button"
				class="btn btn-danger btn-small"
				onclick={() => void sending.send(sending.text)}
			>
				Retry
			</button>
		</div>
	{:else}
		{@render after?.()}
	{/if}
</div>

<style>
	.messages {
		flex: 1 1 auto;
		min-height: 0;
		overflow-y: auto;
		display: flex;
		flex-direction: column;
		gap: 0.7rem;
		padding: 0.35rem 0.1rem 0.35rem 0.9rem;
		border-left: 1px dashed var(--border-strong);
	}

	.text {
		white-space: pre-wrap;
	}

	.typing {
		display: flex;
		gap: 0.3rem;
		padding: 0.35rem 0.1rem;
	}

	.dot {
		width: 0.4rem;
		height: 0.4rem;
		border-radius: 50%;
		background: var(--text-muted);
		animation: dot-pulse 1.1s ease-in-out infinite;
	}

	.dot:nth-child(2) {
		animation-delay: 0.15s;
	}

	.dot:nth-child(3) {
		animation-delay: 0.3s;
	}

	@keyframes dot-pulse {
		0%,
		60%,
		100% {
			opacity: 0.3;
		}
		30% {
			opacity: 1;
		}
	}

	.failed {
		align-self: flex-start;
		max-width: min(84%, 38rem);
		padding: 0.7rem 0.9rem;
		border: 1px solid color-mix(in srgb, var(--danger) 35%, var(--border));
		border-radius: var(--radius);
		background: color-mix(in srgb, var(--danger) 12%, var(--surface));
	}

	.failed p {
		margin: 0 0 0.5rem;
		color: var(--danger);
		font-size: 0.9rem;
		font-weight: 700;
	}

	@media (prefers-reduced-motion: reduce) {
		.dot {
			animation: none;
			opacity: 0.6;
		}
	}
</style>
