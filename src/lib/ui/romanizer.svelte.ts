import { loadRomanizer, type Romanizer } from '$lib/romanize';

/**
 * The language's local romanizer, `null` until its chunk lands, where there is
 * none, or when the fetch fails: stored readings carry the page meanwhile.
 */
export function romanizerOf(tag: () => string | undefined): { readonly current: Romanizer | null } {
	let current = $state.raw<Romanizer | null>(null);
	$effect(() => {
		let live = true;
		current = null;
		loadRomanizer(tag())
			.then((loaded) => {
				if (live) current = loaded;
			})
			.catch(() => {});
		return () => {
			live = false;
		};
	});
	return {
		get current() {
			return current;
		}
	};
}
