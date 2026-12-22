<!-- Sync fails silently by design, so this goes and looks: once on mount, then on demand. -->
<script lang="ts">
	import { onMount } from 'svelte';

	import { lastSyncOutcome, probeSync, runSync, SYNC_URL, type SyncProbeResult } from '$lib/sync';
	import { Action } from '$lib/ui/action.svelte';

	let { phrase }: { phrase: string } = $props();

	let probe = $state.raw<SyncProbeResult>();
	let last = $state.raw(lastSyncOutcome());
	const probing = new Action();
	const syncing = new Action();

	const check = () =>
		probing.run(async () => {
			if (SYNC_URL) probe = await probeSync(SYNC_URL, phrase);
		});

	const syncNow = () =>
		syncing.run(async () => {
			await runSync();
			last = lastSyncOutcome();
		});

	onMount(() => void check());
</script>

<div class="field">
	<span class="label">Connection</span>
	<p class="state" class:bad={probe && !probe.ok} class:good={probe?.ok}>
		{probing.busy ? 'Checking the sync server…' : (probe?.message ?? 'Not checked yet.')}
	</p>
	{#if last}
		<p class="hint">Last sync {new Date(last.at).toLocaleString()} — {last.message}</p>
	{/if}
	<div class="actions-row">
		<button type="button" class="btn" onclick={syncNow} disabled={syncing.busy}>
			{syncing.busy ? 'Syncing…' : 'Sync now'}
		</button>
		<button type="button" class="btn btn-ghost" onclick={check} disabled={probing.busy}>
			{probing.busy ? 'Checking…' : 'Check again'}
		</button>
	</div>
</div>

<style>
	.state {
		margin: 0;
		font-size: 0.9rem;
		color: var(--text-muted);
	}

	.good {
		color: var(--text);
	}

	.bad {
		color: var(--danger);
	}
</style>
