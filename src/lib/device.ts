import { readKey, writeKey } from './storage';

const DEVICE_KEY = 'll.syncDevice';

/** Where storage refuses the id, one still has to last as long as the page. */
let unstored: string | undefined;

/** This device's id in the event log, minted once. */
export function getDeviceId(): string {
	const stored = readKey(DEVICE_KEY)?.trim();
	if (stored) return stored;
	const minted = newUuid();
	writeKey(DEVICE_KEY, minted);
	if (readKey(DEVICE_KEY) === minted) return minted;
	unstored ??= minted;
	return unstored;
}

export function newUuid(): string {
	if (typeof crypto.randomUUID === 'function') return crypto.randomUUID();
	// `randomUUID` needs a secure context, which a phone on the LAN dev server is not.
	const hex = (n: number) =>
		Array.from({ length: n }, () => Math.floor(Math.random() * 16).toString(16)).join('');
	const variant = (8 + Math.floor(Math.random() * 4)).toString(16);
	return `${hex(8)}-${hex(4)}-4${hex(3)}-${variant}${hex(3)}-${hex(12)}`;
}
