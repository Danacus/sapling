<script lang="ts">
	import type { Aim, Profile } from '$lib/types';
	import { Action } from '$lib/ui/action.svelte';
	import InlineStatus from '$lib/ui/InlineStatus.svelte';
	import SectionCard from '$lib/ui/SectionCard.svelte';

	let { profile, save }: { profile: Profile; save: (changes: Partial<Profile>) => Promise<void> } =
		$props();

	const AIMS: { value: Aim; title: string; blurb: string }[] = [
		{ value: 'easier', title: 'Easier', blurb: 'About 9 in 10 right' },
		{ value: 'normal', title: 'Normal', blurb: 'About 8 in 10 right' },
		{ value: 'harder', title: 'Harder', blurb: 'About 7 in 10 right' }
	];
	const chosen = $derived(profile.aim ?? 'normal');
	const saving = new Action('Could not save that.');

	const choose = (aim: Aim) =>
		saving.run(async () => {
			if (aim === chosen) return;
			await save({ aim });
			return 'Saved';
		});
</script>

<SectionCard title="Practice" icon="target" delay={90}>
	<p class="hint">
		How often you should get a challenge right. Practice picks each one to land there, from how your
		answers have gone.
	</p>
	<div class="aims" role="group" aria-label="How hard practice aims">
		{#each AIMS as { value, title, blurb } (value)}
			<button type="button" aria-pressed={chosen === value} onclick={() => choose(value)}>
				<strong>{title}</strong>
				<span>{blurb}</span>
			</button>
		{/each}
	</div>
	<InlineStatus status={saving.status} message={saving.message} />
</SectionCard>

<style>
	.hint {
		margin: 0;
	}

	.aims {
		display: grid;
		grid-template-columns: repeat(3, minmax(0, 1fr));
		gap: 0.5rem;
		margin-block: 1.1rem 0.5rem;
	}

	button {
		display: flex;
		flex-direction: column;
		padding: 0.7rem 0.75rem;
		border: 1.5px solid var(--border);
		border-bottom-width: 3px;
		border-radius: var(--radius);
		background: var(--surface);
		color: var(--text);
		font: inherit;
		text-align: left;
		cursor: pointer;
	}

	button:hover {
		border-color: var(--border-strong);
	}

	button[aria-pressed='true'] {
		border-color: var(--primary);
		background: var(--primary-soft);
	}

	button span {
		font-size: 0.78rem;
		color: var(--text-muted);
	}
</style>
