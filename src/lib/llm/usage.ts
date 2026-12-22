import type { TokenUsage } from '$lib/db/generated/index';
import { readKey, writeKey } from '$lib/storage';

const PROMPT_KEY = 'll.usage.promptTokens';
const COMPLETION_KEY = 'll.usage.completionTokens';
const REQUESTS_KEY = 'll.usage.requests';

function read(key: string): number {
	return Number.parseInt(readKey(key) ?? '', 10) || 0;
}

function add(key: string, amount: number): void {
	writeKey(key, String(read(key) + amount));
}

export function recordUsage({ promptTokens, completionTokens, requests }: TokenUsage): void {
	add(PROMPT_KEY, promptTokens ?? 0);
	add(COMPLETION_KEY, completionTokens ?? 0);
	add(REQUESTS_KEY, requests || 1);
}

export function getUsageTotals() {
	return {
		promptTokens: read(PROMPT_KEY),
		completionTokens: read(COMPLETION_KEY),
		requests: read(REQUESTS_KEY)
	};
}
