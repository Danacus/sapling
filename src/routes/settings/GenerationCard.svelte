<script lang="ts">
	import {
		getReasoningEffort,
		getRequestItems,
		MAX_REQUEST_ITEMS,
		REASONING_EFFORTS,
		setReasoningEffort,
		setRequestItems,
		type ReasoningEffort
	} from '$lib/db';
	import { REQUEST_ITEMS } from '$lib/llm';
	import SectionCard from '$lib/ui/SectionCard.svelte';

	const EFFORT_LABELS: Record<ReasoningEffort, string> = {
		default: 'Provider default',
		minimal: 'Minimal',
		low: 'Low',
		medium: 'Medium',
		high: 'High',
		max: 'Max'
	};

	let effort = $state(getReasoningEffort());
	let items = $state<number | null>(getRequestItems() ?? null);

	/** Out of range is treated as blank, which restores the built-in number. */
	function commitItems() {
		const whole = items === null ? 0 : Math.trunc(items);
		items = whole >= 1 && whole <= MAX_REQUEST_ITEMS ? whole : null;
		setRequestItems(items ?? undefined);
	}
</script>

<SectionCard title="Lesson generation" icon="gauge" delay={200}>
	<div class="field">
		<label class="label" for="settings-reasoning">Reasoning effort</label>
		<select
			id="settings-reasoning"
			class="input"
			bind:value={effort}
			onchange={() => setReasoningEffort(effort)}
		>
			{#each REASONING_EFFORTS as option (option)}
				<option value={option}>{EFFORT_LABELS[option]}</option>
			{/each}
		</select>
		<p class="hint">
			How long the model may think before answering. Reasoning is billed as output tokens; low is
			plenty for structured lessons.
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
			bind:value={items}
			onchange={commitItems}
			placeholder={String(REQUEST_ITEMS)}
		/>
		<p class="hint">Blank uses {REQUEST_ITEMS}. Each challenge type is still a separate request.</p>
	</div>
</SectionCard>
