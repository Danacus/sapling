/**
 * The review backlog as chart data. The core answers only the days the count
 * moved; the chart wants every day from the first to today, each holding the
 * last value seen, as uPlot's `[xs, ys]` with x in seconds at local midnight.
 */
import type { BacklogDay } from '$lib/db';
import { nextDay } from './calendar';

function secondsOf(day: string): number {
	const [year, month, date] = day.split('-').map(Number);
	return new Date(year, month - 1, date).getTime() / 1000;
}

/** One point per local day from the first row to `today`, each the end-of-day backlog. */
export function backlogSeries(rows: BacklogDay[], today: string): [number[], number[]] {
	const xs: number[] = [];
	const ys: number[] = [];
	if (rows.length === 0 || rows[0].day > today) return [xs, ys];
	let next = 0;
	let due = 0;
	for (let day = rows[0].day; day <= today; day = nextDay(day)) {
		while (next < rows.length && rows[next].day <= day) due = rows[next++].due;
		xs.push(secondsOf(day));
		ys.push(due);
	}
	return [xs, ys];
}
