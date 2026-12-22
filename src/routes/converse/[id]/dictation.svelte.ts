import { appendDictation, dictationAvailable, listen, type DictationSession } from '$lib/asr';

interface DictationTarget {
	read(): string;
	write(text: string): void;
	done(): void;
}

/** The microphone. Create it during component setup; leaving the page closes it. */
export class Dictation {
	supported = $state(false);
	recording = $state(false);
	error = $state('');
	#session: DictationSession | undefined;

	constructor(
		private readonly tag: string | undefined,
		private readonly target: DictationTarget
	) {
		// Also warms the probe `listen` reads.
		$effect(() => {
			void dictationAvailable(tag).then((available) => (this.supported = available));
			return () => this.#session?.abort();
		});
	}

	toggle(): void {
		if (this.recording) return this.#session?.stop();
		this.error = '';
		const before = this.target.read();
		this.#session = listen(this.tag, {
			onTranscript: (text) => this.target.write(appendDictation(before, text)),
			onEnd: (message) => {
				this.recording = false;
				this.#session = undefined;
				if (message) this.error = message;
				this.target.done();
			}
		});
		if (this.#session) this.recording = true;
		else this.error = 'Dictation could not start. Type your reply instead.';
	}

	abort(): void {
		this.error = '';
		this.#session?.abort();
	}
}
