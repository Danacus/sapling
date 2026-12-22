// The content script on Sapling's own origin: it relays between the background
// and the app's window, since Firefox has no `externally_connectable`.
import { parseWindowMessage } from '$lib/extension/protocol';
import { reply, WindowCalls } from '$lib/extension/window-calls';

import { answerRuntime, api, send, type RuntimeMessage } from './runtime';

const app = new WindowCalls(5000);

// The manifest matches by host (Firefox ignores ports there), so another localhost app gets this script too.
const isApp = __SAPLING_ORIGINS__.includes(window.location.origin);

window.addEventListener('message', (event) => {
	if (!isApp || event.source !== window || event.origin !== window.location.origin) return;
	const message = parseWindowMessage(event.data);
	if (!message || message.to !== 'extension') return;

	if ('notice' in message) void send({ type: 'app-ready' }).catch(() => {});
	else if ('request' in message) {
		void reply('app', message.id, send({ type: 'app-request', request: message.request }));
	} else app.settle(message);
});

api.runtime.onMessage.addListener((message, _sender, sendResponse) => {
	const ask = message as RuntimeMessage;
	if (!isApp || ask?.type !== 'ask-app') return;
	// Silence: no profile yet, or another tab holds the database. The background
	// finds no term list in it and tries the next tab.
	return answerRuntime(app.ask({ to: 'app', request: ask.request }), sendResponse);
});
