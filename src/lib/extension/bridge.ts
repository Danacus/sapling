/** The app's end of the extension bridge, over `window.postMessage`. */
import { maturityOf } from '$lib/challenges/serve';
import { getAllItems, getKnownTerms, getProfile } from '$lib/db';
import { targetTagOf } from '$lib/text';
import type { KnowledgeItem } from '$lib/types';

import {
	EXTENSION_PROTOCOL,
	listTerms,
	parseInbox,
	parseWindowMessage,
	type InboxEntry,
	type TermList,
	type TermStatus
} from './protocol';
import { post, reply, WindowCalls } from './window-calls';

/** Silence for this long means the extension is not installed. */
const extension = new WindowCalls(1500);

const STATUS_OF: Record<ReturnType<typeof maturityOf>, TermStatus> = {
	new: 'new',
	young: 'learning',
	solid: 'known'
};

const statusOf = (item: KnowledgeItem): TermStatus => STATUS_OF[maturityOf(item)];

async function termList(): Promise<TermList> {
	const [profile, items, known] = await Promise.all([getProfile(), getAllItems(), getKnownTerms()]);
	return {
		language: (profile && targetTagOf(profile)) ?? null,
		languageName: profile?.targetLanguage ?? '',
		terms: listTerms(items, known, statusOf)
	};
}

let installed = false;

/** Starts answering the extension; call it once the database is open. */
export function installExtensionBridge(): void {
	if (installed) return;
	installed = true;
	window.addEventListener('message', (event) => {
		// The content script shares this window; nothing else may speak here.
		if (event.source !== window || event.origin !== window.location.origin) return;
		const message = parseWindowMessage(event.data);
		if (!message || message.to !== 'app') return;
		if ('request' in message) void reply('extension', message.id, termList());
		else if ('id' in message) extension.settle(message);
	});
	post({ protocol: EXTENSION_PROTOCOL, to: 'extension', notice: 'ready' });
}

/** The words collected on web pages, or `undefined` when the extension is not installed. */
export async function getExtensionInbox(): Promise<InboxEntry[] | undefined> {
	installExtensionBridge();
	const answer = await extension.ask({ to: 'extension', request: { kind: 'inbox' } });
	return answer === undefined ? undefined : (parseInbox(answer) ?? []);
}

/** The extension refreshes its term list after. */
export async function removeFromExtensionInbox(ids: string[]): Promise<void> {
	if (ids.length > 0) await extension.ask({ to: 'extension', request: { kind: 'remove', ids } });
}
