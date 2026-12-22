<script lang="ts">
	import { getRomanizationMode } from '$lib/prefs';
	import type { PracticeSummary } from '$lib/types';
	import Icon from '$lib/ui/Icon.svelte';
	import Plant from '$lib/ui/Plant.svelte';
	import SpeakButton from '$lib/ui/SpeakButton.svelte';
	import EndCard from './EndCard.svelte';
	import type { Ending } from './ending';

	let {
		summary,
		ending,
		lang,
		onagain
	}: {
		summary: PracticeSummary;
		ending?: Ending;
		lang?: string;
		onagain: () => void;
	} = $props();

	const accuracy = $derived(Math.round((100 * summary.accepted) / summary.answered));
	const thriving = $derived(accuracy >= 80);
	const showReadings = getRomanizationMode() !== 'off';

	const COLORS = ['var(--primary)', 'var(--accent)', 'var(--warn)', 'var(--primary)'];
	const petals = Array.from({ length: 26 }, (_, id) => ({
		id,
		left: Math.round(Math.random() * 100),
		delay: Math.round(Math.random() * 1800),
		duration: 3400 + Math.round(Math.random() * 2600),
		size: 9 + Math.round(Math.random() * 9),
		color: COLORS[id % COLORS.length]
	}));
</script>

<div class="petals" aria-hidden="true">
	{#each petals as { id, left, delay, duration, size, color } (id)}
		<span
			style:left={`${left}%`}
			style:width={`${size}px`}
			style:height={`${size}px`}
			style:background={color}
			style:animation-delay={`${delay}ms, ${delay}ms`}
			style:animation-duration={`${duration}ms, ${duration / 3}ms`}
		></span>
	{/each}
</div>

<EndCard>
	<div class="grown" class:thriving aria-hidden="true">
		<div><Plant species="tulip" ink={1} /></div>
		<div><Plant species={thriving ? 'blossom' : 'shoot'} /></div>
		<div><Plant species="daisy" /></div>
	</div>
	<h1>Practice done</h1>
	{#if ending}<p class="lead">{ending.body}</p>{/if}

	<div class="score-hero">
		<span class="score-number">{summary.accepted}/{summary.answered}</span>
		<span class="score-label">correct</span>
	</div>

	<hr class="stitch" />

	<div class="stat-grid">
		<div class="stat">
			<span class="stat-value">{accuracy}%</span>
			<span class="stat-label">Accuracy</span>
		</div>
		<div class="stat">
			<span class="stat-value">{summary.strengthened}</span>
			<span class="stat-label">Words strengthened</span>
		</div>
		<div class="stat">
			<span class="stat-value streak-value">
				<Icon name="leaf" size="1.05rem" />
				{summary.streak}
			</span>
			<span class="stat-label">Day streak</span>
		</div>
	</div>

	{#if summary.newWords.length > 0}
		<section class="new-words">
			<h2>New words</h2>
			<hr class="stitch" />
			<ul>
				{#each summary.newWords as word (word.id)}
					<li>
						<div class="word-text">
							<span class="term-row">
								<span class="term">{word.term}</span>
								<SpeakButton text={word.term} {lang} size="sm" />
							</span>
							{#if showReadings && word.romanization}
								<span class="rom">{word.romanization}</span>
							{/if}
						</div>
						<span class="meaning">{word.meaning}</span>
					</li>
				{/each}
			</ul>
		</section>
	{/if}

	<button type="button" class="btn btn-primary btn-block" onclick={onagain}>
		{ending ? 'Try again' : 'Practise more'}
	</button>
</EndCard>

<style>
	/* Three plants on the card's own ground line. */
	.grown {
		display: flex;
		align-items: flex-end;
		justify-content: center;
		height: 7.5rem;
		margin-bottom: 1.1rem;
		border-bottom: 5px solid var(--primary);
		border-radius: 0 0 6px 6px;
	}

	.grown div {
		transform-origin: 50% 100%;
		animation: ll-grow 0.8s var(--ease-spring) 0.35s backwards;
	}

	.grown div:nth-child(2) {
		margin-inline: -0.6rem;
		font-size: 1.35rem;
		animation-delay: 0.15s;
	}

	.grown div:last-child {
		animation-delay: 0.5s;
	}

	.score-hero {
		display: flex;
		align-items: baseline;
		justify-content: center;
		gap: 0.35rem;
		margin: 0.85rem 0 0;
		color: var(--primary-strong);
	}

	.score-number {
		font-family: var(--font-display);
		font-size: 3.2rem;
		font-weight: 800;
		font-variant-numeric: tabular-nums;
		letter-spacing: -0.025em;
		line-height: 1;
	}

	.score-label {
		font-size: 1rem;
		font-weight: 600;
	}

	.score-hero + .stitch {
		margin: 1.25rem 0 1.1rem;
	}

	.stat-grid {
		display: grid;
		grid-template-columns: repeat(3, minmax(0, 1fr));
	}

	.stat {
		display: flex;
		flex-direction: column;
		align-items: center;
		gap: 0.25rem;
		padding: 0.1rem 0.35rem;
	}

	.stat + .stat {
		border-left: 1px solid var(--border);
	}

	.stat-value {
		font-family: var(--font-display);
		font-size: 1.4rem;
		font-weight: 700;
		font-variant-numeric: tabular-nums;
		line-height: 1.15;
	}

	.streak-value {
		display: inline-flex;
		align-items: center;
		gap: 0.25rem;
	}

	.streak-value :global(.ico) {
		color: var(--primary);
	}

	.stat-label {
		font-size: 0.82rem;
		font-weight: 600;
		color: var(--text-muted);
		text-wrap: balance;
	}

	.new-words {
		margin-top: 1.6rem;
		text-align: left;
	}

	.new-words h2 {
		margin: 0;
		font-family: var(--font);
		font-size: 0.82rem;
		font-weight: 600;
		color: var(--text-muted);
	}

	.new-words h2 + .stitch {
		margin: 0.4rem 0 0.2rem;
	}

	.new-words ul {
		display: flex;
		flex-direction: column;
		margin: 0;
		padding: 0;
		list-style: none;
	}

	.new-words li {
		display: flex;
		align-items: baseline;
		justify-content: space-between;
		gap: 0.75rem;
		padding: 0.55rem 0;
	}

	.new-words li + li {
		border-top: 1px solid var(--border);
	}

	.new-words .word-text {
		display: flex;
		flex-direction: column;
		min-width: 0;
	}

	.new-words .term-row {
		display: flex;
		align-items: center;
		gap: 0.15rem;
		min-width: 0;
	}

	.new-words .term {
		font-family: var(--font-display);
		font-size: 1.05rem;
		font-weight: 700;
		overflow-wrap: anywhere;
	}

	.new-words .word-text :global(.rom) {
		overflow-wrap: anywhere;
	}

	.new-words .meaning {
		color: var(--text-muted);
		font-size: 0.9rem;
		text-align: right;
		overflow-wrap: anywhere;
	}

	.petals {
		position: fixed;
		inset: 0;
		overflow: hidden;
		pointer-events: none;
		z-index: 0;
	}

	.petals span {
		position: absolute;
		top: 0;
		border-radius: 0 80% 0 80%;
		animation:
			fall linear both,
			flutter ease-in-out infinite alternate;
	}

	@keyframes fall {
		from {
			translate: 0 -10vh;
		}
		80% {
			opacity: 1;
		}
		to {
			opacity: 0;
			translate: 0 100vh;
		}
	}

	@keyframes flutter {
		from {
			transform: translateX(-1.4rem) rotate(-50deg);
		}
		to {
			transform: translateX(1.4rem) rotate(70deg);
		}
	}

	@media (min-width: 48rem) {
		.score-number {
			font-size: 4rem;
		}

		.stat-value {
			font-size: 1.6rem;
		}

		.stat-label {
			font-size: 0.9rem;
		}
	}

	@media (prefers-reduced-motion: reduce) {
		.petals {
			display: none;
		}

		.grown div {
			animation: none;
		}
	}
</style>
