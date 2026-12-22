import { storedChoice } from '$lib/storage';

/** `kokoro` is any downloaded neural voice, whichever model and runtime speaks it. */
export type TtsEngine = 'kokoro' | 'webspeech' | 'off';

export type TtsVoice = 'auto' | 'zf_001' | 'zf_018' | 'zm_010';

export const { get: getTtsEngine, set: setTtsEngine } = storedChoice<TtsEngine>(
	'll.ttsEngine',
	['kokoro', 'webspeech', 'off'],
	() => 'kokoro'
);

export const { get: getTtsVoice, set: setTtsVoice } = storedChoice<TtsVoice>(
	'll.ttsVoice',
	['auto', 'zf_001', 'zf_018', 'zm_010'],
	() => 'auto'
);
