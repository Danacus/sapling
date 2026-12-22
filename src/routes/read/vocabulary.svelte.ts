import { getAllItems, getKnownTerms, getProfile } from '$lib/db';
import { tokenizeByTerms, type AnnotateContext, type TokenizeFn } from '$lib/reading';
import { hasLocalRomanizer, loadRomanizer } from '$lib/romanize';
import { targetTagOf } from '$lib/text';
import type { KnowledgeItem, Profile } from '$lib/types';

export class Vocabulary {
	profile = $state.raw<Profile>();
	items = $state.raw<KnowledgeItem[]>([]);
	knownTerms = $state.raw<string[]>([]);
	/** The romanizer's once its lazy chunk lands; without one, no readings. */
	tokenize = $state.raw<TokenizeFn>(tokenizeByTerms);
	readonly lang = $derived(targetTagOf(this.profile));

	/** `false` without a profile: the root layout is redirecting to onboarding. */
	async load(): Promise<boolean> {
		const [profile] = await Promise.all([getProfile(), this.refresh()]);
		if (!profile) return false;
		this.profile = profile;
		if (hasLocalRomanizer(this.lang)) {
			void loadRomanizer(this.lang).then(
				(romanizer) => {
					if (romanizer) this.tokenize = (text, terms) => romanizer.tokenize(text, terms);
				},
				() => undefined
			);
		}
		return true;
	}

	async refresh(): Promise<void> {
		[this.items, this.knownTerms] = await Promise.all([getAllItems(), getKnownTerms()]);
	}

	context(
		mode: AnnotateContext['mode'],
		rolls: AnnotateContext['rolls'] = new Map()
	): AnnotateContext {
		return { items: this.items, knownTerms: this.knownTerms, mode, rolls };
	}
}
