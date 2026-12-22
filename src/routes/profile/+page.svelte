<!-- Facts about the person. Facts about this device are on /settings. -->
<script lang="ts">
	import { getProfile, saveProfile } from '$lib/db';
	import type { Profile } from '$lib/types';
	import { load } from '$lib/ui/load.svelte';
	import Loaded from '$lib/ui/Loaded.svelte';
	import PageHeader from '$lib/ui/PageHeader.svelte';

	import AboutCard from './AboutCard.svelte';
	import LanguagesCard from './LanguagesCard.svelte';
	import PracticeCard from './PracticeCard.svelte';

	const profile = load(getProfile, 'Could not load your profile.');

	/** Changes these fields over the stored profile, keeping what older builds wrote. */
	async function save(changes: Partial<Profile>) {
		if (!profile.data) return;
		const updated = { ...profile.data, ...changes };
		await saveProfile(updated);
		profile.data = updated;
	}
</script>

<svelte:head>
	<title>Profile</title>
</svelte:head>

<main class="shell shell-page">
	<PageHeader title="Profile" back={{ href: '/', label: 'Back to home' }} />

	<Loaded from={profile}>
		{#snippet children(profile)}
			<AboutCard {profile} {save} />
			<PracticeCard {profile} {save} />
			<LanguagesCard {profile} {save} />
		{/snippet}
	</Loaded>
</main>
