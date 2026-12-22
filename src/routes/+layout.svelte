<script lang="ts">
	import { browser } from '$app/environment';
	import { afterNavigate, goto, onNavigate } from '$app/navigation';
	import { page } from '$app/state';

	import favicon from '$lib/assets/favicon.svg';
	import { getProfile } from '$lib/db';
	import { installExtensionBridge } from '$lib/extension/bridge';
	import { syncRemotes } from '$lib/remotes';
	import { isSyncEnabled, runSync } from '$lib/sync';
	import { errorMessage } from '$lib/errors';
	import { preloadReloadGuard } from '$lib/ui/preload-reload';
	import AppNav from '$lib/ui/AppNav.svelte';
	import { travelBetween } from '$lib/ui/destinations';
	import { motionMs } from '$lib/ui/motion';
	import { applyTheme, getThemeMode } from '$lib/prefs';
	import Spinner from '$lib/ui/Spinner.svelte';
	import TaskTray from '$lib/ui/TaskTray.svelte';

	import '../app.css';

	let { children } = $props();

	let checking = $state(browser);

	/** The reader and a live conversation need the room and carry their own way out. */
	const showAppNav = $derived.by(() => {
		const path = page.url.pathname;
		const immersive = /^\/read\/[^/]+/.test(path) || /^\/converse\/[^/]+/.test(path);
		const outsideApp =
			path.startsWith('/onboarding') ||
			path.startsWith('/settings') ||
			path.startsWith('/profile') ||
			path.startsWith('/tts-test');
		return !immersive && !outsideApp;
	});

	/** The database could not be opened at all — another tab holds it. */
	let bootError = $state<string | undefined>(undefined);

	/** Only a real navigation re-arms it; see `preload-reload`. */
	const preloadGuard = browser
		? preloadReloadGuard({
				storage: sessionStorage,
				reload: () => window.location.reload(),
				log: (message) => console.error(message)
			})
		: undefined;

	afterNavigate((navigation) => preloadGuard?.onNavigated(navigation));

	/** The page change is drawn by `app.css`; without the API, or with reduced motion, it just happens. */
	onNavigate((navigation) => {
		const from = navigation.from?.url.pathname;
		const to = navigation.to?.url.pathname;
		if (!from || !to || from === to) return;
		if (!document.startViewTransition || motionMs(1) === 0) return;
		document.documentElement.dataset.travel = travelBetween(from, to);
		return new Promise((swap) => {
			const transition = document.startViewTransition(async () => {
				swap();
				await navigation.complete;
			});
			// A newer navigation skips this one, which rejects; the page has changed all the same.
			transition.ready.catch(() => {});
			transition.finished.catch(() => {});
		});
	});

	if (browser) {
		window.addEventListener('vite:preloadError', (event) => {
			preloadGuard?.onPreloadError(event.payload);
		});

		// Hidden: a stretch of study just ended. Visible: another device may have written.
		document.addEventListener('visibilitychange', () => void syncRemotes());
	}

	/** The boot pass fires once, not on every navigation the effect below re-runs on. */
	let remotesKicked = false;
	/** The pull a profile-less device waits on, likewise once. */
	let profilePulled = false;

	$effect(() => {
		if (!browser) return;
		const systemTheme = window.matchMedia('(prefers-color-scheme: dark)');
		const refreshTheme = () => applyTheme(getThemeMode());
		refreshTheme();
		systemTheme.addEventListener('change', refreshTheme);
		return () => systemTheme.removeEventListener('change', refreshTheme);
	});

	/**
	 * A device that joined a library has its profile in the log. Pull first, or onboarding writes
	 * a fresh one that wins everywhere.
	 */
	async function resolveProfile() {
		const profile = await getProfile();
		if (profile || profilePulled || !isSyncEnabled()) return profile;
		profilePulled = true;
		await runSync();
		return getProfile();
	}

	$effect(() => {
		// Every navigation re-checks for a profile; only the first one hides the app.
		const path = page.url.pathname;
		if (!browser) return;

		let cancelled = false;

		resolveProfile()
			.then((profile) => {
				if (cancelled) return;
				if (!profile && !path.startsWith('/onboarding')) {
					// Keep the spinner up; the effect re-runs after the navigation.
					void goto('/onboarding', { replaceState: true });
					return;
				}
				checking = false;
				// The companion extension may ask now that the database answers.
				installExtensionBridge();
				// Never awaited: no remote may hold the app up.
				if (!remotesKicked) {
					remotesKicked = true;
					void syncRemotes();
				}
			})
			.catch((error: unknown) => {
				if (cancelled) return;
				bootError = errorMessage(error, 'The database could not be opened.');
				checking = false;
			});

		return () => {
			cancelled = true;
		};
	});
</script>

<svelte:head>
	<link rel="icon" href={favicon} />
</svelte:head>

{#if bootError}
	<div class="boot">
		<p>{bootError}</p>
	</div>
{:else if checking}
	<div class="boot">
		<Spinner />
	</div>
{:else}
	<div class="app-frame" class:has-app-nav={showAppNav}>
		{#if showAppNav}<AppNav />{/if}
		<div class="app-content">
			{@render children()}
		</div>
	</div>
	<TaskTray />
{/if}

<style>
	/* Room for the navigation's fixed phone bar, and the task pill above it. */
	.app-frame.has-app-nav .app-content {
		padding-bottom: calc(4.6rem + env(safe-area-inset-bottom));
	}

	.app-frame.has-app-nav ~ :global(.tray) {
		bottom: calc(5.2rem + env(safe-area-inset-bottom));
	}

	@media (min-width: 48rem) {
		.app-frame.has-app-nav .app-content {
			padding-bottom: 0;
		}

		.app-frame.has-app-nav ~ :global(.tray) {
			bottom: var(--gutter);
		}
	}

	.boot {
		display: grid;
		place-items: center;
		min-height: 100dvh;
		padding: var(--gutter);
		text-align: center;
	}

	.boot p {
		max-width: var(--measure);
	}
</style>
