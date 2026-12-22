<script lang="ts">
	import { getProfile } from '$lib/db';
	import { balanceColumns } from '$lib/ui/balance';
	import { load } from '$lib/ui/load.svelte';
	import Loaded from '$lib/ui/Loaded.svelte';
	import PageHeader from '$lib/ui/PageHeader.svelte';

	import DataCard from './DataCard.svelte';
	import DisplayCard from './DisplayCard.svelte';
	import GenerationCard from './GenerationCard.svelte';
	import ModelCard from './ModelCard.svelte';
	import ProfileCard from './ProfileCard.svelte';
	import ResetCard from './ResetCard.svelte';
	import SpeechCard from './SpeechCard.svelte';
	import SyncCard from './SyncCard.svelte';
	import TaalCard from './TaalCard.svelte';
	import UsageCard from './UsageCard.svelte';

	const profile = load(getProfile, 'Could not load your settings.');

	/** The browser's own jump to `#settings-api-key` ran while the spinner was up. */
	function focusHash(_node: HTMLElement) {
		const target = document.getElementById(decodeURIComponent(location.hash.slice(1)));
		target?.scrollIntoView({ block: 'center' });
		target?.focus({ preventScroll: true });
	}
</script>

<svelte:head>
	<title>Settings</title>
</svelte:head>

<main class="shell shell-broad shell-page">
	<PageHeader title="Settings" back={{ href: '/', label: 'Back to home' }} />

	<Loaded from={profile}>
		{#snippet children(profile)}
			<div class="spread-flow" use:balanceColumns use:focusHash>
				<ProfileCard {profile} />
				<DisplayCard />
				<SpeechCard {profile} />
				<ModelCard />
				<GenerationCard />
				<UsageCard />
				<SyncCard />
				<TaalCard />
				<DataCard />
				<ResetCard />
			</div>
		{/snippet}
	</Loaded>
</main>
