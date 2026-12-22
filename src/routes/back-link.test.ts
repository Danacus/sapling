/**
 * The desktop shell has no back button, so a page without a link strands the learner. Checked
 * on the source: there is no DOM here.
 */

import { readFileSync, readdirSync } from 'node:fs';
import { dirname, join, relative, sep } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';

const ROUTES = dirname(fileURLToPath(import.meta.url));

/** The screens with no way back, each with why nobody is stranded there. */
const NO_PARENT: Record<string, string> = {
	'/': 'the dashboard is the root — there is nothing above it',
	'/explore': 'Explore is a primary destination in the persistent app navigation',
	'/learn': 'Practice is a primary destination in the persistent app navigation',
	'/review': 'Review is a primary destination in the persistent app navigation',
	'/words': 'The Garden is a primary destination in the persistent app navigation',
	'/onboarding':
		'first run, before there is an app to go back to; steps 2+ carry their own in-form Back'
};

/** `src/routes/converse/[id]/+page.svelte` → `/converse/[id]`; the root → `/`. */
function routeOf(file: string): string {
	const dir = relative(ROUTES, dirname(file));
	return dir === '' ? '/' : `/${dir.split(sep).join('/')}`;
}

/** Every `.svelte` file under `src/routes`, deepest last, in a stable order. */
function svelteFiles(dir: string): string[] {
	const found: string[] = [];
	for (const entry of readdirSync(dir, { withFileTypes: true }).sort((a, b) =>
		a.name.localeCompare(b.name)
	)) {
		const path = join(dir, entry.name);
		if (entry.isDirectory()) found.push(...svelteFiles(path));
		else if (entry.name.endsWith('.svelte')) found.push(path);
	}
	return found;
}

const sources = svelteFiles(ROUTES).map((path) => ({
	/** `src/routes`-relative, for messages about files that are not pages. */
	rel: relative(ROUTES, path).split(sep).join('/'),
	route: routeOf(path),
	isPage: path.endsWith(`${sep}+page.svelte`),
	source: readFileSync(path, 'utf8')
}));

const pages = sources.filter((file) => file.isPage);

/** A `BackLink` of its own, or a `PageHeader` given a `back`. */
const hasWayBack = (source: string) =>
	source.includes('$lib/ui/BackLink.svelte') || /<PageHeader\b[^>]*\sback=/.test(source);

describe('every screen has a way back', () => {
	it('finds the route pages at all', () => {
		// A broken walk would make every assertion below vacuously true.
		expect(pages.length).toBeGreaterThan(5);
		expect(pages.map((page) => page.route)).toContain('/learn');
	});

	it('every route page has a way back, or is a listed exception', () => {
		const missing = pages
			.filter((page) => !hasWayBack(page.source))
			.filter((page) => !(page.route in NO_PARENT))
			.map(
				(page) =>
					`${page.route}: render <PageHeader back={{ href, label }} /> or <BackLink /> with a ` +
					`fixed parent, or add it to NO_PARENT with the reason it cannot strand anyone`
			);

		expect(missing).toEqual([]);
	});

	it('lists no exception that is not a real route', () => {
		const routes = new Set(pages.map((page) => page.route));
		const stale = Object.keys(NO_PARENT)
			.filter((route) => !routes.has(route))
			.map((route) => `${route}: no such page — drop it from NO_PARENT`);

		expect(stale).toEqual([]);
	});

	it('lists no exception that has since grown a way back', () => {
		const redundant = pages
			.filter((page) => page.route in NO_PARENT)
			.filter((page) => hasWayBack(page.source))
			.map((page) => `${page.route}: now has a way back — drop its NO_PARENT entry`);

		expect(redundant).toEqual([]);
	});

	it('never navigates back through history', () => {
		const offenders = sources
			.filter((file) => /history\s*\.\s*back\s*\(/.test(file.source))
			.map(
				(file) =>
					`${file.rel}: use <BackLink href="/its-parent" …/>, not history.back() — ` +
					`a deep-linked or reloaded page has no history`
			);

		expect(offenders).toEqual([]);
	});

	it('has no page-local copy of the back control left', () => {
		const offenders = sources
			.filter((file) => file.source.includes('class="back"'))
			.map((file) => `${file.rel}: replace the inline <a class="back"> with <BackLink />`);

		expect(offenders).toEqual([]);
	});
});
