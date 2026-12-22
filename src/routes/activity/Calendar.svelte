<script lang="ts">
	import type { ActivityDay } from '$lib/types';
	import CardHead from '$lib/ui/CardHead.svelte';
	import IconButton from '$lib/ui/IconButton.svelte';

	import { longDay, monthCalendar, monthOf, monthTitle, shiftMonth } from './calendar';
	import DayDetail from './DayDetail.svelte';

	let {
		days,
		today,
		selected,
		onselect
	}: {
		days: ActivityDay[];
		today: string;
		selected: string;
		onselect: (day: string) => void;
	} = $props();

	const month = $derived(monthOf(selected));
	const isCurrentMonth = $derived(month === monthOf(today));
	const byDay = $derived(new Map(days.map((entry) => [entry.day, entry])));

	// 2024 began on a Monday.
	const weekdays = Array.from({ length: 7 }, (_, index) =>
		new Date(2024, 0, 1 + index).toLocaleDateString(undefined, { weekday: 'short' })
	);

	/** Opens on the month's last active day, or its first. */
	function openMonth(offset: number) {
		const next = shiftMonth(month, offset);
		const active = days.filter((entry) => entry.total > 0 && monthOf(entry.day) === next);
		onselect(active.at(-1)?.day ?? `${next}-01`);
	}

	function describe(day: string): string {
		const entry = byDay.get(day);
		if (!entry?.total) return `${longDay(day)}: no activity`;
		const { answers, reviewed, added } = entry;
		return `${longDay(day)}: ${answers} answers, ${reviewed} cards reviewed, ${added} words added`;
	}
</script>

<section class="card ll-rise" style:animation-delay="120ms">
	<CardHead eyebrow="Month in view" title={monthTitle(month)}>
		<div class="nav">
			{#if !isCurrentMonth}
				<button type="button" class="btn btn-ghost btn-small" onclick={() => onselect(today)}>
					Today
				</button>
			{/if}
			<IconButton icon="back" label="Previous month" framed onclick={() => openMonth(-1)} />
			<IconButton
				icon="chevron"
				label="Next month"
				framed
				disabled={isCurrentMonth}
				onclick={() => openMonth(1)}
			/>
		</div>
	</CardHead>

	<div class="layout">
		<div>
			<div class="week" aria-hidden="true">
				{#each weekdays as weekday (weekday)}<span class="caps">{weekday}</span>{/each}
			</div>
			<div class="week" role="group" aria-label={monthTitle(month)}>
				{#each monthCalendar(month) as day, index (day ?? index)}
					{#if day}
						{@const entry = byDay.get(day)}
						<button
							type="button"
							class="day shade-{entry?.shade ?? 0}"
							class:today={day === today}
							disabled={day > today}
							aria-label={describe(day)}
							aria-pressed={day === selected}
							onclick={() => onselect(day)}
						>
							<span>{Number(day.slice(-2))}</span>
							{#if entry?.total}<small>{entry.total}</small>{/if}
						</button>
					{:else}
						<span></span>
					{/if}
				{/each}
			</div>
			<div class="key" aria-hidden="true">
				Quiet
				{#each [1, 2, 3, 4] as shade (shade)}<i class="shade-{shade}"></i>{/each}
				Full
			</div>
		</div>
		<DayDetail title={selected === today ? 'Today' : longDay(selected)} day={byDay.get(selected)} />
	</div>
</section>

<style>
	.nav {
		display: flex;
		align-items: center;
		gap: 0.35rem;
	}

	.layout {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: 1.25rem;
	}

	.week {
		display: grid;
		grid-template-columns: repeat(7, minmax(0, 1fr));
		gap: 0.25rem;
	}

	.week .caps {
		margin-bottom: 0.4rem;
		overflow: hidden;
		text-align: center;
	}

	.day {
		display: flex;
		flex-direction: column;
		align-items: flex-start;
		justify-content: space-between;
		min-width: 0;
		aspect-ratio: 1;
		padding: 0.32rem;
		border: 1px solid transparent;
		border-radius: clamp(5px, 1vw, 10px);
		color: var(--text);
		font: inherit;
		font-size: 0.78rem;
		font-weight: 700;
		line-height: 1;
		cursor: pointer;
	}

	.day small {
		align-self: flex-end;
		font-size: 0.65rem;
		opacity: 0.8;
	}

	.day:hover:not(:disabled) {
		border-color: var(--border-strong);
	}

	.day:disabled {
		opacity: 0.28;
		cursor: default;
	}

	.shade-0 {
		border-color: color-mix(in srgb, var(--border) 75%, transparent);
		background: transparent;
	}

	.shade-1 {
		background: color-mix(in srgb, var(--primary) 24%, var(--surface-alt));
	}

	.shade-2 {
		background: color-mix(in srgb, var(--primary) 43%, var(--surface-alt));
	}

	.shade-3 {
		background: color-mix(in srgb, var(--primary) 65%, var(--surface));
	}

	.shade-4 {
		background: var(--primary);
		color: var(--text-inverse);
	}

	.day.today {
		border-color: var(--accent);
	}

	.day[aria-pressed='true'] {
		box-shadow: 0 0 0 3px var(--accent);
	}

	.key {
		display: flex;
		align-items: center;
		justify-content: flex-end;
		gap: 0.3rem;
		margin-top: 0.7rem;
		color: var(--text-muted);
		font-size: 0.68rem;
		font-weight: 700;
	}

	.key i {
		width: 0.8rem;
		height: 0.8rem;
		border-radius: 3px;
	}

	@media (min-width: 48rem) {
		.layout {
			grid-template-columns: minmax(0, 2.2fr) minmax(14rem, 1fr);
		}

		.day {
			padding: 0.45rem;
			font-size: 0.9rem;
		}
	}
</style>
