<script lang="ts">
	import type { ActivityMonth } from '$lib/types';
	import Icon from '$lib/ui/Icon.svelte';
	import type { IconName } from '$lib/ui/icons';

	import { monthTitle, percent } from './calendar';

	let { month, totals }: { month: string; totals: ActivityMonth | undefined } = $props();

	const stats = $derived<{ icon: IconName; count: number; label: string }[]>([
		{ icon: 'cards', count: totals?.reviewed ?? 0, label: 'cards reviewed' },
		{ icon: 'search', count: totals?.lookups ?? 0, label: 'words looked up' },
		{ icon: 'leaf', count: totals?.added ?? 0, label: 'words planted' }
	]);
</script>

<section class="card ll-rise" style:animation-delay="180ms">
	<div>
		<p class="eyebrow">{monthTitle(month)}</p>
		{#if totals}
			<h2>{totals.activeDays} active day{totals.activeDays === 1 ? '' : 's'}</h2>
			{#if totals.answers > 0}
				<p class="hint">
					{totals.answers} answers with {percent(totals.accepted, totals.answers)}% marked right or
					almost right.
				</p>
			{/if}
		{:else}
			<h2>A fresh page</h2>
			<p class="hint">There is no activity recorded in this month yet.</p>
		{/if}
	</div>
	<ul>
		{#each stats as { icon, count, label } (label)}
			<li>
				<span class="mark"><Icon name={icon} /></span>
				<strong>{count}</strong>
				<span>{label}</span>
			</li>
		{/each}
	</ul>
</section>

<style>
	section {
		display: grid;
		gap: 1rem;
	}

	h2 {
		margin-bottom: 0.25rem;
	}

	ul {
		display: grid;
		gap: 0.5rem;
		margin: 0;
		padding: 0;
		list-style: none;
	}

	li {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: 0.15rem 0.5rem;
		padding: 0.75rem;
		border-radius: var(--radius);
		background: var(--surface-alt);
		color: var(--text-muted);
		font-size: 0.75rem;
		font-weight: 700;
	}

	.mark {
		display: grid;
		place-items: center;
		width: 2rem;
		height: 2rem;
		border-radius: 50%;
		background: var(--primary-soft);
		color: var(--primary-strong);
	}

	strong {
		color: var(--text);
		font-family: var(--font-display);
		font-size: 1.35rem;
		line-height: 1;
	}

	@media (min-width: 48rem) {
		section {
			grid-template-columns: minmax(14rem, 1fr) minmax(24rem, 1.4fr);
			align-items: center;
		}

		ul {
			grid-template-columns: repeat(3, minmax(0, 1fr));
		}
	}
</style>
