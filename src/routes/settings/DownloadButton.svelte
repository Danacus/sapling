<script lang="ts">
	import { isBusy, type TaskKind } from '$lib/tasks';
	import { taskStore } from '$lib/tasks/store.svelte';
	import InlineStatus from '$lib/ui/InlineStatus.svelte';

	let {
		kind,
		label,
		ready,
		installed = false,
		start
	}: {
		kind: TaskKind;
		label: string;
		ready: string;
		installed?: boolean;
		start: () => void;
	} = $props();

	const task = $derived(taskStore.latestOf(kind));
	const busy = $derived(isBusy(task));
</script>

<div class="actions-row">
	<button type="button" class="btn btn-primary" onclick={start} disabled={busy || installed}>
		{installed ? 'Downloaded' : busy ? 'Downloading…' : label}
	</button>
	{#if task?.status === 'done'}
		<InlineStatus status="saved" message={ready} />
	{:else if task?.status === 'failed'}
		<InlineStatus status="error" message={task.error} />
	{/if}
</div>
