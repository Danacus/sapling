/** Where a character's parts go, in a 1024 box with y down. */
import type { Strokes } from './strokes';

export interface Box {
	x: number;
	y: number;
	width: number;
	height: number;
}

type Rect = [x: number, y: number, width: number, height: number];

const FULL: Rect = [0, 0, 1, 1];

/** Per description operator, the share of the box each operand gets. */
const SHARES: Record<string, Rect[]> = {
	'⿰': [
		[0, 0, 0.42, 1],
		[0.42, 0, 0.58, 1]
	],
	'⿱': [
		[0, 0, 1, 0.46],
		[0, 0.46, 1, 0.54]
	],
	'⿲': [
		[0, 0, 0.33, 1],
		[0.33, 0, 0.34, 1],
		[0.67, 0, 0.33, 1]
	],
	'⿳': [
		[0, 0, 1, 0.33],
		[0, 0.33, 1, 0.34],
		[0, 0.67, 1, 0.33]
	],
	'⿴': [FULL, [0.24, 0.24, 0.52, 0.52]],
	'⿵': [FULL, [0.24, 0.36, 0.52, 0.58]],
	'⿶': [FULL, [0.24, 0.06, 0.52, 0.58]],
	'⿷': [FULL, [0.32, 0.22, 0.62, 0.56]],
	'⿸': [FULL, [0.36, 0.36, 0.6, 0.6]],
	'⿹': [FULL, [0.06, 0.36, 0.58, 0.6]],
	'⿺': [FULL, [0.38, 0.06, 0.58, 0.66]],
	'⿻': [FULL, [0.15, 0.15, 0.7, 0.7]]
};

const SIZE = 1024;
const MARGIN = 72;

/** One box per part of `layout`, in its order. */
export function layoutBoxes(layout: string): Box[] {
	const chars = Array.from(layout);
	const boxes: Box[] = [];
	const place = (box: Box) => {
		const shares = SHARES[chars.shift() ?? ''];
		if (!shares) {
			boxes.push(box);
			return;
		}
		for (const [x, y, width, height] of shares) {
			place({
				x: box.x + x * box.width,
				y: box.y + y * box.height,
				width: width * box.width,
				height: height * box.height
			});
		}
	};
	place({ x: MARGIN, y: MARGIN, width: SIZE - 2 * MARGIN, height: SIZE - 2 * MARGIN });
	return boxes;
}

/** The strokes' own bounds per part, `partOf` naming each stroke's. */
export function strokeBoxes(medians: Strokes['medians'], partOf: number[]): Box[] {
	const pad = 44;
	return Array.from({ length: Math.max(...partOf) + 1 }, (_, part) => {
		const points = medians.flatMap((median, stroke) => (partOf[stroke] === part ? median : []));
		const xs = points.map(([x]) => x);
		const ys = points.map(([, y]) => 900 - y);
		const x = Math.min(...xs) - pad;
		const y = Math.min(...ys) - pad;
		return { x, y, width: Math.max(...xs) + pad - x, height: Math.max(...ys) + pad - y };
	});
}
