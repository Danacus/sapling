/** The same page reader on a Tauri host (`crates/sapling-ocr`). Imported dynamically, only there. */
import { invoke } from '@tauri-apps/api/core';

import { withHostProgress } from '$lib/host-progress';

import type { OcrProgress, OcrResult } from './index';
import type { ModelSet } from './models';
import type { Raster } from './pipeline';

export function ocrPageNatively(
	raster: Raster,
	set: ModelSet,
	onProgress?: (progress: OcrProgress) => void
): Promise<OcrResult> {
	// A raw IPC body: as JSON a page is tens of megabytes of digits.
	const body = new Uint8Array(raster.data.buffer, raster.data.byteOffset, raster.data.byteLength);
	return withHostProgress('ocr://progress', onProgress, () =>
		invoke('ocr_page', body, {
			headers: {
				'sapling-width': String(raster.width),
				'sapling-height': String(raster.height),
				'sapling-ocr-set': set.id
			}
		})
	);
}
