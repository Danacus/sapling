/** Cache Storage buckets; the service worker leaves them alone. */
export const MODEL_CACHE_NAME = 'll-tts-models';

/** Clips of the downloaded voices. */
export const AUDIO_CACHE_NAME = 'll-tts-audio';

const ONLINE_CACHE_PREFIX = `${AUDIO_CACHE_NAME}:`;

/** One bucket per hosted model: a new model never plays, or evicts, another's clips. */
export function onlineCacheName(modelId: string): string {
	return ONLINE_CACHE_PREFIX + modelId;
}

/** The hosted model a bucket belongs to, or `undefined`. */
export function onlineCacheModel(bucket: string): string | undefined {
	return bucket.startsWith(ONLINE_CACHE_PREFIX)
		? bucket.slice(ONLINE_CACHE_PREFIX.length)
		: undefined;
}

const BUNDLE_REPO = 'datasets/jiangzhuo9357/sherpa-onnx-tts-models';

export type TtsModelId = 'kokoro' | 'cantonese';

/**
 * Pinned: each `.data` file is a package whose byte offsets are baked into the
 * glue vendored in `static/tts/`, so the two must come from one build.
 */
export const BUNDLE_REVISION = 'c1285229a3298e283467dca880086b3ac59fb50d';

interface RuntimeArtifact {
	readonly file: string;
	/** Exact: checked against what was downloaded. */
	readonly bytes: number;
}

interface BrowserTtsModel {
	readonly label: string;
	readonly bundleDir: string;
	readonly artifacts: readonly RuntimeArtifact[];
	readonly scripts: readonly string[];
	readonly ttsConfig: Readonly<Record<string, unknown>>;
}

const SHERPA_WASM: RuntimeArtifact = {
	file: 'sherpa-onnx-wasm-main-tts.wasm',
	bytes: 11_903_250
};

export const BROWSER_TTS_MODELS: Readonly<Record<TtsModelId, BrowserTtsModel>> = {
	kokoro: {
		label: 'kokoro-multi-lang-v1_1 (fp32)',
		// Not int8: every WASM build of it returns NaN samples (k2-fsa/sherpa-onnx#2236).
		bundleDir: 'wasm-kokoro-fp32',
		artifacts: [SHERPA_WASM, { file: 'sherpa-onnx-wasm-main-tts.data', bytes: 426_654_376 }],
		// The wrapper first: the glue calls into it the moment its runtime is up.
		scripts: ['sherpa-onnx-tts.js', 'sherpa-onnx-wasm-main-tts.js'],
		ttsConfig: {
			offlineTtsModelConfig: {
				offlineTtsKokoroModelConfig: {
					model: './model.onnx',
					voices: './voices.bin',
					tokens: './tokens.txt',
					dataDir: './espeak-ng-data',
					lexicon: './lexicon-us-en.txt,./lexicon-zh.txt',
					lang: '',
					lengthScale: 1
				},
				numThreads: 1,
				debug: 0,
				provider: 'cpu'
			},
			ruleFsts: './date-zh.fst,./number-zh.fst',
			ruleFars: '',
			maxNumSentences: 1,
			silenceScale: 0.2
		}
	},
	cantonese: {
		label: 'vits-cantonese-hf-xiaomaiiwn',
		bundleDir: 'wasm-cantonese',
		artifacts: [SHERPA_WASM, { file: 'sherpa-onnx-wasm-main-tts.data', bytes: 114_426_339 }],
		scripts: ['sherpa-onnx-tts.js', 'models/cantonese/sherpa-onnx-wasm-main-tts.js'],
		ttsConfig: {
			offlineTtsModelConfig: {
				offlineTtsVitsModelConfig: {
					model: './vits-cantonese-hf-xiaomaiiwn.onnx',
					lexicon: './lexicon.txt',
					tokens: './tokens.txt',
					dataDir: '',
					noiseScale: 0.667,
					noiseScaleW: 0.8,
					lengthScale: 1
				},
				numThreads: 1,
				debug: 0,
				provider: 'cpu'
			},
			ruleFsts: './rule.fst',
			ruleFars: '',
			maxNumSentences: 1,
			silenceScale: 0.2
		}
	}
};

/**
 * A classic worker, because the glue needs `importScripts`; served from `static/`
 * because Vite bundles a classic worker as ESM in dev only.
 */
export const WORKER_SCRIPT_FILE = 'sherpa-worker.js';

export function ttsAssetUrl(file: string, base = ''): string {
	return `${base}/tts/${file}`;
}

export function artifactUrl(model: TtsModelId, file: string): string {
	return `https://huggingface.co/${BUNDLE_REPO}/resolve/${BUNDLE_REVISION}/${BROWSER_TTS_MODELS[model].bundleDir}/${file}`;
}

export function browserModelDownloadBytes(model: TtsModelId): number {
	return BROWSER_TTS_MODELS[model].artifacts.reduce((total, artifact) => total + artifact.bytes, 0);
}
