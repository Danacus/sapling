<!--
  The Video drawer, two questions in order: the recording (a link, a file, or
  both) and where its subtitles come from. Neither answer ever clears the other.
-->
<script lang="ts">
	import { fileMedia, listCaptions, recordingsOf, videoIdFrom } from '$lib/media';

	import { baseName, firstLine } from './compose';
	import ImportFooter from './ImportFooter.svelte';
	import { Importer } from './importing.svelte';
	import RecordingFields from './RecordingFields.svelte';
	import SubtitlePicker from './SubtitlePicker.svelte';
	import { SubtitleSlot } from './subtitles.svelte';

	interface Props {
		/** A written text is on its way; its arrival opens it, so an import waits. */
		busy: boolean;
		/** The target language's tag. */
		tag?: string;
	}

	let { busy, tag }: Props = $props();

	let link = $state('');
	let file = $state.raw<File>();
	let title = $state('');
	const importer = new Importer();
	const subtitles = new SubtitleSlot();

	const videoId = $derived(videoIdFrom(link));
	const media = $derived(recordingsOf(videoId, file && fileMedia(file)));

	let attempt = $state(0);
	const listing = $derived.by(() => {
		void attempt;
		return videoId ? listCaptions(videoId) : undefined;
	});
	let videoTitle = $state('');
	$effect(() => {
		let stale = false;
		videoTitle = '';
		listing?.then(
			(found) => {
				if (!stale) videoTitle = found.title;
			},
			() => {}
		);
		return () => {
			stale = true;
		};
	});

	const defaultTitle = $derived(
		videoTitle ||
			(file ? baseName(file.name) : '') ||
			(subtitles.source?.origin === 'uploaded' ? baseName(subtitles.source.name) : '') ||
			firstLine(subtitles.cut.result.segments)
	);
	const missing = $derived.by(() => {
		if (subtitles.source && media.length === 0) {
			return 'Add the recording they belong to: a YouTube link or a file.';
		}
		if (media.length > 0 && !subtitles.source && !subtitles.waitingFor) {
			return 'Choose where the subtitles come from.';
		}
		return undefined;
	});

	async function add() {
		const { segments } = await subtitles.cut.latest();
		await importer.save(
			{ title: title.trim() || defaultTitle || 'Untitled', segments, media },
			file
		);
	}
</script>

<section aria-labelledby="step-recording">
	<h3 class="caps" id="step-recording">Recording</h3>
	<RecordingFields
		bind:link
		fileName={file?.name}
		disabled={importer.adding}
		onfile={(chosen) => (file = chosen)}
	/>
</section>

<section aria-labelledby="step-subtitles">
	<h3 class="caps" id="step-subtitles">Subtitles</h3>
	<SubtitlePicker
		{subtitles}
		{videoId}
		{listing}
		{file}
		{tag}
		disabled={importer.adding}
		onretry={() => (attempt += 1)}
	/>
</section>

<ImportFooter
	bind:title
	placeholder={defaultTitle || 'Named after the video'}
	adding={importer.adding}
	ready={!busy && subtitles.timed && media.length > 0}
	{missing}
	error={importer.error}
	onimport={() => void add()}
/>

<style>
	section {
		margin: 0 0 1.1rem;
	}

	section + section {
		padding-top: 0.9rem;
		border-top: 1px dashed var(--border);
	}

	h3 {
		margin: 0 0 0.6rem;
		font-family: var(--font);
	}
</style>
