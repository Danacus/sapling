<script lang="ts">
	import { dateOf } from '$lib/db/day';
	import type { DayTotal } from '$lib/types';
	import CardHead from '$lib/ui/CardHead.svelte';

	let { week, reviewedToday }: { week: DayTotal[]; reviewedToday: number } = $props();

	const peak = $derived(Math.max(1, ...week.map((day) => day.total)));
	/** Percent of the track, with a floor so one answer still shows. */
	const height = (total: number) => Math.max(18, Math.round((total / peak) * 100));
	const letter = (day: string) => dateOf(day).toLocaleDateString(undefined, { weekday: 'narrow' });
	const label = $derived(
		`Activity over seven days: ${week.map(({ day, total }) => `${day}, ${total}`).join('; ')}`
	);
</script>

<section class="card">
	<CardHead eyebrow="Last seven days" title="Activity">
		<a href="/activity">History</a>
	</CardHead>
	<div class="strip" role="img" aria-label={label}>
		{#each week as { day, total }, index (day)}
			<div class="day" class:today={index === week.length - 1}>
				<div class="track">
					{#if total > 0}
						<span style:height={`${height(total)}%`} style:animation-delay={`${300 + index * 55}ms`}
						></span>
					{/if}
				</div>
				{letter(day)}
			</div>
		{/each}
	</div>
	<p class="hint">
		{reviewedToday > 0
			? `${reviewedToday} reviewed today`
			: week.at(-1)?.total
				? 'Nothing reviewed yet today'
				: 'A quiet day so far'}
	</p>
</section>

<style>
	.strip {
		display: flex;
		height: 6rem;
		gap: 0.35rem;
	}

	.day {
		display: flex;
		flex: 1;
		min-width: 0;
		flex-direction: column;
		align-items: center;
		gap: 0.35rem;
		color: var(--text-muted);
		font-size: 0.8rem;
		font-weight: 600;
	}

	.track {
		display: flex;
		width: 100%;
		flex: 1;
		align-items: flex-end;
		overflow: hidden;
		border-radius: 0 1.1rem 0 0.35rem;
		background: color-mix(in srgb, var(--surface-alt) 60%, transparent);
	}

	.track span {
		width: 100%;
		border-radius: inherit;
		background: var(--primary);
		transform-origin: bottom;
		animation: rise 0.6s var(--ease-out) backwards;
	}

	@keyframes rise {
		from {
			transform: scaleY(0);
		}
	}

	.today {
		color: var(--primary-strong);
	}

	.today .track span {
		background: var(--warn);
	}

	.hint {
		margin-top: 0.75rem;
	}

	@media (prefers-reduced-motion: reduce) {
		.track span {
			animation: none;
		}
	}
</style>
