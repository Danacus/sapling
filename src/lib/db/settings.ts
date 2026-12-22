/** Device settings, among them the API key; none ever reaches the event log or an export. */
import { readKey, storedChoice, writeKey } from '$lib/storage';

const API_KEY = 'll.openrouter.apiKey';
const MODEL_KEY = 'll.openrouter.model';
const BASE_URL_KEY = 'll.llm.baseUrl';
const EFFORT_KEY = 'll.llm.reasoningEffort';
const REQUEST_ITEMS_KEY = 'll.llm.requestItems';

export const DEFAULT_MODEL = 'google/gemini-3.7-flash';

const text = (value: string | undefined): string | undefined => value?.trim() || undefined;

export function getApiKey(): string | undefined {
	return text(readKey(API_KEY));
}

export function setApiKey(key: string): void {
	writeKey(API_KEY, text(key));
}

export function getModel(): string {
	return text(readKey(MODEL_KEY)) ?? DEFAULT_MODEL;
}

export function setModel(model: string): void {
	writeKey(MODEL_KEY, text(model));
}

/** `default` sends nothing and leaves the choice to the model. */
export type ReasoningEffort = 'default' | 'minimal' | 'low' | 'medium' | 'high' | 'max';

export const REASONING_EFFORTS: readonly ReasoningEffort[] = [
	'default',
	'minimal',
	'low',
	'medium',
	'high',
	'max'
];

/** Low: generation is structured output, and thinking is billed as output. */
export const { get: getReasoningEffort, set: setReasoningEffort } = storedChoice<ReasoningEffort>(
	EFFORT_KEY,
	REASONING_EFFORTS,
	() => 'low'
);

export const MAX_REQUEST_ITEMS = 24;

function requestItems(n: number): number | undefined {
	return n >= 1 && n <= MAX_REQUEST_ITEMS ? n : undefined;
}

export function getRequestItems(): number | undefined {
	return requestItems(Number.parseInt(readKey(REQUEST_ITEMS_KEY) ?? '', 10));
}

export function setRequestItems(items: number | undefined): void {
	writeKey(REQUEST_ITEMS_KEY, requestItems(Math.round(items ?? 0))?.toString());
}

/** A custom OpenAI-compatible endpoint, without a trailing slash; `undefined` is OpenRouter. */
export function getBaseUrl(): string | undefined {
	return text(readKey(BASE_URL_KEY));
}

export function setBaseUrl(url: string): void {
	writeKey(BASE_URL_KEY, text(url.trim().replace(/\/+$/, '')));
}
