<script lang="ts">
	import { onMount, untrack } from 'svelte';
	import { fade } from 'svelte/transition';

	import type { Romanizer } from '$lib/romanize';
	import type { Profile } from '$lib/types';
	import { motionMs } from '$lib/ui/motion';
	import Spinner from '$lib/ui/Spinner.svelte';
	import EndCard from './EndCard.svelte';
	import Player from './Player.svelte';
	import { Practice } from './practice.svelte';
	import Summary from './Summary.svelte';

	let { profile, romanizer }: { profile: Profile; romanizer: Romanizer | null } = $props();

	const practice = untrack(() => new Practice(profile));
	onMount(() => void practice.start());
</script>

{#if practice.phase === 'loading'}
	<div class="centered"><Spinner /></div>
{:else if practice.phase === 'waiting'}
	<div class="centered" in:fade={{ duration: motionMs(200) }}>
		<Spinner />
		<p class="lead">Writing more challenges for you…</p>
		{#if practice.answered > 0}
			<button type="button" class="btn btn-ghost" onclick={() => void practice.finish()}>
				Finish
			</button>
		{/if}
	</div>
{:else if practice.phase === 'playing' && practice.step}
	<Player {practice} step={practice.step} {profile} {romanizer} />
{:else if practice.summary && practice.answered > 0}
	<Summary
		summary={practice.summary}
		ending={practice.ending}
		lang={practice.tag}
		onagain={() => void (practice.ending ? practice.next() : practice.start())}
	/>
{:else}
	<EndCard>
		<h1>Nothing to practise</h1>
		<p class="lead">{practice.ending?.body}</p>
		{#if practice.ending?.actions.length}
			<div class="actions">
				{#each practice.ending.actions as action (action.href)}
					<a class="btn btn-primary" href={action.href}>{action.label}</a>
				{/each}
			</div>
		{/if}
		{#if practice.ending?.retry}
			<button type="button" class="btn btn-primary btn-block" onclick={() => void practice.start()}>
				Try again
			</button>
		{/if}
	</EndCard>
{/if}

<style>
	.actions {
		display: flex;
		flex-wrap: wrap;
		justify-content: center;
		gap: 0.5rem;
		margin-top: 1.25rem;
	}
</style>
