<script lang="ts">
	import { goto } from '$app/navigation';

	import { deleteConversation, getConversations } from '$lib/db';
	import { startConversation } from '$lib/llm';
	import { Action } from '$lib/ui/action.svelte';
	import Chips from '$lib/ui/Chips.svelte';
	import InlineStatus from '$lib/ui/InlineStatus.svelte';
	import { load } from '$lib/ui/load.svelte';
	import Loaded from '$lib/ui/Loaded.svelte';
	import MockNote from '$lib/ui/MockNote.svelte';
	import PageHeader from '$lib/ui/PageHeader.svelte';
	import SectionCard from '$lib/ui/SectionCard.svelte';

	import SceneRow from './SceneRow.svelte';

	const EXAMPLES = [
		'Get your deposit back from a stubborn landlord',
		'Haggle for a souvenir at a night market',
		'Track down a missing package with a nosy neighbour',
		'Redirect a lost taxi driver before your train leaves',
		'Talk your way into a fully booked restaurant'
	].map((topic) => ({ value: topic, label: topic }));

	const scenes = load(getConversations, 'Could not open your conversations.');
	const starting = new Action('Could not start a conversation.');
	let topic = $state('');

	const start = () =>
		starting.run(async () => {
			await goto(`/converse/${await startConversation({ topic })}`);
		});

	async function remove(id: string) {
		await deleteConversation(id);
		scenes.data = scenes.data?.filter((scene) => scene.id !== id);
	}
</script>

<svelte:head>
	<title>Sapling · Conversation</title>
</svelte:head>

<main class="shell shell-broad shell-page">
	<PageHeader title="Conversation" back={{ href: '/explore', label: 'Back to explore' }} />
	<MockNote>
		Offline demo — add an API key in <a href="/settings">Settings</a> for real conversations.
	</MockNote>

	<Loaded from={scenes}>
		{#snippet children(list)}
			<div class="spread">
				<SectionCard title="Set a scene" icon="conversation">
					<form
						onsubmit={(event) => {
							event.preventDefault();
							void start();
						}}
					>
						<label class="field">
							<span class="label">What about?</span>
							<input
								class="input"
								type="text"
								placeholder="Leave it blank and I'll pick a scene"
								disabled={starting.busy}
								bind:value={topic}
							/>
						</label>
						<Chips
							label="Example scenes"
							options={EXAMPLES}
							value={topic}
							disabled={starting.busy}
							onchange={(example) => (topic = example)}
						/>
						<button type="submit" class="btn btn-primary btn-block" disabled={starting.busy}>
							{starting.busy
								? 'Setting the scene…'
								: starting.status === 'error'
									? 'Try again'
									: 'Start'}
						</button>
						<InlineStatus status={starting.status} message={starting.message} />
					</form>
				</SectionCard>

				<section>
					<h2>Your conversations</h2>
					{#each list as scene (scene.id)}
						<SceneRow {scene} ondelete={() => remove(scene.id)} />
					{:else}
						<p class="hint">Scenes you play stay here.</p>
					{/each}
				</section>
			</div>
		{/snippet}
	</Loaded>
</main>

<style>
	h2 {
		margin: 0 0 0.75rem;
		font-size: 1.05rem;
	}

	.btn-block {
		margin-block: 1.1rem 0.6rem;
	}
</style>
