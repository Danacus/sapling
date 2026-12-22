<script lang="ts">
	import { cubicOut } from 'svelte/easing';
	import { fly } from 'svelte/transition';

	import ChallengeHost from '$lib/challenges/ChallengeHost.svelte';
	import type { Romanizer } from '$lib/romanize';
	import type { PracticeChallenge, Profile } from '$lib/types';
	import { motionMs } from '$lib/ui/motion';
	import FeedbackBanner from './FeedbackBanner.svelte';
	import Vine from './Vine.svelte';
	import type { Practice } from './practice.svelte';

	let {
		practice,
		step,
		profile,
		romanizer
	}: {
		practice: Practice;
		step: PracticeChallenge;
		profile: Profile;
		romanizer: Romanizer | null;
	} = $props();

	/** Groups tokens around the learner's own words; `null` renders stored readings. */
	const tokenize = $derived.by(() => {
		const ready = romanizer;
		const terms = step.terms;
		return ready ? (text: string) => ready.tokenize(text, terms) : null;
	});
</script>

<div class="session">
	<header class="topbar">
		<p class="answered" aria-live="polite">
			{practice.answered}
			<span class="answered-label">answered</span>
		</p>
		<Vine count={practice.answered} />
		{#if practice.answered > 0}
			<button type="button" class="btn btn-ghost finish-btn" onclick={() => void practice.finish()}>
				Finish
			</button>
		{/if}
	</header>

	{#if practice.mock}
		<p class="mock-banner">
			Practice mode — add your OpenRouter key in <a href="/settings">Settings</a> for personalized content.
		</p>
	{/if}

	<section class="stage" class:with-banner={practice.graded}>
		{#key step}
			<!-- Only an `in:`: an `out:` would keep the old challenge mounted beside the new one. -->
			<div class="challenge" in:fly={{ x: 36, duration: motionMs(360), easing: cubicOut }}>
				<ChallengeHost
					challenge={step.challenge}
					served={step.served}
					graded={practice.graded}
					onanswer={(answer) => void practice.answer(answer)}
					targetLanguage={profile.targetLanguage}
					nativeLanguage={profile.nativeLanguage}
					targetLanguageTag={practice.tag}
					{tokenize}
				/>
				{#if step.reviews && !practice.graded}
					<button type="button" class="btn btn-ghost skip-btn" onclick={() => void practice.skip()}>
						Skip
					</button>
				{/if}
			</div>
		{/key}
	</section>
</div>

{#if practice.graded}
	<FeedbackBanner
		{step}
		graded={practice.graded}
		skipped={practice.skipped}
		overturned={practice.overturned}
		clip={practice.clip}
		lang={practice.tag}
		oncontinue={() => void practice.next()}
		onoverturn={(disputed) => practice.overturn(disputed)}
		onreport={() => practice.report()}
	/>
{/if}

<style>
	.session {
		display: flex;
		flex-direction: column;
		gap: 1rem;
		width: 100%;
		flex: 1;
		min-height: 0;
	}

	@media (min-width: 72rem) {
		.session {
			flex: none;
		}
	}

	.topbar {
		position: relative;
		display: flex;
		align-items: center;
		gap: 0.75rem;
		min-height: 2.25rem;
	}

	.answered {
		margin: 0;
		font-family: var(--font-display);
		font-size: 1.5rem;
		font-weight: 800;
		line-height: 1;
		font-variant-numeric: tabular-nums;
		color: var(--text);
	}

	.answered-label {
		margin-left: 0.3rem;
		font-family: var(--font);
		font-size: 0.95rem;
		font-weight: 500;
		color: var(--text-muted);
	}

	.finish-btn {
		padding: 0.4rem 0.85rem;
		font-size: 0.85rem;
	}

	.mock-banner {
		margin: 0;
		padding: 0.5rem 0.75rem;
		border: 1px solid color-mix(in srgb, var(--warn) 70%, transparent);
		border-radius: var(--radius-sm);
		background: var(--warn-soft);
		color: var(--text);
		font-size: 0.82rem;
		font-weight: 500;
		text-align: center;
		text-wrap: balance;
	}

	/* One grid cell, so two challenges can never share the width mid-swap; `1fr`
	   because the submit button is pinned to the stage's full height. */
	.stage {
		position: relative;
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		grid-template-rows: 1fr;
		flex: 1;
		min-height: 0;
		padding-bottom: 1rem;
		transition: padding-bottom 0.24s cubic-bezier(0.2, 0.7, 0.3, 1);
	}

	.stage > .challenge {
		grid-area: 1 / 1;
		min-width: 0;
	}

	/* Keep the last row of the challenge clear of the feedback banner. */
	.stage.with-banner {
		padding-bottom: 15rem;
	}

	.challenge {
		display: flex;
		flex-direction: column;
		width: 100%;
	}

	.skip-btn {
		align-self: center;
		margin-top: 1rem;
		padding: 0.5rem 0.9rem;
		font-size: 0.8rem;
		font-weight: 500;
		opacity: 0.7;
	}

	.skip-btn:hover {
		opacity: 1;
	}

	@media (prefers-reduced-motion: reduce) {
		.stage {
			transition: none;
		}
	}
</style>
