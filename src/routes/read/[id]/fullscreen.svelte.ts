import { inTauri } from '$lib/platform';

/**
 * The reader's spread, not the player's own, which would drop the caption. Tauri fullscreens
 * the window: the AppImage's WebKitGTK dies on element fullscreen over the framed player.
 */
export class Fullscreen {
	active = $state(false);
	/** Not on iPhone Safari. */
	readonly available = inTauri() || document.fullscreenEnabled === true;

	constructor() {
		$effect(() => {
			const sync = () => (this.active = document.fullscreenElement !== null);
			document.addEventListener('fullscreenchange', sync);
			return () => {
				document.removeEventListener('fullscreenchange', sync);
				this.exit();
			};
		});
	}

	toggle(el: HTMLElement | null): void {
		if (this.active) this.exit();
		else if (inTauri()) void this.#window(true);
		else if (this.available) el?.requestFullscreen().catch(() => {});
	}

	exit(): void {
		if (inTauri()) {
			if (this.active) void this.#window(false);
		} else if (document.fullscreenElement) void document.exitFullscreen();
	}

	async #window(on: boolean): Promise<void> {
		this.active = on;
		try {
			const { getCurrentWindow } = await import('@tauri-apps/api/window');
			await getCurrentWindow().setFullscreen(on);
		} catch {
			// Android has no window to resize; the page's own styles already fill the screen.
		}
	}
}
