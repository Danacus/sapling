<script lang="ts">
	import SwitchRow from '$lib/ui/SwitchRow.svelte';

	import { TEMPLATE_LABELS, type TemplateFields, type WordTemplate } from './options';

	let { template, fields = $bindable() }: { template: WordTemplate; fields: TemplateFields } =
		$props();

	const label = $derived(TEMPLATE_LABELS[template]);
</script>

<section>
	<SwitchRow
		label={label.name}
		hint={label.what}
		checked={fields.on}
		onchange={(on) => (fields.on = on)}
	/>
	<div class="row">
		<div class="field">
			<label class="label" for="opt-{template}-retention">Retention %</label>
			<input
				id="opt-{template}-retention"
				class="input"
				inputmode="numeric"
				bind:value={fields.retention}
			/>
		</div>
		{#if template !== 'read'}
			<div class="field">
				<label class="label" for="opt-{template}-days">Days stable on Read first</label>
				<input
					id="opt-{template}-days"
					class="input"
					inputmode="decimal"
					disabled={!fields.on}
					bind:value={fields.days}
				/>
			</div>
		{/if}
	</div>
</section>

<style>
	section {
		padding-block: 1rem 0;
		border-top: 1px solid var(--border);
	}

	.row {
		display: flex;
		flex-wrap: wrap;
		gap: 0 1.25rem;
	}

	.input {
		display: block;
		max-width: 8rem;
	}
</style>
