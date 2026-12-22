<!--
	The free round, built locally from known words: pick one tile from each column until every
	pair is matched.
-->
<script lang="ts">
	import type { ChallengeProps } from '$lib/challenges/props';
	import { readingSlot, storedReading } from '$lib/challenges/readings';
	import { speak } from '$lib/tts';
	import { createAnswerLock } from '$lib/challenges/blocks/answer-lock.svelte.js';
	import PromptHeader from '$lib/challenges/blocks/PromptHeader.svelte';
	import TapOption from '$lib/challenges/blocks/TapOption.svelte';

	let {
		challenge,
		screen,
		onanswer,
		targetLanguageTag,
		tokenize = null
	}: ChallengeProps<'match-pairs'> = $props();

	const readings = $derived({ sentence: screen.readings, byTerm: new Map<string, boolean>() });

	/** Only the left column is target-language text. */
	function leftSlot(text: string, rom: string | undefined) {
		return readingSlot(tokenize, readings, text, rom);
	}

	function textKey(text: string): string {
		return text.trim().toLowerCase().replace(/\s+/g, ' ');
	}

	/** By text, so two tiles with one label are interchangeable. */
	function isValidPair(leftText: string, rightText: string): boolean {
		const left = textKey(leftText);
		const right = textKey(rightText);
		return challenge.pairs.some((p) => textKey(p.a) === left && textKey(p.b) === right);
	}

	const SHAKE_MS = 460;
	const FINISH_MS = 420;

	interface Tile {
		pair: number;
		text: string;
		rom?: string;
	}

	function shuffled(tiles: Tile[]): Tile[] {
		const out = [...tiles];
		for (let i = out.length - 1; i > 0; i--) {
			const j = Math.floor(Math.random() * (i + 1));
			[out[i], out[j]] = [out[j], out[i]];
		}
		return out;
	}

	// Both columns are shuffled independently, otherwise the answer is the
	// identity mapping and the exercise is a row-by-row read.
	const left = $derived(
		shuffled(challenge.pairs.map((p, pair) => ({ pair, text: p.a, rom: p.aRom })))
	);
	const right = $derived(
		shuffled(challenge.pairs.map((p, pair) => ({ pair, text: p.b, rom: p.bRom })))
	);

	let matchedLeft = $state<number[]>([]);
	let matchedRight = $state<number[]>([]);
	let selectedLeft = $state<number | null>(null);
	let selectedRight = $state<number | null>(null);
	let wrong = $state<{ left: number; right: number } | null>(null);
	let poppedLeft = $state<number | null>(null);
	let poppedRight = $state<number | null>(null);
	let mistakes = $state(0);
	let busy = $state(false);
	let done = $state(false);

	let timers: ReturnType<typeof setTimeout>[] = [];

	function later(fn: () => void, ms: number): void {
		timers.push(setTimeout(fn, ms));
	}

	const lock = createAnswerLock(
		() => challenge.id,
		() => {
			matchedLeft = [];
			matchedRight = [];
			selectedLeft = null;
			selectedRight = null;
			wrong = null;
			poppedLeft = null;
			poppedRight = null;
			mistakes = 0;
			busy = false;
			done = false;
		}
	);

	$effect(() => {
		void challenge.id;
		return () => {
			for (const timer of timers) clearTimeout(timer);
			timers = [];
		};
	});

	const remaining = $derived(challenge.pairs.length - matchedLeft.length);

	function isMatchedLeft(pair: number): boolean {
		return matchedLeft.includes(pair);
	}

	function isMatchedRight(pair: number): boolean {
		return matchedRight.includes(pair);
	}

	function resolve(): void {
		if (selectedLeft === null || selectedRight === null) return;

		if (isValidPair(challenge.pairs[selectedLeft].a, challenge.pairs[selectedRight].b)) {
			const leftPair = selectedLeft;
			const rightPair = selectedRight;
			matchedLeft = [...matchedLeft, leftPair];
			matchedRight = [...matchedRight, rightPair];
			poppedLeft = leftPair;
			poppedRight = rightPair;
			selectedLeft = null;
			selectedRight = null;
			later(() => {
				poppedLeft = null;
				poppedRight = null;
			}, 400);

			if (matchedLeft.length === challenge.pairs.length && !done) {
				done = true;
				busy = true;
				later(finish, FINISH_MS);
			}
			return;
		}

		mistakes++;
		wrong = { left: selectedLeft, right: selectedRight };
		busy = true;
		later(() => {
			wrong = null;
			selectedLeft = null;
			selectedRight = null;
			busy = false;
		}, SHAKE_MS);
	}

	function finish(): void {
		lock.commit();
		onanswer({ mistakes });
	}

	function stateOf(matched: boolean, selected: boolean, shaking: boolean) {
		if (shaking) return 'wrong' as const;
		if (matched) return 'correct' as const;
		return selected ? ('selected' as const) : ('idle' as const);
	}

	/** Only on selection: a deselecting tap is not asking to hear it. */
	function tapLeft(pair: number): void {
		if (busy || done || isMatchedLeft(pair)) return;
		const selecting = selectedLeft !== pair;
		selectedLeft = selecting ? pair : null;
		if (selecting) void speak(challenge.pairs[pair].a, targetLanguageTag);
		resolve();
	}

	function tapRight(pair: number): void {
		if (busy || done || isMatchedRight(pair)) return;
		selectedRight = selectedRight === pair ? null : pair;
		resolve();
	}
</script>

<div class="match">
	<PromptHeader
		kicker="Tap the matching pairs"
		size="md"
		prompt={remaining > 0
			? `${remaining} pair${remaining === 1 ? '' : 's'} to go`
			: 'All matched — nice.'}
	/>

	<div class="columns">
		<div class="column">
			{#each left as tile (tile.pair)}
				{@const slot = leftSlot(tile.text, tile.rom)}
				<TapOption
					text={tile.text}
					reading={slot.reading}
					tokens={slot.tokens}
					fill
					selection="toggle"
					state={stateOf(
						isMatchedLeft(tile.pair),
						selectedLeft === tile.pair,
						wrong?.left === tile.pair
					)}
					pop={poppedLeft === tile.pair}
					disabled={isMatchedLeft(tile.pair) || done}
					onclick={() => tapLeft(tile.pair)}
				/>
			{/each}
		</div>

		<div class="column">
			{#each right as tile (tile.pair)}
				<TapOption
					text={tile.text}
					reading={storedReading(readings, tile.rom)}
					fill
					selection="toggle"
					state={stateOf(
						isMatchedRight(tile.pair),
						selectedRight === tile.pair,
						wrong?.right === tile.pair
					)}
					pop={poppedRight === tile.pair}
					disabled={isMatchedRight(tile.pair) || done}
					onclick={() => tapRight(tile.pair)}
				/>
			{/each}
		</div>
	</div>
</div>

<style>
	.match {
		display: flex;
		flex-direction: column;
	}

	.columns {
		position: relative;
		display: grid;
		grid-template-columns: 1fr 1fr;
		gap: 0.75rem;
	}

	.columns::before {
		content: '';
		position: absolute;
		top: 0;
		bottom: 0;
		left: 50%;
		border-left: 1px dashed var(--border-strong);
		opacity: 0.75;
		pointer-events: none;
	}

	.column {
		position: relative;
		display: flex;
		flex-direction: column;
		gap: 0.7rem;
	}
</style>
