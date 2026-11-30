<script lang="ts">
	import { tick } from 'svelte';

	import { browser } from '$app/environment';

	import {
		DEFAULT_MODEL,
		exportData,
		getApiKey,
		getBaseUrl,
		getModel,
		getProfile,
		getReasoningEffort,
		getRequestItems,
		importData,
		MAX_REQUEST_ITEMS,
		REASONING_EFFORTS,
		setApiKey,
		setBaseUrl,
		resetData,
		setModel,
		setReasoningEffort,
		setRequestItems,
		type ReasoningEffort
	} from '$lib/db';
	import {
		dictationCoversLanguage,
		dictationDownloadBytes,
		dictationModelInstalled
	} from '$lib/asr';
	import { getUsageTotals, REQUEST_ITEMS, type UsageTotals } from '$lib/llm';
	import { isOpenRouterEndpoint } from '$lib/llm/openrouter-auth';
	import { inTauri } from '$lib/platform';
	import { startTask } from '$lib/tasks';
	import { taskStore } from '$lib/tasks/store.svelte';
	import {
		BAD_CODE,
		clearTaalCode,
		getTaalCode,
		lastTaalOutcome,
		pushTaal,
		setTaalCode,
		type TaalRecord
	} from '$lib/taal';
	import {
		BAD_PHRASE,
		clearSyncPhrase,
		formatPhrase,
		getSyncPhrase,
		isSyncAvailable,
		isSyncEnabled,
		lastSyncOutcome,
		pairDevice as pairWithPhrase,
		probeSync,
		runSync,
		setSyncEnabled,
		SYNC_URL,
		type SyncProbeResult,
		type SyncRecord
	} from '$lib/sync';
	import {
		audioCacheBytes,
		AUDIO_CACHE_MAX_BYTES,
		clearAudioCache,
		formatCacheSize,
		formatMb,
		getTtsEngine,
		getTtsVoice,
		isMandarin,
		sherpaSupports,
		MANDARIN_SPEAKERS,
		RUNTIME_DOWNLOAD_BYTES,
		setTtsEngine,
		setTtsVoice,
		voiceDownloadBytes,
		type TtsEngine,
		type TtsVoice
	} from '$lib/tts';
	import { targetTagOf } from '$lib/text';
	import type { Profile } from '$lib/types';
	import { balanceColumns } from '$lib/ui/balance';
	import BackLink from '$lib/ui/BackLink.svelte';
	import InlineStatus from '$lib/ui/InlineStatus.svelte';
	import ModelPicker from '$lib/ui/ModelPicker.svelte';
	import OpenRouterConnect from '$lib/ui/OpenRouterConnect.svelte';
	import {
		applyTheme,
		getListeningMode,
		getOcrModelSize,
		getRomanizationMode,
		getThemeMode,
		setListeningMode,
		setOcrModelSize,
		setRomanizationMode,
		setThemeMode,
		type OcrModelSize,
		type RomanizationMode,
		type ThemeMode
	} from '$lib/prefs';
	import Spinner from '$lib/ui/Spinner.svelte';

	type Status = 'idle' | 'saved' | 'error';

	const ROMANIZATION_MODES: { value: RomanizationMode; label: string }[] = [
		{ value: 'off', label: 'Off' },
		{ value: 'on', label: 'On' },
		{ value: 'adaptive', label: 'Adaptive' }
	];
	const THEME_MODES: { value: ThemeMode; label: string }[] = [
		{ value: 'system', label: 'System' },
		{ value: 'light', label: 'Light' },
		{ value: 'dark', label: 'Dark' }
	];
	const REASONING_EFFORT_LABELS: Record<ReasoningEffort, string> = {
		default: 'Provider default',
		minimal: 'Minimal',
		low: 'Low',
		medium: 'Medium',
		high: 'High',
		max: 'Max'
	};

	let loading = $state(true);
	let loadError = $state('');
	let profile = $state<Profile | undefined>(undefined);

	// Display -----------------------------------------------------------------------
	let themeMode = $state<ThemeMode>('system');
	let romanizationMode = $state<RomanizationMode>('on');
	let listeningMode = $state(true);
	let ocrModelSize = $state<OcrModelSize>('mobile');

	// Speech ----------------------------------------------------------------------
	let ttsEngine = $state<TtsEngine>('kokoro');
	let ttsVoice = $state<TtsVoice>('auto');
	/**
	 * The download is a background task, so its state is the runner's: still
	 * right after a navigation, and watchable from the tray anywhere.
	 */
	const preloadTask = $derived(taskStore.latestOf('tts-model'));
	const preloading = $derived(
		preloadTask?.status === 'queued' || preloadTask?.status === 'running'
	);
	let preloadStatus = $state<Status>('idle');
	let preloadMessage = $state('');

	// Dictation ---------------------------------------------------------------
	//
	// Only a Tauri host has a recognizer to download: a browser dictates through
	// Web Speech, which downloads nothing and is not a choice anyone makes here.
	// So the whole row is hidden unless the host answers with a size.
	/** Bytes a first install costs, or 0 where there is nothing to install. */
	let dictationBytes = $state(0);
	let dictationInstalled = $state(false);
	/** Whether the host's model covers the learner's language, downloaded or not. */
	let dictationCoversTarget = $state(true);
	const dictationTask = $derived(taskStore.latestOf('asr-model'));
	const dictating = $derived(
		dictationTask?.status === 'queued' || dictationTask?.status === 'running'
	);
	let dictationStatus = $state<Status>('idle');
	let dictationMessage = $state('');

	/** Stored spoken clips, in bytes. 0 until the first read comes back. */
	let audioBytes = $state(0);
	let clearingAudio = $state(false);
	let audioCacheStatus = $state<Status>('idle');
	let audioCacheMessage = $state('');

	// LLM: endpoint + key + model, applied together ---------------------------------
	let baseUrlInput = $state('');
	let apiKeySet = $state(false);
	let apiKeyInput = $state('');
	let modelInput = $state(DEFAULT_MODEL);
	/** The endpoint field, settled for a moment, so typing a URL lists its models once. */
	let modelsBaseUrl = $state<string | undefined>(undefined);
	$effect(() => {
		const url = baseUrlInput;
		const timer = setTimeout(() => (modelsBaseUrl = url), 600);
		return () => clearTimeout(timer);
	});
	let llmStatus = $state<Status>('idle');
	let llmMessage = $state('');

	// Lesson generation: the model-call knobs, for tuning cost and output size.
	let reasoningEffort = $state<ReasoningEffort>('low');
	/** Blank means the built-in {@link REQUEST_ITEMS}. */
	let requestItemsInput = $state('');

	// Usage -------------------------------------------------------------------------
	let usage = $state<UsageTotals>({ promptTokens: 0, completionTokens: 0, requests: 0 });

	// Sync --------------------------------------------------------------------------
	// Everything here takes effect on the *next* boot: the sync backend is chosen
	// when the leader worker builds the store, so the UI offers a reload rather
	// than pretending a switch flipped mid-session did anything.
	let syncAvailable = $state(false);
	let syncEnabled = $state(false);
	let syncPhrase = $state<string | undefined>(undefined);
	/** The phrase is a credential; it is covered until asked for. */
	let syncRevealed = $state(false);
	let pairInput = $state('');
	/** Adopting a *different* phrase re-points this device, so it asks first. */
	let pairStage = $state<'idle' | 'confirm'>('idle');
	/** Pairing runs a first cycle, which takes a moment. */
	let pairing = $state(false);
	let syncStatus = $state<Status>('idle');
	let syncMessage = $state('');
	let syncNeedsReload = $state(false);
	/** Live connection check — the only honest feedback sync can give. */
	let probing = $state(false);
	let probe = $state<SyncProbeResult | undefined>(undefined);
	let syncing = $state(false);
	/** What the last cycle did, from wherever it ran — boot, a session, or here. */
	let lastRun = $state<SyncRecord | undefined>(undefined);

	// Taal ------------------------------------------------------------------------
	// The leaderboard's connect code. Pushing happens on its own triggers
	// (`$lib/taal`); this card only stores the code and reads the last outcome.
	let taalConnected = $state(false);
	let taalInput = $state('');
	let taalSaving = $state(false);
	let taalError = $state('');
	let taalLast = $state<TaalRecord | undefined>(undefined);

	// Export / import -----------------------------------------------------------
	let exportStatus = $state<Status>('idle');
	let exportMessage = $state('');
	let importing = $state(false);
	let importStatus = $state<Status>('idle');
	let importMessage = $state('');

	// Danger zone -----------------------------------------------------------------
	let resetStage = $state<'idle' | 'confirm'>('idle');
	let resetInput = $state('');
	let resetting = $state(false);
	let resetError = $state('');

	$effect(() => {
		if (!browser) return;

		let cancelled = false;
		loading = true;
		loadError = '';

		getProfile()
			.then((loadedProfile) => {
				if (cancelled) return;
				profile = loadedProfile;

				apiKeySet = getApiKey() !== undefined;
				modelInput = getModel();
				baseUrlInput = getBaseUrl() ?? '';
				modelsBaseUrl = baseUrlInput;
				reasoningEffort = getReasoningEffort();
				const storedItems = getRequestItems();
				requestItemsInput = storedItems === undefined ? '' : String(storedItems);
				romanizationMode = getRomanizationMode();
				listeningMode = getListeningMode();
				ocrModelSize = getOcrModelSize();
				themeMode = getThemeMode();

				ttsEngine = getTtsEngine();
				ttsVoice = getTtsVoice();

				syncAvailable = isSyncAvailable();
				syncEnabled = isSyncEnabled();
				syncPhrase = getSyncPhrase();
				lastRun = lastSyncOutcome();
				taalConnected = getTaalCode() !== undefined;
				taalLast = lastTaalOutcome();
				// Goes to the network, so it must not hold up the page.
				if (syncEnabled) void checkSyncConnection();

				// Walks Cache Storage, so it must not hold up the rest of the page;
				// it reports 0 rather than failing if the cache is unreachable.
				void audioCacheBytes().then((bytes) => {
					if (!cancelled) audioBytes = bytes;
				});

				// Crosses to the host on the desktop, and is already known on the
				// web — either way it is not worth waiting for.
				void voiceDownloadBytes(targetTagOf(loadedProfile)).then((bytes) => {
					if (!cancelled) downloadSize = formatMb(bytes);
				});

				// The same, for the recognizer. Both answer 0 rather than
				// rejecting on a host that has none, because neither is awaited.
				void dictationDownloadBytes().then((bytes) => {
					if (!cancelled) dictationBytes = bytes;
				});
				void dictationModelInstalled().then((installed) => {
					if (!cancelled) dictationInstalled = installed;
				});
				void dictationCoversLanguage(targetTagOf(loadedProfile)).then((covers) => {
					if (!cancelled) dictationCoversTarget = covers;
				});

				usage = getUsageTotals();

				loading = false;
				// A link to a field (the home screen's "Add a key" goes to
				// #settings-api-key) arrives while the spinner is up, so the
				// browser's own jump to the hash found nothing: do it now.
				void tick().then(() => {
					if (!cancelled) focusFromHash();
				});
			})
			.catch((cause) => {
				if (cancelled) return;
				loadError = cause instanceof Error ? cause.message : 'Could not load your settings.';
				loading = false;
			});

		return () => {
			cancelled = true;
		};
	});

	/**
	 * Whether Kokoro can actually pronounce what this learner is studying. It
	 * speaks Mandarin, Cantonese and English; everyone else gets the browser's own
	 * voice — worth saying out loud rather than leaving them to wonder why the
	 * download changed nothing.
	 */
	const targetTag = $derived(targetTagOf(profile));
	const sherpaCoversTarget = $derived(sherpaSupports(targetTag));
	const mandarinTarget = $derived(isMandarin(targetTag));

	/**
	 * e.g. "439 MB" — never hard-coded, so the copy cannot drift.
	 *
	 * The two hosts download different things (two mirrored runtime files in a
	 * browser, one release archive natively), so the number is asked for rather
	 * than imported. The web constant seeds it because on the web that is
	 * already the answer and nothing should flicker.
	 */
	let downloadSize = $state(formatMb(RUNTIME_DOWNLOAD_BYTES));
	/** True in a Tauri shell, desktop or Android, where the voice is native. */
	const nativeVoice = inTauri();

	/** e.g. "37 MB of 105 MB" — both halves come from the cache module. */
	const audioCacheSize = $derived(formatCacheSize(audioBytes));
	const audioCacheCap = formatCacheSize(AUDIO_CACHE_MAX_BYTES);

	function focusFromHash() {
		const id = decodeURIComponent(location.hash.slice(1));
		if (!id) return;
		const target = document.getElementById(id);
		if (!target) return;
		target.scrollIntoView({ block: 'center' });
		target.focus({ preventScroll: true });
	}

	function flash(setStatus: (value: Status) => void, delay = 1800) {
		setStatus('saved');
		setTimeout(() => setStatus('idle'), delay);
	}

	function toggleListeningMode() {
		listeningMode = !listeningMode;
		setListeningMode(listeningMode);
	}

	/**
	 * Turns sync on or off for the next boot.
	 *
	 * Enabling mints a phrase if this device has none. Disabling deliberately
	 * *keeps* it, so switching back on rejoins the same library rather than
	 * stranding the device in a fresh empty one.
	 */
	function toggleSync() {
		const next = !syncEnabled;
		setSyncEnabled(next);
		syncEnabled = isSyncEnabled();
		syncPhrase = getSyncPhrase();

		if (next && !syncEnabled) {
			// `setSyncEnabled` refused, which it only does when the phrase could not
			// be stored — a browser with localStorage blocked. Sync needs a phrase
			// that survives a reload, so say so rather than showing a switch that
			// silently springs back.
			syncStatus = 'error';
			syncMessage = 'This browser will not let the app store the pairing phrase.';
			return;
		}

		syncNeedsReload = true;
		syncStatus = 'saved';
		syncMessage = next ? 'Sync on after reload.' : 'Sync off after reload.';
	}

	/**
	 * Asks the server whether this device could connect, and shows the answer.
	 *
	 * Runs on load as well as on demand. Sync's failure mode is silence — the
	 * app is designed to keep working when the backend is gone — so without
	 * something that actively goes and looks, a refused phrase and a healthy
	 * connection are indistinguishable from this page.
	 */
	async function checkSyncConnection() {
		const phrase = getSyncPhrase();
		if (!SYNC_URL || !phrase) return;
		probing = true;
		probe = await probeSync(SYNC_URL, phrase);
		probing = false;
	}

	/** Runs a cycle now. It never throws; the outcome is the whole feedback. */
	async function syncNow() {
		syncing = true;
		await runSync();
		lastRun = lastSyncOutcome();
		syncing = false;
	}

	async function copyPhrase() {
		if (!syncPhrase) return;
		try {
			await navigator.clipboard.writeText(formatPhrase(syncPhrase));
			syncMessage = 'Phrase copied.';
			flash((value) => (syncStatus = value));
		} catch {
			// Clipboard access is refused often enough (permissions, insecure
			// origins) that it has to be a nudge rather than a failure.
			syncRevealed = true;
			syncStatus = 'error';
			syncMessage = 'Could not copy — the phrase is shown above.';
		}
	}

	/**
	 * Adopts a phrase from another device — the same pairing onboarding does
	 * (`$lib/sync`'s `pairDevice`): store the phrase, turn sync on, run one
	 * cycle now. Following a different library starts over against it, so
	 * everything this device holds is sent there and that library's whole log
	 * comes down (`sapling-sync`'s `room_key`).
	 *
	 * Confirmed rather than immediate when it replaces a *different* phrase:
	 * this device stops following the library it was in, and its own words
	 * join the new one.
	 */
	async function pairDevice() {
		if (pairing) return;
		pairing = true;
		const outcome = await pairWithPhrase(pairInput);
		pairing = false;
		if (outcome.message === BAD_PHRASE) {
			syncStatus = 'error';
			syncMessage = BAD_PHRASE;
			return;
		}
		syncPhrase = getSyncPhrase();
		syncEnabled = isSyncEnabled();
		lastRun = lastSyncOutcome();
		pairInput = '';
		pairStage = 'idle';
		syncNeedsReload = true;
		// The phrase is stored either way; a cycle that failed is retried by
		// the next one, on reload or from "Sync now".
		syncStatus = outcome.ok ? 'saved' : 'error';
		syncMessage = outcome.ok
			? 'Paired and synced. Reload to see the library.'
			: `Paired, but the first sync failed: ${outcome.message ?? 'unknown error'}`;
		void checkSyncConnection();
	}

	function requestPair() {
		const replacing = syncPhrase !== undefined;
		if (replacing && pairStage === 'idle') {
			pairStage = 'confirm';
			return;
		}
		void pairDevice();
	}

	/** Forgets the phrase and turns sync off. The local library is untouched. */
	function unpair() {
		clearSyncPhrase();
		syncPhrase = undefined;
		syncEnabled = false;
		syncRevealed = false;
		pairStage = 'idle';
		syncNeedsReload = true;
		syncStatus = 'saved';
		syncMessage = 'This device is no longer paired.';
	}

	/** Stores a pasted code and sends at once, so the status line answers. */
	async function connectTaal() {
		if (taalSaving) return;
		if (setTaalCode(taalInput) === undefined) {
			taalError = BAD_CODE;
			return;
		}
		taalError = '';
		taalInput = '';
		taalConnected = true;
		taalSaving = true;
		await pushTaal();
		taalLast = lastTaalOutcome();
		taalSaving = false;
	}

	function disconnectTaal() {
		clearTaalCode();
		taalConnected = false;
		taalLast = undefined;
		taalError = '';
	}

	/** One line: when it last landed, or why the last try did not. */
	function taalStatusLine(record: TaalRecord | undefined): string {
		if (!record) return 'Not sent yet.';
		const landed = record.okAt ? `Last sent ${new Date(record.okAt).toLocaleString()}.` : '';
		if (record.status === 'ok') return `${landed} ${record.message}`.trim();
		if (record.status === 'refused') return record.message;
		return `${record.message} Will try again. ${landed}`.trim();
	}

	function setRomanization(mode: RomanizationMode) {
		romanizationMode = mode;
		setRomanizationMode(mode);
	}

	function chooseOcrModelSize(size: OcrModelSize) {
		ocrModelSize = size;
		setOcrModelSize(size);
	}

	function chooseTheme(mode: ThemeMode) {
		themeMode = mode;
		setThemeMode(mode);
		applyTheme(mode);
	}

	function chooseEngine(engine: TtsEngine) {
		ttsEngine = engine;
		setTtsEngine(engine);
	}

	/** The speaker is a per-generation argument, so nothing has to reload. */
	function chooseVoice(voice: TtsVoice) {
		ttsVoice = voice;
		setTtsVoice(voice);
	}

	/**
	 * Downloads and warms up the Kokoro runtime on demand, so the first word of
	 * the first lesson is not the thing that waits on a few hundred megabytes.
	 *
	 * **The promise is enough here, unlike the composer's.** `startTask`'s
	 * `done` resolves the *first* outcome and Retry in the tray is a new record
	 * with a new promise, so a row like this one keeps the line it wrote when
	 * the download first failed. What it does not keep is anything the learner
	 * would be misled by: the button reads `preloading` off the runner, so a
	 * retry visibly re-runs, and the download's real state — progress, failure,
	 * success — is the tray's, once, where a retry is pressed. The stale line is
	 * a confirmation of an action that has since been superseded, and the next
	 * visit re-reads the host. Nothing here navigates or spends money on the
	 * strength of it, which is what made the composer's copy a bug.
	 */
	async function preloadVoiceModel() {
		if (preloading) return;
		preloadStatus = 'idle';
		preloadMessage = '';

		// The task does the download and draws the progress bar; this only reports
		// how it ended, in the same inline slot as every other action here.
		const outcome = await startTask('tts-model', targetTag ?? '').done;
		if (outcome.status === 'done') {
			preloadMessage = 'Voice model ready';
			flash((value) => (preloadStatus = value), 3000);
		} else if (outcome.status === 'failed') {
			preloadMessage = outcome.error;
			preloadStatus = 'error';
		}
	}

	/**
	 * Downloads the recognizer, so the first dictated sentence is not the thing
	 * that waits on a hundred and sixty megabytes. Same shape as the voice's,
	 * one row down — including why awaiting the promise is enough here; see
	 * {@link preloadVoiceModel}.
	 */
	async function preloadDictationModel() {
		if (dictating) return;
		dictationStatus = 'idle';
		dictationMessage = '';

		const outcome = await startTask('asr-model', undefined).done;
		if (outcome.status === 'done') {
			dictationInstalled = true;
			dictationMessage = 'Dictation model ready';
			flash((value) => (dictationStatus = value), 3000);
		} else if (outcome.status === 'failed') {
			dictationMessage = outcome.error;
			dictationStatus = 'error';
		}
	}

	/**
	 * Throws away the stored clips. Only the clip bucket — the voice model is a
	 * separate cache, and nobody wants a stray tap to cost them that download.
	 */
	async function clearAudioClips() {
		if (clearingAudio) return;
		clearingAudio = true;
		audioCacheStatus = 'idle';
		try {
			await clearAudioCache();
			audioBytes = await audioCacheBytes();
			audioCacheMessage = 'Audio cache cleared';
			flash((value) => (audioCacheStatus = value));
		} catch (cause) {
			audioCacheMessage =
				cause instanceof Error ? cause.message : 'Could not clear the audio cache.';
			audioCacheStatus = 'error';
		} finally {
			clearingAudio = false;
		}
	}

	/** Applies endpoint, key and model at once. A blank key keeps the saved one. */
	function applyLlmSettings() {
		try {
			setBaseUrl(baseUrlInput);
			baseUrlInput = getBaseUrl() ?? '';
			const key = apiKeyInput.trim();
			if (key) {
				setApiKey(key);
				apiKeySet = true;
				apiKeyInput = '';
			}
			setModel(modelInput);
			modelInput = getModel();
			llmMessage = 'Saved';
			flash((value) => (llmStatus = value));
		} catch (cause) {
			llmMessage = cause instanceof Error ? cause.message : 'Could not save.';
			llmStatus = 'error';
		}
	}

	/** A key from "Connect OpenRouter" is saved at once; the other fields wait for Apply. */
	function saveConnectedKey(key: string) {
		setApiKey(key);
		apiKeySet = true;
		apiKeyInput = '';
		llmMessage = 'Connected';
		flash((value) => (llmStatus = value), 3000);
	}

	/** Applies at once: the next top-up reads whatever is stored here. */
	function chooseReasoningEffort(effort: ReasoningEffort) {
		reasoningEffort = effort;
		setReasoningEffort(effort);
	}

	/**
	 * Commits the request-size override on blur. Blank restores the built-in;
	 * anything out of range is treated as blank rather than clamped, matching
	 * `setRequestItems` itself.
	 */
	function commitRequestItems() {
		const parsed = Number.parseInt(requestItemsInput.trim(), 10);
		if (!Number.isFinite(parsed) || parsed < 1 || parsed > MAX_REQUEST_ITEMS) {
			requestItemsInput = '';
			setRequestItems(undefined);
			return;
		}
		requestItemsInput = String(parsed);
		setRequestItems(parsed);
	}

	function backupFilename(): string {
		const date = new Date();
		const year = date.getFullYear();
		const month = `${date.getMonth() + 1}`.padStart(2, '0');
		const day = `${date.getDate()}`.padStart(2, '0');
		return `language-learning-backup-${year}-${month}-${day}.json`;
	}

	async function handleExport() {
		exportStatus = 'idle';
		try {
			const json = await exportData();
			const blob = new Blob([json], { type: 'application/json' });
			const url = URL.createObjectURL(blob);
			const anchor = document.createElement('a');
			anchor.href = url;
			anchor.download = backupFilename();
			document.body.appendChild(anchor);
			anchor.click();
			anchor.remove();
			URL.revokeObjectURL(url);
			exportMessage = 'Downloaded';
			flash((value) => (exportStatus = value));
		} catch (cause) {
			exportMessage = cause instanceof Error ? cause.message : 'Could not export your data.';
			exportStatus = 'error';
		}
	}

	async function handleImportChange(event: Event) {
		const input = event.currentTarget as HTMLInputElement;
		const file = input.files?.[0];
		if (!file) return;

		importStatus = 'idle';

		const proceed = confirm(
			'Importing a backup replaces all current progress on this device. Continue?'
		);
		if (!proceed) {
			input.value = '';
			return;
		}

		importing = true;
		try {
			const text = await file.text();
			await importData(text);
			location.reload();
		} catch (cause) {
			importMessage = cause instanceof Error ? cause.message : 'Could not import that file.';
			importStatus = 'error';
			importing = false;
		} finally {
			input.value = '';
		}
	}

	function startReset() {
		resetStage = 'confirm';
		resetInput = '';
		resetError = '';
	}

	function cancelReset() {
		resetStage = 'idle';
		resetInput = '';
		resetError = '';
	}

	async function confirmReset() {
		if (resetInput.trim().toUpperCase() !== 'RESET' || resetting) return;
		resetting = true;
		resetError = '';
		try {
			await resetData();
			try {
				const keys = Object.keys(localStorage).filter((key) => key.startsWith('ll.'));
				for (const key of keys) localStorage.removeItem(key);
			} catch {
				/* ignore: storage unavailable */
			}
			location.href = '/';
		} catch (cause) {
			resetting = false;
			resetError = cause instanceof Error ? cause.message : 'Could not reset your progress.';
		}
	}
