<script lang="ts">
	import type { Snippet } from 'svelte';

	import BackLink from './BackLink.svelte';

	let {
		title,
		eyebrow,
		back,
		children
	}: {
		title: string;
		/** Where this page sits, only when the title does not say. */
		eyebrow?: string;
		/** Left out only by the primary destinations in the navigation. */
		back?: { href: string; label: string };
		children?: Snippet;
	} = $props();
</script>

<header class="topbar" class:primary={!back}>
	{#if back}<BackLink {...back} />{/if}
	<div class="identity">
		{#if eyebrow}<p class="eyebrow">{eyebrow}</p>{/if}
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
		font-size: 1.7rem;
		line-height: 1.05;
		overflow-wrap: anywhere;
	}

	.primary h1 {
		font-size: clamp(2.3rem, 9vw, 3.4rem);
	}
</style>
