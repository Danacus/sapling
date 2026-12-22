<script lang="ts">
	import IconButton from '$lib/ui/IconButton.svelte';

	import type { PdfView } from './pdf-view.svelte';
	import { parseZoom, ZOOM_PRESETS, zoomChoice, zoomLabel } from './position';

	let { view }: { view: PdfView } = $props();

	const choice = $derived(zoomChoice(view.zoom));

	function choose(event: Event) {
		const zoom = parseZoom((event.currentTarget as HTMLSelectElement).value);
		if (zoom !== undefined) view.setZoom(zoom);
	}
</script>

<div role="group" aria-label="Zoom">
	<IconButton
		icon="minus"
		label="Zoom out"
		title="Zoom out (−)"
		onclick={() => view.stepZoom(-1)}
	/>
	<select aria-label="Zoom" value={choice} onchange={choose}>
		{#each ZOOM_PRESETS as { zoom, label } (zoom)}
			<option value={String(zoom)}>{label}</option>
		{/each}
		{#if choice === 'custom'}
			<option value="custom" disabled>{zoomLabel(view.scale)}</option>
		{/if}
	</select>
	<IconButton icon="plus" label="Zoom in" title="Zoom in (+)" onclick={() => view.stepZoom(1)} />
</div>

<style>
	div {
		display: flex;
		align-items: center;
		gap: 0.15rem;
	}

	select {
		height: 2.25rem;
		min-width: 6.5rem;
		padding: 0 0.5rem;
		border: 1px solid var(--border);
		border-radius: var(--radius-sm);
		background: var(--surface);
		color: var(--text);
		font: inherit;
		font-size: 0.88rem;
		font-variant-numeric: tabular-nums;
		cursor: pointer;
	}

	select:focus-visible {
		outline: none;
		box-shadow: var(--ring);
	}
</style>
