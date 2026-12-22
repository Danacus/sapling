<script lang="ts">
	import IconButton from '$lib/ui/IconButton.svelte';
	import { videoIdFrom } from '$lib/media';

	import FileSlot from './FileSlot.svelte';

	interface Props {
		link: string;
		fileName?: string;
		disabled?: boolean;
		onfile: (file: File | undefined) => void;
	}

	let { link = $bindable(), fileName, disabled = false, onfile }: Props = $props();

	let input = $state<HTMLInputElement | null>(null);

	function choose() {
		const file = input?.files?.[0];
		if (file) onfile(file);
	}

	function remove() {
		// Emptied, or picking the same file again would fire no change.
		if (input) input.value = '';
		onfile(undefined);
	}
</script>

<div class="recording">
	<div>
		<label class="field">
			<span class="label">YouTube link</span>
			<input
				class="input"
				type="url"
				inputmode="url"
				placeholder="https://www.youtube.com/watch?v=…"
				{disabled}
				bind:value={link}
			/>
		</label>
		{#if link.trim() && !videoIdFrom(link)}
			<p class="hint">That is not a YouTube link.</p>
		{/if}
	</div>
	<div class="field">
		<span class="label">Video or audio file</span>
		<div class="file">
			<FileSlot
				label={fileName ?? 'Choose a file'}
				accept="video/*,audio/*"
				icon="video"
				{disabled}
				bind:input
				onchange={choose}
			/>
			{#if fileName}
				<IconButton icon="close" label="Remove {fileName}" {disabled} onclick={remove} />
			{/if}
		</div>
		{#if fileName}
			<p class="hint">Only its name is kept, so you'll pick the file again later.</p>
		{/if}
	</div>
</div>

<style>
	.recording {
		display: grid;
		grid-template-columns: repeat(auto-fit, minmax(min(100%, 16rem), 1fr));
		gap: 0.25rem 1.25rem;
	}

	.field {
		margin-bottom: 0.75rem;
	}

	.file {
		display: flex;
		align-items: center;
		gap: 0.5rem;
	}

	.hint {
		margin: 0.4rem 0 0.75rem;
		font-size: 0.8rem;
	}
</style>
