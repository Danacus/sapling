<!-- A bench for `$lib/tts`: any text, in any language, through the engine Settings chose. -->
<script lang="ts">
	import { getProfile } from '$lib/db';
	import { languageOption, targetTagOf } from '$lib/text';
	import {
		getTtsEngine,
		getTtsVoice,
		isMandarin,
		MANDARIN_SPEAKERS,
		ONLINE_MODEL,
		onlineSpeechReady,
		onlineVoiceFor,
		preloadVoice,
		setTtsVoice,
		sherpaSupports,
		speak,
		speechFailure,
		stopSpeaking,
		ttsAvailable,
		webSpeechAvailable
	} from '$lib/tts';
	import { errorMessage } from '$lib/errors';
	import Chips from '$lib/ui/Chips.svelte';
	import LanguagePicker from '$lib/ui/LanguagePicker.svelte';
	import PageHeader from '$lib/ui/PageHeader.svelte';
	import SectionCard from '$lib/ui/SectionCard.svelte';

	const CHINESE_SAMPLE = '你好，我想买三个苹果。';
	const ENGLISH_SAMPLE = "Hello, I'd like three apples, please.";

	let text = $state(ENGLISH_SAMPLE);
	/** `undefined` speaks untagged. */
	let language = $state<string>();
	let tags = $state(['zh-CN', 'en']);
	let voice = $state(getTtsVoice());
	const engine = getTtsEngine();

	$effect(() => {
		getProfile().then(
			(profile) => {
				language = targetTagOf(profile);
				if (isMandarin(language)) text = CHINESE_SAMPLE;
				if (language && !tags.includes(language)) tags = [...tags, language];
			},
			() => {}
		);
	});

	const engineLabel = $derived(
		engine === 'off'
			? 'Off'
			: engine === 'kokoro' && sherpaSupports(language)
				? 'Sherpa neural voice'
				: engine === 'online' && onlineSpeechReady() && onlineVoiceFor(language)
					? `${ONLINE_MODEL.label}, ${onlineVoiceFor(language)?.label}`
					: engine === 'online' && !webSpeechAvailable() && sherpaSupports(language)
						? 'Sherpa neural voice, if downloaded'
						: 'Browser built-in'
	);

	let speaking = $state(false);
	let stopped = false;
	let status = $state('Idle.');

	/** For its progress line; `speak` falls back to the browser voice if this fails. */
	async function loadVoice() {
		await preloadVoice(language, ({ loaded, total }) => {
			status = `Loading voice model: ${Math.round((loaded / (total || 1)) * 100)}%`;
		}).catch(() => {});
	}

	async function say() {
		speaking = true;
		stopped = false;
		const start = performance.now();
		try {
			if (engine === 'kokoro' && sherpaSupports(language)) await loadVoice();
			status = 'Synthesizing…';
			await speak(text.trim(), language);
			const seconds = ((performance.now() - start) / 1000).toFixed(1);
			const problem = speechFailure();
			status = stopped ? 'Stopped.' : (problem ?? `Done in ${seconds}s.`);
		} catch (cause) {
			status = errorMessage(cause, 'Something went wrong.');
		} finally {
			speaking = false;
		}
	}

	function stop() {
		stopped = true;
		stopSpeaking();
	}
</script>

<svelte:head>
	<title>Speech test bench</title>
</svelte:head>

<main class="shell shell-page">
	<PageHeader
		title="Speech test bench"
		eyebrow="Settings"
		back={{ href: '/settings', label: 'Back to settings' }}
	/>

	<SectionCard title="Say something" icon="speaker">
		<div class="field">
			<label class="label" for="tts-text">Text</label>
			<textarea class="input" id="tts-text" rows="4" bind:value={text}></textarea>
		</div>

		<div class="field">
			<LanguagePicker label="Language" bind:value={language} placeholder="e.g. Spanish" />
			<Chips
				label="Common languages"
				options={tags.map((tag) => ({ value: tag, label: languageOption(tag)?.name ?? tag }))}
				value={language}
				onchange={(tag) => (language = tag)}
			/>
			<p class="hint">
				Will use: {engineLabel}{ttsAvailable(language) ? '' : ', not available right now'}
			</p>
		</div>

		{#if engine === 'kokoro' && isMandarin(language)}
			<div class="field">
				<label class="label" for="tts-voice">Mandarin voice</label>
				<select class="input" id="tts-voice" bind:value={voice} onchange={() => setTtsVoice(voice)}>
					<option value="auto">Default (zf_001, female)</option>
					{#each MANDARIN_SPEAKERS as speaker (speaker.name)}
						<option value={speaker.name}>{speaker.label}</option>
					{/each}
				</select>
				<p class="hint">The same choice as in Settings.</p>
			</div>
		{/if}

		<div class="actions-row">
			<button
				type="button"
				class="btn btn-primary"
				onclick={say}
				disabled={speaking || !text.trim()}
			>
				{speaking ? 'Working…' : 'Speak'}
			</button>
			<button type="button" class="btn btn-ghost" onclick={stop} disabled={!speaking}>Stop</button>
		</div>
		<p class="hint" role="status">{status}</p>
	</SectionCard>
</main>

<style>
	textarea {
		resize: vertical;
	}
</style>
