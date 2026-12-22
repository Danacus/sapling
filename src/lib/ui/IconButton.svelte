<script lang="ts">
	import type { HTMLButtonAttributes } from 'svelte/elements';

	import Icon from './Icon.svelte';
	import type { IconName } from './icons';

	interface Props extends HTMLButtonAttributes {
		icon: IconName;
		label: string;
		/** Draws the frame at rest, not only on hover. */
		framed?: boolean;
		/** A full touch target. */
		large?: boolean;
	}

	let { icon, label, framed = false, large = false, ...rest }: Props = $props();
</script>

<button type="button" class="icon-button" class:framed class:large aria-label={label} {...rest}>
	<Icon name={icon} size={large ? undefined : '1.1rem'} />
</button>

<style>
	.icon-button {
		display: inline-grid;
		place-items: center;
		flex: 0 0 auto;
		width: 2.25rem;
		height: 2.25rem;
		padding: 0;
		border: 1px solid transparent;
		border-radius: var(--radius-sm);
		background: none;
		color: var(--text-muted);
		cursor: pointer;
	}

	.framed {
		border-color: var(--border-strong);
		background: var(--surface);
	}

	.large {
		width: 2.75rem;
		height: 2.75rem;
		color: var(--text);
	}

	.icon-button:hover:not(:disabled) {
		border-color: var(--border);
		background: var(--surface-alt);
		color: var(--text);
	}

	.icon-button[aria-pressed='true'] {
		border-color: var(--primary);
		background: var(--primary-soft);
		color: var(--primary-strong);
	}

	.icon-button:disabled {
		opacity: 0.5;
		cursor: not-allowed;
	}
</style>
