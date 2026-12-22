<script lang="ts">
	import { getAllItems, getProfile } from '$lib/db';
	import { targetTagOf } from '$lib/text';
	import type { KnowledgeItem } from '$lib/types';
	import { load } from '$lib/ui/load.svelte';
	import Loaded from '$lib/ui/Loaded.svelte';
	import PageHeader from '$lib/ui/PageHeader.svelte';
	import SectionCard from '$lib/ui/SectionCard.svelte';

	import Glossary from './Glossary.svelte';
	import Ledger from './Ledger.svelte';

	const garden = load(async () => {
		const [profile, items] = await Promise.all([getProfile(), getAllItems()]);
		// One instant for the page, so every relative time on it agrees.
		return profile && { language: targetTagOf(profile), items, now: Date.now() };
	}, 'Could not load your words.');

	function update(change: (items: KnowledgeItem[]) => KnowledgeItem[]) {
		if (garden.data) garden.data = { ...garden.data, items: change(garden.data.items) };
	}
</script>

<svelte:head>
	<title>Garden</title>
</svelte:head>

<main class="shell shell-full shell-page">
	<PageHeader title="Garden">
		<a class="btn btn-ghost" href="/words/inbox">Inbox</a>
	</PageHeader>

	<Loaded from={garden}>
		{#snippet children({ language, items, now })}
			{#if items.length === 0}
				<SectionCard title="Nothing entered yet" icon="list">
					<p class="hint empty">Words arrive from conversations, the assistant and your reading.</p>
					<a class="btn btn-primary btn-block" href="/converse">Have a conversation</a>
				</SectionCard>
			{:else}
				<Ledger
					{items}
					{now}
					{language}
					onchanged={(fresh) =>
						update((items) => items.map((item) => (item.id === fresh.id ? fresh : item)))}
					onforgotten={(id) => update((items) => items.filter((item) => item.id !== id))}
				/>
				<Glossary />
			{/if}
		{/snippet}
	</Loaded>
</main>

<style>
	.empty {
		margin-bottom: 1rem;
	}
</style>
