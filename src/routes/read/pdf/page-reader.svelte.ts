import { untrack } from 'svelte';
import { SvelteMap } from 'svelte/reactivity';

import { modelSet, ocrPage, scriptFor, type OcrLine } from '$lib/ocr';
import type { ViewerDocument, ViewerPage } from '$lib/ocr/pdf';
import { getOcrModelSize } from '$lib/prefs';
import { errorMessage } from '$lib/errors';

import { foldProgress, NO_STEPS, textLinesOf, type ReadingSteps } from './printed-page';

interface PageText {
	lines: OcrLine[];
	/** The raster the lines were measured on. */
	size: { width: number; height: number };
}

/** Model sets that have read a page this session: the worker holds them warm. */
const warm = new Set<string>();

/** A text layer worth trusting: some letters, not just page numbers. */
function hasText(page: ViewerPage): boolean {
	return page.textLines.reduce((n, line) => n + line.text.trim().length, 0) >= 20;
}

/**
 * Each page's text, for this open only: the PDF's own, else OCR on the device.
 * The current page is read, then the next one ahead, one at a time.
 */
export class PageReader {
	readonly texts = new SvelteMap<number, PageText>();
	readonly errors = new SvelteMap<number, string>();
	reading = $state<number>();
	steps = $state.raw<ReadingSteps>(NO_STEPS);
	modelsReady = $state(false);
	#doc: ViewerDocument;
	#models;
	#wanted: number[] = [];
	#busy = false;

	constructor(doc: ViewerDocument, page: () => number, lang: string | undefined) {
		this.#doc = doc;
		this.#models = modelSet(scriptFor(lang), getOcrModelSize());
		$effect(() => {
			const current = page();
			untrack(() => {
				this.errors.delete(current);
				this.#wanted = [current, current + 1].filter((n) => n <= doc.count);
				void this.#run();
			});
			return () => {
				this.#wanted = [];
			};
		});
	}

	async #run(): Promise<void> {
		if (this.#busy) return;
		this.#busy = true;
		// Asked again each time, so flicking through a book reads only where it stops.
		const next = () => this.#wanted.find((n) => !this.texts.has(n) && !this.errors.has(n));
		for (let n = next(); n !== undefined; n = next()) {
			try {
				await this.#read(n);
			} catch (cause) {
				this.errors.set(n, errorMessage(cause, 'That page could not be read.'));
			}
		}
		this.#busy = false;
	}

	async #read(n: number): Promise<void> {
		const page = await this.#doc.page(n);
		const size = { width: page.raster.width, height: page.raster.height };
		if (hasText(page)) {
			this.texts.set(n, { lines: page.textLines, size });
			return;
		}
		if (!this.#wanted.includes(n)) return;
		this.reading = n;
		this.steps = NO_STEPS;
		this.modelsReady = warm.has(this.#models.id);
		try {
			const { lines } = await ocrPage(page.raster, this.#models, (progress) => {
				this.steps = foldProgress(this.steps, progress);
			});
			warm.add(this.#models.id);
			this.texts.set(n, { lines: textLinesOf(lines), size });
		} finally {
			this.reading = undefined;
		}
	}
}
