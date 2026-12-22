import type { PDFViewer } from 'pdfjs-dist/web/pdf_viewer.mjs';
import { untrack } from 'svelte';

import { viewerModule, type ViewerDocument } from '$lib/ocr/pdf';
import { errorMessage } from '$lib/errors';
import { readKey, writeKey } from '$lib/storage';

import { dragToPan, wheelToZoom, ZoomGesture } from './gestures';
import {
	clampPage,
	DEFAULT_ZOOM,
	parsePosition,
	positionKey,
	serializePosition,
	zoomOf,
	zoomStep,
	type Zoom
} from './position';

export class PdfView {
	readonly doc: ViewerDocument;
	page = $state(1);
	zoom = $state<Zoom>(DEFAULT_ZOOM);
	scale = $state(1);
	dragging = $state(false);
	error = $state('');
	/** pdf.js's page list, once built. Raw: a proxy would break its private fields. */
	viewer = $state.raw<PDFViewer>();
	#onleave: () => void;
	#onrescale: () => void;

	/** `onleave` when the current page changes, `onrescale` when every page is redrawn. */
	constructor(
		doc: ViewerDocument,
		file: File,
		{ onleave, onrescale }: { onleave: () => void; onrescale: () => void }
	) {
		this.doc = doc;
		this.#onleave = onleave;
		this.#onrescale = onrescale;
		const key = positionKey(file);
		const start = parsePosition(readKey(key));
		this.page = clampPage(start?.page ?? 1, doc.count);
		this.zoom = start?.zoom ?? DEFAULT_ZOOM;

		// A beat after it settles: a pinch reports dozens of scales a second.
		$effect(() => {
			const position = serializePosition({ page: this.page, zoom: this.zoom });
			const timer = setTimeout(() => writeKey(key, position), 300);
			return () => clearTimeout(timer);
		});
	}

	goTo(page: number): void {
		if (this.viewer) this.viewer.currentPageNumber = clampPage(page, this.doc.count, this.page);
	}

	settleOn(page: number): void {
		const viewer = this.viewer as unknown as { _setCurrentPageNumber(n: number): boolean };
		viewer?._setCurrentPageNumber(page);
		this.#arrive(page);
	}

	setZoom(zoom: Zoom): void {
		if (this.viewer) this.viewer.currentScaleValue = String(zoom);
	}

	stepZoom(direction: 1 | -1): void {
		this.setZoom(zoomStep(this.scale, direction));
	}

	#arrive(page: number): void {
		if (page === this.page) return;
		this.page = page;
		this.#onleave();
	}

	readonly attach = (container: HTMLDivElement) =>
		untrack(() => {
			const abort = new AbortController();
			void this.#build(container, abort.signal).catch((cause) => {
				if (!abort.signal.aborted) this.error = errorMessage(cause, 'Could not show that book.');
			});
			return () => {
				abort.abort();
				this.viewer?.setDocument(null);
				this.viewer = undefined;
			};
		});

	async #build(container: HTMLDivElement, signal: AbortSignal): Promise<void> {
		const kit = await viewerModule();
		if (signal.aborted) return;
		const eventBus = new kit.EventBus();
		// `abortSignal` is read by the constructor but missing from the typings.
		const options: ConstructorParameters<typeof kit.PDFViewer>[0] & { abortSignal: AbortSignal } = {
			container,
			viewer: container.firstElementChild as HTMLDivElement,
			eventBus,
			abortSignal: signal,
			textLayerMode: 0,
			annotationMode: kit.AnnotationMode.DISABLE,
			annotationEditorMode: kit.AnnotationEditorType.DISABLE,
			enableAutoLinking: false
		};
		const viewer = new kit.PDFViewer(options);
		const start = { page: this.page, zoom: this.zoom };
		// Until the pages exist, what pdf.js reports is its own default position.
		let ready = false;
		eventBus.on(
			'pagesinit',
			() => {
				ready = true;
				viewer.currentScaleValue = String(start.zoom);
				viewer.currentPageNumber = start.page;
			},
			{ signal }
		);
		eventBus.on(
			'pagechanging',
			({ pageNumber }: { pageNumber: number }) => {
				if (ready) this.#arrive(pageNumber);
			},
			{ signal }
		);
		eventBus.on(
			'scalechanging',
			({ scale, presetValue }: { scale: number; presetValue?: string }) => {
				if (scale !== this.scale) this.#onrescale();
				this.scale = scale;
				if (ready) this.zoom = zoomOf(scale, presetValue);
			},
			{ signal }
		);
		viewer.setDocument(this.doc.proxy);
		this.viewer = viewer;

		// The border box: a scrollbar appearing after a fit is not a resize.
		let frame = 0;
		const resized = new ResizeObserver(() => {
			cancelAnimationFrame(frame);
			frame = requestAnimationFrame(() => {
				if (ready && typeof this.zoom === 'string') this.setZoom(this.zoom);
			});
		});
		resized.observe(container, { box: 'border-box' });

		const zoom = new ZoomGesture(viewer);
		wheelToZoom(container, zoom, signal);
		dragToPan(container, (dragging) => (this.dragging = dragging), signal);
		const touch = new kit.TouchManager({
			container,
			signal,
			onPinchStart: () => zoom.reset(),
			onPinching: (
				origin: [number, number],
				previous: number,
				distance: number,
				dx: number,
				dy: number
			) => zoom.by(distance / previous, { x: origin[0], y: origin[1] }, [dx, dy]),
			onPanning: (dx: number, dy: number) => viewer.panBy(dx, dy)
		});
		signal.addEventListener('abort', () => {
			resized.disconnect();
			cancelAnimationFrame(frame);
			touch.destroy();
		});
	}
}
