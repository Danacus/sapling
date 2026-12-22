<script lang="ts">
	import type { Activity } from '$lib/types';
	import Icon from '$lib/ui/Icon.svelte';

	let { screen }: { screen: Activity } = $props();
</script>

<section class="ll-rise" style:animation-delay="60ms">
	<div class="lead">
		<span class="mark"><Icon name="leaf" size="2.15rem" /></span>
		<span class="now">{screen.streak}</span>
		<p>
			<strong>day streak</strong><br />
			{screen.streak > 0 ? 'Keep the garden growing.' : 'Tend a word to start one.'}
		</p>
	</div>
	<dl>
		<div>
			<dt class="caps">Longest streak</dt>
			<dd>{screen.longestStreak}</dd>
		</div>
		<div>
			<dt class="caps">Active days</dt>
			<dd>{screen.activeDays}</dd>
		</div>
		<div>
			<dt class="caps">Answers</dt>
			<dd>{screen.answers.toLocaleString()}</dd>
		</div>
	</dl>
</section>

<style>
	section {
		display: grid;
		gap: 1rem;
		padding: 1rem;
		border: 1px solid var(--border);
		border-bottom: 3px solid var(--border-strong);
		border-radius: var(--radius-lg);
		background: linear-gradient(125deg, var(--primary-soft), var(--surface) 62%);
	}

	.lead {
		display: flex;
		align-items: center;
		gap: 0.7rem;
	}

	.mark {
		display: grid;
		place-items: center;
		width: 3.5rem;
		height: 3.5rem;
		border-radius: 50%;
		background: var(--primary);
		color: var(--text-inverse);
	}

	.now {
		color: var(--primary-strong);
		font-family: var(--font-display);
		font-size: 2.8rem;
		font-weight: 800;
		line-height: 1;
	}

	.lead p {
		margin: 0;
		color: var(--text-muted);
		line-height: 1.25;
	}

	.lead strong {
		color: var(--text);
	}

	dl {
		display: grid;
		grid-template-columns: repeat(3, minmax(0, 1fr));
		margin: 0;
		padding-top: 0.8rem;
		border-top: 1px solid color-mix(in srgb, var(--border-strong) 55%, transparent);
	}

	dl div {
		display: flex;
		flex-direction: column-reverse;
		justify-content: flex-end;
		padding-inline: 0.6rem;
		border-left: 1px solid var(--border);
	}

	dl div:first-child {
		padding-left: 0;
		border: 0;
	}

	dt {
		font-size: 0.62rem;
		letter-spacing: 0.05em;
	}

	dd {
		margin: 0;
		font-family: var(--font-display);
		font-size: 1.3rem;
		font-weight: 700;
		font-variant-numeric: tabular-nums;
	}

	@media (min-width: 48rem) {
		section {
			grid-template-columns: minmax(15rem, 1fr) minmax(20rem, 1.3fr);
			align-items: center;
			padding: 1.25rem 1.5rem;
		}

		dl {
			padding-top: 0;
			border-top: 0;
		}
	}
</style>
