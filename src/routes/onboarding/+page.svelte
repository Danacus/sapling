<!-- First run, and with `?add` a further language. `steps.ts` holds the branching. -->
<script lang="ts">
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import {
		createProfile,
		DEFAULT_MODEL,
		getApiKey,
		getBaseUrl,
		getModel,
		saveProfile,
		setApiKey,
		setModel
	} from '$lib/db';
	import { isMockForced } from '$lib/llm';
	import { isOpenRouterEndpoint } from '$lib/llm/openrouter-auth';
	import { isSyncAvailable } from '$lib/sync';
	import { languageOption } from '$lib/text';
	import type { Profile } from '$lib/types';
	import { Action } from '$lib/ui/action.svelte';
	import type { IconName } from '$lib/ui/icons';
	import LanguagePicker from '$lib/ui/LanguagePicker.svelte';
	import ModelPicker from '$lib/ui/ModelPicker.svelte';
	import OpenRouterConnect from '$lib/ui/OpenRouterConnect.svelte';

	import LevelChoice from './LevelChoice.svelte';
	import PairCard from './PairCard.svelte';
	import StepHead from './StepHead.svelte';
	import { FINISH_HREF, onboardingSteps, startHref } from './steps';

	const adding = page.url.searchParams.has('add');

	let step = $state(1);
	let nativeTag = $state<string | undefined>();
	let targetTag = $state<string | undefined>();
	let apiKey = $state('');
	let model = $state(adding ? getModel() : DEFAULT_MODEL);

	const native = $derived(languageOption(nativeTag));
	const target = $derived(languageOption(targetTag));
	const steps = $derived(
		onboardingSteps({
			adding,
			keyed: apiKey.trim() !== '' || (adding && getApiKey() !== undefined),
			mockForced: isMockForced()
		})
	);
	const current = $derived(steps[step - 1]);
	const last = $derived(step === steps.length);
	const sameLanguage = $derived(native !== undefined && native.tag === target?.tag);
	const ready = $derived(native !== undefined && target !== undefined && !sameLanguage);

	const saving = new Action('Could not save your profile.');

	const finish = (href = FINISH_HREF) =>
		saving.run(async () => {
			if (!native || !target) return;
			const chosenModel = model.trim() || DEFAULT_MODEL;
			const profile: Profile = {
				// The English name stays beside the tag: prompts and older builds read it.
				nativeLanguage: native.name,
				targetLanguage: target.name,
				nativeLanguageTag: native.tag,
				targetLanguageTag: target.tag,
				// Never read, but an older synced build cannot parse a profile without them.
				level: 'beginner',
				interests: [],
				model: chosenModel,
				createdAt: Date.now()
			};
			if (adding) {
				await createProfile(profile);
			} else {
				await saveProfile(profile);
				setModel(chosenModel);
				if (apiKey.trim()) setApiKey(apiKey);
			}
			await goto(href);
		});

	const HEADS = $derived<Record<typeof current, { icon: IconName; title: string; sub: string }>>({
		languages: {
			icon: 'leaf',
			title: adding ? 'Add a language' : "Let's set you up",
			sub: 'Which language are you bringing, and which one are you here for?'
		},
		model: {
			icon: 'key',
			title: 'Connect a model',
			sub: 'Words, lessons and conversations are written through OpenRouter with your own key.'
		},
		level: {
			icon: 'tiles',
			title: `How much ${target?.name ?? ''} do you know?`,
			sub: "Either way, you'll have words to practise in a minute."
		}
	});
</script>

<svelte:head>
	<title>{adding ? 'Add a language' : 'Welcome'}</title>
</svelte:head>

<main class="shell">
	<section class="card ll-rise">
		<StepHead {...HEADS[current]} {step} total={steps.length} />

		{#if current === 'languages'}
			<LanguagePicker label="I speak" bind:value={nativeTag} placeholder="e.g. English" />
			<LanguagePicker label="I want to learn" bind:value={targetTag} placeholder="e.g. Spanish" />
			{#if sameLanguage}
				<p class="hint">Pick two different languages to get started.</p>
			{/if}
		{:else if current === 'model'}
			<label class="field">
				<span class="label">OpenRouter API key</span>
				<input
					class="input"
					type="password"
					bind:value={apiKey}
					placeholder="sk-or-v1-..."
					autocomplete="off"
					spellcheck="false"
				/>
				<p class="hint">
					Create one at
					<a href="https://openrouter.ai/keys" target="_blank" rel="noreferrer noopener"
						>openrouter.ai/keys</a
					> — it stays in this browser.
				</p>
			</label>
			{#if isOpenRouterEndpoint(getBaseUrl())}
				<OpenRouterConnect onkey={(key) => (apiKey = key)} />
			{/if}
			<ModelPicker bind:value={model} baseUrl={getBaseUrl()} apiKey={apiKey || getApiKey()} />
			{#if !apiKey.trim()}
				<p class="keyless">
					Without a key Sapling can't generate words, lessons or conversations. Importing your own
					text and reading it still work, and you can add a key later in Settings.
				</p>
			{/if}
		{:else}
			<LevelChoice disabled={saving.busy} onchoose={(start) => finish(startHref(start))} />
		{/if}

		{#if saving.status === 'error'}<p class="error" role="alert">{saving.message}</p>{/if}

		<footer class="actions-row">
			{#if step > 1}
				<button
					type="button"
					class="btn btn-ghost"
					onclick={() => (step -= 1)}
					disabled={saving.busy}
				>
					Back
				</button>
			{/if}
			{#if !last}
				<button
					type="button"
					class="btn btn-primary grow"
					onclick={() => (step += 1)}
					disabled={!ready}
				>
					Continue
				</button>
			{:else if current !== 'level'}
				<button
					type="button"
					class="btn btn-primary grow"
					onclick={() => finish()}
					disabled={saving.busy || !ready}
				>
					{saving.busy ? 'Saving…' : adding ? 'Add language' : 'Start learning'}
				</button>
			{:else if saving.busy}
				<p class="hint grow" role="status">Saving…</p>
			{/if}
		</footer>

		{#if last && current === 'model'}
			<button
				type="button"
				class="btn btn-ghost btn-block skip"
				onclick={() => finish()}
				disabled={saving.busy}
			>
				Skip for now
			</button>
		{/if}
	</section>

	{#if !adding && step === 1 && isSyncAvailable()}<PairCard />{/if}
</main>

<style>
	.shell {
		display: grid;
		place-items: center;
		align-content: center;
		gap: var(--gap);
		min-height: 100dvh;
		padding-block: 2rem;
	}

	.keyless {
		margin: 1rem 0 0;
		padding: 0.75rem 0.9rem;
		border: 1px dashed var(--border-strong);
		border-radius: var(--radius-sm);
		color: var(--text-muted);
		font-size: 0.9rem;
	}

	footer {
		margin-top: 1.5rem;
	}

	.grow {
		flex: 1;
	}

	.skip {
		margin-top: 0.75rem;
		font-weight: 500;
	}
</style>
