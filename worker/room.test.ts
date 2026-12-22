import { describe, expect, it } from 'vitest';

import { PHRASE_LENGTH } from './phrase';
import { roomIdForPhrase } from './room';

const PHRASE = 'ABCDEFGHJKMNPQRSTVWX';
const DISPLAYED = 'ABCDE-FGHJK-MNPQR-STVWX';

describe('roomIdForPhrase', () => {
	it('derives a stable room id', async () => {
		// If this changes, every learner's devices stop finding each other's data.
		await expect(roomIdForPhrase(PHRASE)).resolves.toBe(
			// = sha256('sapling:sync:v1:ABCDEFGHJKMNPQRSTVWX'), checkable by hand.
			'e422ea0a3c5f6dfb4637dad3602cb6abe311deebe063577d0d697624b34c3d33'
		);
	});

	it('never returns the phrase itself', async () => {
		const roomId = await roomIdForPhrase(PHRASE);
		expect(roomId).not.toContain(PHRASE);
		expect(roomId).toMatch(/^[0-9a-f]{64}$/);
	});

	it('reaches the same room from every form a learner might type', async () => {
		const expected = await roomIdForPhrase(PHRASE);
		for (const typed of [
			DISPLAYED,
			PHRASE.toLowerCase(),
			`  ${DISPLAYED.toLowerCase()}  `,
			PHRASE.split('').join(' ')
		]) {
			await expect(roomIdForPhrase(typed)).resolves.toBe(expected);
		}
	});

	it('separates two different phrases', async () => {
		const a = await roomIdForPhrase(PHRASE);
		const b = await roomIdForPhrase('0123456789YZ0123456Y');
		expect(a).not.toBe(b);
	});

	it('refuses anything that is not a phrase', async () => {
		// A typo must not open a real, empty room: that failure is indistinguish-
		// able from a learner whose library has vanished.
		for (const junk of [
			'',
			'hello',
			PHRASE.slice(0, -1),
			`${PHRASE}7`,
			'U'.repeat(PHRASE_LENGTH)
		]) {
			await expect(roomIdForPhrase(junk)).resolves.toBeUndefined();
		}
	});
});
