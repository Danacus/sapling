/** The calendar the core is lent: it has no time zone of its own. */

export function localDay(at: number): string {
	const date = new Date(at);
	const month = `${date.getMonth() + 1}`.padStart(2, '0');
	const day = `${date.getDate()}`.padStart(2, '0');
	return `${date.getFullYear()}-${month}-${day}`;
}

/** When the local hour holding `at` began; not a UTC hour in a half-hour zone. */
export function localHour(at: number): number {
	const date = new Date(at);
	date.setMinutes(0, 0, 0);
	return date.getTime();
}

export function dateOf(day: string, offset = 0): Date {
	const [year, month, date] = day.split('-').map(Number);
	return new Date(year, month - 1, date + offset);
}
