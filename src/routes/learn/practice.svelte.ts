/**
 * The practice screen's state. The core decides everything and is called in order, so an answer
 * is filed before the next pick without being awaited here.
 */

import {
	answerChallenge,
	nextChallenge,
	practiceClip,
	practiceSummary,
	reportChallenge,
	skipChallenge,
	startPractice
} from '$lib/db';
import { isMockMode } from '$lib/llm';
import { getListeningMode, getRomanizationMode } from '$lib/prefs';
import { syncRemotes } from '$lib/remotes';
import { writtenWithReadings } from '$lib/romanize';
import { isBusy, startTask } from '$lib/tasks';
import { taskStore } from '$lib/tasks/store.svelte';
import { targetTagOf } from '$lib/text';
import { ttsAvailable, warmSpeech } from '$lib/tts';
import type {
	ChallengeAnswer,
	Clip,
	Graded,
	PracticeChallenge,
	PracticeSummary,
	Profile
} from '$lib/types';
import { endingFor, type Ending } from './ending';

export class Practice {
	/** `waiting`: the most urgent word has nothing until a batch lands. */
	phase = $state<'loading' | 'playing' | 'waiting' | 'over'>('loading');
	step = $state.raw<PracticeChallenge>();
	graded = $state.raw<Graded>();
	skipped = $state(false);
	overturned = $state(false);
	clip = $state.raw<Clip>();
	answered = $state(0);
	/** Set when practice stopped by itself; absent when the learner did. */
	ending = $state.raw<Ending>();
	summary = $state.raw<PracticeSummary>();

	readonly tag: string | undefined;
	readonly mock = isMockMode();

	readonly #writing = $derived(isBusy(taskStore.latestOf('top-up')));
	#unsent = false;
	/** Bumped per step, so a warm-up or clip for an older one stops. */
	#shown = 0;
	#picking = false;

	constructor(profile: Profile) {
		this.tag = targetTagOf(profile);
		// A settled batch, whatever came of it, is when to look again.
		$effect(() => {
			if (this.phase === 'waiting' && !this.#writing) void this.next();
		});
		// The tray would sit on the feedback banner.
		$effect(() => {
			taskStore.setHidden(this.phase === 'playing');
			return () => taskStore.setHidden(false);
		});
		$effect(() => () => {
			this.#shown++;
			this.#send();
		});
	}

	async start(): Promise<void> {
		this.answered = 0;
		this.ending = undefined;
		const device = {
			romanizationMode: getRomanizationMode(),
			audio: getListeningMode() && ttsAvailable(this.tag),
			readings: writtenWithReadings(this.tag)
		};
		await this.#try(() => startPractice(device));
		if (!this.ending) await this.next();
	}

	async next(): Promise<void> {
		// A second Continue would pass over the challenge the first is fetching.
		if (this.#picking) return;
		this.#picking = true;
		await this.#pick();
		this.#picking = false;
	}

	async #pick(): Promise<void> {
		this.ending = undefined;
		if (this.phase === 'over') this.phase = 'loading';
		const canWrite = this.mock || navigator.onLine !== false;
		const step = await this.#try(() => nextChallenge({ canWrite, refilling: this.#writing }));
		if (!step) return;
		if (step.kind === 'ended') return this.#end(endingFor(step.reason, step.message));
		if (step.kind === 'challenge') this.#show(step);
		this.phase = step.kind === 'challenge' ? 'playing' : 'waiting';
		if (step.refill && !this.#writing) startTask('top-up', undefined);
	}

	answer(answer: ChallengeAnswer): Promise<void> {
		return this.#grade(() => answerChallenge(answer));
	}

	skip(): Promise<void> {
		return this.#grade(skipChallenge, true);
	}

	/** The answer to `step` counts after all; the learner may have moved on since. */
	overturn(step: PracticeChallenge): void {
		if (step === this.step) this.overturned = true;
	}

	/** Stays on the challenge: one worth reporting is often one worth explaining. */
	report(): void {
		void reportChallenge().catch(() => {});
	}

	finish(): Promise<void> {
		return this.#end();
	}

	#show(step: PracticeChallenge): void {
		this.step = step;
		this.graded = undefined;
		this.skipped = false;
		this.overturned = false;
		this.clip = undefined;
		void this.#warm(step.served.audio, ++this.#shown);
	}

	async #warm(texts: string[], shown: number): Promise<void> {
		for (const text of texts) {
			if (shown !== this.#shown) return;
			await warmSpeech(text, this.tag);
		}
	}

	async #grade(file: () => Promise<Graded>, skipped = false): Promise<void> {
		if (this.graded) return;
		const graded = await this.#try(file);
		if (!graded) return;
		this.skipped = skipped;
		this.graded = graded;
		this.answered++;
		this.#unsent = true;
		const shown = this.#shown;
		const clip = await practiceClip().catch(() => undefined);
		if (shown === this.#shown) this.clip = clip;
	}

	async #end(ending?: Ending): Promise<void> {
		this.#shown++;
		this.summary = await this.#try(practiceSummary);
		this.ending ??= ending;
		this.phase = 'over';
		this.#send();
	}

	#send(): void {
		if (!this.#unsent) return;
		this.#unsent = false;
		void syncRemotes();
	}

	async #try<T>(call: () => Promise<T>): Promise<T | undefined> {
		try {
			return await call();
		} catch (cause) {
			const why = cause instanceof Error ? cause.message : 'Something went wrong.';
			this.ending = { body: why, actions: [], retry: true };
			this.phase = 'over';
			return undefined;
		}
	}
}
