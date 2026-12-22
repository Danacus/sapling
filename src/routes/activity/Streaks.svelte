<script lang="ts">
	import type { Activity } from '$lib/types';
	import Icon from '$lib/ui/Icon.svelte';

	let { screen }: { screen: Activity } = $props();
</script>

<section>
	<div class="lead">
		<span class="mark leaf"><Icon name="leaf" size="2.15rem" /></span>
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
		border-radius: var(--radius-lg);
		background: var(--warn-soft);
	}

	.lead {
		display: flex;
		align-items: center;
		gap: 0.7rem;
	}

	.mark {
		width: 3.75rem;
		height: 3.75rem;
		background: var(--warn);
		color: #14302a;
	}

	.now {
		font-family: var(--font-display);
		font-size: 3.4rem;
		font-weight: 800;
		line-height: 1;
	}

	.lead p {
		margin: 0;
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
		border-top: 1px solid color-mix(in srgb, var(--warn) 60%, transparent);
	}

	dl div {
		display: flex;
		flex-direction: column-reverse;
		justify-content: flex-end;
		padding-inline: 0.6rem;
		border-left: 1px solid color-mix(in srgb, var(--warn) 60%, transparent);
	}

	dl div:first-child {
		padding-left: 0;
		border: 0;
	}

	dt {
		color: var(--text);
	}

	dd {
		margin: 0;
		font-family: var(--font-display);
		font-size: 1.5rem;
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
