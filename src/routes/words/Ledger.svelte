<!--
	The words behind one query, as a garden or as a list. In the list, from 48rem an entry's `<li>` has no box, so an opened detail spans
	the grid without moving its neighbours.
-->
<script lang="ts">
	import { getWordsView, setWordsView } from '$lib/prefs';
	import type { KnowledgeItem } from '$lib/types';
	import Chips from '$lib/ui/Chips.svelte';
	import { romanizerOf } from '$lib/ui/romanizer.svelte';
	import {
		filterWords,
		matchesFilter,
		PLOT_FILTERS,
		toWordRow,
		WORD_FILTERS,
		type WordQuery,
		templatesOf,
		type WordTemplate
	} from '$lib/words/view';

	import LedgerControls from './LedgerControls.svelte';
	import Plot from './Plot.svelte';
	import WordEntry from './WordEntry.svelte';

	let {
		items,
		now,
		language,
		onchanged,
		onforgotten
	}: {
		items: KnowledgeItem[];
		now: number;
		language: string | undefined;
		onchanged: (item: KnowledgeItem) => void;
		onforgotten: (id: string) => void;
	} = $props();

	let query = $state<WordQuery>({ search: '', sort: 'due', dir: 'asc', filter: 'all' });
	let template = $state<WordTemplate>('read');
	let view = $state(getWordsView());

	const romanizer = romanizerOf(() => language);
	const planted = $derived(view === 'garden');
	const all = $derived(items.map((item) => toWordRow(item, now, planted ? 'read' : template)));
	const rows = $derived(filterWords(all, query));
	const filtered = $derived(query.search.trim() !== '' || query.filter !== 'all');
	const filters = $derived(
		(planted ? PLOT_FILTERS : WORD_FILTERS).map(({ value, label }) => ({
			value,
			label: `${label} ${all.filter((row) => matchesFilter(row, value)).length}`
		}))
	);

	function look(next: typeof view) {
		view = next;
		setWordsView(next);
		if (!filters.some(({ value }) => value === query.filter)) query.filter = 'all';
	}
</script>

<div class="tools">
	<LedgerControls bind:query bind:template templates={templatesOf(items)} sorting={!planted} />
	<Chips
		label="How to show your words"
		options={[
			{ value: 'garden', label: 'Garden' },
			{ value: 'list', label: 'List' }
		]}
		value={view}
		onchange={look}
	/>
</div>
<Chips
	label="Filter words"
	options={filters}
	value={query.filter}
	onchange={(filter) => (query.filter = filter)}
/>

{#if rows.length === 0}
	<p class="nothing">
		Nothing matches.
		<button
			type="button"
			class="btn btn-small"
			onclick={() => (query = { ...query, search: '', filter: 'all' })}
		>
			Clear filters
		</button>
	</p>
{:else if planted}
	<Plot
		{all}
		{rows}
		{filtered}
		{now}
		{language}
		romanizer={romanizer.current}
		{onchanged}
		{onforgotten}
	/>
{:else}
	<ul>
		{#each rows as row (row.item.id)}
			<WordEntry
				{row}
				{now}
				{language}
				sort={query.sort}
				romanizer={romanizer.current}
				{onchanged}
				{onforgotten}
			/>
		{/each}
	</ul>
{/if}

<style>
	.tools {
		display: flex;
		flex-wrap: wrap;
		align-items: flex-start;
		justify-content: space-between;
		gap: 0.6rem 1.25rem;
	}

	ul {
		margin: 0;
		padding: 0.4rem 0.9rem;
		border-radius: var(--radius-lg);
		background: var(--surface);
		list-style: none;
	}

	.nothing {
		display: flex;
		align-items: center;
		flex-wrap: wrap;
		gap: 0.6rem;
		margin: 0.4rem 0 0;
		color: var(--text-muted);
	}

	@media (min-width: 48rem) {
		ul {
			display: grid;
			padding: 0;
			background: none;
			grid-template-columns: repeat(2, minmax(0, 1fr));
			grid-auto-flow: dense;
			gap: var(--gap);
		}
	}

	@media (min-width: 72rem) {
		ul {
			grid-template-columns: repeat(3, minmax(0, 1fr));
		}
	}
</style>
