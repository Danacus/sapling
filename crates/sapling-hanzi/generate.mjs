// Make Me a Hanzi's dictionary.txt, cut down to data/parts.tsv.
// node crates/sapling-hanzi/generate.mjs [path to dictionary.txt]
import { readFileSync, writeFileSync } from 'node:fs';

const COMMIT = 'bddc96d41bef78427ed0e034e9f7e31d71fd1b92';
const SOURCE = `https://raw.githubusercontent.com/skishore/makemeahanzi/${COMMIT}/dictionary.txt`;
const MAX_PARTS = 4;

const source = process.argv[2]
	? readFileSync(process.argv[2], 'utf8')
	: await fetch(SOURCE).then((r) => (r.ok ? r.text() : Promise.reject(new Error(r.statusText))));

const arity = (c) => (c >= '⿰' && c <= '⿻' ? (c === '⿲' || c === '⿳' ? 3 : 2) : 0);

/** The layout as a tree whose leaves are their own index. */
function tree(chars, leaves) {
	const c = chars.shift();
	const n = arity(c);
	if (n) return Array.from({ length: n }, () => tree(chars, leaves));
	return leaves.push(c) - 1;
}

/** One digit per stroke, the part it belongs to; `null` when a stroke has none. */
function strokesOf(matches, root) {
	const digits = matches.map((path) => path?.reduce((node, i) => node?.[i], root));
	return digits.every((d) => typeof d === 'number') ? digits.join('') : null;
}

const clean = (text) => (text ?? '').replace(/\s+/g, ' ').trim();
const entries = source
	.split('\n')
	.filter(Boolean)
	.map((line) => JSON.parse(line));

const built = new Map();
const used = new Set();
for (const e of entries) {
	const leaves = [];
	const root = tree([...e.decomposition], leaves);
	if (leaves.length < 2 || leaves.length > MAX_PARTS || leaves.includes('？')) continue;
	const strokes = strokesOf(e.matches, root);
	if (!strokes || leaves.some((_, i) => !strokes.includes(String(i)))) continue;
	// 二 is two strokes, not two parts.
	if (strokes.length === leaves.length) continue;
	built.set(e.character, [e.decomposition, strokes]);
	for (const part of leaves) used.add(part);
}

/**
 * Parts that are one another in the other script or another position: swapping them turns a
 * character into one with the same reading and definition, as 讠 and 言 do for 请 and 請.
 */
const twins = new Map();
const byLayout = new Map();
for (const e of entries) {
	const layout = built.get(e.character)?.[0];
	if (!layout || !e.definition) continue;
	const chars = [...layout];
	for (const [i, part] of chars.entries()) {
		if (arity(part)) continue;
		const key = [chars.with(i, '_').join(''), e.pinyin[0], e.definition].join('|');
		for (const other of byLayout.get(key) ?? []) {
			if (other === part) continue;
			twins.set(part, (twins.get(part) ?? new Set()).add(other));
			twins.set(other, (twins.get(other) ?? new Set()).add(part));
		}
		byLayout.set(key, [...(byLayout.get(key) ?? []), part]);
	}
}

const rows = [];
for (const e of entries) {
	const [layout, strokes] = built.get(e.character) ?? ['', ''];
	if (!layout && !used.has(e.character)) continue;
	const why = layout ? (e.etymology ?? {}) : {};
	const sound = why.type === 'pictophonetic';
	rows.push(
		[
			e.character,
			layout,
			strokes,
			sound ? clean(why.semantic) : '',
			sound ? clean(why.phonetic) : '',
			clean(why.hint),
			used.has(e.character) ? (e.pinyin[0] ?? '') : '',
			used.has(e.character) ? clean(e.definition?.split(/[;,]/)[0]) : '',
			[...(twins.get(e.character) ?? [])].join('')
		].join('\t')
	);
}
writeFileSync(new URL('data/parts.tsv', import.meta.url), rows.join('\n') + '\n');
console.log(`${built.size} characters, ${used.size} parts`);
