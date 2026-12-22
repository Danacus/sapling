import type { Llm } from '$lib/db/generated/llm';
import { callLlm } from './core';
import type { CallOptions } from './core';

function useCase<M extends keyof Llm>(method: M) {
	return (args: Parameters<Llm[M]>[0], opts?: CallOptions) => callLlm(method, args, opts);
}

export const topUp = useCase('topUp');
export const escalate = useCase('escalate');
export const writeText = useCase('writeText');
export const lookUpWord = useCase('lookUpWord');
export const translateLine = useCase('translateLine');
export const glossWords = useCase('glossWords');
export const wordGrid = useCase('wordGrid');
export const sendChatMessage = useCase('sendChatMessage');
export const startConversation = useCase('startConversation');
export const sendTurn = useCase('sendTurn');

export { LlmError } from './core';
export { MAX_ABOUT_CHARS, MAX_TOPIC_CHARS, REQUEST_ITEMS } from '$lib/db/generated/llm';
export type {
	ChatTurn,
	GlossEntry,
	NewWord,
	ReadingStyle,
	TopUpResult,
	WrittenText
} from '$lib/db/generated/index';

export { isMockForced, isMockMode } from './mock';

export { getUsageTotals } from './usage';
