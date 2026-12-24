<script lang="ts">
	import { getProfile, getReviewSettings } from '$lib/db';
	import { writtenWithReadings } from '$lib/romanize';
	import { primarySubtag, targetTagOf } from '$lib/text';
	import { load } from '$lib/ui/load.svelte';
	import Loaded from '$lib/ui/Loaded.svelte';
	import PageHeader from '$lib/ui/PageHeader.svelte';

	import OptionsForm from './OptionsForm.svelte';

	const options = load(async () => {
		const [profile, settings] = await Promise.all([getProfile(), getReviewSettings()]);
		if (!profile) return profile;
		const lang = targetTagOf(profile);
		return {
			settings,
			writing: primarySubtag(lang) === 'zh',
			script: writtenWithReadings(lang)
		};
	}, 'Could not read the review options.');
</script>

<svelte:head>
	<title>Sapling · Review options</title>
</svelte:head>

<main class="shell shell-broad shell-page">
	<PageHeader
		title="Options"
		eyebrow="Review"
		back={{ href: '/review', label: 'Back to Review' }}
	/>
	<Loaded from={options}>
		{#snippet children({ settings, writing, script })}
			<OptionsForm {settings} {writing} {script} />
		{/snippet}
	</Loaded>
</main>
