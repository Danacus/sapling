<script lang="ts">
	import { onMount } from 'svelte';
	import { cubicOut } from 'svelte/easing';
	import { fly } from 'svelte/transition';

	import HeardClip from '$lib/challenges/blocks/HeardClip.svelte';
	import { getRomanizationMode } from '$lib/prefs';
	import { speak } from '$lib/tts';
	import type { Clip, Graded, PracticeChallenge } from '$lib/types';
	import Icon from '$lib/ui/Icon.svelte';
	import { motionMs } from '$lib/ui/motion';
	import SpeakButton from '$lib/ui/SpeakButton.svelte';
	import Explain from './Explain.svelte';

	let {
		step,
		graded,
		lang,
		skipped,
		overturned,
		clip,
		oncontinue,
		onoverturn,
		onreport
	}: {
		step: PracticeChallenge;
		graded: Graded;
		lang?: string;
		/** Still a `wrong` verdict: it only changes what the banner says. */
		skipped: boolean;
		/** An explanation agreed that the answer should have counted. */
		overturned: boolean;
		clip?: Clip;
		oncontinue: () => void;
		onoverturn: (step: PracticeChallenge) => void;
		onreport: () => void;
	} = $props();

	let clipFailed = $state(false);
	let showExplain = $state(false);
	let explained = $state(false);
	let reported = $state(false);

	const verdict = $derived(graded.verdict);
	const shownVerdict = $derived(overturned ? 'correct' : verdict);
	const mark = $derived.by(() => {
		if (shownVerdict === 'correct') return 'check';
		if (skipped) return 'skip';
		return verdict === 'almost' ? 'almost' : 'close';
	});
	const correctAnswer = $derived(graded.feedback.correctAnswerText);
	/** Always the target-script form: a voice reads a romanization as Latin letters. */
	const spokenAnswer = $derived(graded.feedback.spokenAnswer);
	/** Shown even in adaptive mode, which hides readings only while recalling. */
	const reading = $derived(getRomanizationMode() === 'off' ? '' : graded.feedback.answerReading);

	const headline = $derived.by(() => {
		if (overturned) return 'Accepted. Your answer counts.';
		if (skipped) return correctAnswer ? 'Skipped. The answer was:' : 'Skipped.';
		if (verdict === 'correct') return 'Correct!';
		if (verdict === 'almost') return 'Almost. We counted it.';
		const gaps = graded.itemVerdicts ?? [];
		const right = gaps.filter((gap) => gap.verdict === 'correct').length;
		return right > 0 ? `${right} of ${gaps.length} blanks correct.` : 'Not quite.';
	});

	const detail = $derived.by(() => {
		if (verdict === 'almost') {
			const form = graded.closestAccepted || correctAnswer;
			return form ? `Correct form: ${form}` : '';
		}
		if (verdict === 'correct' || !correctAnswer) return '';
		if (overturned) return `Also fine: ${correctAnswer}`;
		return skipped ? correctAnswer : `Answer: ${correctAnswer}`;
	});

	onMount(() => {
		if (spokenAnswer) void speak(spokenAnswer, lang);
	});

	function toggleExplain(): void {
		showExplain = !showExplain;
		explained = true;
	}

	function report(): void {
		reported = true;
		onreport();
	}

	/** Enter continues, except where it does something of its own. */
	function onkeydown(event: KeyboardEvent): void {
		if (event.key !== 'Enter' || event.shiftKey || event.metaKey || event.ctrlKey) return;
		const target = event.target as HTMLElement | null;
		if (target && (target.tagName === 'INPUT' || target.tagName === 'TEXTAREA')) return;
		event.preventDefault();
		oncontinue();
	}
</script>

<svelte:window {onkeydown} />

<div
	class="banner {skipped && !overturned ? 'skipped' : shownVerdict}"
	role="status"
	aria-live="polite"
	transition:fly={{ y: 220, duration: motionMs(340), easing: cubicOut }}
