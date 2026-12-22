import type { ModelSet } from './models';
import type { OcrLine, Raster } from './pipeline';

export interface OcrProgress {
	stage: string;
	done: number;
	total: number;
}

export interface OcrRequest {
	id: number;
	raster: Raster;
	set: ModelSet;
}

export type OcrResponse = { id: number } & (
	| ({ kind: 'progress' } & OcrProgress)
	| { kind: 'done'; lines: OcrLine[] }
	| { kind: 'error'; message: string }
);
