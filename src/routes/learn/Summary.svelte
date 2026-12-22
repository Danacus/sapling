<script lang="ts">
	import { getRomanizationMode } from '$lib/prefs';
	import type { PracticeSummary } from '$lib/types';
	import Icon from '$lib/ui/Icon.svelte';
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

	const COLORS = ['var(--primary)', 'var(--accent)', 'var(--amber)', 'var(--warn)'];
	const confetti = Array.from({ length: 36 }, (_, id) => ({
		id,
		left: Math.round(Math.random() * 100),
		delay: Math.round(Math.random() * 1600),
		duration: 2200 + Math.round(Math.random() * 1800),
		size: 6 + Math.round(Math.random() * 7),
		color: COLORS[id % COLORS.length],
		round: id % 3 === 0
	}));
</script>

<div class="confetti" aria-hidden="true">
	{#each confetti as piece (piece.id)}
		<span
			class="piece"
			class:round={piece.round}
			style="left:{piece.left}%; width:{piece.size}px; height:{piece.size *
				1.6}px; background:{piece.color}; animation-delay:{piece.delay}ms; animation-duration:{piece.duration}ms;"
		></span>
	{/each}
</div>

<EndCard>
	<p class="summary-mark" aria-hidden="true">
		<span class="medal" class:thriving>
			<Icon name={thriving ? 'leaf' : 'sprout'} size="2rem" />
		</span>
	</p>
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
	.summary-mark {
		margin: 0 0 0.9rem;
		line-height: 1;
	}

	.medal {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		width: 3.4rem;
		height: 3.4rem;
		border: 1px dashed var(--border-strong);
		border-radius: var(--radius);
		background: color-mix(in srgb, var(--primary-soft) 65%, transparent);
		color: var(--primary-strong);
		animation: ll-pop 0.6s cubic-bezier(0.34, 1.56, 0.64, 1) both;
	}

	.medal.thriving {
		border-style: solid;
		border-color: color-mix(in srgb, var(--accent) 45%, transparent);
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
		font-size: 2.6rem;
		font-weight: 700;
		font-variation-settings:
			'SOFT' 32,
			'WONK' 1;
		font-variant-numeric: tabular-nums;
		letter-spacing: -0.025em;
		line-height: 1;
	}

	.score-label {
		font-size: 1rem;
		font-weight: 700;
		letter-spacing: 0.1em;
		text-transform: uppercase;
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
		font-size: 1.15rem;
		font-weight: 700;
		font-variation-settings: 'SOFT' 26;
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
		font-size: 0.62rem;
		font-weight: 700;
		letter-spacing: 0.06em;
		text-transform: uppercase;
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
		font-size: 0.7rem;
		font-weight: 700;
		letter-spacing: 0.11em;
		text-transform: uppercase;
		color: color-mix(in srgb, var(--accent) 65%, var(--text-muted));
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
		font-variation-settings: 'SOFT' 26;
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

	.confetti {
		position: fixed;
		inset: 0;
		overflow: hidden;
		pointer-events: none;
		z-index: 0;
	}

	.piece {
		position: absolute;
		top: -10vh;
		border-radius: 2px;
		animation-name: ll-confetti-fall;
		animation-timing-function: linear;
		animation-fill-mode: both;
	}

	.piece.round {
		border-radius: 999px;
	}

	@media (min-width: 48rem) {
		.score-number {
			font-size: 3.2rem;
		}

		.stat-value {
			font-size: 1.35rem;
		}

		.stat-label {
			font-size: 0.68rem;
			letter-spacing: 0.09em;
		}
	}

	@media (prefers-reduced-motion: reduce) {
		.confetti {
			display: none;
		}

		.medal {
			animation: none;
		}
	}
</style>
