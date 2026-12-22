import {
	EXTENSION_PROTOCOL,
	type AppRequest,
	type ExtensionRequest,
	type WindowMessage
} from './protocol';

export function post(message: WindowMessage): void {
	window.postMessage(message, window.location.origin);
}

type Ask = { to: 'app'; request: AppRequest } | { to: 'extension'; request: ExtensionRequest };

/** Requests to the other side of the window, matched to their answers by id. */
export class WindowCalls {
	readonly #waiting = new Map<string, (message: WindowMessage) => void>();
	readonly #timeoutMs: number;

	constructor(timeoutMs: number) {
		this.#timeoutMs = timeoutMs;
	}

	ask(call: Ask): Promise<unknown> {
		const id = crypto.randomUUID();
		return new Promise((resolve, reject) => {
			const settle = (message?: WindowMessage) => {
				clearTimeout(timer);
				this.#waiting.delete(id);
				if (message && 'error' in message) reject(new Error(message.error));
				else resolve(message && 'reply' in message ? message.reply : undefined);
			};
			const timer = setTimeout(settle, this.#timeoutMs);
			this.#waiting.set(id, settle);
			post({ protocol: EXTENSION_PROTOCOL, id, ...call });
		});
	}

	settle(message: Extract<WindowMessage, { id: string }>): void {
		this.#waiting.get(message.id)?.(message);
	}
}

/** Posts what `answer` comes to, a failure as its message. */
export async function reply(
	to: 'app' | 'extension',
	id: string,
	answer: Promise<unknown>
): Promise<void> {
	const base = { protocol: EXTENSION_PROTOCOL, to, id } as const;
	try {
		post({ ...base, reply: await answer });
	} catch (cause) {
		post({ ...base, error: cause instanceof Error ? cause.message : 'Nothing answered.' });
	}
}
