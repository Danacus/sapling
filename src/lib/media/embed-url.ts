/**
 * Where the hosted YouTube page lives, a build setting. Unset, only a Tauri host loses
 * anything: YouTube playback.
 */

export const YOUTUBE_EMBED_URL: string | undefined =
	(import.meta.env.VITE_YOUTUBE_EMBED_URL as string | undefined)?.trim() || undefined;
