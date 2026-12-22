/**
 * Drops combining marks, `nǐ hǎo` to `ni hao`: the folding `crates/sapling-challenges`'
 * `text.rs` grades with.
 */
export function foldDiacritics(s: string): string {
	return s.normalize('NFD').replace(/[̀-ͯ]/g, '').normalize('NFC');
}
