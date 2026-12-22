/** A fit pdf.js recomputes from the frame, or a scale (1 is 100%). */
export type Zoom = 'page-fit' | 'page-width' | number;

export const ZOOM_MIN = 0.25;
export const ZOOM_MAX = 5;
export const DEFAULT_ZOOM: Zoom = 'page-fit';

const SCALES = [0.5, 0.75, 1, 1.25, 1.5, 2, 3, 4];

export const ZOOM_PRESETS: readonly { zoom: Zoom; label: string }[] = [
	{ zoom: 'page-fit', label: 'Fit page' },
	{ zoom: 'page-width', label: 'Fit width' },
	...SCALES.map((zoom) => ({ zoom, label: zoomLabel(zoom) }))
];

export function clampPage(value: number, count: number, current = 1): number {
	if (!Number.isFinite(value)) return current;
	return Math.min(Math.max(1, Math.round(value)), Math.max(1, count));
}

export function clampScale(scale: number): number {
	return Math.min(ZOOM_MAX, Math.max(ZOOM_MIN, scale));
}

export function zoomLabel(scale: number): string {
	return `${Math.round(scale * 100)}%`;
}

export function parseZoom(value: unknown): Zoom | undefined {
	if (value === 'page-fit' || value === 'page-width') return value;
	const scale = typeof value === 'string' && value.trim() ? Number(value) : value;
	if (typeof scale !== 'number' || !Number.isFinite(scale) || scale <= 0) return undefined;
	return clampScale(scale);
}

/** What pdf.js reports as the zoom in effect: the fit, which a resize refits, or the scale. */
export function zoomOf(scale: number, preset?: string): Zoom {
	if (preset === 'page-fit' || preset === 'page-width') return preset;
	return Math.round(scale * 100) / 100;
}

export function zoomChoice(zoom: Zoom): string {
	return typeof zoom === 'string' || SCALES.includes(zoom) ? String(zoom) : 'custom';
}

export function zoomStep(scale: number, direction: 1 | -1): number {
	return direction > 0
		? (SCALES.find((preset) => preset > scale * 1.01) ?? ZOOM_MAX)
		: (SCALES.findLast((preset) => preset < scale / 1.01) ?? ZOOM_MIN);
}

/**
 * A Ctrl/⌘ wheel event, or the trackpad pinch browsers report as one, as a scale
 * factor. Capped at 10px an event, so a mouse notch (100px) is one ~10% step.
 */
export function wheelFactor(deltaY: number, deltaMode: number): number {
	const px = deltaMode === 1 ? deltaY * 16 : deltaMode === 2 ? deltaY * 800 : deltaY;
	return Math.exp(-Math.min(10, Math.max(-10, px)) / 100);
}

/**
 * Folds small factors into scales pdf.js will take: it rounds to 0.01, so one pinch event at
 * 50% would round back to where it started.
 */
export function accumulateZoom(
	scale: number,
	pending: number,
	factor: number
): { scale: number | undefined; pending: number } {
	const wanted = scale * pending * factor;
	const target = clampScale(Math.round(wanted * 100) / 100);
	if (target !== Math.round(scale * 100) / 100) return { scale: target, pending: 1 };
	if (wanted < ZOOM_MIN || wanted > ZOOM_MAX) return { scale: undefined, pending: 1 };
	return { scale: undefined, pending: pending * factor };
}

/**
 * A point on screen as the origin `updateScale` takes: container-relative, plus
 * the container's own offsets, which pdf.js subtracts again.
 */
export function zoomOrigin(
	client: { x: number; y: number },
	rect: { left: number; top: number },
	offset: { left: number; top: number }
): [number, number] {
	return [client.x - rect.left + offset.left, client.y - rect.top + offset.top];
}

interface Position {
	page: number;
	zoom: Zoom;
}

/** By name and size, since the book itself is never stored. */
export function positionKey(file: { name: string; size: number }): string {
	return `ll.pdfPosition.${file.size}:${file.name}`;
}

export function serializePosition({ page, zoom }: Position): string {
	return JSON.stringify({ page, zoom });
}

/** Leniently: a bad zoom is the default, a bad page no position at all. */
export function parsePosition(raw: string | null | undefined): Position | undefined {
	let value: { page?: unknown; zoom?: unknown } | null;
	try {
		value = JSON.parse(raw ?? 'null');
	} catch {
		return undefined;
	}
	const page = value?.page;
	if (typeof page !== 'number' || !Number.isInteger(page) || page < 1) return undefined;
	return { page, zoom: parseZoom(value?.zoom) ?? DEFAULT_ZOOM };
}
