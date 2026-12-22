<script lang="ts">
	import { page } from '$app/state';

	import { getConversation, getProfile } from '$lib/db';
	import { targetTagOf } from '$lib/text';
	import { load } from '$lib/ui/load.svelte';
	import Loaded from '$lib/ui/Loaded.svelte';
	import MockNote from '$lib/ui/MockNote.svelte';
	import PageHeader from '$lib/ui/PageHeader.svelte';

	import Play from './Play.svelte';

	const opened = load(async () => {
		const id = page.params.id ?? '';
		const [profile, detail] = await Promise.all([getProfile(), getConversation(id)]);
		// `null` is a conversation deleted here or on another device.
		return profile && { profile, detail: detail ?? null };
	}, 'Could not open that conversation.');
</script>

<svelte:head>
	<title>Sapling · Conversation</title>
</svelte:head>

<main class="shell shell-wide">
	<PageHeader
		title="Conversation"
		back={{ href: '/converse', label: 'Back to your conversations' }}
	/>
	<MockNote>
		Offline demo — add an API key in <a href="/settings">Settings</a> for real conversations.
	</MockNote>

	<Loaded from={opened}>
		{#snippet children({ profile, detail })}
			{#if detail}
				<Play {detail} language={profile.targetLanguage} tag={targetTagOf(profile)} />
			{:else}
				<section class="card">
					<h2>This conversation is gone</h2>
					<p class="hint">It was deleted, here or on another device.</p>
				</section>
			{/if}
		{/snippet}
	</Loaded>
</main>

<style>
	/* The page fills the screen; only the transcript scrolls. */
	.shell {
		display: flex;
		flex-direction: column;
		gap: 0.85rem;
		height: 100dvh;
		padding-block: 1.25rem 0;
	}

	h2 {
		margin: 0;
	}
</style>
