import { errorMessage } from '$lib/errors';

/** The message on its way: on screen until it is answered, kept for a retry when it is not. */
export class Sending {
	text = $state('');
	busy = $state(false);
	error = $state('');

	/** `reply` asks for the answer and puts the whole exchange on screen. */
	constructor(private readonly reply: (text: string) => Promise<void>) {}

	async send(text: string): Promise<void> {
		if (this.busy) return;
		this.text = text;
		this.busy = true;
		this.error = '';
		try {
			await this.reply(text);
			this.text = '';
		} catch (cause) {
			this.error = errorMessage(cause, 'Something went wrong.');
		} finally {
			this.busy = false;
		}
	}
}
