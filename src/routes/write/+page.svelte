<!-- The Writing deck, Chinese only. The core picks the characters and grades them. -->
<script lang="ts">
	import { getProfile, writingSession } from '$lib/db';
	import { primarySubtag, targetTagOf } from '$lib/text';
	import { load } from '$lib/ui/load.svelte';
	import Loaded from '$lib/ui/Loaded.svelte';
	import PageHeader from '$lib/ui/PageHeader.svelte';

	import Session from './Session.svelte';

	const session = load(async () => {
		const [profile, cards] = await Promise.all([getProfile(), writingSession()]);
		return profile && { tag: targetTagOf(profile), cards };
	}, 'Could not open writing practice.');

	let progress = $state('');
</script>

<svelte:head>
	<title>Sapling · Write characters</title>
</svelte:head>

<main class="shell shell-wide shell-page">
	<PageHeader
		title="Write characters"
		eyebrow="Review"
		back={{ href: '/review', label: 'Back to Review' }}
	>
		{#if progress}<p aria-live="polite">{progress}</p>{/if}
	</PageHeader>

	<Loaded from={session}>
		{#snippet children({ tag, cards })}
			{#if primarySubtag(tag) === 'zh'}
				<Session {cards} {tag} onprogress={(text) => (progress = text)} />
			{:else}
				<section class="card">
					Writing practice is for Chinese characters, so it is not available for this language.
				</section>
			{/if}
		{/snippet}
	</Loaded>
</main>

<style>
	p {
		margin: 0;
		padding: 0.3rem 0.7rem;
		border-radius: 999px;
		background: var(--primary-soft);
		color: var(--primary-strong);
		font-size: 0.85rem;
		font-weight: 700;
	}
</style>
