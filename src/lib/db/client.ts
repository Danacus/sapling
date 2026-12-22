/**
 * The window's `Backend` over whatever carries a call to the core. Arguments are made plain
 * here, because structured clone throws on a `$state` proxy.
 */
import SqliteWorker from './sqlite.worker?worker';
import { BUSY_MESSAGE, isSahPoolBusy } from './backend';
import { toPlain } from './plain';
import {
	BACKEND_METHODS,
	type Backend,
	type BackendMethod,
	type WorkerInbound,
	type WorkerOutbound
} from './protocol';

export type Transport = (method: BackendMethod, args: unknown[]) => Promise<unknown>;

/**
 * Each argument is made plain on its own, so a trailing `undefined` stays one and a default
 * still applies.
 */
export function backendOver(transport: Transport): Backend {
	const backend: Partial<Record<BackendMethod, unknown>> = {};
	for (const method of BACKEND_METHODS) {
		backend[method] = (...args: unknown[]) =>
			transport(
				method,
				args.map((arg) => toPlain(arg))
			);
	}
	return backend as Backend;
}

export async function openWorkerBackend(deviceId: string): Promise<Backend> {
	const worker = new SqliteWorker();
	const waiting = new Map<
		number,
		{ resolve: (result: unknown) => void; reject: (e: Error) => void }
	>();
	let nextId = 0;

	const opened = new Promise<void>((resolve, reject) => {
		const onBoot = (event: MessageEvent<WorkerOutbound>) => {
			const message = event.data;
			if ('ready' in message) {
				worker.removeEventListener('message', onBoot);
				resolve();
			} else if ('bootError' in message) {
				worker.removeEventListener('message', onBoot);
				// Only a held pool is the learner's to fix; any other boot failure keeps the Worker's
				// own reason.
				reject(
					new Error(
						isSahPoolBusy(message.bootError)
							? BUSY_MESSAGE
							: `The database could not be opened: ${message.bootError}`
					)
				);
			}
		};
		worker.addEventListener('message', onBoot);
		// A Worker script that will not load would otherwise leave the app on a
		// spinner forever.
		worker.addEventListener('error', () => reject(new Error('The database could not be opened.')));
	});

	worker.addEventListener('message', (event: MessageEvent<WorkerOutbound>) => {
		const message = event.data;
		if (!('id' in message)) return;
		const pending = waiting.get(message.id);
		if (!pending) return;
		waiting.delete(message.id);
		if ('error' in message) pending.reject(new Error(message.error));
		else pending.resolve(message.result);
	});

	function post(message: WorkerInbound): void {
		worker.postMessage(message);
	}

	const call: Transport = (method, args) => {
		const id = nextId++;
		return new Promise<unknown>((resolve, reject) => {
			waiting.set(id, { resolve, reject });
			post({ id, method, args } as WorkerInbound);
		});
	};

	post({ init: { deviceId } });
	await opened;

	return backendOver(call);
}
