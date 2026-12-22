import { MediaQuery } from 'svelte/reactivity';

export const wide = new MediaQuery('min-width: 48rem');
export const broad = new MediaQuery('min-width: 72rem');

/** Whether the keyboard belongs to a field, so a page's own keys stand down. */
export function isTyping(): boolean {
	return (
		document.activeElement?.closest(
			'input, textarea, select, [contenteditable]:not([contenteditable="false"])'
		) != null
	);
}
