import { dateOf } from '$lib/db/day';
import type { StudySession } from '$lib/types';

export const monthOf = (day: string) => day.slice(0, 7);

export function shiftMonth(month: string, offset: number): string {
	const [year, index] = month.split('-').map(Number);
	const date = new Date(year, index - 1 + offset, 1);
	return `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, '0')}`;
}

/** A month's days in Monday-first weeks, `null` where another month's would be. */
export function monthCalendar(month: string): (string | null)[] {
	const [year, index] = month.split('-').map(Number);
	const daysInMonth = new Date(year, index, 0).getDate();
	const leading = (dateOf(`${month}-01`).getDay() + 6) % 7;
	const cells: (string | null)[] = Array.from({ length: leading }, () => null);
	for (let date = 1; date <= daysInMonth; date++) {
		cells.push(`${month}-${String(date).padStart(2, '0')}`);
	}
	while (cells.length % 7 !== 0) cells.push(null);
	return cells;
}

const monthYear = new Intl.DateTimeFormat(undefined, { month: 'long', year: 'numeric' });
export const monthTitle = (month: string) => monthYear.format(dateOf(`${month}-01`));

const longDate = new Intl.DateTimeFormat(undefined, {
	weekday: 'long',
	day: 'numeric',
	month: 'long'
});
export const longDay = (day: string, offset = 0) => longDate.format(dateOf(day, offset));

export const percent = (part: number, whole: number) =>
	whole === 0 ? 0 : Math.round((part / whole) * 100);

export const STUDY_MODES: Record<StudySession['mode'], string> = {
	input: 'Reading & watching',
	output: 'Conversation',
	practice: 'Practice',
	textbook: 'Textbook',
	words: 'Words added',
	writing: 'Characters written',
	review: 'Review'
};

const plural = (count: number, noun: string) => `${count} ${noun}${count === 1 ? '' : 's'}`;

/** What a session is measured in: its count for counted modes, else its minutes. */
export function studyAmount(session: StudySession): string {
	switch (session.mode) {
		case 'practice':
			return plural(session.answers, 'answer');
		case 'words':
			return plural(session.words, 'word');
		case 'writing':
			return plural(session.characters, 'character');
		default:
			return `${session.minutes} min`;
	}
}
