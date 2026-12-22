import type { PDFViewer } from 'pdfjs-dist/web/pdf_viewer.mjs';

import { accumulateZoom, wheelFactor, zoomOrigin } from './position';

/** A continuous zoom, anchored at a point on screen, fed one small factor at a time. */
export class ZoomGesture {
	#viewer: PDFViewer;
	#pending = 1;

	constructor(viewer: PDFViewer) {
		this.#viewer = viewer;
	}

	reset(): void {
		this.#pending = 1;
	}

	by(factor: number, client: { x: number; y: number }, pan?: [number, number]): void {
		const viewer = this.#viewer;
		const step = accumulateZoom(viewer.currentScale, this.#pending, factor);
		this.#pending = step.pending;
		if (step.scale === undefined) {
			if (pan) viewer.panBy(pan[0], pan[1]);
			return;
		}
		const { container } = viewer;
		viewer.updateScale({
			scaleFactor: step.scale / viewer.currentScale,
			origin: zoomOrigin(client, container.getBoundingClientRect(), {
				left: container.offsetLeft,
				top: container.offsetTop
			}),
			...(pan ? { pan } : {}),
			drawingDelay: 400
		});
	}
}

/** Ctrl/⌘+wheel, and the trackpad pinch browsers report as one, zoom the page and never the app. */
export function wheelToZoom(container: HTMLElement, zoom: ZoomGesture, signal: AbortSignal): void {
	container.addEventListener(
		'wheel',
		(event) => {
			if (!event.ctrlKey && !event.metaKey) return;
			event.preventDefault();
			zoom.by(wheelFactor(event.deltaY, event.deltaMode), { x: event.clientX, y: event.clientY });
		},
		{ passive: false, signal }
	);
}

/** Pans with the mouse. A press on a word is a click, and so is one that barely moves. */
export function dragToPan(
	container: HTMLElement,
	ondrag: (dragging: boolean) => void,
	signal: AbortSignal
): void {
	let press: { id: number; x: number; y: number; left: number; top: number } | undefined;
	let dragging = false;

	container.addEventListener(
		'pointerdown',
		(event) => {
			if (event.pointerType !== 'mouse' || event.button !== 0) return;
			if ((event.target as Element).closest('button')) return;
			press = {
				id: event.pointerId,
				x: event.clientX,
				y: event.clientY,
				left: container.scrollLeft,
				top: container.scrollTop
			};
		},
		{ signal }
	);
	container.addEventListener(
		'pointermove',
		(event) => {
			if (press?.id !== event.pointerId) return;
			const dx = event.clientX - press.x;
			const dy = event.clientY - press.y;
			if (!dragging) {
				if (Math.hypot(dx, dy) < 4) return;
				dragging = true;
				container.setPointerCapture(press.id);
				ondrag(true);
			}
			container.scrollLeft = press.left - dx;
			container.scrollTop = press.top - dy;
		},
		{ signal }
	);
	const release = (event: PointerEvent) => {
		if (press?.id !== event.pointerId) return;
		press = undefined;
		if (!dragging) return;
		dragging = false;
		ondrag(false);
	};
	container.addEventListener('pointerup', release, { signal });
	container.addEventListener('pointercancel', release, { signal });
}
