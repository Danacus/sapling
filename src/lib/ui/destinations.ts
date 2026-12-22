import type { IconName } from './icons';

/** The navigation, in its order. `owns` says which paths belong to a destination. */
export const DESTINATIONS: { label: string; href: string; icon: IconName; owns: RegExp }[] = [
	{ label: 'Today', href: '/', icon: 'home', owns: /^\/($|activity)/ },
	{ label: 'Review', href: '/review', icon: 'cards', owns: /^\/(review|write)/ },
	{ label: 'Practice', href: '/learn', icon: 'sheet', owns: /^\/learn/ },
	{
		label: 'Explore',
		href: '/explore',
		icon: 'compass',
		owns: /^\/(explore|read|converse|chat)/
	},
	{ label: 'Garden', href: '/words', icon: 'leaf', owns: /^\/words/ }
];

/** The index of the destination a path belongs to, or -1. */
export const destinationOf = (path: string) =>
	DESTINATIONS.findIndex(({ owns }) => owns.test(path));

export type Travel = 'forward' | 'back' | 'none';

/** Which way a page change moves: along the navigation, or in and out of one destination. */
export function travelBetween(from: string, to: string): Travel {
	const depth = (path: string) => path.split('/').filter(Boolean).length;
	const step =
		destinationOf(to) - destinationOf(from) ||
		Number(to !== '/') - Number(from !== '/') ||
		depth(to) - depth(from);
	return step === 0 ? 'none' : step > 0 ? 'forward' : 'back';
}
