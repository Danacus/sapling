/// <reference types="@sveltejs/kit" />
/// <reference no-default-lib="true" />
/// <reference lib="esnext" />
/// <reference lib="webworker" />

import { build, files, version } from '$service-worker';

// `self` in a service worker is a ServiceWorkerGlobalScope, but TS types the
// ambient `self` for the DOM. This cast is the standard SvelteKit workaround.
const sw = self as unknown as ServiceWorkerGlobalScope;

/**
 * Deliberately namespaced. `caches` is shared across the whole origin and the
 * TTS layer keeps its own buckets there (see `$lib/tts/models.ts`).
 */
const CACHE_PREFIX = 'app-shell-';
const CACHE = `${CACHE_PREFIX}${version}`;

const SHELL = '/';

/**
 * Cloudflare consumes these and 404s them as URLs, and one bad response fails `cache.addAll`
 * whole.
 */
const isPagesConfigFile = (path: string) =>
	/^\/(_headers|_redirects|_routes\.json|_worker\.js)$/.test(path);

const PRECACHE = [SHELL, ...build, ...files].filter((path) => !isPagesConfigFile(path));

const PRECACHED = new Set(PRECACHE);

/**
 * The database worker's build never appears in SvelteKit's `build` list, so hashed assets are
 * also adopted on first fetch. Without that the installed app cannot open offline.
 */
const isImmutable = (path: string) => path.startsWith('/_app/immutable/');

sw.addEventListener('install', (event) => {
	event.waitUntil(
		(async () => {
			const cache = await caches.open(CACHE);
			await cache.addAll(PRECACHE);
			await sw.skipWaiting();
		})()
	);
});

sw.addEventListener('activate', (event) => {
	event.waitUntil(
		(async () => {
			// Never sweep every cache: `ll-tts-models` is hundreds of megabytes and belongs to the
			// voice.
			for (const key of await caches.keys()) {
				if (key.startsWith(CACHE_PREFIX) && key !== CACHE) await caches.delete(key);
			}
			await sw.clients.claim();
		})()
	);
});

sw.addEventListener('fetch', (event) => {
	const { request } = event;
	if (request.method !== 'GET') return;

	const url = new URL(request.url);

	if (url.origin !== location.origin) return;

	const isPrecached = PRECACHED.has(url.pathname);
	const immutable = isImmutable(url.pathname);

	event.respondWith(
		(async () => {
			const cache = await caches.open(CACHE);

			// Not navigations: answered from the cache, a tab on an old worker could never recover,
			// not even by a hard reload.
			if ((isPrecached || immutable) && request.mode !== 'navigate') {
				const hit = await cache.match(url.pathname);
				if (hit) return hit;
			}

			// Network first, so a reachable deploy is always the fresh one.
			try {
				const response = await fetch(request);
				if (request.mode === 'navigate' && !response.ok) throw new Error('bad response');
				// Not awaited: the page must not wait on a cache write. Only `ok`, or a missing chunk's
				// 404 would be cached.
				if (immutable && !isPrecached && response.ok) {
					void cache.put(url.pathname, response.clone()).catch(() => {
						// Storage pressure or a private-mode browser. The asset still
						// works online; only the offline copy is missed.
					});
				}
				return response;
			} catch (err) {
				const fallback = await cache.match(request.mode === 'navigate' ? SHELL : request);
				if (fallback) return fallback;
				return new Response(err instanceof Error ? err.message : 'fetch failed', {
					status: 503,
					statusText: 'Service Unavailable'
				});
			}
		})()
	);
});
