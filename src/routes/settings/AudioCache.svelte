<!--
  Shown whatever the engine: someone who just left Kokoro is who wants the
  space back. A native host keeps no clips, so there only if some are left over.
-->
<script lang="ts">
	import { onMount } from 'svelte';

	import { formatBytes } from '$lib/format-bytes';
	import { inTauri } from '$lib/platform';
	import { audioCacheBytes, AUDIO_CACHE_MAX_BYTES, clearAudioCache } from '$lib/tts';
	import { Action } from '$lib/ui/action.svelte';
	import InlineStatus from '$lib/ui/InlineStatus.svelte';

	let bytes = $state(0);
	const clearing = new Action('Could not clear the audio cache.');

	async function measure() {
		bytes = await audioCacheBytes();
	}

	onMount(() => void measure());

	function clear() {
		return clearing.run(async () => {
			await clearAudioCache();
			await measure();
			return 'Audio cache cleared';
		});
	}
</script>

{#if !inTauri() || bytes > 0}
	<div class="field">
		<span class="label">Audio cache</span>
		<p class="size">{formatBytes(bytes)} of {formatBytes(AUDIO_CACHE_MAX_BYTES)}</p>
		<div class="actions-row">
			<button
				type="button"
				class="btn btn-small"
				onclick={clear}
				disabled={clearing.busy || bytes === 0}
			>
				{clearing.busy ? 'Clearing…' : 'Clear audio cache'}
			</button>
			<InlineStatus status={clearing.status} message={clearing.message} />
		</div>
	</div>
{/if}

<style>
	.size {
		margin: 0;
		font-size: 0.85rem;
		font-variant-numeric: tabular-nums;
	}
</style>