</script>

<svelte:head>
	<title>Settings</title>
</svelte:head>

<main class="shell shell-broad">
	<header class="topbar ll-rise">
		<BackLink href="/" label="Back to home" />
		<div class="identity">
			<p class="eyebrow">Sapling</p>
			<h1>Settings</h1>
		</div>
	</header>

	{#if loading}
		<div class="loading">
			<Spinner />
		</div>
	{:else if loadError}
		<section class="card">
			<p class="error" role="alert">{loadError}</p>
		</section>
	{:else}
		<div class="spread-flow" use:balanceColumns>
			<section class="card ll-rise" style="animation-delay: 60ms">
				<div class="card-head">
					<svg class="ico head-ico" viewBox="0 0 24 24" aria-hidden="true">
						<circle cx="12" cy="8.4" r="3.4" />
						<path d="M4.9 19.6c.7-3.4 3.5-5.5 7.1-5.5s6.4 2.1 7.1 5.5" />
					</svg>
					<h2>Profile</h2>
				</div>
				<hr class="stitch" />
				{#if profile}
					<p class="readonly-row">
						<span class="readonly-label">Learning</span>
						<span class="readonly-value">
							{profile.targetLanguage} <span class="muted">from</span>
							{profile.nativeLanguage}
						</span>
					</p>
					{#if !targetTag}
						<p class="hint unresolved" role="status">
							Sapling can't tell which language “{profile.targetLanguage}” is, so voice, dictation
							and readings are off. <a href="/profile">Choose your language</a>.
						</p>
					{/if}
					<!--
				  Read-only on purpose: the self-description is edited in one place
				  (/profile) so there is never a second copy of that form to keep in
				  step with this one. No level: it is read off the word list.
				-->
					<p class="hint profile-link">
						<a href="/profile">
							Edit about you
							<svg class="ico jump-ico" viewBox="0 0 24 24" aria-hidden="true">
								<path d="M4.8 12h14" />
								<path d="m13.4 6.6 5.4 5.4-5.4 5.4" />
							</svg>
						</a>
					</p>
				{/if}
			</section>

			<section class="card ll-rise" style="animation-delay: 110ms">
				<div class="card-head">
					<svg class="ico head-ico" viewBox="0 0 24 24" aria-hidden="true">
						<path d="M2.9 12S6.7 6.4 12 6.4 21.1 12 21.1 12 17.3 17.6 12 17.6 2.9 12 2.9 12Z" />
						<circle cx="12" cy="12" r="2.6" />
					</svg>
					<h2>Display</h2>
				</div>
				<hr class="stitch" />
				<div class="field">
					<span class="label">Appearance</span>
					<div class="preset-row" role="group" aria-label="Appearance">
						{#each THEME_MODES as option (option.value)}
							<button
								type="button"
								class="chip"
								class:selected={themeMode === option.value}
								aria-pressed={themeMode === option.value}
								onclick={() => chooseTheme(option.value)}
							>
								{option.label}
							</button>
						{/each}
					</div>
					<p class="hint">System follows this device's appearance.</p>
				</div>

				<div class="field">
					<span class="label">Pronunciation (romanization)</span>
					<div class="preset-row" role="group" aria-label="Pronunciation (romanization)">
						{#each ROMANIZATION_MODES as option (option.value)}
							<button
								type="button"
								class="chip"
								class:selected={romanizationMode === option.value}
								aria-pressed={romanizationMode === option.value}
								onclick={() => setRomanization(option.value)}
							>
								{option.label}
							</button>
						{/each}
					</div>
					<p class="hint">Adaptive fades the reading as a word sticks.</p>
				</div>

				<div class="field">
					<span class="label">Reading printed pages</span>
					<div class="preset-row" role="group" aria-label="Reading printed pages">
						<button
							type="button"
							class="chip"
							class:selected={ocrModelSize === 'mobile'}
							aria-pressed={ocrModelSize === 'mobile'}
							onclick={() => chooseOcrModelSize('mobile')}
						>
							Fast
						</button>
						<button
							type="button"
							class="chip"
							class:selected={ocrModelSize === 'server'}
							aria-pressed={ocrModelSize === 'server'}
							onclick={() => chooseOcrModelSize('server')}
						>
							Accurate
						</button>
					</div>
					<p class="hint">
						How a scanned page is read on this device. Accurate misreads less, but downloads 170 MB
						once and takes several times longer a page.
					</p>
				</div>

				<div class="switch-row">
					<div class="switch-copy">
						<span class="label">Listening challenges</span>
						<p class="hint">Some prompts are spoken instead of shown.</p>
					</div>
					<button
						type="button"
						class="switch"
						class:on={listeningMode}
						role="switch"
						aria-checked={listeningMode}
						aria-label="Listening challenges"
						onclick={toggleListeningMode}
					>
						<span class="switch-thumb"></span>
					</button>
				</div>
			</section>

			<section class="card ll-rise" style="animation-delay: 160ms">
				<div class="card-head">
					<svg class="ico head-ico" viewBox="0 0 24 24" aria-hidden="true">
						<path d="M4.6 9.6h3.1L12 6.1v11.8l-4.3-3.5H4.6Z" />
						<path d="M15.6 9.7a3.4 3.4 0 0 1 0 4.6" />
						<path d="M18.1 7.4a6.7 6.7 0 0 1 0 9.2" />
					</svg>
					<h2>Speech</h2>
				</div>
				<hr class="stitch" />

				<div class="field">
					<span class="label" id="tts-engine-label">Voice engine</span>
					<select
						class="input"
						aria-labelledby="tts-engine-label"
						value={ttsEngine}
						onchange={(event) => chooseEngine(event.currentTarget.value as TtsEngine)}
					>
						<option value="kokoro">Sherpa neural voices</option>
						<option value="webspeech">Browser built-in</option>
						<option value="off">Off</option>
					</select>
					{#if ttsEngine === 'kokoro' && profile && !sherpaCoversTarget}
						<p class="hint">
							Sherpa has no {profile.targetLanguage} voice; your browser speaks it instead.
						</p>
					{:else if ttsEngine === 'kokoro'}
						<p class="hint">
							Mandarin, Cantonese, and English; other languages use the browser voice.
						</p>
					{/if}
				</div>

				{#if ttsEngine === 'kokoro'}
					{#if mandarinTarget}
						<div class="field">
							<span class="label" id="tts-voice-label">Mandarin voice</span>
							<select
								class="input"
								aria-labelledby="tts-voice-label"
								value={ttsVoice}
								onchange={(event) => chooseVoice(event.currentTarget.value as TtsVoice)}
							>
								<option value="auto">Default (zf_001, female)</option>
								{#each MANDARIN_SPEAKERS as speaker (speaker.name)}
									<option value={speaker.name}>{speaker.label}</option>
								{/each}
							</select>
						</div>
					{/if}

					<div class="field">
						<div class="actions-row">
							<button
								type="button"
								class="btn btn-primary"
								onclick={() => void preloadVoiceModel()}
								disabled={preloading}
							>
								{preloading ? 'Downloading…' : 'Download the voice'}
							</button>
							<InlineStatus status={preloadStatus} message={preloadMessage} />
						</div>
						<p class="hint">Downloads {downloadSize} once, then works offline.</p>
					</div>
				{/if}

				<!--
			  Dictation, and only where there is something to download: a browser
			  dictates through Web Speech, which costs nothing and is not a choice
			  anyone makes here, so the row exists only on a host that answered
			  `asr_status` with a size.
			-->
				{#if dictationBytes > 0}
					<div class="field">
						<span class="label">Dictation</span>
						{#if dictationInstalled}
							<p class="hint">Transcribes on this device.</p>
						{:else}
							<p class="hint">{formatMb(dictationBytes)} download; transcribes on this device.</p>
						{/if}
						{#if profile && !dictationCoversTarget}
							<p class="hint">
								{profile.targetLanguage} is not covered, so the microphone button stays hidden.
							</p>
						{/if}
						<div class="actions-row">
							<button
								type="button"
								class="btn btn-primary"
								onclick={() => void preloadDictationModel()}
								disabled={dictating || dictationInstalled}
							>
								{#if dictationInstalled}
									Downloaded
								{:else}
									{dictating ? 'Downloading…' : 'Download'}
								{/if}
							</button>
							<InlineStatus status={dictationStatus} message={dictationMessage} />
						</div>
					</div>
				{/if}

				<!--
			  Outside the Kokoro block on purpose: only Kokoro fills this cache, but
			  someone who has just switched to the browser voice is exactly the
			  person who wants to reclaim the space. Hidden only where nothing can
			  ever fill it — a native host re-synthesizes rather than storing
			  clips — and even there it comes back if some earlier build left
			  something behind.
			-->
				{#if !nativeVoice || audioBytes > 0}
					<div class="field">
						<span class="label">Audio cache</span>
						<p class="hint cache-size">{audioCacheSize} of {audioCacheCap}</p>
						<div class="actions-row">
							<button
								type="button"
								class="btn btn-ghost"
								onclick={() => void clearAudioClips()}
								disabled={clearingAudio || audioBytes === 0}
							>
								{clearingAudio ? 'Clearing…' : 'Clear audio cache'}
							</button>
							<InlineStatus status={audioCacheStatus} message={audioCacheMessage} />
						</div>
					</div>
				{/if}

				<p class="hint test-bench-link">
					<a href="/tts-test">
						Test voices
						<svg class="ico jump-ico" viewBox="0 0 24 24" aria-hidden="true">
							<path d="M4.8 12h14" />
							<path d="m13.4 6.6 5.4 5.4-5.4 5.4" />
						</svg>
					</a>
				</p>
			</section>

			<section class="card ll-rise" style="animation-delay: 200ms">
				<div class="card-head">
					<svg class="ico head-ico" viewBox="0 0 24 24" aria-hidden="true">
						<circle cx="7.2" cy="12" r="3.9" />
						<path d="M11.1 12h9.3" />
						<path d="M17.2 12v3.3" />
						<path d="M20.4 12v2.3" />
					</svg>
					<h2>Language model</h2>
				</div>
				<hr class="stitch" />

				<div class="field">
					<label class="label" for="settings-api-key">API key</label>
					<input
						id="settings-api-key"
						class="input"
						type="password"
						bind:value={apiKeyInput}
						placeholder={apiKeySet ? '••• saved' : 'sk-or-v1-...'}
						autocomplete="off"
						spellcheck="false"
					/>
					<p class="hint">The key stays in this browser.</p>
				</div>
				{#if isOpenRouterEndpoint(baseUrlInput)}
					<OpenRouterConnect onkey={saveConnectedKey} />
				{/if}
				<ModelPicker
					bind:value={modelInput}
					baseUrl={modelsBaseUrl}
					apiKey={apiKeyInput.trim() || getApiKey()}
				/>
				<!--
			  Last, and set quieter: the endpoint is an expert knob. Blank is
			  OpenRouter, which the placeholder already says.
			-->
				<div class="field field-aside">
					<label class="label" for="settings-api-endpoint">API endpoint</label>
					<input
						id="settings-api-endpoint"
						class="input"
						type="url"
						bind:value={baseUrlInput}
						placeholder="https://openrouter.ai/api/v1"
						autocomplete="off"
						spellcheck="false"
					/>
				</div>
				<div class="actions-row">
					<button type="button" class="btn btn-primary" onclick={applyLlmSettings}>Apply</button>
					<InlineStatus status={llmStatus} message={llmMessage} />
				</div>
			</section>

			<!--
			  The generation knobs. Reasoning is the big one: on a thinking model
			  its tokens are billed as output, and a lesson is structured output
			  that a strict schema already holds together. Both values are read at
			  the moment a top-up starts, so changing them needs no reload.
			-->
			<section class="card ll-rise" style="animation-delay: 200ms">
				<div class="card-head">
					<svg class="ico head-ico" viewBox="0 0 24 24" aria-hidden="true">
						<path d="M4.8 15.4a7.8 7.8 0 1 1 14.4 0" />
						<path d="m12 15.4 3.6-4.6" />
						<path d="M4.2 18.4h15.6" />
					</svg>
					<h2>Lesson generation</h2>
				</div>
				<hr class="stitch" />

				<div class="field">
					<label class="label" for="settings-reasoning">Reasoning effort</label>
					<select
						id="settings-reasoning"
						class="input"
						value={reasoningEffort}
						onchange={(event) =>
							chooseReasoningEffort(event.currentTarget.value as ReasoningEffort)}
					>
						{#each REASONING_EFFORTS as effort (effort)}
							<option value={effort}>{REASONING_EFFORT_LABELS[effort]}</option>
						{/each}
					</select>
					<p class="hint">
						How long the model may think before answering. Reasoning is billed as output tokens; low
						is plenty for structured lessons.
					</p>
				</div>

				<div class="field">
					<label class="label" for="settings-request-items">Challenges per request</label>
					<input
						id="settings-request-items"
						class="input"
						type="number"
						min="1"
						max={MAX_REQUEST_ITEMS}
						inputmode="numeric"
						value={requestItemsInput}
						oninput={(event) => (requestItemsInput = event.currentTarget.value)}
						onchange={commitRequestItems}
						placeholder={String(REQUEST_ITEMS)}
					/>
					<p class="hint">
						Blank uses {REQUEST_ITEMS}. Each challenge type is still a separate request.
					</p>
				</div>
			</section>

			<section class="card ll-rise" style="animation-delay: 200ms">
				<div class="card-head">
					<svg class="ico head-ico" viewBox="0 0 24 24" aria-hidden="true">
						<path d="M4.4 19.4h15.2" />
						<path d="M8 19.4v-5.6" />
						<path d="M12 19.4V8.2" />
						<path d="M16 19.4v-3.4" />
					</svg>
					<h2>Usage</h2>
				</div>
				<hr class="stitch" />
				<dl class="usage-grid">
					<div class="usage-item">
						<dt>Requests</dt>
						<dd>{usage.requests.toLocaleString()}</dd>
					</div>
					<div class="usage-item">
						<dt>Prompt tokens</dt>
						<dd>{usage.promptTokens.toLocaleString()}</dd>
					</div>
					<div class="usage-item">
						<dt>Completion tokens</dt>
						<dd>{usage.completionTokens.toLocaleString()}</dd>
					</div>
				</dl>
				<p class="hint">Cost depends on your model.</p>
			</section>

			<section class="card ll-rise" style="animation-delay: 200ms">
				<div class="card-head">
					<svg class="ico head-ico" viewBox="0 0 24 24" aria-hidden="true">
						<path d="M4.6 12a7.4 7.4 0 0 1 12.6-5.2l2.2 2.2" />
						<path d="M19.4 12a7.4 7.4 0 0 1-12.6 5.2l-2.2-2.2" />
						<path d="M19.4 4.8V9h-4.2" />
						<path d="M4.6 19.2V15h4.2" />
					</svg>
					<h2>Sync</h2>
				</div>
				<hr class="stitch" />

				{#if !syncAvailable}
					<p class="hint">This build has no sync server; everything stays on this device.</p>
				{:else}
					<div class="switch-row">
						<div class="switch-copy">
							<span class="label">Sync this device</span>
							<p class="hint">Your words and reviews reach every device you pair.</p>
						</div>
						<button
							type="button"
							class="switch"
							class:on={syncEnabled}
							role="switch"
							aria-checked={syncEnabled}
							aria-label="Sync this device"
							onclick={toggleSync}
						>
							<span class="switch-thumb"></span>
						</button>
					</div>

					{#if syncEnabled}
						<div class="field">
							<span class="label">Connection</span>
							<p class="sync-state" class:bad={probe && !probe.ok} class:good={probe?.ok}>
								{#if probing}
									Checking the sync server…
								{:else if probe}
									{probe.message}
								{:else}
									Not checked yet.
								{/if}
							</p>
							{#if lastRun}
								<p class="hint">
									Last sync {new Date(lastRun.at).toLocaleString()} — {lastRun.message}
								</p>
							{/if}
							<div class="actions-row">
								<button type="button" class="btn" onclick={() => void syncNow()} disabled={syncing}>
									{syncing ? 'Syncing…' : 'Sync now'}
								</button>
								<button
									type="button"
									class="btn btn-ghost"
									onclick={() => void checkSyncConnection()}
									disabled={probing}
								>
									{probing ? 'Checking…' : 'Check again'}
								</button>
							</div>
						</div>
					{/if}

					{#if syncPhrase}
						<div class="field">
							<span class="label">Pairing phrase</span>
							<p class="hint">Treat it like a password.</p>
							<p class="phrase" class:covered={!syncRevealed}>
								{syncRevealed ? formatPhrase(syncPhrase) : '•••••-•••••-•••••-•••••'}
							</p>
							<div class="actions-row">
								<button
									type="button"
									class="btn btn-ghost"
									onclick={() => (syncRevealed = !syncRevealed)}
								>
									{syncRevealed ? 'Hide' : 'Show'}
								</button>
								<button type="button" class="btn" onclick={() => void copyPhrase()}>Copy</button>
								<button type="button" class="btn btn-ghost" onclick={unpair}>Unpair</button>
							</div>
						</div>
					{/if}

					<div class="field">
						<label class="label" for="settings-pairing-phrase">Pair with another device</label>
						<input
							id="settings-pairing-phrase"
							class="input"
							bind:value={pairInput}
							oninput={() => (pairStage = 'idle')}
							placeholder="ABCDE-FGHJK-MNPQR-STVWX"
							autocomplete="off"
							spellcheck="false"
						/>
						{#if pairStage === 'confirm'}
							<p class="hint">
								This device will follow that library instead, and everything on it joins that
								library.
							</p>
						{/if}
						<div class="actions-row">
							<button
								type="button"
								class="btn btn-primary"
								onclick={requestPair}
								disabled={pairing || pairInput.trim() === ''}
							>
								{#if pairing}
									<Spinner />
								{/if}
								{pairStage === 'confirm' ? 'Yes, pair' : 'Pair this device'}
							</button>
						</div>
					</div>

					<div class="actions-row">
						{#if syncNeedsReload}
							<button type="button" class="btn btn-primary" onclick={() => location.reload()}>
								Reload now
							</button>
						{/if}
						<InlineStatus status={syncStatus} message={syncMessage} />
					</div>
				{/if}
			</section>

			<section class="card ll-rise" style="animation-delay: 200ms">
				<div class="card-head">
					<svg class="ico head-ico" viewBox="0 0 24 24" aria-hidden="true">
						<path d="M8 21h8" />
						<path d="M12 17v4" />
						<path d="M7 4h10v5a5 5 0 0 1-10 0z" />
						<path d="M7 6H4.5a2.5 2.5 0 0 0 2.6 4" />
						<path d="M17 6h2.5a2.5 2.5 0 0 1-2.6 4" />
					</svg>
					<h2>Taal</h2>
				</div>
				<hr class="stitch" />

				{#if taalConnected}
					<div class="field">
						<span class="label">Study time</span>
						<p class="hint">
							Your reading, conversations, practice and reviews count in your Taal challenge.
						</p>
						<p
							class="sync-state"
							class:bad={taalLast?.status === 'refused' || taalLast?.status === 'invalid'}
							class:good={taalLast?.status === 'ok'}
						>
							{taalSaving ? 'Sending to Taal…' : taalStatusLine(taalLast)}
						</p>
						<div class="actions-row">
							<button type="button" class="btn btn-ghost" onclick={disconnectTaal}>
								Disconnect
							</button>
						</div>
					</div>
				{/if}

				<div class="field">
					<label class="label" for="settings-taal-code">
						{taalConnected ? 'Replace the Taal code' : 'Taal code'}
					</label>
					<p class="hint">In Taal: Settings → Connected apps → Connect. Paste the code here.</p>
					<input
						id="settings-taal-code"
						class="input"
						bind:value={taalInput}
						oninput={() => (taalError = '')}
						autocomplete="off"
						spellcheck="false"
					/>
					<div class="actions-row">
						<button
							type="button"
							class="btn btn-primary"
							onclick={() => void connectTaal()}
							disabled={taalSaving || taalInput.trim() === ''}
						>
							{#if taalSaving}
								<Spinner />
							{/if}
							Connect
						</button>
						<InlineStatus status={taalError ? 'error' : 'idle'} message={taalError} />
					</div>
				</div>
			</section>

			<section class="card ll-rise" style="animation-delay: 200ms">
				<div class="card-head">
					<svg class="ico head-ico" viewBox="0 0 24 24" aria-hidden="true">
						<path d="M4.6 8.4h14.8v9.6a1.4 1.4 0 0 1-1.4 1.4H6a1.4 1.4 0 0 1-1.4-1.4Z" />
						<path d="M3.6 5.2h16.8v3.2H3.6Z" />
						<path d="M10.2 12h3.6" />
					</svg>
					<h2>Data</h2>
				</div>
				<hr class="stitch" />
				<div class="actions-row">
					<button type="button" class="btn btn-primary" onclick={handleExport}>
						Export progress
					</button>
					<InlineStatus status={exportStatus} message={exportMessage} />
				</div>

				<div class="field import-field">
					<label class="label" for="settings-import-progress">Import progress</label>
					<input
						id="settings-import-progress"
						class="input"
						type="file"
						accept="application/json"
						onchange={handleImportChange}
						disabled={importing}
					/>
					<p class="hint">Replaces everything on this device.</p>
				</div>
				<InlineStatus status={importStatus} message={importMessage} />
			</section>

			<section class="card danger-card ll-rise" style="animation-delay: 200ms">
				<div class="card-head">
					<svg class="ico head-ico" viewBox="0 0 24 24" aria-hidden="true">
						<path d="M12 4.4 21 19.6H3Z" />
						<path d="M12 10.2v4" />
						<path d="M12 17.1h.01" />
					</svg>
					<h2>Danger zone</h2>
				</div>
				<hr class="stitch" />

				{#if resetStage === 'idle'}
					<button type="button" class="btn danger-btn" onclick={startReset}>
						Reset all progress
					</button>
				{:else}
					<div class="reset-confirm">
						<label class="field" for="reset-confirm-input">
							<span class="label">Type RESET to confirm</span>
							<input
								id="reset-confirm-input"
								class="input"
								bind:value={resetInput}
								autocomplete="off"
								spellcheck="false"
							/>
						</label>
						<div class="actions-row">
							<button
								type="button"
								class="btn danger-btn"
								disabled={resetInput.trim().toUpperCase() !== 'RESET' || resetting}
								onclick={confirmReset}
							>
								{resetting ? 'Resetting…' : 'Confirm reset'}
							</button>
							<button
								type="button"
								class="btn btn-ghost"
								onclick={cancelReset}
								disabled={resetting}
							>
								Cancel
							</button>
						</div>
						{#if resetError}
							<p class="error" role="alert">{resetError}</p>
						{/if}
					</div>
				{/if}
			</section>
		</div>
	{/if}
</main>

<style>
	/*
	  Width and the horizontal gutter belong to the global `.shell`/`.shell-broad`
	  pair now; only the vertical rhythm — the page's own top/bottom padding and
	  the stack of header and the spread below it — stays scoped here. `--gap`
	  rather than a literal keeps this in step with the gap inside the spread.

	  The sections use `.spread-flow`, not `.spread`: they are independent cards
	  of very different heights with no meaningful pairing between them, so what
	  is wanted is two balanced columns in source order — which also keeps the
	  danger zone at the foot of the page, where it belongs.
	*/
	.shell {
		padding-block: 2rem 4rem;
		display: flex;
		flex-direction: column;
		gap: var(--gap);
	}

	.loading {
		display: grid;
		place-items: center;
		min-height: 60dvh;
	}

	/* One hand for every icon on this screen, matching the dashboard: 24-unit
	   box, hairline stroke, round joins. */
	.ico {
		width: 1.2rem;
		height: 1.2rem;
		flex: 0 0 auto;
		fill: none;
		stroke: currentColor;
		stroke-width: 1.6;
		stroke-linecap: round;
		stroke-linejoin: round;
	}

	.topbar {
		display: flex;
		align-items: center;
		gap: 0.75rem;
	}

	/* The same 2.25rem squircle the dashboard's topbar controls wear, so the
	   way back looks like the way out rather than a stray link. */
	.identity {
		min-width: 0;
	}

	.eyebrow {
		margin: 0 0 0.05rem;
		font-size: 0.7rem;
		font-weight: 700;
		letter-spacing: 0.14em;
		text-transform: uppercase;
		color: color-mix(in srgb, var(--accent) 65%, var(--text-muted));
	}

	.topbar h1 {
		margin: 0;
		font-size: 1.55rem;
		line-height: 1.1;
	}

	/* Scoped to the flow — the column already bounds these, and below 48rem the
	   shell can outgrow a card. The load-error card sits outside it and keeps
	   the reading measure: one sentence has no use for 64rem. */
	.spread-flow .card {
		max-width: none;
	}

	/* Each section is headed like a pressed specimen: its mark on tinted paper
	   inside a dashed frame, then the app's stitched rule under the heading. */
	.card-head {
		display: flex;
		align-items: center;
		gap: 0.6rem;
	}

	.card-head h2 {
		margin: 0;
		font-size: 1.08rem;
	}

	.head-ico {
		width: 1.85rem;
		height: 1.85rem;
		padding: 0.3rem;
		border: 1px dashed var(--border-strong);
		border-radius: var(--radius-sm);
		background: color-mix(in srgb, var(--primary-soft) 60%, transparent);
		color: var(--primary-strong);
	}

	.card-head + .stitch {
		margin: 0.85rem 0 1.15rem;
	}

	/* A ledger row: the fact on the left, its value on the right. */
	.readonly-row {
		display: flex;
		align-items: baseline;
		justify-content: space-between;
		gap: 1rem;
		margin: 0;
		padding: 0.5rem 0;
		font-size: 0.95rem;
	}

	.readonly-label {
		flex: 0 0 auto;
		font-size: 0.72rem;
		font-weight: 700;
		letter-spacing: 0.09em;
		text-transform: uppercase;
		color: var(--text-muted);
	}

	.readonly-value {
		text-align: right;
		font-weight: 600;
	}

	.muted {
		color: var(--text-muted);
		font-weight: 400;
	}

	.preset-row {
		display: flex;
		gap: 0.5rem;
	}

	/*
	 * The pairing phrase is read off one screen and typed into another, so it is
	 * set monospaced and spaced out: the groups have to stay countable and the
	 * characters distinguishable. `break-all` because a narrow phone must wrap it
	 * rather than push the card sideways — width never buys a longer line here.
	 */
	.phrase {
		margin: 0 0 0.6rem;
		font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
		font-size: 1.05rem;
		letter-spacing: 0.08em;
		word-break: break-all;
		color: var(--text);
	}

	.phrase.covered {
		color: var(--text-muted);
	}

	/*
	 * The connection verdict. Colour is a second signal on top of the sentence,
	 * never the only one — the message says what happened on its own.
	 */
	.sync-state {
		margin: 0 0 0.6rem;
		font-size: 0.9rem;
		color: var(--text-muted);
	}

	.sync-state.good {
		color: var(--text);
	}

	.sync-state.bad {
		color: var(--danger);
	}

	.chip {
		padding: 0.35rem 0.8rem;
		border: 1px solid var(--border-strong);
		border-radius: 999px;
		background: var(--surface);
		color: var(--text-muted);
		font: inherit;
		font-size: 0.83rem;
		font-weight: 500;
		font-variant-numeric: tabular-nums;
		cursor: pointer;
		transition:
			border-color 0.15s ease,
			background 0.15s ease,
			color 0.15s ease;
	}

	.chip:hover {
		border-color: var(--text-muted);
		background: var(--surface-alt);
		color: var(--text);
	}

	.chip.selected {
		border-color: var(--primary);
		background: var(--primary-soft);
		color: var(--text);
		font-weight: 700;
	}

	.chip:focus-visible {
		outline: none;
		box-shadow: var(--ring);
	}

	.switch-row {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 1rem;
		padding-top: 1rem;
		border-top: 1px solid var(--border);
	}

	.switch-copy {
		min-width: 0;
	}

	/* Not a direct child of `.field`, so it does not inherit the global label
	   rule — matched here so every label on the page reads the same. */
	.switch-copy .label {
		display: block;
		margin-bottom: 0.3rem;
		font-size: 0.74rem;
		font-weight: 700;
		letter-spacing: 0.09em;
		text-transform: uppercase;
		color: var(--text-muted);
	}

	.switch-copy .hint {
		margin: 0;
	}

	/* A slider on a ruled track rather than a plastic pill: hairline frame, the
	   same squared radius as the inputs, and a thumb that reads as a paper tab. */
	.switch {
		flex: 0 0 auto;
		position: relative;
		width: 3rem;
		height: 1.75rem;
		padding: 0;
		border: 1px solid var(--border-strong);
		border-radius: var(--radius-sm);
		background: var(--surface-alt);
		box-shadow: inset 0 1px 2px rgb(60 50 20 / 8%);
		cursor: pointer;
		transition:
			background 0.15s ease,
			border-color 0.15s ease;
	}

	.switch:focus-visible {
		outline: none;
		box-shadow: var(--ring);
	}

	.switch.on {
		border-color: var(--primary-strong);
		background: var(--primary);
	}

	.switch-thumb {
		position: absolute;
		top: 0.15rem;
		left: 0.15rem;
		width: 1.3rem;
		height: 1.3rem;
		border-radius: 4px;
		background: var(--surface);
		border: 1px solid var(--border-strong);
		transition: transform 0.16s cubic-bezier(0.2, 0.7, 0.3, 1);
	}

	.switch.on .switch-thumb {
		border-color: var(--primary-strong);
		transform: translateX(1.28rem);
	}

	@media (prefers-reduced-motion: reduce) {
		.switch-thumb {
			transition: none;
		}
	}

	/* A side door out of the card rather than the first thing in it: ruled off at
	   the foot and set at body weight, so it reads quieter than the controls. */
	.test-bench-link {
		margin: 0.35rem 0 0;
		padding-top: 0.9rem;
		border-top: 1px solid var(--border);
	}

	.unresolved {
		color: var(--accent);
		font-weight: 600;
	}

	.profile-link {
		margin: 0.85rem 0 0;
	}

	.profile-link a,
	.test-bench-link a {
		display: inline-flex;
		align-items: center;
		gap: 0.3rem;
		color: var(--primary-strong);
		font-weight: 700;
		text-decoration: none;
	}

	.test-bench-link a {
		font-weight: 500;
	}

	.profile-link a:hover,
	.test-bench-link a:hover {
		text-decoration: underline;
	}

	/* The arrow leans into the walk on hover — the only movement on the page. */
	.jump-ico {
		width: 0.95rem;
		height: 0.95rem;
		transition: transform 0.15s ease;
	}

	.profile-link a:hover .jump-ico,
	.test-bench-link a:hover .jump-ico {
		transform: translateX(2px);
	}

	@media (prefers-reduced-motion: reduce) {
		.jump-ico {
			transition: none;
		}
	}

	/* A measurement, not an aside: set in the ink colour with the same tabular
	   figures the usage tally uses. */
	.cache-size {
		margin-bottom: 0.6rem;
		color: var(--text);
		font-variant-numeric: tabular-nums;
	}

	/* The expert knob of a card: still a full field, just set back from the two
	   above it so the eye stops at the key and the model. */
	.field-aside .input {
		background: var(--surface-alt);
	}

	.import-field {
		margin-top: 1.25rem;
		margin-bottom: 0.5rem;
	}

	.actions-row {
		display: flex;
		align-items: center;
		flex-wrap: wrap;
		gap: 0.75rem;
	}

	/* A tally sheet rather than three tiles: the figure is the thing worth
	   reading, set in the display face with tabular numerals so the column of
	   counts lines up. */
	.usage-grid {
		margin: 0 0 0.85rem;
	}

	.usage-item {
		display: flex;
		align-items: baseline;
		justify-content: space-between;
		gap: 1rem;
		padding: 0.5rem 0;
	}

	.usage-item + .usage-item {
		border-top: 1px solid var(--border);
	}

	.usage-item dt {
		font-size: 0.72rem;
		font-weight: 700;
		letter-spacing: 0.09em;
		text-transform: uppercase;
		color: var(--text-muted);
	}

	.usage-item dd {
		margin: 0;
		font-family: var(--font-display);
		font-size: 1.15rem;
		font-weight: 700;
		font-variation-settings: 'SOFT' 26;
		font-variant-numeric: tabular-nums;
	}

	/* Native selects keep the `.input` frame; only the marker is ours — two
	   gradient halves, so the caret follows the ink colour in either theme. */
	select.input {
		appearance: none;
		padding-right: 2.2rem;
		background-image:
			linear-gradient(45deg, transparent 50%, var(--text-muted) 50%),
			linear-gradient(135deg, var(--text-muted) 50%, transparent 50%);
		background-position:
			right 1.15rem center,
			right 0.85rem center;
		background-size: 0.32rem 0.32rem;
		background-repeat: no-repeat;
	}

	/* The file picker's own button, dressed as one of ours. */
	input[type='file'].input {
		padding: 0.5rem 0.6rem;
		font-size: 0.9rem;
	}

	input[type='file'].input::file-selector-button {
		margin-right: 0.7rem;
		padding: 0.4rem 0.8rem;
		border: 1px solid var(--border-strong);
		border-radius: var(--radius-sm);
		background: var(--surface-alt);
		color: var(--text);
		font: inherit;
		font-size: 0.85rem;
		font-weight: 700;
		cursor: pointer;
	}

	.danger-card {
		border-color: color-mix(in srgb, var(--danger) 35%, var(--border));
	}

	.danger-card .head-ico {
		border-color: color-mix(in srgb, var(--danger) 40%, var(--border-strong));
		background: color-mix(in srgb, var(--danger) 8%, transparent);
		color: var(--danger);
	}

	/* Stamped in red ink rather than filled: destructive, but it does not want
	   to be the brightest thing on a page of calm paper. */
	.danger-btn {
		border-color: color-mix(in srgb, var(--danger) 45%, transparent);
		background: color-mix(in srgb, var(--danger) 12%, transparent);
		color: var(--danger);
	}

	.danger-btn:hover:not(:disabled) {
		border-color: var(--danger);
		background: color-mix(in srgb, var(--danger) 20%, transparent);
		filter: none;
	}

	.reset-confirm {
		margin-top: 0.85rem;
	}

	.error {
		margin: 0.85rem 0 0;
		padding: 0.65rem 0.85rem;
		border: 1px solid color-mix(in srgb, var(--danger) 35%, transparent);
		border-radius: var(--radius-sm);
		background: color-mix(in srgb, var(--danger) 12%, transparent);
		color: var(--danger);
		font-size: 0.9rem;
		font-weight: 700;
	}
</style>
