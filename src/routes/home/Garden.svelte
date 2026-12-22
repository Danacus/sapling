<script lang="ts">
	import type { Garden } from '$lib/types';
	import CardHead from '$lib/ui/CardHead.svelte';

	let { garden }: { garden: Garden } = $props();

	const beds = $derived([
		{ label: 'sprouting', count: garden.new, color: 'var(--amber)' },
		{ label: 'growing', count: garden.young, color: 'var(--primary)' },
		{ label: 'rooted', count: garden.solid, color: 'var(--primary-strong)' }
	]);
</script>

<section class="card ll-rise" style:animation-delay="190ms">
	<CardHead eyebrow="Your collection" title="Garden">
		<a href="/words">View all</a>
	</CardHead>
	<p class="total">{garden.words}<span class="caps">word{garden.words === 1 ? '' : 's'}</span></p>
	<div class="beds" aria-hidden="true">
		{#each beds as bed (bed.label)}
			{#if bed.count > 0}
				<span style:flex-grow={bed.count} style:background={bed.color}></span>
			{/if}
		{/each}
	</div>
	<ul>
		{#each beds as bed (bed.label)}
			<li><i style:background={bed.color}></i><strong>{bed.count}</strong> {bed.label}</li>
		{/each}
	</ul>
</section>

<style>
	.total {
		display: flex;
		align-items: baseline;
		gap: 0.4rem;
		margin: 0.25rem 0 1rem;
		font-family: var(--font-display);
		font-size: 2.5rem;
		font-weight: 700;
		line-height: 1;
	}

	.caps {
		font-family: var(--font);
	}

	.beds {
		display: flex;
		gap: 3px;
		height: 0.65rem;
		overflow: hidden;
		border-radius: 999px;
		background: var(--surface-alt);
	}

	.beds span {
		min-width: 0.3rem;
	}

	ul {
		display: flex;
		flex-wrap: wrap;
		gap: 0.6rem 1rem;
		margin: 0.85rem 0 0;
		padding: 0;
		color: var(--text-muted);
		font-size: 0.75rem;
		list-style: none;
	}

	li {
		display: flex;
		align-items: center;
		gap: 0.3rem;
	}

	li strong {
		color: var(--text);
	}

	i {
		width: 0.48rem;
		height: 0.48rem;
		border-radius: 50%;
	}
</style>
