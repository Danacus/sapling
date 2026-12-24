<script lang="ts">
	import { untrack } from 'svelte';

	import { setReviewSettings } from '$lib/db';
	import type { ReviewSettings } from '$lib/types';
	import { Action } from '$lib/ui/action.svelte';
	import Chips from '$lib/ui/Chips.svelte';
	import InlineStatus from '$lib/ui/InlineStatus.svelte';
	import SectionCard from '$lib/ui/SectionCard.svelte';
	import SwitchRow from '$lib/ui/SwitchRow.svelte';

	import {
		formOf,
		RETENTION_MAX,
		RETENTION_MIN,
		REVIEW_ORDERS,
		settingsOf,
		WORD_TEMPLATES
	} from './options';
	import TemplateFields from './TemplateFields.svelte';

	let {
		settings,
		writing,
		script
	}: {
		settings: ReviewSettings;
		writing: boolean;
		/** The language has readings a card can hide. */
		script: boolean;
	} = $props();

	let form = $state(untrack(() => formOf(settings)));
	const saving = new Action('Could not save the review options.');

	function save(event: SubmitEvent) {
		event.preventDefault();
		void saving.run(async () => {
			await setReviewSettings(settingsOf(form, settings, writing));
			return 'Saved';
		});
	}
</script>

<form onsubmit={save} novalidate>
	<div class="spread">
		<SectionCard title="Words deck" icon="cards">
			<div class="field">
				<label class="label" for="opt-new">New cards per day</label>
				<input id="opt-new" class="input" inputmode="numeric" bind:value={form.newPerDay} />
			</div>
			<div class="field">
				<label class="label" for="opt-reviews">Reviews per day</label>
				<input
					id="opt-reviews"
					class="input"
					inputmode="numeric"
					placeholder="No limit"
					bind:value={form.reviewsPerDay}
				/>
				<p class="hint">
					Blank for no limit. While the limit holds reviews back, no new cards are added.
				</p>
			</div>
			<div class="field">
				<span class="label">Review order</span>
				<Chips
					label="Review order"
					options={REVIEW_ORDERS}
					value={form.reviewOrder}
					onchange={(order) => (form.reviewOrder = order)}
				/>
				<p class="hint">
					{REVIEW_ORDERS.find((order) => order.value === form.reviewOrder)?.hint}
				</p>
			</div>
			{#if writing}
				<div class="field">
					<label class="label" for="opt-writing-new">Writing: new characters per day</label>
					<input
						id="opt-writing-new"
						class="input"
						inputmode="numeric"
						bind:value={form.writingNewPerDay}
					/>
				</div>
				<SwitchRow
					label="Writing: strokes too"
					hint="Also write characters stroke by stroke, on another day than building them."
					checked={form.strokes}
					onchange={(on) => (form.strokes = on)}
				/>
				<p class="hint">
					Character parts come from
					<a href="https://github.com/skishore/makemeahanzi" target="_blank" rel="noreferrer"
						>Make Me a Hanzi</a
					>, under the LGPL.
				</p>
			{/if}
		</SectionCard>

		<SectionCard title="Cards" icon="sliders" delay={120}>
			<p class="hint intro">
				Retention is how sure you want to be of remembering a card when it comes back, from
				{RETENTION_MIN}% to {RETENTION_MAX}%: higher means more reviews.
			</p>
			{#each WORD_TEMPLATES.filter((t) => script || t !== 'script') as template (template)}
				<TemplateFields {template} bind:fields={form.templates[template]} />
			{/each}
		</SectionCard>
	</div>

	<div class="actions-row">
		<InlineStatus status={saving.status} message={saving.message} />
		<button type="submit" class="btn btn-primary" disabled={saving.busy}>Save</button>
	</div>
</form>

<style>
	form {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--gap);
	}

	.input {
		display: block;
		max-width: 8rem;
	}

	.intro {
		margin: 0 0 1rem;
	}

	.actions-row {
		justify-content: flex-end;
	}
</style>
