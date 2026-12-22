<script lang="ts">
	import { dateOf } from '$lib/db/day';
	import type { DeckHistory } from '$lib/types';
	import CardHead from '$lib/ui/CardHead.svelte';

	import { longDay, percent } from './calendar';
	import DeckChart from './DeckChart.svelte';

	let { deck }: { deck: DeckHistory } = $props();

	/** Local midnights in seconds, which is what uPlot's time axis takes. */
	const xs = $derived(deck.due.map((_, index) => dateOf(deck.from, index).getTime() / 1000));
	const last = $derived(deck.due.length - 1);

	let hovered = $state<number | null>(null);
	const at = $derived(hovered ?? last);

	const since = $derived(longDay(deck.from));
	const deckLabel = $derived(
		`Cards in the deck from ${since} to today: ${deck.cards[last]} now, ${deck.mature[last]} of them mature.`
	);
	const dueLabel = $derived(
		`Review backlog from ${since} to today: ${deck.due[last]} due now, at most ${Math.max(...deck.due)}.`
	);
	const deckLines = $derived([
		{ label: 'In the deck', values: deck.cards, token: '--primary', fill: 0.16 },
		{ label: 'Mature', values: deck.mature, token: '--primary', fill: 0.45 }
	]);
	const dueLines = $derived([{ label: 'Due', values: deck.due, token: '--accent', fill: 0.22 }]);
	const onhover = (index: number | null) => (hovered = index);
</script>

<section class="card ll-rise" style:animation-delay="210ms">
	<CardHead eyebrow="Your deck" title="Cards over time">
		<p class="when" aria-live="polite">{at === last ? 'Today' : longDay(deck.from, at)}</p>
	</CardHead>
	<dl>
		<div>
			<dt><i class="due"></i>Due</dt>
			<dd>{deck.due[at]}</dd>
		</div>
		<div>
			<dt><i class="cards"></i>In the deck</dt>
			<dd>{deck.cards[at]}</dd>
		</div>
		<div>
			<dt><i class="mature"></i>Mature</dt>
			<dd>
				{deck.mature[at]}
				{#if deck.cards[at]}<small>{percent(deck.mature[at], deck.cards[at])}%</small>{/if}
			</dd>
		</div>
	</dl>
	<p class="caps">In the deck · mature darker</p>
	<DeckChart
		{xs}
		lines={deckLines}
		label={deckLabel}
		height={150}
		xAxis={false}
		sync="deck"
		{onhover}
	/>
	<p class="caps">Due</p>
	<DeckChart {xs} lines={dueLines} label={dueLabel} height={130} sync="deck" {onhover} />
	<p class="hint">
		Counts at the end of each day. A card joins the deck at its first review and is mature once it
		would hold for a month or more; suspended cards are left out.
	</p>
</section>

<style>
	.when {
		margin: 0;
		color: var(--text-muted);
		font-size: 0.85rem;
		font-weight: 700;
	}

	dl {
		display: grid;
		grid-template-columns: repeat(3, minmax(0, 1fr));
		gap: 0.75rem;
		margin: 0;
	}

	dt {
		display: flex;
		align-items: center;
		gap: 0.35rem;
		color: var(--text-muted);
		font-size: 0.72rem;
		font-weight: 700;
	}

	dd {
		margin: 0.15rem 0 0;
		font-family: var(--font-display);
		font-size: 1.7rem;
		font-variant-numeric: tabular-nums;
		line-height: 1;
	}

	small {
		color: var(--text-muted);
		font-family: var(--font);
		font-size: 0.75rem;
		font-weight: 700;
	}

	i {
		flex: none;
		width: 0.7rem;
		height: 0.7rem;
		border-radius: 3px;
	}

	.due {
		background: var(--accent);
	}

	.cards {
		background: color-mix(in srgb, var(--primary) 30%, var(--surface));
		box-shadow: inset 0 0 0 2px var(--primary);
	}

	.mature {
		background: var(--primary);
	}

	.caps {
		margin: 1rem 0 0.35rem;
	}

	.hint {
		max-width: var(--measure);
	}
</style>
