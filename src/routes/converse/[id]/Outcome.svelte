<script lang="ts">
	import type { ConversationTeacherTurn } from '$lib/types';
	import Icon from '$lib/ui/Icon.svelte';

	let { ending, complication }: { ending: ConversationTeacherTurn; complication?: string } =
		$props();

	const achieved = $derived(ending.outcome === 'achieved');
</script>

<div class="outcome" class:achieved role="status">
	<strong>
		{#if achieved}<Icon name="check" size="1.1rem" />{/if}
		{achieved ? 'Goal achieved' : 'Scene ended'}
	</strong>
	{#if ending.outcomeNote}<p>{ending.outcomeNote}</p>{/if}
	{#if complication}
		<p class="secret"><strong>Behind the scenes:</strong> {complication}</p>
	{/if}
	<a class="btn btn-primary btn-small" href="/converse">Play another scene</a>
</div>

<style>
	.outcome {
		display: grid;
		justify-items: start;
		gap: 0.5rem;
		max-width: var(--measure);
		padding: 0.9rem 1rem;
		border: 1px solid var(--border);
		border-left: 3px solid var(--accent);
		border-radius: var(--radius);
		background: var(--surface);
	}

	.achieved {
		border-color: color-mix(in srgb, var(--primary) 35%, var(--border));
		border-left-color: var(--primary-strong);
		background: color-mix(in srgb, var(--primary-soft) 55%, var(--surface));
	}

	.outcome > strong {
		display: flex;
		align-items: center;
		gap: 0.4rem;
		font-family: var(--font-display);
		font-size: 1.05rem;
	}

	.achieved > strong {
		color: var(--primary-strong);
	}

	p {
		margin: 0;
		font-size: 0.9rem;
		line-height: 1.45;
	}

	.secret {
		padding-top: 0.45rem;
		border-top: 1px dashed var(--border-strong);
		color: var(--text-muted);
		font-size: 0.82rem;
	}
</style>
