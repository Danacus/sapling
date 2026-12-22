<!--
  Shown whatever the engine: someone who just left one is who wants the space
  back. One row per cache, so clearing the free clips keeps the paid ones.
-->
<script lang="ts">
	import { onMount } from 'svelte';

	import { formatBytes } from '$lib/format-bytes';
	import {
		AUDIO_CACHE_MAX_BYTES,
		audioCaches,
		clearAudioCache,
		ONLINE_MODEL,
		type AudioCacheInfo
	} from '$lib/tts';
	import { Action } from '$lib/ui/action.svelte';
	import InlineStatus from '$lib/ui/InlineStatus.svelte';

	let rows = $state<AudioCacheInfo[]>([]);
	const clearing = new Action('Could not clear the audio cache.');

	onMount(async () => {
		rows = (await audioCaches()).filter((cache) => cache.bytes > 0);
	});

	function nameOf({ model }: AudioCacheInfo): string {
		if (!model) return 'Downloaded voices';
		return model === ONLINE_MODEL.id ? ONLINE_MODEL.label : model;
	}

	function clear(bucket: string) {
		return clearing.run(async () => {
			await clearAudioCache(bucket);
			const left = await audioCaches();
			rows = rows.map((row) => ({
				...row,
				bytes: left.find((cache) => cache.bucket === row.bucket)?.bytes ?? 0
			}));
			return 'Audio cache cleared';
		});
	}
</script>

{#if rows.length > 0}
	<div class="field">
		<span class="label">Audio cache</span>
		{#each rows as row (row.bucket)}
			<div class="actions-row">
				<p class="size">
					{nameOf(row)}: {formatBytes(row.bytes)} of {formatBytes(AUDIO_CACHE_MAX_BYTES)}
				</p>
				<button
					type="button"
					class="btn btn-small"
					aria-label="Clear the audio cache of {nameOf(row)}"
					onclick={() => clear(row.bucket)}
					disabled={clearing.busy || row.bytes === 0}
				>
					Clear
				</button>
			</div>
		{/each}
		<InlineStatus status={clearing.status} message={clearing.message} />
	</div>
{/if}

<style>
	.size {
		margin: 0;
		font-size: 0.85rem;
		font-variant-numeric: tabular-nums;
	}
</style>
