<script lang="ts">
	import type { Snippet } from 'svelte';

	let { eyebrow, title, children }: { eyebrow: string; title: string; children?: Snippet } =
		$props();
</script>

<header>
	<div>
		<p class="eyebrow">{eyebrow}</p>
		<h2>{title}</h2>
	</div>
	{@render children?.()}
</header>

<style>
	header {
		display: flex;
		align-items: flex-end;
		justify-content: space-between;
		gap: 1rem;
		margin-bottom: 1rem;
	}

	div {
		min-width: 0;
	}

	h2 {
		margin: 0;
		font-size: 1.45rem;
	}

	header > :global(a) {
		flex: 0 0 auto;
		color: var(--primary-strong);
		font-size: 0.8rem;
		text-decoration: none;
	}

	header > :global(a:hover) {
		text-decoration: underline;
	}
</style>
