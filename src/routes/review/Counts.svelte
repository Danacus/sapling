<script lang="ts">
	import { countsOf, type DeckCounts } from './review';

	let { deck }: { deck: DeckCounts } = $props();
</script>

<p aria-live="polite">
	{#each countsOf(deck) as { kind, value, label }, index (kind)}
		{index > 0 ? ' · ' : ''}<span class={kind}>{value}</span> {label}
	{/each}
</p>

<style>
	p {
		margin: 0;
		font-size: 0.9rem;
		font-weight: 700;
		white-space: nowrap;
	}

	.due {
		color: var(--primary-strong);
	}

	.owed {
		color: var(--danger);
	}

	.new {
		color: var(--accent);
	}
</style>
