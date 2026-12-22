/**
 * Which screens first run shows. The level step leads to a check that needs a model, so it
 * exists only with a key.
 */

type OnboardingStep = 'languages' | 'model' | 'level';

export type StartingPoint = 'scratch' | 'some';

interface StepsInput {
	/** `?add`: a further language on an existing library. */
	adding: boolean;
	/** A key to generate with: the one typed on the model step, or (adding) the stored one. */
	keyed: boolean;
	mockForced: boolean;
}

export function onboardingSteps({ adding, keyed, mockForced }: StepsInput): OnboardingStep[] {
	const steps: OnboardingStep[] = adding ? ['languages'] : ['languages', 'model'];
	if (keyed || mockForced) steps.push('level');
	return steps;
}

export const FINISH_HREF = '/';

export function startHref(start: StartingPoint): string {
	return start === 'scratch' ? '/explore/check?mode=starter' : '/explore/check';
}
