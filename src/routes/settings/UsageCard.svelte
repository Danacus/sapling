<script lang="ts">
	import { getUsageTotals } from '$lib/llm';
	import SectionCard from '$lib/ui/SectionCard.svelte';

	const usage = getUsageTotals();
	const rows = [
		{ label: 'Requests', count: usage.requests },
		{ label: 'Prompt tokens', count: usage.promptTokens },
		{ label: 'Completion tokens', count: usage.completionTokens }
	];
</script>

<SectionCard title="Usage" icon="chart" delay={200}>
	<dl>
		{#each rows as { label, count } (label)}
			<div>
				<dt class="caps">{label}</dt>
				<dd>{count.toLocaleString()}</dd>
			</div>
		{/each}
	</dl>
	<p class="hint">Cost depends on your model.</p>
</SectionCard>

<style>
	dl {
		margin: 0;
	}

	div {
		display: flex;
		align-items: baseline;
		justify-content: space-between;
		gap: 1rem;
		padding: 0.5rem 0;
	}

	div + div {
		border-top: 1px solid var(--border);
	}

	dd {
		margin: 0;
		font-family: var(--font-display);
		font-size: 1.15rem;
		font-weight: 700;
		font-variant-numeric: tabular-nums;
	}
</style>
