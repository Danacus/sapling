<script lang="ts">
	import type { Snippet } from 'svelte';

	import Icon from '$lib/ui/Icon.svelte';

	let { href, children }: { href: string; children: Snippet } = $props();
</script>

<a {href}>{@render children()} <Icon name="arrow" size="0.95rem" /></a>

<style>
	a {
		display: inline-flex;
		align-items: center;
		gap: 0.3rem;
		color: var(--primary-strong);
		font-size: 0.85rem;
		text-decoration: none;
	}

	a:hover {
		text-decoration: underline;
	}
</style>
