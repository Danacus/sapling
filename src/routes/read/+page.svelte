<!-- The library, and the drawer that adds to it. The drawer, filter and sort are the URL. -->
<script lang="ts">
	import { page } from '$app/state';

	import { getAllItems, getKnownTerms, getProfile, getTexts } from '$lib/db';
	import { measureLibraryProgress } from '$lib/reading';
	import { targetTagOf } from '$lib/text';
	import { load } from '$lib/ui/load.svelte';
	import Loaded from '$lib/ui/Loaded.svelte';
	import MockNote from '$lib/ui/MockNote.svelte';
	import PageHeader from '$lib/ui/PageHeader.svelte';

	import Adders from './Adders.svelte';
	import Drawer from './Drawer.svelte';
	import { viewFrom } from './library';
	import Shelf from './Shelf.svelte';

	const view = $derived(viewFrom(page.url.searchParams));

	const library = load(async () => {
		const [profile, items, knownTerms, texts] = await Promise.all([
			getProfile(),
			getAllItems(),
			getKnownTerms(),
			getTexts()
		]);
		if (!profile) return undefined;
		const tag = targetTagOf(profile);
		return { tag, texts, progress: measureLibraryProgress(texts, items, knownTerms, tag) };
	}, 'Could not open your library.');
</script>

<svelte:head>
	<title>Sapling · Media</title>
</svelte:head>

<main class="shell shell-full shell-page">
	<PageHeader title="Media" back={{ href: '/explore', label: 'Back to explore' }}>
		<Adders {view} />
	</PageHeader>
	<MockNote>
		No API key configured — written texts come from a fixed offline sample, and a word you look up
		gets a placeholder meaning.
	</MockNote>
	<Drawer {view} tag={library.data?.tag} />
	<Loaded from={library}>
		{#snippet children({ texts, progress })}
			<Shelf {texts} {progress} {view} />
		{/snippet}
	</Loaded>
</main>
