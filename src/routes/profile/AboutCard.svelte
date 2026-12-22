<!-- Saved only on request: a half-typed sentence must not shape a lesson. -->
<script lang="ts">
	import { untrack } from 'svelte';

	import { MAX_ABOUT_CHARS } from '$lib/llm';
	import type { Profile } from '$lib/types';
	import { Action } from '$lib/ui/action.svelte';
	import InlineStatus from '$lib/ui/InlineStatus.svelte';
	import SectionCard from '$lib/ui/SectionCard.svelte';

	let { profile, save }: { profile: Profile; save: (changes: Partial<Profile>) => Promise<void> } =
		$props();

	let about = $state(untrack(() => profile.about ?? ''));
	const remaining = $derived(MAX_ABOUT_CHARS - about.length);
	const saving = new Action('Could not save your profile.');

	const submit = () =>
		saving.run(async () => {
			about = about.trim();
			await save({ about: about || undefined });
			return 'Saved';
		});
</script>

<SectionCard title="About you" icon="pencil">
	<div class="field">
		<label class="label" for="about">About me</label>
		<textarea
			id="about"
			class="input"
			rows="5"
			maxlength={MAX_ABOUT_CHARS}
			bind:value={about}
			placeholder="e.g. I am a nurse in Valencia, I live with my partner and two kids, and I climb most weekends."
		></textarea>
		<p class="hint count" class:tight={remaining <= 50}>
			{remaining} character{remaining === 1 ? '' : 's'} left
		</p>
	</div>

	<div class="actions-row">
		<button type="button" class="btn btn-primary" onclick={submit} disabled={saving.busy}>
			{saving.busy ? 'Saving…' : 'Save profile'}
		</button>
		<InlineStatus status={saving.status} message={saving.message} />
	</div>
	<p class="hint">Used to write your lessons around your life. Applies to new lessons only.</p>
</SectionCard>

<style>
	/* Ruled like a notebook: the rule's period is the line height, so the ink
	   lands on the line. */
	textarea {
		min-height: 7.5rem;
		line-height: 1.5rem;
		resize: vertical;
		background-image: repeating-linear-gradient(
			to bottom,
			transparent 0,
			transparent calc(1.5rem - 1px),
			color-mix(in srgb, var(--border) 75%, transparent) calc(1.5rem - 1px),
			color-mix(in srgb, var(--border) 75%, transparent) 1.5rem
		);
		background-attachment: local;
		background-position: 0 0.75rem;
	}

	.count {
		text-align: right;
		font-variant-numeric: tabular-nums;
	}

	.tight {
		color: var(--danger);
		font-weight: 700;
	}
</style>
