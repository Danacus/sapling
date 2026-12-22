<!-- The Practice tab: one stream of challenges that runs until the learner stops. -->
<script lang="ts">
	import { onMount } from 'svelte';
	import { fade } from 'svelte/transition';

	import { getProfile } from '$lib/db';
	import { loadRomanizer, type Romanizer } from '$lib/romanize';
	import { targetTagOf } from '$lib/text';
	import { getTtsEngine, preloadVoice, sherpaSupports } from '$lib/tts';
	import type { Profile } from '$lib/types';
	import { motionMs } from '$lib/ui/motion';
	import Spinner from '$lib/ui/Spinner.svelte';
	import EndCard from './EndCard.svelte';
	import Stream from './Stream.svelte';

	let profile = $state.raw<Profile>();
	let romanizer = $state.raw<Romanizer | null>(null);
	let failed = $state('');

	onMount(async () => {
		try {
			// The layout sends a visitor with no profile to onboarding.
			profile = await getProfile();
		} catch (cause) {
			failed = cause instanceof Error ? cause.message : 'Could not start practice.';
			return;
		}
		if (!profile) return;
		const tag = targetTagOf(profile);
		loadRomanizer(tag).then(
			(loaded) => (romanizer = loaded),
			() => {}
		);
		// The first spoken challenge should not wait for the model to load.
		if (getTtsEngine() === 'kokoro' && sherpaSupports(tag)) preloadVoice(tag).catch(() => {});
	});
</script>

<svelte:head>
	<title>Sapling · Practice</title>
</svelte:head>

<main class="shell">
	{#if failed}
		<EndCard><p class="lead">{failed}</p></EndCard>
	{:else if profile}
		<Stream {profile} {romanizer} />
	{:else}
		<div class="centered" in:fade={{ duration: motionMs(200) }}><Spinner /></div>
	{/if}
</main>

<style>
	/* The viewport less the app nav, as a column, so a challenge can pin its
	   submit button just above the tab bar. */
	.shell {
		position: relative;
		display: flex;
		flex-direction: column;
		gap: 1rem;
		min-height: calc(100dvh - 4.6rem - env(safe-area-inset-bottom));
		padding-block: 1rem 2rem;
	}

	@media (min-width: 48rem) {
		.shell {
			min-height: calc(100dvh - 3.55rem);
		}
	}

	@media (min-width: 72rem) {
		.shell {
			justify-content: center;
		}
	}

	.shell :global(.centered) {
		display: flex;
		flex-direction: column;
		align-items: center;
		justify-content: center;
		gap: 0.75rem;
		flex: 1;
		min-height: 60dvh;
		text-align: center;
	}

	.shell :global(.lead) {
		color: var(--text-muted);
		text-wrap: balance;
	}
</style>
