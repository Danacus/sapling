/**
 * The deck's history as chart data. The core answers only the days a count
 * moved; the charts want every day from the first to today, each holding the
 * last values seen, with x in seconds at local midnight (uPlot's axis).
 */
import type { DeckDay } from '$lib/db';
import { nextDay } from './calendar';

/** Parallel arrays, one entry per local day: the end-of-day counts. */
export type DeckSeries = {
	xs: number[];
	due: number[];
	cards: number[];
	mature: number[];
};

function secondsOf(day: string): number {
	const [year, month, date] = day.split('-').map(Number);
	return new Date(year, month - 1, date).getTime() / 1000;
}

/** One point per local day from the first row to `today`, each the end-of-day counts. */
export function deckSeries(rows: DeckDay[], today: string): DeckSeries {
	const series: DeckSeries = { xs: [], due: [], cards: [], mature: [] };
	if (rows.length === 0 || rows[0].day > today) return series;
	let next = 0;
	let last = { due: 0, cards: 0, mature: 0 };
	for (let day = rows[0].day; day <= today; day = nextDay(day)) {
		while (next < rows.length && rows[next].day <= day) last = rows[next++];
		series.xs.push(secondsOf(day));
		series.due.push(last.due);
		series.cards.push(last.cards);
		series.mature.push(last.mature);
	}
	return series;
}
