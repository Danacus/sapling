<script lang="ts">
	import { resetData } from '$lib/db';
	import { Action } from '$lib/ui/action.svelte';
	import InlineStatus from '$lib/ui/InlineStatus.svelte';
	import SectionCard from '$lib/ui/SectionCard.svelte';

	let confirming = $state(false);
	let typed = $state('');
	const resetting = new Action('Could not reset your progress.');
	const confirmed = $derived(typed.trim().toUpperCase() === 'RESET');

	const reset = () =>
		resetting.run(async () => {
			await resetData();
			try {
				for (const key of Object.keys(localStorage)) {
					if (key.startsWith('ll.')) localStorage.removeItem(key);
				}
			} catch {
				/* storage unavailable */
			}
			location.href = '/';
		});

	function cancel() {
		confirming = false;
		typed = '';
		resetting.clear();
	}
</script>

<SectionCard title="Danger zone" icon="warning" danger delay={200}>
	{#if !confirming}
		<button type="button" class="btn btn-danger" onclick={() => (confirming = true)}>
			Reset all progress
		</button>
	{:else}
		<label class="field">
			<span class="label">Type RESET to confirm</span>
			<input class="input" bind:value={typed} autocomplete="off" spellcheck="false" />
		</label>
		<div class="actions-row">
			<button
				type="button"
				class="btn btn-danger"
				disabled={!confirmed || resetting.busy}
				onclick={reset}
			>
				{resetting.busy ? 'Resetting…' : 'Confirm reset'}
			</button>
			<button type="button" class="btn btn-ghost" onclick={cancel} disabled={resetting.busy}>
				Cancel
			</button>
			<InlineStatus status={resetting.status} message={resetting.message} />
		</div>
	{/if}
</SectionCard>
