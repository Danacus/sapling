/**
 * A pasted YouTube link, in any of its shapes, or a bare id. Hosts match exactly: a suffix test
 * would take a look-alike domain.
 */

const VIDEO_ID = /^[A-Za-z0-9_-]{11}$/;

const HOSTS = new Set([
	'youtube.com',
	'www.youtube.com',
	'm.youtube.com',
	'music.youtube.com',
	'youtube-nocookie.com',
	'www.youtube-nocookie.com',
	'youtu.be',
	'www.youtu.be'
]);

/**
 * The path prefixes that carry the id in the path rather than in `?v=`.
 *
 * `/v/` is the retired flash embed and costs one line to keep accepting.
 */
const PATH_KINDS = new Set(['shorts', 'embed', 'live', 'v']);

/** The one rule for an id; the embed page checks its query parameter with it too. */
export function isVideoId(text: string): boolean {
	return VIDEO_ID.test(text);
}

export function videoIdFrom(text: string): string | undefined {
	const trimmed = text.trim();
	if (trimmed === '') return undefined;
	if (VIDEO_ID.test(trimmed)) return trimmed;

	// A link copied out of a chat app often lost its scheme.
	const withScheme = /^[a-z][a-z0-9+.-]*:/i.test(trimmed)
		? trimmed
		: `https://${trimmed.replace(/^\/\//, '')}`;

	let url: URL;
	try {
		url = new URL(withScheme);
	} catch {
		return undefined;
	}
	if (url.protocol !== 'http:' && url.protocol !== 'https:') return undefined;
	if (!HOSTS.has(url.hostname.toLowerCase())) return undefined;

	// Empty segments dropped, so a trailing or doubled slash is not a segment.
	const parts = url.pathname.split('/').filter(Boolean);

	// `youtu.be/ID` — the whole path is the id.
	if (url.hostname.toLowerCase().endsWith('youtu.be')) return check(parts[0]);

	if (parts[0] === 'watch') return check(url.searchParams.get('v') ?? undefined);
	if (parts.length === 2 && PATH_KINDS.has(parts[0] ?? '')) return check(parts[1]);

	return undefined;
}

/** A candidate is an id only if it is shaped like one — a short one is a typo, not a video. */
function check(candidate: string | undefined): string | undefined {
	return candidate !== undefined && VIDEO_ID.test(candidate) ? candidate : undefined;
}
