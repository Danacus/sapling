<script lang="ts">
	interface Props {
		title: string;
		placeholder: string;
		adding: boolean;
		ready: boolean;
		missing?: string;
		error: string;
		onimport: () => void;
	}

	let {
		title = $bindable(),
		placeholder,
		adding,
		ready,
		missing,
		error,
		onimport
	}: Props = $props();
</script>

<label class="field">
	<span class="label">Title <span class="note">optional</span></span>
	<input class="input" type="text" {placeholder} disabled={adding} bind:value={title} />
</label>

<button
	type="button"
	class="btn btn-primary btn-block"
	disabled={adding || !ready}
	onclick={onimport}
>
	{adding ? 'Importing…' : error ? 'Try again' : 'Import'}
</button>

{#if missing}<p class="hint">{missing}</p>{/if}
{#if error}<p class="error" role="alert">{error}</p>{/if}

<style>
	.note {
		margin-left: 0.35rem;
		font-weight: 400;
		letter-spacing: 0.04em;
		text-transform: none;
		opacity: 0.8;
	}
</style>
