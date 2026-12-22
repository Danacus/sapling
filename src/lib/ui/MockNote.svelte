<!-- Said where a page would ask a model and there is no API key. -->
<script lang="ts">
	import type { Snippet } from 'svelte';

	import { isMockMode } from '$lib/llm';

	import Icon from './Icon.svelte';

	let { children }: { children: Snippet } = $props();
</script>

{#if isMockMode()}
	<p>
		<Icon name="exclamation" size="1.05rem" />
		<span>{@render children()}</span>
	</p>
{/if}

<style>
	p {
		display: flex;
		align-items: flex-start;
		gap: 0.5rem;
		flex: 0 0 auto;
		max-width: var(--measure);
		margin: 0;
		padding: 0.6rem 0.75rem;
		border: 1px dashed color-mix(in srgb, var(--accent) 45%, var(--border-strong));
		border-radius: var(--radius-sm);
		background: color-mix(in srgb, var(--accent-soft) 70%, transparent);
		font-size: 0.82rem;
		line-height: 1.4;
	}
</style>
