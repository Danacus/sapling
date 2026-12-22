import { mount, unmount, untrack } from 'svelte';

import type { WordPosition } from '$lib/reading';

import type { PageBox, PlacedWord } from './printed-page';
import PageOverlay from './PageOverlay.svelte';
import type { PdfView } from './pdf-view.svelte';

export interface OverlayData {
	marks: PlacedWord[];
	unsure: PageBox[];
	/** Every line's box, under `?debug`. */
	debug: PageBox[];
}

const EMPTY: OverlayData = { marks: [], unsure: [], debug: [] };

/**
 * Draws the learner's words on pdf.js's pages. pdf.js empties a page's div on a zoom or redraw,
 * so each overlay has a host that an observer puts back.
 */
export function overlayPages(
	view: PdfView,
	data: () => ReadonlyMap<number, OverlayData>,
	open: () => WordPosition | undefined,
	onpick: (page: number, at: WordPosition) => void
): void {
	const mounted = new Map<number, { host: HTMLElement; remove: () => void }>();

	function add(page: number) {
		const host = document.createElement('div');
		host.style.cssText = 'position:absolute;inset:0;z-index:1;pointer-events:none';
		const overlay = mount(PageOverlay, {
			target: host,
			props: {
				get data() {
					return data().get(page) ?? EMPTY;
				},
				get open() {
					return page === view.page ? open() : undefined;
				},
				onpick: (at: WordPosition) => onpick(page, at)
			}
		});
		mounted.set(page, {
			host,
			remove: () => {
				void unmount(overlay);
				host.remove();
				mounted.delete(page);
			}
		});
	}

	function attach() {
		for (const [page, { host }] of mounted) {
			const div = view.viewer?.getPageView(page - 1)?.div as HTMLElement | undefined;
			if (div && host.parentElement !== div) div.append(host);
		}
	}

	$effect(() => {
		const pages = [...data().keys()];
		if (!view.viewer) return;
		untrack(() => {
			for (const [page, { remove }] of [...mounted]) if (!pages.includes(page)) remove();
			for (const page of pages) if (!mounted.has(page)) add(page);
			attach();
		});
	});

	$effect(() => {
		if (!view.viewer) return;
		const observer = new MutationObserver(attach);
		observer.observe(view.viewer.container, { childList: true, subtree: true });
		return () => {
			observer.disconnect();
			for (const { remove } of [...mounted.values()]) remove();
		};
	});
}
