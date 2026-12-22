<script lang="ts">
	import PageTurner from './PageTurner.svelte';
	import type { PdfView } from './pdf-view.svelte';

	interface Props {
		view: PdfView;
		asLines: boolean;
		missing?: number;
		listing: boolean;
		onwords: () => void;
	}

	let { view, asLines = $bindable(), missing, listing, onwords }: Props = $props();
</script>

<div class="bar">
	<PageTurner {view} />
	<div class="segmented" role="group" aria-label="View">
		<button type="button" aria-pressed={!asLines} onclick={() => (asLines = false)}>Page</button>
		<button type="button" aria-pressed={asLines} onclick={() => (asLines = true)}>Lines</button>
	</div>
	<button type="button" class="btn btn-primary" aria-expanded={listing} onclick={onwords}>
		Words · {missing ?? '…'}
	</button>
</div>

<style>
	.bar {
		display: flex;
		flex: none;
		align-items: center;
		gap: 0.4rem;
		margin-inline: calc(-1 * var(--gutter));
		padding: 0.5rem var(--gutter) calc(0.5rem + env(safe-area-inset-bottom));
		border-top: 1px solid var(--border);
		background: var(--surface);
	}

	.segmented {
		display: flex;
		flex: none;
		overflow: hidden;
		border: 1px solid var(--border);
		border-radius: var(--radius);
	}

	.segmented button {
		min-height: 2.75rem;
		padding: 0 0.55rem;
		border: 0;
		background: transparent;
		color: var(--text);
		font: inherit;
		font-size: 0.88rem;
		font-weight: 700;
		cursor: pointer;
	}

	.segmented button[aria-pressed='true'] {
		background: var(--text);
		color: var(--surface);
	}

	.segmented button:focus-visible {
		outline: none;
		box-shadow: inset var(--ring);
	}

	.btn {
		flex: 1;
		min-height: 2.75rem;
		padding-inline: 0.4rem;
		white-space: nowrap;
	}
</style>
