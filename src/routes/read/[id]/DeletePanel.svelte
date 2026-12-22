<script lang="ts">
	import { goto } from '$app/navigation';

	import { deleteText } from '$lib/db';
	import { Action } from '$lib/ui/action.svelte';

	import PanelCard from './PanelCard.svelte';

	let { textId, onclose }: { textId: string; onclose: () => void } = $props();

	const removing = new Action('Could not delete that text.');
	const remove = () =>
		removing.run(async () => {
			await deleteText(textId);
			await goto('/read');
		});
</script>

<PanelCard title="Delete this text?" {onclose}>
	<p class="hint">Gone for good, on every device.</p>
	{#if removing.message}<p class="error" role="alert">{removing.message}</p>{/if}
	<hr class="stitch" />
	<div class="actions-row">
		<button type="button" class="btn btn-danger" disabled={removing.busy} onclick={remove}>
			Delete for good
		</button>
		<button type="button" class="btn btn-ghost" disabled={removing.busy} onclick={onclose}
			>Keep</button
		>
	</div>
</PanelCard>

<style>
	.btn {
		flex: 1 1 9rem;
	}
</style>
