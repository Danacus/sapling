/**
 * The recordings picked this session, in memory only: a text stores just the file's name, and
 * only a picker can hand the file back.
 */

const chosen = new Map<string, File>();

export function rememberFile(textId: string, file: File): void {
	chosen.set(textId, file);
}

/** A read, not a take: the reader may mount twice for one text. */
export function takeFile(textId: string): File | undefined {
	return chosen.get(textId);
}

export function forgetFile(textId: string): void {
	chosen.delete(textId);
}

/** An object URL and the revoke that must follow it, or the file stays pinned in memory. */
export function objectUrl(file: File): { url: string; revoke: () => void } {
	const url = URL.createObjectURL(file);
	return { url, revoke: () => URL.revokeObjectURL(url) };
}
