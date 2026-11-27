/**
 * The shape of the activity calendar, kept pure so the page is only markup.
 *
 * The journal uses one Monday-first month at a time. Everything is built from
 * `YYYY-MM-DD` strings through `$lib/db`'s local-day helpers, so a DST change
 * never moves a cell.
 */
import { localDay } from '$lib/db';
import type { DailyActivity, StudySession } from '$lib/db';

/** The local calendar day after `day` (DST-safe: built from local parts). */
export function nextDay(day: string): string {
	const [year, month, date] = day.split('-').map(Number);
	return localDay(new Date(year, month - 1, date + 1).getTime());
}

/** A stable `YYYY-MM` key for moving through the activity journal month by month. */
export function monthKey(day: string): string {
	return day.slice(0, 7);
}

/** Move a `YYYY-MM` key by whole calendar months, including across year boundaries. */
export function shiftMonth(month: string, offset: number): string {
	const [year, index] = month.split('-').map(Number);
	const date = new Date(year, index - 1 + offset, 1);
	return `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, '0')}`;
}

/**
 * A complete Monday-first calendar page for `month`. Days outside the month
 * are `null`, keeping the familiar weekday columns without making adjacent
 * months look selectable.
 */
export function monthCalendar(month: string): (string | null)[] {
	const [year, index] = month.split('-').map(Number);
	const daysInMonth = new Date(year, index, 0).getDate();
	const leading = (new Date(year, index - 1, 1).getDay() + 6) % 7;
	const cells: (string | null)[] = Array.from({ length: leading }, () => null);

	for (let date = 1; date <= daysInMonth; date++) {
		cells.push(`${month}-${String(date).padStart(2, '0')}`);
	}
	while (cells.length % 7 !== 0) cells.push(null);
	return cells;
}

/**
 * How much happened that day, for the shade of a cell. Every row of work
 * counts once — an answer, a word reviewed, a word looked up, a word added —
 * and a drill therefore weighs about twice what its answers alone would, on
 * every day alike. The shade is relative to the busiest day on screen, so a
 * uniform weighting changes nothing about which days stand out.
 */
export function activityOf(day: DailyActivity | undefined): number {
	if (!day) return 0;
	return day.count + day.reviewed + day.lookups + day.added;
}

/** Five shades: 0 is nothing; 1..4 is the quarter of the busiest day a cell reaches. */
export function shadeOf(value: number, peak: number): 0 | 1 | 2 | 3 | 4 {
	if (value <= 0 || peak <= 0) return 0;
	return Math.min(4, Math.max(1, Math.ceil((4 * value) / peak))) as 1 | 2 | 3 | 4;
}

function dayNumber(day: string): number {
	const [year, month, date] = day.split('-').map(Number);
	return Date.UTC(year, month - 1, date) / 86_400_000;
}

/** The longest run of active days, allowing up to two inactive days between them. */
export function longestStreak(days: string[]): number {
	const present = [...new Set(days)].sort((a, b) => a.localeCompare(b));
	let longest = 0;
	let current = 0;
	let previous: string | undefined;
	for (const day of present) {
		const missed = previous ? dayNumber(day) - dayNumber(previous) - 1 : 0;
		current = previous && missed <= 2 ? current + 1 : 1;
		longest = Math.max(longest, current);
		previous = day;
	}
	return longest;
}

/** What each study mode is called in the log. */
export const STUDY_MODES: Record<StudySession['mode'], string> = {
	input: 'Reading & watching',
	output: 'Conversation',
	practice: 'Practice',
	textbook: 'Textbook',
	words: 'Words added',
	writing: 'Characters written',
	review: 'Review'
};

/** The study log of one local day: its hourly sessions, oldest first. */
export function studyOn(sessions: StudySession[], day: string): StudySession[] {
	return sessions
		.filter((session) => localDay(session.at) === day)
		.sort((a, b) => a.at - b.at || a.id.localeCompare(b.id));
}

/** A session's amount: answers for practice, words for words, characters for writing, minutes for the rest. */
export function studyAmount(session: StudySession): string {
	if (session.mode === 'practice')
		return `${session.answers} answer${session.answers === 1 ? '' : 's'}`;
	if (session.mode === 'words') return `${session.words} word${session.words === 1 ? '' : 's'}`;
	if (session.mode === 'writing')
		return `${session.characters} character${session.characters === 1 ? '' : 's'}`;
	return `${session.minutes} min`;
}

/** Minutes of reading, watching, textbooks and conversation across `sessions`, to 0.1. */
export function studyMinutes(sessions: StudySession[]): number {
	return Math.round(sessions.reduce((sum, session) => sum + session.minutes, 0) * 10) / 10;
}
