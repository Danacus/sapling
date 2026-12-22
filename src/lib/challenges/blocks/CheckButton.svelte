<script lang="ts">
	let {
		disabled = false,
		label = 'Check',
		type = 'button',
		onclick
	}: {
		disabled?: boolean;
		label?: string;
		/** `submit` inside a form, so Enter in a field commits it. */
		type?: 'button' | 'submit';
		onclick?: () => void;
	} = $props();
</script>

{#if type === 'submit'}
	<button type="submit" class="btn btn-primary btn-block check" {disabled}>{label}</button>
{:else}
	<button type="button" class="btn btn-primary btn-block check" {disabled} {onclick}>
		{label}
	</button>
{/if}
