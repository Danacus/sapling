<script lang="ts">
	import { untrack } from 'svelte';

	import { fileOf, videoIdFrom, youtubeOf, type FileMedia } from '$lib/media';
	import { Action } from '$lib/ui/action.svelte';

	import RecordingFields from '../RecordingFields.svelte';
	import PanelCard from './PanelCard.svelte';
	import type { Reader } from './reader.svelte';

	let { reader, onclose }: { reader: Reader; onclose: () => void } = $props();

	const stored = untrack(() => reader.text.media);
	let link = $state(youtubeOf(stored) ?? '');
	let file = $state.raw<File | FileMedia | undefined>(fileOf(stored));
	const saving = new Action('Could not save the recording.');

	const videoId = $derived(videoIdFrom(link));

	const save = () =>
		saving.run(async () => {
			await reader.setRecording(videoId, file);
			onclose();
		});
</script>

<PanelCard title="Recording" {onclose}>
	<RecordingFields
		bind:link
		fileName={file?.name}
		disabled={saving.busy}
		onfile={(chosen) => (file = chosen)}
	/>
	{#if saving.message}<p class="error" role="alert">{saving.message}</p>{/if}
	<hr class="stitch" />
	<div class="actions-row">
		<button
			type="button"
			class="btn btn-primary"
			disabled={saving.busy || (link.trim() !== '' && !videoId)}
			onclick={save}
		>
			{saving.busy ? 'Saving…' : 'Save'}
		</button>
		<button type="button" class="btn btn-ghost" disabled={saving.busy} onclick={onclose}
			>Cancel</button
		>
	</div>
</PanelCard>

<style>
	.btn {
		flex: 1 1 9rem;
	}
</style>
