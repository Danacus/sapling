import { clipsFor, getProfile, reviewCard, reviewQueue, undoCardReview } from '$lib/db';
import { syncRemotes } from '$lib/remotes';
import type { Grade } from '$lib/srs';
import { targetTagOf } from '$lib/text';
import { speak, ttsAvailable } from '$lib/tts';
import type { Clip, QueuedCard } from '$lib/types';
import { Action } from '$lib/ui/action.svelte';
import { load } from '$lib/ui/load.svelte';

import { clipPicker, shows } from '../review';

export class Sitting {
	clip = $state.raw<Clip>();

	/** `listen` cards that cannot play here. */
	#skipped = $state.raw<ReadonlySet<string>>(new Set());
	/** The card an undo put back, shown before the queue's head. */
	#restored = $state.raw<QueuedCard>();
	#turned = $state.raw<QueuedCard>();
	#filed = $state.raw<{ reviewId: string; card: QueuedCard }[]>([]);
	#shownAt = 0;
	/** Something was filed here, so leaving is worth a sync. */
	#dirty = false;
	readonly #clipOf = clipPicker((term) => clipsFor([term]));

	readonly saving = new Action('Could not save that review.');
	readonly opened = load(async () => {
		const [profile, queue] = await Promise.all([getProfile(), reviewQueue()]);
		return profile && { lang: targetTagOf(profile), queue, now: Date.now() };
	}, 'Could not open Review.');

	readonly lang = $derived(this.opened.data?.lang);
	readonly queue = $derived(this.opened.data?.queue);
	readonly current = $derived(
		this.#restored ?? this.queue?.cards.find((card) => !this.#skipped.has(card.card))
	);
	readonly revealed = $derived(this.current !== undefined && this.#turned === this.current);
	readonly canUndo = $derived(this.#filed.length > 0);

	constructor() {
		$effect(() => this.#present(this.current));
		$effect(() => this.#awaitLearningStep());
		$effect(() => {
			// Looked up ahead, so a front's sentence does not arrive after the front.
			for (const card of this.queue?.cards.slice(0, 3) ?? []) void this.#findClip(card);
		});
		$effect(() => () => {
			if (this.#dirty) void syncRemotes();
		});
	}

	#present(card: QueuedCard | undefined) {
		this.clip = undefined;
		if (!card) return;
		this.#shownAt = Date.now();
		if (shows(card, 'audio', false)) {
			if (ttsAvailable(this.lang)) void speak(card.item.term, this.lang);
			else this.#skipped = new Set([...this.#skipped, card.card]);
		}
		let live = true;
		void this.#findClip(card).then((clip) => {
			if (live) this.clip = clip;
		});
		return () => {
			live = false;
		};
	}

	/** Nothing to show, but a learning step falls due later today: read again then. */
	#awaitLearningStep() {
		const later = this.queue?.later;
		if (this.current || later === undefined) return;
		const wait = Math.max(1000, later - Date.now());
		const timer = setTimeout(() => void this.opened.refresh().catch(() => {}), wait);
		return () => clearTimeout(timer);
	}

	async #findClip(card: QueuedCard) {
		return shows(card, 'context', true) ? this.#clipOf(card.item.term) : undefined;
	}

	reveal = () => {
		const card = this.current;
		if (!card || this.revealed) return;
		this.#turned = card;
		if (card.back.includes('audio') && ttsAvailable(this.lang)) {
			void speak(card.item.term, this.lang);
		}
	};

	grade = (grade: Grade) =>
		this.saving.run(async () => {
			const card = this.current;
			if (!card || !this.revealed) return;
			const { reviewId } = await reviewCard(card.card, grade, Date.now() - this.#shownAt);
			this.#filed = [...this.#filed, { reviewId, card }];
			this.#dirty = true;
			await this.opened.refresh();
			this.#restored = undefined;
		});

	undo = () =>
		this.saving.run(async () => {
			const last = this.#filed.at(-1);
			if (!last) return;
			await undoCardReview(last.reviewId);
			this.#filed = this.#filed.slice(0, -1);
			this.#turned = undefined;
			this.#restored = last.card;
			await this.opened.refresh();
		});
}
