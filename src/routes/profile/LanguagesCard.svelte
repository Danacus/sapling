<!-- A pick is a whole, valid choice, so it saves at once. -->
<script lang="ts">
	import { untrack } from 'svelte';

	import { nativeTagOf, targetTagOf, type LanguageOption } from '$lib/text';
	import type { Profile } from '$lib/types';
	import { Action } from '$lib/ui/action.svelte';
	import InlineStatus from '$lib/ui/InlineStatus.svelte';
	import LanguagePicker from '$lib/ui/LanguagePicker.svelte';
	import SectionCard from '$lib/ui/SectionCard.svelte';

	let { profile, save }: { profile: Profile; save: (changes: Partial<Profile>) => Promise<void> } =
		$props();

	// The pickers' own copies, so a refused pick can be put back.
	let native = $state(untrack(() => nativeTagOf(profile)));
	let target = $state(untrack(() => targetTagOf(profile)));
	const saving = new Action('Could not save that.');

	const choose = (side: 'native' | 'target', { name, tag }: LanguageOption) =>
		saving.run(async () => {
			try {
				if (tag === (side === 'native' ? targetTagOf(profile) : nativeTagOf(profile))) {
					throw new Error('Pick two different languages.');
				}
				// The English name travels beside the tag: prompts read it.
				await save(
					side === 'native'
						? { nativeLanguage: name, nativeLanguageTag: tag }
						: { targetLanguage: name, targetLanguageTag: tag }
				);
				return 'Saved';
			} finally {
				native = nativeTagOf(profile);
				target = targetTagOf(profile);
			}
		});
</script>

<SectionCard title="Languages" icon="globe" delay={120}>
	{#if !target}
		<p class="hint attention unresolved" role="status">
			Sapling can't tell which language “{profile.targetLanguage}” is. Choose it below so voice,
			dictation and readings know what to do.
		</p>
	{/if}
	<LanguagePicker
		label="Learning"
		bind:value={target}
		onchange={(option) => void choose('target', option)}
	/>
	<LanguagePicker
		label="From"
		bind:value={native}
		onchange={(option) => void choose('native', option)}
	/>
	<InlineStatus status={saving.status} message={saving.message} />
	<p class="hint">
		For a variant or a fix. To learn another language, <a href="/onboarding?add=1">add it</a>.
	</p>
</SectionCard>

<style>
	.unresolved {
		margin: 0 0 0.9rem;
	}
</style>
