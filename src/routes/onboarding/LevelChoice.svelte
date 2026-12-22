<script lang="ts">
	import Icon from '$lib/ui/Icon.svelte';
	import type { IconName } from '$lib/ui/icons';

	import type { StartingPoint } from './steps';

	let { disabled, onchoose }: { disabled: boolean; onchoose: (start: StartingPoint) => void } =
		$props();

	const CHOICES: { start: StartingPoint; icon: IconName; title: string; copy: string }[] = [
		{
			start: 'scratch',
			icon: 'leaf',
			title: 'Starting from scratch',
			copy: "We'll start you with a few words on a topic you pick."
		},
		{
			start: 'some',
			icon: 'tiles',
			title: 'I know some already',
			copy: 'Tap the words you recognise to fill your garden.'
		}
	];
</script>

<div class="choices">
	{#each CHOICES as { start, icon, title, copy } (start)}
		<button type="button" {disabled} onclick={() => onchoose(start)}>
			<span class="mark"><Icon name={icon} size="1.35rem" /></span>
			<span class="copy">
				<strong>{title}</strong>
				<span>{copy}</span>
			</span>
		</button>
	{/each}
</div>

<style>
	.choices {
		display: grid;
		gap: 0.75rem;
	}

	button {
		display: grid;
		grid-template-columns: auto minmax(0, 1fr);
		align-items: center;
		gap: 1rem;
		padding: 1.1rem;
		border: 1px solid var(--border);
		border-radius: var(--radius);
		background: var(--surface);
		color: var(--text);
		font: inherit;
		text-align: left;
		cursor: pointer;
	}

	button:hover:not(:disabled) {
		border-color: var(--border-strong);
		box-shadow: 0 14px 34px rgb(60 50 20 / 14%);
	}

	button:disabled {
		opacity: 0.6;
		cursor: default;
	}

	.mark {
		display: grid;
		place-items: center;
		width: 2.75rem;
		height: 2.75rem;
		border-radius: var(--radius);
		background: var(--primary-soft);
		color: var(--primary-strong);
	}

	.copy {
		display: flex;
		flex-direction: column;
		gap: 0.2rem;
	}

	strong {
		font-family: var(--font-display);
		font-size: 1.15rem;
	}

	.copy span {
		color: var(--text-muted);
	}
</style>
