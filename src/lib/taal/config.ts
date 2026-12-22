import type { TaalOutcome } from '$lib/db/generated/index';
import { readKey, readRecord, writeKey } from '$lib/storage';

import { isTaalCode } from './core';

const CODE_KEY = 'll.taal.code';
/** `{code, profiles}`: per profile, because a push covers the active profile's hours only. */
const THROUGH_KEY = 'll.taal.through';
const LAST_KEY = 'll.taal.last';

export function getTaalCode(): string | undefined {
	const code = readKey(CODE_KEY)?.trim();
	return code && isTaalCode(code) ? code : undefined;
}

/** Answers the code as stored; `undefined` when it is not one. A new code starts over. */
export function setTaalCode(raw: string): string | undefined {
	const code = raw.trim();
	if (!isTaalCode(code)) return undefined;
	if (code !== getTaalCode()) clearTaalCode();
	writeKey(CODE_KEY, code);
	return getTaalCode() === code ? code : undefined;
}

export function clearTaalCode(): void {
	for (const key of [CODE_KEY, THROUGH_KEY, LAST_KEY]) writeKey(key, undefined);
}

function pushedProfiles(code: string): Record<string, unknown> {
	const stored = readRecord(THROUGH_KEY);
	const mine = stored?.code === code && typeof stored.profiles === 'object';
	return mine ? ((stored.profiles as Record<string, unknown> | null) ?? {}) : {};
}

export function getPushedThrough(code: string, profile: string): number | undefined {
	const through = pushedProfiles(code)[profile];
	return typeof through === 'number' ? through : undefined;
}

export function setPushedThrough(code: string, profile: string, through: number): void {
	const profiles = { ...pushedProfiles(code), [profile]: through };
	writeKey(THROUGH_KEY, JSON.stringify({ code, profiles }));
}

export interface TaalRecord {
	at: number;
	status: TaalOutcome['status'];
	message: string;
	/** When a push last landed whole, kept across failures. */
	okAt?: number;
}

export function lastTaalOutcome(): TaalRecord | undefined {
	const { at, status, message, okAt } = readRecord(LAST_KEY) ?? {};
	if (typeof at !== 'number' || typeof message !== 'string' || typeof status !== 'string') {
		return undefined;
	}
	return {
		at,
		status: status as TaalRecord['status'],
		message,
		...(typeof okAt === 'number' ? { okAt } : {})
	};
}

export function recordTaalOutcome({ status, message }: TaalOutcome): void {
	const at = Date.now();
	const okAt = status === 'ok' ? at : lastTaalOutcome()?.okAt;
	const entry: TaalRecord = { at, status, message, ...(okAt === undefined ? {} : { okAt }) };
	writeKey(LAST_KEY, JSON.stringify(entry));
}
