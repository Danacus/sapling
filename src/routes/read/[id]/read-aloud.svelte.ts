import { speak, stopSpeaking, warmSpeech } from '$lib/tts';

export class ReadAloud {
	playing = $state(false);
	#run = 0;

	constructor() {
		$effect(() => () => this.stop());
	}

	stop(): void {
		this.#run += 1;
		this.playing = false;
		stopSpeaking();
	}

	async start(lines: readonly string[], lang: string | undefined): Promise<void> {
		const run = ++this.#run;
		const live = () => this.#run === run;
		this.playing = true;
		// Synthesis runs ahead of playback, or every line would start with a pause.
		void (async () => {
			for (const line of lines) if (live()) await warmSpeech(line, lang);
		})();
		try {
			for (const line of lines) if (live()) await speak(line, lang);
		} finally {
			if (live()) this.playing = false;
		}
	}
}
