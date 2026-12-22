/**
 * Dictation over Web Speech, which Firefox lacks: callers must not offer the control where it
 * is missing. The DOM lib does not declare these types.
 */

interface AlternativeLike {
	readonly transcript: string;
}

interface ResultLike {
	readonly length: number;
	readonly isFinal: boolean;
	readonly [index: number]: AlternativeLike | undefined;
}

export interface ResultListLike {
	readonly length: number;
	readonly [index: number]: ResultLike | undefined;
}

interface RecognitionLike {
	lang: string;
	continuous: boolean;
	interimResults: boolean;
	maxAlternatives: number;
	start(): void;
	stop(): void;
	abort(): void;
	onresult: ((event: { results: ResultListLike }) => void) | null;
	onerror: ((event: { error: string }) => void) | null;
	onend: (() => void) | null;
}

type RecognitionCtor = new () => RecognitionLike;

export interface DictationHandlers {
	/**
	 * The transcript so far. Called repeatedly as the engine revises its guess,
	 * each call superseding the last, with `final` true on the one that sticks.
	 */
	onTranscript(text: string, final: boolean): void;
	/**
	 * The session is over. `message` only when the learner needs telling, such as a blocked
	 * microphone.
	 */
	onEnd(message?: string): void;
}

export interface DictationSession {
	stop(): void;
	abort(): void;
}

function recognitionCtor(): RecognitionCtor | undefined {
	const scope = globalThis as {
		SpeechRecognition?: RecognitionCtor;
		webkitSpeechRecognition?: RecognitionCtor;
	};
	return scope.SpeechRecognition ?? scope.webkitSpeechRecognition;
}

export function webSpeechRecognitionAvailable(): boolean {
	return recognitionCtor() !== undefined;
}

/**
 * The session's one transcript, final once no result is still being revised. Joined raw: Chrome
 * puts any separating space inside the continuation.
 */
export function bestTranscript(results: ResultListLike): { text: string; final: boolean } {
	let text = '';
	let final = results.length > 0;

	for (let index = 0; index < results.length; index++) {
		const result = results[index];
		if (!result) continue;
		text += result[0]?.transcript ?? '';
		if (!result.isFinal) final = false;
	}

	return { text: text.trim(), final };
}

/** What to tell the learner, or `undefined`: `no-speech` and `aborted` are not failures. */
export function micErrorMessage(code: string): string | undefined {
	switch (code) {
		case 'not-allowed':
		case 'service-not-allowed':
			return 'Microphone access is blocked. Allow it in your browser settings to dictate.';
		case 'audio-capture':
			return 'No microphone found.';
		case 'network':
			return 'Dictation could not reach the speech service.';
		default:
			return undefined;
	}
}

/**
 * Opens the microphone for one utterance. `undefined` means it never started and no handler
 * will fire; otherwise `onEnd` fires exactly once.
 */
export function dictateWithWebSpeech(
	tag: string,
	handlers: DictationHandlers
): DictationSession | undefined {
	const Recognition = recognitionCtor();
	if (!Recognition) return undefined;

	let recognition: RecognitionLike;
	try {
		recognition = new Recognition();
	} catch (cause) {
		console.warn('[asr] Could not create a recognizer.', cause);
		return undefined;
	}

	recognition.lang = tag;
	// One utterance, then stop: a conversation turn is a sentence or two, and
	// continuous mode leaves the mic open through the learner's thinking.
	recognition.continuous = false;
	recognition.interimResults = true;
	recognition.maxAlternatives = 1;

	let message: string | undefined;
	let ended = false;

	recognition.onresult = (event) => {
		const { text, final } = bestTranscript(event.results);
		handlers.onTranscript(text, final);
	};

	recognition.onerror = (event) => {
		message = micErrorMessage(event.error);
		if (message) console.warn('[asr] Speech recognition failed.', event.error);
	};

	recognition.onend = () => {
		if (ended) return;
		ended = true;
		handlers.onEnd(message);
	};

	try {
		recognition.start();
	} catch (cause) {
		// Chrome throws here if a recognizer is already running.
		console.warn('[asr] Could not start listening.', cause);
		return undefined;
	}

	const guard = (act: () => void) => (): void => {
		try {
			act();
		} catch (cause) {
			console.warn('[asr] Could not stop listening.', cause);
		}
	};

	return {
		stop: guard(() => recognition.stop()),
		abort: guard(() => recognition.abort())
	};
}
