<script lang="ts">
	import type { Snippet } from 'svelte';

	import BackLink from './BackLink.svelte';

	let {
		title,
		eyebrow = 'Sapling',
		back,
		children
	}: {
		title: string;
		eyebrow?: string;
		/** Left out only by the primary destinations in the navigation. */
		back?: { href: string; label: string };
		children?: Snippet;
	} = $props();
</script>

<header class="topbar ll-rise">
	{#if back}<BackLink {...back} />{/if}
	<div class="identity">
		<p class="eyebrow">{eyebrow}</p>
		<h1>{title}</h1>
	</div>
	{@render children?.()}
</header>

<style>
	.topbar {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: 0.75rem;
	}

	.identity {
		flex: 1;
		min-width: 0;
	}

	h1 {
		margin: 0;
		font-size: 1.55rem;
		line-height: 1.1;
		overflow-wrap: anywhere;
	}
</style>
