/** A character's strokes, from the CDN hanzi-writer draws from. */
import HanziWriter from 'hanzi-writer';

export interface Strokes {
	/** SVG outlines, in a 1024 box with y up from 900. */
	outlines: string[];
	/** The line the brush follows through each. */
	medians: [number, number][][];
}

const loading = new Map<string, Promise<Strokes | null>>();

/** `null` when they cannot be loaded now; a later call tries again. */
export function strokesOf(character: string): Promise<Strokes | null> {
	const held = loading.get(character);
	if (held) return held;
	const load = HanziWriter.loadCharacterData(character).then(
		(data) =>
			data ? { outlines: data.strokes, medians: data.medians as [number, number][][] } : null,
		() => null
	);
	loading.set(character, load);
	void load.then((strokes) => strokes ?? loading.delete(character));
	return load;
}
