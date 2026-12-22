<script lang="ts">
	import Icon from '$lib/ui/Icon.svelte';

	interface Props {
		label: string;
		accept: string;
		icon: 'upload' | 'video' | 'subtitles';
		disabled?: boolean;
		onchange: (event: Event) => void;
		/** For a caller to empty; no state assignment reaches a file input. */
		input?: HTMLInputElement | null;
	}

	let {
		label,
		accept,
		icon,
		disabled = false,
		onchange,
		input = $bindable(null)
	}: Props = $props();
</script>

<label class="file-btn">
	<input class="file-real" type="file" {accept} {disabled} bind:this={input} {onchange} />
	<Icon name={icon} />
	<span>{label}</span>
</label>

<style>
	.file-btn {
		display: flex;
		align-items: center;
		gap: 0.55rem;
		width: 100%;
		padding: 0.65rem 0.85rem;
		border: 1px dashed var(--border-strong);
		border-radius: var(--radius-sm);
		background: color-mix(in srgb, var(--surface-alt) 55%, transparent);
		color: var(--text-muted);
		font-size: 0.85rem;
		font-weight: 700;
		text-align: left;
		cursor: pointer;
		transition:
			border-color 0.15s ease,
			background 0.15s ease,
			color 0.15s ease;
	}

	.file-btn span {
		min-width: 0;
		overflow-wrap: anywhere;
	}

	/* A label is never `:disabled` itself, only the label of something that is. */
	.file-btn:not(:has(:disabled)):hover {
		border-color: var(--text-muted);
		background: var(--surface-alt);
		color: var(--text);
	}

	.file-btn:has(:disabled) {
		cursor: not-allowed;
		opacity: 0.6;
	}

	.file-btn:focus-within {
		border-color: var(--accent);
		box-shadow: var(--ring);
	}

	/* Hidden from the eye only: `display: none` would drop it from the tab order. */
	.file-real {
		position: absolute;
		width: 1px;
		height: 1px;
		margin: -1px;
		padding: 0;
		overflow: hidden;
		clip-path: inset(50%);
		white-space: nowrap;
	}
</style>
