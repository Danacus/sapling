<script lang="ts">
	import { onMount } from 'svelte';

	import { listProfiles, setActiveProfile, type LanguageProfile } from '$lib/db';

	import Icon from './Icon.svelte';
	import IconButton from './IconButton.svelte';

	let profiles = $state<LanguageProfile[]>([]);
	let choosing = $state(false);
	let switching = $state(false);
	const active = $derived(profiles.find((entry) => entry.active));

	onMount(async () => {
		profiles = await listProfiles();
	});

	async function switchTo(id: string) {
		switching = true;
		try {
			await setActiveProfile(id);
			location.assign('/');
		} catch {
			switching = false;
		}
	}

	const initial = (language = '') => language.trim().charAt(0).toLocaleUpperCase() || '·';
</script>

<details
	ontoggle={(event) => {
		if (!event.currentTarget.open) choosing = false;
	}}
>
	<summary aria-label="Profile and settings">
		<Icon name="dots" size="var(--nav-icon)" />
		<span>More</span>
	</summary>
	<div class="panel">
		{#if !choosing}
			<div class="view">
				<div class="heading">
					<div>
						<p class="caps">Your Sapling</p>
						<strong>More</strong>
					</div>
				</div>
				<button type="button" class="row current" onclick={() => (choosing = true)}>
					<span class="initial" aria-hidden="true">{initial(active?.targetLanguage)}</span>
					<span class="copy">
						<small>Language garden</small>
						<strong>{active?.targetLanguage || 'Choose a language'}</strong>
					</span>
					<Icon name="chevron" />
				</button>
				<hr />
				<a class="row" href="/profile"><Icon name="person" /> Profile</a>
				<a class="row" href="/settings"><Icon name="sliders" /> Settings</a>
			</div>
		{:else}
			<div class="view forward">
				<div class="heading">
					<IconButton icon="back" framed label="Back to More" onclick={() => (choosing = false)} />
					<div>
						<p class="caps">Your gardens</p>
						<strong>Choose a language</strong>
					</div>
				</div>
				{#each profiles as entry (entry.id)}
					<button
						type="button"
						class="row"
						class:current={entry.active}
						disabled={entry.active || switching}
						onclick={() => void switchTo(entry.id)}
					>
						<span class="initial" aria-hidden="true">{initial(entry.targetLanguage)}</span>
						<span class="copy">
							<strong>{entry.targetLanguage}</strong>
							<small>from {entry.nativeLanguage}</small>
						</span>
						{#if entry.active}<Icon name="check" />{/if}
					</button>
				{/each}
				<a class="row add" href="/onboarding?add=1">
					<span class="initial" aria-hidden="true">+</span>
					Add another language
				</a>
			</div>
		{/if}
	</div>
</details>

<style>
	details {
		position: relative;
		min-width: 0;
	}

	summary {
		display: flex;
		height: 100%;
		min-height: 3.6rem;
		align-items: center;
		justify-content: center;
		flex-direction: column;
		gap: 0.15rem;
		border-radius: var(--radius);
		color: var(--text-muted);
		font-size: 0.69rem;
		font-weight: 700;
		cursor: pointer;
		list-style: none;
	}

	summary::-webkit-details-marker {
		display: none;
	}

	summary:hover,
	[open] summary {
		background: var(--surface-alt);
		color: var(--text);
	}

	.panel {
		position: fixed;
		z-index: 2;
		inset: auto 0.75rem calc(4.65rem + env(safe-area-inset-bottom));
		max-height: min(31rem, calc(100dvh - 6.5rem));
		overflow: hidden auto;
		padding: 0.7rem;
		border: 1px solid var(--border-strong);
		border-radius: var(--radius-lg);
		background: var(--surface);
		box-shadow: 0 18px 50px rgb(38 48 31 / 24%);
		transform-origin: bottom right;
		animation: open 180ms cubic-bezier(0.2, 0.8, 0.2, 1) backwards;
	}

	.view {
		--from: -0.8rem;
		animation: slide 170ms cubic-bezier(0.2, 0.8, 0.2, 1) backwards;
	}

	.forward {
		--from: 0.8rem;
	}

	@keyframes open {
		from {
			opacity: 0;
			transform: translateY(0.65rem) scale(0.97);
		}
	}

	@keyframes slide {
		from {
			opacity: 0;
			transform: translateX(var(--from));
		}
	}

	.heading {
		display: flex;
		align-items: center;
		gap: 0.65rem;
		padding: 0.25rem 0.4rem 0.7rem;
	}

	.heading p {
		margin: 0;
	}

	.heading strong {
		font-family: var(--font-display);
		font-size: 1.15rem;
	}

	.row {
		display: flex;
		align-items: center;
		width: 100%;
		gap: 0.65rem;
		padding: 0.65rem;
		border: 0;
		border-radius: var(--radius-sm);
		background: transparent;
		color: var(--text);
		font: inherit;
		font-size: 0.88rem;
		font-weight: 700;
		text-align: left;
		text-decoration: none;
		cursor: pointer;
	}

	.row:hover:not(:disabled) {
		background: var(--surface-alt);
	}

	.row:disabled {
		cursor: default;
	}

	.row.current {
		background: color-mix(in srgb, var(--primary-soft) 60%, transparent);
	}

	.row > :global(.ico) {
		color: var(--text-muted);
	}

	.initial {
		display: grid;
		place-items: center;
		width: 2.25rem;
		height: 2.25rem;
		flex: 0 0 auto;
		border: 1px solid var(--border);
		border-radius: 50%;
		background: var(--surface);
		color: var(--primary-strong);
		font-family: var(--font-display);
		font-size: 1rem;
	}

	.copy {
		display: flex;
		min-width: 0;
		flex: 1;
		flex-direction: column;
		line-height: 1.2;
	}

	.copy small {
		color: var(--text-muted);
		font-size: 0.72rem;
		font-weight: 600;
	}

	hr {
		height: 1px;
		margin: 0.45rem 0.35rem;
		border: 0;
		background: var(--border);
	}

	.add {
		color: var(--primary-strong);
	}

	@media (min-width: 48rem) {
		details {
			justify-self: end;
		}

		summary {
			min-height: 2.35rem;
			padding: 0.25rem 0.7rem;
			flex-direction: row;
			gap: 0.4rem;
			border-radius: var(--radius-sm);
			font-size: 0.78rem;
		}

		.panel {
			position: absolute;
			inset: calc(100% + 0.7rem) 0 auto auto;
			width: 19rem;
			max-height: min(31rem, calc(100dvh - 5.5rem));
			transform-origin: top right;
		}
	}

	@media (prefers-reduced-motion: reduce) {
		.panel,
		.view {
			animation: none;
		}
	}
</style>
