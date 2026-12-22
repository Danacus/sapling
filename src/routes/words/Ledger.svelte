<!--
	The words behind one query. From 48rem an entry's `<li>` has no box, so an opened detail spans
	the grid without moving its neighbours.
-->
<script lang="ts">
	import type { KnowledgeItem } from '$lib/types';
	import { romanizerOf } from '$lib/ui/romanizer.svelte';
	import SectionCard from '$lib/ui/SectionCard.svelte';
	import { filterWords, toWordRow, type WordQuery, type WordTemplate } from '$lib/words/view';

	import FilterTiles from './FilterTiles.svelte';
	import LedgerControls from './LedgerControls.svelte';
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

	const romanizer = romanizerOf(() => language);
	const all = $derived(items.map((item) => toWordRow(item, now, template)));
	const rows = $derived(filterWords(all, query));
	const filtered = $derived(query.search.trim() !== '' || query.filter !== 'all');
</script>

<FilterTiles rows={all} bind:filter={query.filter} />

<SectionCard title="Entries" icon="list" wide delay={120}>
	{#snippet aside()}
		{filtered ? `${rows.length} of ${all.length}` : `${all.length} words`}
	{/snippet}

	<LedgerControls bind:query bind:template />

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
</SectionCard>

<style>
	ul {
		margin: 0;
		padding: 0;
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
