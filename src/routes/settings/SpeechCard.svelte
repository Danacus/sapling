<script lang="ts">
	import {
		dictationCoversLanguage,
		dictationDownloadBytes,
		dictationModelInstalled
	} from '$lib/asr';
	import { formatBytes } from '$lib/format-bytes';
	import { startTask } from '$lib/tasks';
	import { targetTagOf } from '$lib/text';
	import {
		getTtsEngine,
		getTtsVoice,
		isMandarin,
		MANDARIN_SPEAKERS,
		setTtsEngine,
		setTtsVoice,
		sherpaSupports,
		voiceDownloadBytes
	} from '$lib/tts';
	import type { Profile } from '$lib/types';
	import SectionCard from '$lib/ui/SectionCard.svelte';

	import AudioCache from './AudioCache.svelte';
	import DownloadButton from './DownloadButton.svelte';
	import JumpLink from './JumpLink.svelte';

	let { profile }: { profile: Profile } = $props();

	const tag = $derived(targetTagOf(profile));

	let engine = $state(getTtsEngine());
	let voice = $state(getTtsVoice());
</script>

<SectionCard title="Speech" icon="speaker" delay={160}>
	<div class="field">
		<label class="label" for="settings-tts-engine">Voice engine</label>
		<select
			id="settings-tts-engine"
			class="input"
			bind:value={engine}
			onchange={() => setTtsEngine(engine)}
		>
			<option value="kokoro">Sherpa neural voices</option>
			<option value="webspeech">Browser built-in</option>
			<option value="off">Off</option>
		</select>
		{#if engine === 'kokoro'}
			<p class="hint">
				{#if sherpaSupports(tag)}
					Mandarin, Cantonese, and English; other languages use the browser voice.
				{:else}
					Sherpa has no {profile.targetLanguage} voice; your browser speaks it instead.
				{/if}
			</p>
		{/if}
	</div>

	{#if engine === 'kokoro'}
		{#if isMandarin(tag)}
			<div class="field">
				<label class="label" for="settings-tts-voice">Mandarin voice</label>
				<select
					id="settings-tts-voice"
					class="input"
					bind:value={voice}
					onchange={() => setTtsVoice(voice)}
				>
					<option value="auto">Default (zf_001, female)</option>
					{#each MANDARIN_SPEAKERS as speaker (speaker.name)}
						<option value={speaker.name}>{speaker.label}</option>
					{/each}
				</select>
			</div>
		{/if}

		<div class="field">
			<DownloadButton
				kind="tts-model"
				label="Download the voice"
				ready="Voice model ready"
				start={() => startTask('tts-model', tag ?? '')}
			/>
			<p class="hint">
				Downloads {#await voiceDownloadBytes(tag) then bytes}{formatBytes(bytes)}{/await} once, then works
				offline.
			</p>
		</div>
	{/if}

	<!-- A size of 0 means a browser, which dictates through Web Speech. -->
	{#await Promise.all( [dictationDownloadBytes(), dictationModelInstalled(), dictationCoversLanguage(tag)] ) then [bytes, installed, covered]}
		{#if bytes > 0}
			<div class="field">
				<span class="label">Dictation</span>
				<p class="hint">
					{installed ? 'Transcribes' : `${formatBytes(bytes)} download; transcribes`} on this device.
				</p>
				{#if !covered}
					<p class="hint">
						{profile.targetLanguage} is not covered, so the microphone button stays hidden.
					</p>
				{/if}
				<DownloadButton
					kind="asr-model"
					label="Download"
					ready="Dictation model ready"
					{installed}
					start={() => startTask('asr-model', undefined)}
				/>
			</div>
		{/if}
	{/await}

	<AudioCache />

	<JumpLink href="/tts-test">Test voices</JumpLink>
</SectionCard>
