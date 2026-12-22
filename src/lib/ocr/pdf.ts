/** A PDF as pages OCR can read, and the text the PDF itself holds in the shape OCR answers. */
import type { PDFDocumentProxy, PDFPageProxy } from 'pdfjs-dist';

import type { OcrLine, Raster } from './pipeline';

/** The long side a page is read at: what OCR is tuned for, whatever the zoom. */
const LONG_SIDE = 1800;

export interface ViewerPage {
	raster: Raster;
	/** pdf.js's text, empty for a PDF whose text is drawn, not encoded. */
	textLines: OcrLine[];
}

/** The long side a thumbnail is drawn at: a rail of nearby pages, not reading. */
const THUMB_SIDE = 160;

export interface ViewerDocument {
	/** The document itself, for `PDFViewer.setDocument`: one load, two readers. */
	proxy: PDFDocumentProxy;
	count: number;
	page(n: number): Promise<ViewerPage>;
	thumbnail(n: number): Promise<string>;
	close(): void;
}

/** The page on a white canvas, scaled by what `scaleFor` answers for its long side. */
async function draw(page: PDFPageProxy, scaleFor: (longSide: number) => number) {
	const { width, height } = page.getViewport({ scale: 1 });
	const viewport = page.getViewport({ scale: scaleFor(Math.max(width, height)) });
	const canvas = document.createElement('canvas');
	canvas.width = Math.max(1, Math.round(viewport.width));
	canvas.height = Math.max(1, Math.round(viewport.height));
	const context = canvas.getContext('2d')!;
	context.fillStyle = '#fff';
	context.fillRect(0, 0, canvas.width, canvas.height);
	await page.render({ canvas, canvasContext: context, viewport }).promise;
	return { canvas, viewport };
}

function rasterOf(canvas: HTMLCanvasElement): Raster {
	const context = canvas.getContext('2d')!;
	const image = context.getImageData(0, 0, canvas.width, canvas.height);
	return { data: image.data, width: image.width, height: image.height };
}

function blobUrl(canvas: HTMLCanvasElement): Promise<string> {
	return new Promise((resolve, reject) =>
		canvas.toBlob(
			(blob) => (blob ? resolve(URL.createObjectURL(blob)) : reject(new Error('No page image.'))),
			'image/jpeg',
			0.9
		)
	);
}

interface TextItemLike {
	str: string;
	transform: number[];
	width: number;
	hasEOL?: boolean;
}

/**
 * pdf.js items on one baseline joined into lines, with characters spaced evenly: an underline
 * only needs to be close.
 */
export function linesOfItems(
	items: TextItemLike[],
	toViewport: (m: number[]) => number[],
	scale: number
): OcrLine[] {
	const lines: (OcrLine & { baseline: number; size: number })[] = [];
	for (const item of items) {
		if (!item.str) continue;
		const m = toViewport(item.transform);
		const size = Math.hypot(m[2], m[3]);
		const x = m[4];
		const baseline = m[5];
		const width = item.width * scale;
		if (size <= 0 || width <= 0) continue;
		const last = lines.at(-1);
		const right = last ? last.box.x + last.box.w : 0;
		const continues =
			last &&
			Math.abs(last.baseline - baseline) < Math.min(size, last.size) / 2 &&
			x > right - size / 2;
		let line = last;
		if (!continues || !line) {
			line = {
				text: '',
				box: { x, y: baseline - size * 0.95, w: 0, h: size * 1.2 },
				edges: [x],
				score: 1,
				baseline,
				size
			};
			lines.push(line);
		} else if (x - right > size / 4 && !/\s$/.test(line.text) && !/^\s/.test(item.str)) {
			line.text += ' ';
			line.edges.push(x);
		}
		const step = width / item.str.length;
		for (let i = 0; i < item.str.length; i++) {
			line.text += item.str[i];
			line.edges.push(x + step * (i + 1));
		}
		line.box.w = x + width - line.box.x;
		line.box.y = Math.min(line.box.y, baseline - size * 0.95);
	}
	return lines
		.filter((line) => line.text.trim())
		.map(({ text, box, edges, score }) => ({ text, box, edges, score }));
}

let loaded: Promise<typeof import('pdfjs-dist')> | undefined;

function pdfjsModule() {
	return (loaded ??= (async () => {
		await import('./stream-iterator');
		const pdfjs = await import('pdfjs-dist');
		pdfjs.GlobalWorkerOptions.workerPort = new Worker(new URL('./pdf.worker.ts', import.meta.url), {
			type: 'module'
		});
		return pdfjs;
	})());
}

/** The viewer reads the API from `globalThis.pdfjsLib`, so it is only imported after pdf.js. */
export async function viewerModule() {
	const pdfjs = await pdfjsModule();
	const viewer = await import('pdfjs-dist/web/pdf_viewer.mjs');
	return {
		...viewer,
		AnnotationMode: pdfjs.AnnotationMode,
		AnnotationEditorType: pdfjs.AnnotationEditorType,
		TouchManager: pdfjs.TouchManager
	};
}

export async function openPdf(file: File): Promise<ViewerDocument> {
	const pdfjs = await pdfjsModule();
	const doc = await pdfjs.getDocument({
		data: new Uint8Array(await file.arrayBuffer()),
		// The JBIG2 and JPEG 2000 decoders, which scans are often encoded in: from
		// the CDN at the installed version, as ONNX Runtime's wasm is.
		wasmUrl: `https://cdn.jsdelivr.net/npm/pdfjs-dist@${pdfjs.version}/wasm/`
	}).promise;
	return {
		proxy: doc,
		count: doc.numPages,
		async page(n) {
			const page = await doc.getPage(n);
			const { canvas, viewport } = await draw(page, (long) =>
				Math.min(4, Math.max(1, LONG_SIDE / long))
			);
			const content = await page.getTextContent();
			const items = content.items.flatMap((item) => ('str' in item ? [item as TextItemLike] : []));
			const textLines = linesOfItems(
				items,
				(m) => pdfjs.Util.transform(viewport.transform, m),
				viewport.scale
			);
			// No `page.cleanup()`: the viewer is drawing the same page proxy.
			return { raster: rasterOf(canvas), textLines };
		},
		async thumbnail(n) {
			const page = await doc.getPage(n);
			const { canvas } = await draw(page, (long) => THUMB_SIDE / long);
			return blobUrl(canvas);
		},
		close() {
			void doc.loadingTask.destroy();
		}
	};
}

export function isPdf(file: File): boolean {
	return file.type === 'application/pdf' || /\.pdf$/i.test(file.name);
}
