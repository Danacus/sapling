import type { PracticeEnd } from '$lib/types';

export interface Ending {
	body: string;
	actions: { href: string; label: string }[];
	/** Whether trying again could help: the store or the connection may move. */
	retry: boolean;
}

export function endingFor(reason: PracticeEnd, message?: string): Ending {
	switch (reason) {
		case 'noWords':
			return {
				body: 'No words yet — a lesson practises words you already have.',
				actions: [
					{ href: '/converse', label: 'Have a conversation' },
					{ href: '/chat', label: 'Ask the assistant' }
				],
				retry: false
			};
		case 'nothingReviewed':
			return {
				body: 'Practice uses the words you have started learning. Review a few first, then put them to use here.',
				actions: [{ href: '/review', label: 'Go to Review' }],
				retry: false
			};
		case 'offline':
			return retry(
				"You're offline, and there is nothing left to practise. New challenges are written once you're back."
			);
		case 'writeFailed':
			return retry(message ?? 'Writing more challenges failed.');
		case 'nothingWritten':
			return retry('Nothing new could be written just now. Try again, or come back later.');
	}
}

function retry(body: string): Ending {
	return { body, actions: [], retry: true };
}
