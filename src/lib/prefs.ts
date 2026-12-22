import { inTauri } from './platform';
import { readKey, storedChoice, writeKey } from './storage';

type ThemeMode = 'system' | 'light' | 'dark';

export const { get: getThemeMode, set: setThemeMode } = storedChoice<ThemeMode>(
	'll.themeMode',
	['system', 'light', 'dark'],
	() => 'system'
);

export function applyTheme(mode: ThemeMode): void {
	const dark =
		mode === 'dark' || (mode === 'system' && matchMedia('(prefers-color-scheme: dark)').matches);
	document.documentElement.dataset.theme = dark ? 'dark' : 'light';
	const themeColor = document.querySelector<HTMLMetaElement>('#sapling-theme-color');
	if (themeColor) themeColor.content = dark ? '#0b1f1f' : '#edf4e9';
}

/** `adaptive` hides a word's reading as its card strengthens. */
export type RomanizationMode = 'off' | 'on' | 'adaptive';

export const { get: getRomanizationMode, set: setRomanizationMode } =
	storedChoice<RomanizationMode>(
		'll.romanizationMode',
		['off', 'on', 'adaptive'],
		// The on/off switch this setting replaced.
		() => (readKey('ll.showRomanization') === '0' ? 'off' : 'on')
	);

const LISTENING_MODE_KEY = 'll.listeningMode';

export function getListeningMode(): boolean {
	return (readKey(LISTENING_MODE_KEY) ?? '1') === '1';
}

export function setListeningMode(on: boolean): void {
	writeKey(LISTENING_MODE_KEY, on ? '1' : '0');
}

type OcrModelSize = 'mobile' | 'server';

/** The accurate models by default only where they run natively. */
export const { get: getOcrModelSize, set: setOcrModelSize } = storedChoice<OcrModelSize>(
	'll.ocrModelSize',
	['mobile', 'server'],
	() => (inTauri() ? 'server' : 'mobile')
);

type WordsView = 'garden' | 'list';

export const { get: getWordsView, set: setWordsView } = storedChoice<WordsView>(
	'll.wordsView',
	['garden', 'list'],
	() => 'garden'
);
