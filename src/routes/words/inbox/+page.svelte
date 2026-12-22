<!-- The words collected with the companion extension, which holds the inbox itself. -->
<script lang="ts">
	import { getAllItems, getProfile } from '$lib/db';
	import { getExtensionInbox, removeFromExtensionInbox } from '$lib/extension/bridge';
	import { groupInbox, type InboxEntry } from '$lib/extension/protocol';
	import { primarySubtag, targetTagOf, termKey } from '$lib/text';
	import type { KnowledgeItem } from '$lib/types';
	import { errorMessage } from '$lib/errors';
	import { load } from '$lib/ui/load.svelte';
	import Loaded from '$lib/ui/Loaded.svelte';
	import PageHeader from '$lib/ui/PageHeader.svelte';
	import WordHarvest, { type HarvestGroup } from '$lib/ui/WordHarvest.svelte';

	const inbox = load(async () => {
		const [profile, items, entries] = await Promise.all([
			getProfile(),
			getAllItems(),
			getExtensionInbox()
		]);
		if (!profile) return undefined;
		const language = primarySubtag(targetTagOf(profile));
		const mine = entries?.filter((entry) => primarySubtag(entry.language) === language) ?? [];
		return {
			profile,
			answered: entries !== undefined,
			count: mine.length,
			elsewhere: (entries?.length ?? 0) - mine.length,
			groups: harvestGroups(mine, items)
		};
	}, 'Could not open the inbox.');

	let dropError = $state('');
	/** The last add's summary, kept here so it outlives the list emptying. */
	let outcome = $state('');

	function harvestGroups(entries: InboxEntry[], items: KnowledgeItem[]): HarvestGroup[] {
		const held = new Set(items.map((item) => termKey(item.term)));
		return groupInbox(entries).map((page) => ({
			key: page.url,
			title: page.title,
			href: page.url,
			words: page.entries.map((entry) => ({
				id: entry.id,
				term: entry.term,
				reading: entry.reading ?? null,
				sentence: entry.sentence,
				tags: held.has(termKey(entry.term)) ? ['in your garden'] : []
			}))
		}));
	}

	async function drop(ids: string[]) {
		dropError = '';
		try {
			await removeFromExtensionInbox(ids);
			await inbox.refresh();
		} catch (cause) {
			dropError = errorMessage(cause, 'Could not update the inbox.');
		}
	}
</script>

<svelte:head>
	<title>Inbox</title>
</svelte:head>

<main class="shell shell-wide shell-page">
	<PageHeader
		title="Inbox"
		eyebrow="Garden"
		back={{ href: '/words', label: 'Back to the garden' }}
	/>

	<Loaded from={inbox}>
		{#snippet children({ profile, answered, count, elsewhere, groups })}
			{#if !answered}
				<section class="card">
					<p>
						The inbox holds words you collect while browsing, with the Sapling browser extension. It
						underlines the words you already have on any page, and a click on any other word
						collects it here with its sentence.
					</p>
					<p class="hint">
						The extension isn't answering in this tab. Install it, or reload this page if you just
						did.
					</p>
				</section>
			{:else if count === 0}
				{#if outcome}<p class="success" aria-live="polite">{outcome}</p>{/if}
				<p class="hint">
					Nothing collected yet. Click a word on any web page with the Sapling extension on, and it
					lands here.
				</p>
			{:else}
				<div>
					<WordHarvest
						{groups}
						summary={`${count} collected word${count === 1 ? '' : 's'}`}
						onadded={(ids, summary) => {
							outcome = summary;
							return drop(ids);
						}}
						ondismiss={(id) => void drop([id])}
					/>
				</div>
			{/if}

			{#if dropError}
				<p class="error" role="alert">{dropError}</p>
			{/if}
			{#if elsewhere > 0}
				<p class="hint">{elsewhere} more in another language, kept in the inbox.</p>
			{/if}
		{/snippet}
	</Loaded>
</main>
