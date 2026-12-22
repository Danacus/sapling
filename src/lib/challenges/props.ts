import type { RomanizedToken } from '$lib/romanize';
import type { AnswerOf, ChallengeOf, ChallengeType, Graded, ScreenOf } from '$lib/types';

export interface ChallengeProps<T extends ChallengeType> {
	challenge: ChallengeOf<T>;
	screen: ScreenOf<T>;
	graded?: Graded;
	onanswer: (answer: AnswerOf<T>) => void;
	targetLanguage?: string;
	nativeLanguage?: string;
	targetLanguageTag?: string;
	tokenize?: ((text: string) => RomanizedToken[]) | null;
}
