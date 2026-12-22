<script lang="ts">
	import IconButton from '$lib/ui/IconButton.svelte';

	import type { PdfView } from './pdf-view.svelte';

	let { view }: { view: PdfView } = $props();

	function commit(event: Event) {
		const input = event.currentTarget as HTMLInputElement;
		view.goTo(Number(input.value));
		// What was typed may have been clamped back to the page it was on.
		input.value = String(view.page);
	}
</script>

<nav aria-label="Pages">
	<IconButton
		icon="prev"
		label="Previous page"
		disabled={view.page <= 1}
		onclick={() => view.goTo(view.page - 1)}
	/>
	<label>
		<input
			type="text"
			inputmode="numeric"
			aria-label="Page number"
			value={view.page}
			onchange={commit}
		/>
		/ {view.doc.count}
	</label>
	<IconButton
		icon="next"
		label="Next page"
		disabled={view.page >= view.doc.count}
		onclick={() => view.goTo(view.page + 1)}
	/>
</nav>

<style>
	nav,
	label {
		display: flex;
		align-items: center;
		gap: 0.25rem;
	}

	label {
		color: var(--text-muted);
		font-size: 0.9rem;
		font-variant-numeric: tabular-nums;
		white-space: nowrap;
	}

	input {
		width: 2.5rem;
		height: 2.25rem;
		border: 1px solid var(--border);
		border-radius: var(--radius-sm);
		background: var(--surface);
		color: var(--text);
		font: inherit;
		font-weight: 700;
		text-align: center;
	}

	input:focus-visible {
		outline: none;
		box-shadow: var(--ring);
	}
</style>
