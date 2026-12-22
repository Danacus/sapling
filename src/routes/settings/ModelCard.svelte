<!-- Endpoint, key and model are applied together; a blank key keeps the saved one. -->
<script lang="ts">
	import { getApiKey, getBaseUrl, getModel, setApiKey, setBaseUrl, setModel } from '$lib/db';
	import { isOpenRouterEndpoint } from '$lib/llm/openrouter-auth';
	import { Action } from '$lib/ui/action.svelte';
	import InlineStatus from '$lib/ui/InlineStatus.svelte';
	import ModelPicker from '$lib/ui/ModelPicker.svelte';
	import OpenRouterConnect from '$lib/ui/OpenRouterConnect.svelte';
	import SectionCard from '$lib/ui/SectionCard.svelte';

	let savedKey = $state(getApiKey());
	let key = $state('');
	let model = $state(getModel());
	let endpoint = $state(getBaseUrl() ?? '');
	/** The endpoint once typing pauses, so a URL lists its models once. */
	let settledEndpoint = $state(getBaseUrl() ?? '');
	const saving = new Action('Could not save.');

	$effect(() => {
		const url = endpoint;
		const timer = setTimeout(() => (settledEndpoint = url), 600);
		return () => clearTimeout(timer);
	});

	function saveKey(value: string) {
		setApiKey(value);
		savedKey = getApiKey();
		key = '';
	}

	function apply() {
		return saving.run(() => {
			setBaseUrl(endpoint);
			endpoint = getBaseUrl() ?? '';
			if (key.trim()) saveKey(key.trim());
			setModel(model);
			model = getModel();
			return 'Saved';
		});
	}
</script>

<SectionCard title="Language model" icon="key" delay={200}>
	<div class="field">
		<label class="label" for="settings-api-key">API key</label>
		<input
			id="settings-api-key"
			class="input"
			type="password"
			bind:value={key}
			placeholder={savedKey ? '••• saved' : 'sk-or-v1-...'}
			autocomplete="off"
			spellcheck="false"
		/>
		<p class="hint">The key stays in this browser.</p>
	</div>
	{#if isOpenRouterEndpoint(endpoint)}
		<OpenRouterConnect
			onkey={(connected) => {
				saveKey(connected);
				saving.succeed('Connected');
			}}
		/>
	{/if}
	<ModelPicker bind:value={model} baseUrl={settledEndpoint} apiKey={key.trim() || savedKey} />
	<div class="field">
		<label class="label" for="settings-api-endpoint">API endpoint</label>
		<input
			id="settings-api-endpoint"
			class="input endpoint"
			type="url"
			bind:value={endpoint}
			placeholder="https://openrouter.ai/api/v1"
			autocomplete="off"
			spellcheck="false"
		/>
	</div>
	<div class="actions-row">
		<button type="button" class="btn btn-primary" onclick={apply}>Apply</button>
		<InlineStatus status={saving.status} message={saving.message} />
	</div>
</SectionCard>

<style>
	.endpoint {
		background: var(--surface-alt);
	}
</style>
