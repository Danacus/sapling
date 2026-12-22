<script lang="ts">
	import IconButton from '$lib/ui/IconButton.svelte';
	import type { Snippet } from 'svelte';

	interface Props {
		title?: string;
		onclose?: () => void;
		children: Snippet;
	}

	let { title, onclose, children }: Props = $props();
</script>

<div class="panel">
	{#if title}
		<div class="head">
			<p>{title}</p>
			{#if onclose}<IconButton icon="close" label="Close" onclick={onclose} />{/if}
		</div>
	{/if}
	{@render children()}
</div>

<style>
	.panel {
		padding: 1rem 1.1rem 1.2rem;
		border: 1px solid var(--border);
		border-radius: var(--radius-lg) var(--radius-lg) 0 0;
		background: var(--surface);
		box-shadow: var(--shadow);
	}

	.head {
		display: flex;
		align-items: flex-start;
		justify-content: space-between;
		gap: 0.5rem;
		margin-bottom: 0.6rem;
	}

	p {
		margin: 0;
		font-family: var(--font-display);
		font-size: 1.15rem;
		font-weight: 700;
		line-height: 1.25;
	}

	@media (min-width: 48rem) {
		.panel {
			border-radius: var(--radius-lg);
		}
	}
</style>
