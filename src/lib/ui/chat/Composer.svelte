<script lang="ts">
	import type { Snippet } from 'svelte';

	let {
		value = $bindable(''),
		label,
		placeholder,
		busy,
		onsend,
		children
	}: {
		value?: string;
		label: string;
		placeholder: string;
		busy: boolean;
		onsend: (text: string) => void;
		children?: Snippet;
	} = $props();

	const MAX_HEIGHT = 144;

	let box: HTMLTextAreaElement;

	$effect(() => {
		void value;
		box.style.height = 'auto';
		box.style.height = `${Math.min(box.scrollHeight, MAX_HEIGHT)}px`;
	});

	// Disabling the box while busy took the focus away.
	let waited = false;
	$effect(() => {
		if (waited && !busy) box.focus();
		waited = busy;
	});

	export function focus(): void {
		box.focus();
	}

	function send(): void {
		const text = value.trim();
		if (!text || busy) return;
		value = '';
		onsend(text);
	}

	function onkeydown(event: KeyboardEvent): void {
		if (event.key !== 'Enter' || event.shiftKey || event.isComposing) return;
		event.preventDefault();
		send();
	}
</script>

<form
	onsubmit={(event) => {
		event.preventDefault();
		send();
	}}
>
	<textarea
		bind:this={box}
		bind:value
		class="input"
		rows="1"
		aria-label={label}
		{placeholder}
		disabled={busy}
		{onkeydown}></textarea>
	{@render children?.()}
	<button type="submit" class="btn btn-primary" disabled={busy || !value.trim()}>Send</button>
</form>

<style>
	form {
		flex: 0 0 auto;
		display: flex;
		align-items: flex-end;
		gap: 0.6rem;
		padding: 0.75rem 0 calc(0.75rem + env(safe-area-inset-bottom));
		border-top: 1px solid var(--border);
	}

	textarea {
		flex: 1 1 auto;
		min-width: 0;
		line-height: 1.35;
		resize: none;
	}
</style>
