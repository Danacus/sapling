<script lang="ts">
	import Icon from '$lib/ui/Icon.svelte';

	let { onchange }: { onchange: (event: Event) => void } = $props();
</script>

<label title="Open another PDF">
	<input type="file" accept="application/pdf" aria-label="Open another PDF" {onchange} />
	<Icon name="open" />
</label>

<style>
	label {
		position: relative;
		display: grid;
		place-items: center;
		flex: none;
		width: 2.5rem;
		height: 2.5rem;
		border: 1px solid var(--border);
		border-radius: var(--radius);
		background: var(--surface);
		cursor: pointer;
	}

	label:hover {
		border-color: var(--border-strong);
		background: var(--surface-alt);
	}

	label:focus-within {
		box-shadow: var(--ring);
	}

	input {
		position: absolute;
		width: 1px;
		height: 1px;
		opacity: 0;
	}
</style>
