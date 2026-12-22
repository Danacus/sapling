<script lang="ts">
	import { activity } from '$lib/db';
	import type { Activity } from '$lib/types';
	import { load } from '$lib/ui/load.svelte';
	import Loaded from '$lib/ui/Loaded.svelte';
	import PageHeader from '$lib/ui/PageHeader.svelte';

	import { longDay, monthOf } from './calendar';
	import Calendar from './Calendar.svelte';
	import Deck from './Deck.svelte';
	import MonthSummary from './MonthSummary.svelte';
	import Streaks from './Streaks.svelte';
	import StudyLog from './StudyLog.svelte';

	const history = load(activity, 'Could not load your activity.');

	/** The day in view, and so the month in view; today until one is picked. */
	let picked = $state<string>();

	const dayOf = ({ days }: Activity, day: string) => days.find((entry) => entry.day === day);
</script>

<svelte:head><title>Sapling · Activity</title></svelte:head>

<main class="shell shell-broad shell-page">
	<PageHeader
		title="Activity"
		eyebrow="Your growing rhythm"
		back={{ href: '/', label: 'Back to Today' }}
	/>

	<Loaded from={history}>
		{#snippet children(screen)}
			{@const selected = picked ?? screen.today}
			{@const month = monthOf(selected)}
			<Streaks {screen} />
			<Calendar
				days={screen.days}
				today={screen.today}
				{selected}
				onselect={(day) => (picked = day)}
			/>
			<StudyLog
				title={selected === screen.today ? 'Today' : longDay(selected)}
				day={dayOf(screen, selected)}
			/>
			<MonthSummary {month} totals={screen.months.find((entry) => entry.month === month)} />
			{#if screen.deck}<Deck deck={screen.deck} />{/if}
		{/snippet}
	</Loaded>
</main>

<style>
	main :global(.card) {
		max-width: none;
	}
</style>