>
	<div class="inner">
		<div class="head">
			<div class="verdict">
				<span class="mark" aria-hidden="true">
					<Icon name={mark} size="1.5rem" />
					{#if shownVerdict === 'correct'}
						{#each { length: 7 } as _, index (index)}
							<i class="burst" style:--turn={`${index * 51 - 100}deg`}></i>
						{/each}
					{/if}
				</span>
				<div class="text">
					<p class="headline">{headline}</p>
					{#if detail}
						<p class="detail">{detail}</p>
						{#if reading}<p class="rom">{reading}</p>{/if}
					{/if}
					{#if spokenAnswer}
						<SpeakButton text={spokenAnswer} {lang} label="Hear it" size="sm" />
					{/if}
				</div>
			</div>
		</div>

		{#if step.challenge.explanation}
			<p class="explanation">{step.challenge.explanation}</p>
		{/if}

		{#if clip && !clipFailed}
			<div class="heard">
				<HeardClip {clip} onfail={() => (clipFailed = true)} />
			</div>
		{/if}

		<!-- Hidden rather than unmounted: opening it again must not pay for a second call. -->
		{#if explained}
			<div hidden={!showExplain}>
				<Explain {step} {graded} {overturned} {onoverturn} />
			</div>
		{/if}

		<hr class="stitch" />

		<div class="actions">
			<button type="button" class="btn btn-ghost explain-btn" onclick={toggleExplain}>
				{showExplain ? 'Hide' : 'Explain'}
			</button>
			{#if step.pooled}
				<button
					type="button"
					class="btn btn-ghost report-btn"
					class:reported
					disabled={reported}
					onclick={report}
					title="This challenge is broken — never show it again"
				>
					{reported ? 'Reported' : 'Report'}
				</button>
			{/if}
			<button type="button" class="btn continue" onclick={oncontinue}> Continue </button>
		</div>
	</div>
</div>

<style>
	/* Above the phone's tab bar (4.3rem and its rule); from 48rem, on the window's edge.
	   Every colour derives from one `--tone`; `--scrim` is the dark ink of either theme. */
	.banner {
		--scrim: var(--text);
		--above: calc(4.3rem + 1px + env(safe-area-inset-bottom, 0px));
		position: fixed;
		inset: auto 0 var(--above) 0;
		max-height: calc(100dvh - var(--above));
		overflow-y: auto;
		z-index: 20;
		border-radius: var(--radius-lg) var(--radius-lg) 0 0;
		background: var(--tone-soft);
	}

	@media (min-width: 48rem) {
		.banner {
			--above: 0px;
			max-height: calc(100dvh - 3.55rem);
			padding-bottom: env(safe-area-inset-bottom, 0);
		}
	}

	:global(html[data-theme='dark']) .banner {
		--scrim: var(--text-inverse);
	}

	.banner.correct {
		--tone: var(--primary);
		--tone-strong: var(--primary-strong);
		--tone-soft: var(--primary-soft);
	}

	.banner.almost {
		--tone: var(--amber);
		--tone-strong: color-mix(in srgb, var(--amber) 55%, var(--text));
		--tone-soft: var(--warn-soft);
	}

	.banner.skipped {
		--tone: var(--text-muted);
		--tone-strong: var(--text);
		--tone-soft: var(--surface-alt);
	}

	.banner.wrong {
		--tone: var(--danger);
		--tone-strong: var(--danger);
		--tone-soft: var(--danger-soft);
	}

	.inner {
		max-width: var(--measure);
		margin: 0 auto;
		padding: 1rem var(--gutter) 1.25rem;
	}

	.head {
		display: flex;
		align-items: flex-start;
		justify-content: space-between;
		gap: 0.75rem;
	}

	.verdict {
		display: flex;
		align-items: flex-start;
		gap: 0.7rem;
		min-width: 0;
	}

	.mark {
		position: relative;
		display: grid;
		place-items: center;
		flex: 0 0 auto;
		width: 2.75rem;
		height: 2.75rem;
		border-radius: var(--leaf);
		background: var(--tone-strong);
		color: var(--tone-soft);
		animation: ll-pop 0.5s var(--ease-spring) 0.12s both;
	}

	.mark :global(path) {
		stroke-width: 2.6;
		animation: ll-draw 0.45s ease-out 0.28s both;
	}

	/* Small leaves thrown from a right answer. */
	.burst {
		position: absolute;
		top: calc(50% - 0.3rem);
		left: calc(50% - 0.3rem);
		z-index: -1;
		width: 0.6rem;
		height: 0.6rem;
		border-radius: var(--leaf);
		background: var(--primary);
		opacity: 0;
		animation: burst 0.8s var(--ease-out) 0.3s;
	}

	.burst:nth-of-type(3n) {
		background: var(--warn);
	}

	.burst:nth-of-type(3n + 1) {
		background: var(--accent);
	}

	@keyframes burst {
		from {
			opacity: 1;
			transform: rotate(var(--turn)) translateX(0.8rem);
		}
		60% {
			opacity: 1;
		}
		to {
			opacity: 0;
			transform: rotate(calc(var(--turn) + 30deg)) translateX(3rem) scale(0.4);
		}
	}

	@media (prefers-reduced-motion: reduce) {
		.mark,
		.mark :global(path),
		.burst {
			animation: none;
		}
	}

	.text {
		min-width: 0;
	}

	.headline {
		margin: 0;
		font-family: var(--font-display);
		font-size: 1.45rem;
		font-weight: 800;
		letter-spacing: -0.02em;
		color: var(--tone-strong);
		line-height: 1.25;
	}

	.detail {
		margin: 0.2rem 0 0;
		font-family: var(--font-display);
		font-size: 1.15rem;
		font-weight: 600;
		overflow-wrap: anywhere;
	}

	.text :global(.speak) {
		margin: 0.2rem 0 0 -0.55rem;
		color: var(--tone-strong);
	}

	.explanation {
		margin: 0.7rem 0 0;
		font-size: 0.92rem;
		line-height: 1.5;
		color: var(--text);
		opacity: 0.85;
	}

	.heard {
		margin-top: 0.85rem;
	}

	.ask-error {
		color: var(--danger);
		font-weight: 700;
	}

	.stitch {
		margin: 0.9rem 0 0.85rem;
		border-color: color-mix(in srgb, var(--tone) 28%, transparent);
	}

	.actions {
		display: flex;
		align-items: center;
		gap: 0.6rem;
	}

	.explain-btn {
		padding: 0.85rem 1rem;
	}

	.report-btn {
		padding: 0.85rem 0.7rem;
		font-size: 0.82rem;
		opacity: 0.7;
	}

	.report-btn:hover:not(:disabled) {
		opacity: 1;
	}

	.report-btn.reported {
		opacity: 0.9;
		color: var(--text-muted);
	}

	.continue {
		flex: 1;
		background: var(--tone-strong);
		color: var(--text-inverse);
		box-shadow: 0 4px 0 color-mix(in srgb, var(--tone-strong) 68%, var(--scrim));
	}

	.continue:hover:not(:disabled) {
		filter: brightness(1.04);
	}

	.continue:active:not(:disabled) {
		box-shadow: 0 1px 0 color-mix(in srgb, var(--tone-strong) 68%, var(--scrim));
	}

	@media (min-width: 48rem) {
		.explanation,
		.heard {
			padding-left: 3.45rem;
		}
	}
</style>
