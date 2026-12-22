/**
 * The hosted YouTube page's own build. It must not ship inside the app: it needs a real HTTPS
 * origin, away from the learner's database.
 */

import { defineConfig } from 'vite';

const here = (path: string) => decodeURIComponent(new URL(path, import.meta.url).pathname);

export default defineConfig({
	root: here('.'),
	// Relative asset URLs, so the page works at whatever path it is served from.
	base: './',
	resolve: {
		alias: { $lib: here('../src/lib') }
	},
	build: {
		outDir: here('dist'),
		emptyOutDir: true,
		rollupOptions: { input: here('youtube.html') }
	}
});
