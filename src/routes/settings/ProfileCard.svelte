<script lang="ts">
	import { targetTagOf } from '$lib/text';
	import type { Profile } from '$lib/types';
	import SectionCard from '$lib/ui/SectionCard.svelte';

	import JumpLink from './JumpLink.svelte';

	let { profile }: { profile: Profile } = $props();
</script>

<SectionCard title="Profile" icon="person">
	<p class="row">
		<span class="caps">Learning</span>
		<span class="value">
			{profile.targetLanguage} <span class="from">from</span>
			{profile.nativeLanguage}
		</span>
	</p>
	{#if !targetTagOf(profile)}
		<p class="hint attention" role="status">
			Sapling can't tell which language “{profile.targetLanguage}” is, so voice, dictation and
			readings are off. <a href="/profile">Choose your language</a>.
		</p>
	{/if}
	<JumpLink href="/profile">Edit about you</JumpLink>
</SectionCard>

<style>
	.row {
		display: flex;
		align-items: baseline;
		justify-content: space-between;
		gap: 1rem;
		margin: 0 0 0.6rem;
	}

	.value {
		text-align: right;
		font-weight: 600;
	}

	.from {
		color: var(--text-muted);
		font-weight: 400;
	}
</style>
