/**
 * A JSON round trip: strips Svelte's `$state` proxies, on which structured clone throws
 * `DataCloneError`. Keys holding `undefined` disappear.
 */
export function toPlain<T>(value: T): T {
	if (value === undefined) return value;
	return JSON.parse(JSON.stringify(value)) as T;
}
