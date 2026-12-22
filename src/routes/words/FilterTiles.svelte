<script lang="ts">
	import { matchesFilter, WORD_FILTERS, type WordFilter, type WordRow } from '$lib/words/view';

	let { rows, filter = $bindable() }: { rows: WordRow[]; filter: WordFilter } = $props();

	const tiles = $derived(
		WORD_FILTERS.map(({ value, label }) => ({
			value,
			label,
			count: rows.filter((row) => matchesFilter(row, value)).length
		}))
	);
</script>

<div class="tiles ll-rise" role="group" aria-label="Filter words">
	{#each tiles as { value, label, count } (value)}
		<button type="button" aria-pressed={filter === value} onclick={() => (filter = value)}>
			<span class="count" class:waiting={count > 0 && (value === 'due' || value === 'leech')}>
				{count}
			</span>
			<span class="caps">{label}</span>
		</button>
	{/each}
</div>

<style>
	.tiles {
		display: grid;
		grid-template-columns: repeat(auto-fit, minmax(5rem, 1fr));
		gap: 0.5rem;
	}

	button {
		display: flex;
		flex-direction: column;
		align-items: flex-start;
		padding: 0.55rem 0.6rem;
		border: 1px solid var(--border);
		border-bottom-width: 3px;
		border-radius: var(--radius);
		background: var(--surface);
		color: var(--text);
		font: inherit;
		text-align: left;
		cursor: pointer;
	}

	button:hover {
		border-color: var(--border-strong);
	}

	button[aria-pressed='true'] {
		border-color: var(--primary);
		background: var(--primary-soft);
	}

	.count {
		font-family: var(--font-display);
		font-size: 1.3rem;
		font-weight: 700;
		font-variant-numeric: tabular-nums;
		line-height: 1.15;
	}

	.count.waiting {
		color: color-mix(in srgb, var(--accent) 75%, var(--text));
	}

	.caps {
		font-size: 0.63rem;
	}
</style>
