<!--
  Review options (`docs/cards.md`): the whole `ReviewSettings` on one page.
  The Words deck's daily limits and review order, then each word template's
  retention and entry threshold, and for a Chinese target the Writing deck's
  new characters. The core answers every template and deck filled in and
  stores the object whole, last writer wins, so Save writes everything and
  what the page does not show goes back as it came (`options.ts`).

  A review cap holds the deck to that many review-state cards a day — learning
  steps are never held — and while it holds any back no new card is offered,
  so a backlog shrinks rather than grows.
-->
<script lang="ts">
	import { browser } from '$app/environment';

	import { getProfile, getReviewSettings, setReviewSettings } from '$lib/db';
	import { primarySubtag, targetTagOf } from '$lib/text';
	import type { ReviewSettings } from '$lib/types';
	import BackLink from '$lib/ui/BackLink.svelte';
	import Spinner from '$lib/ui/Spinner.svelte';

	import {
		formOf,
		RETENTION_MAX,
		RETENTION_MIN,
		REVIEW_ORDERS,
		settingsOf,
		TEMPLATE_LABELS,
		WORD_TEMPLATES,
		type ReviewForm
	} from './options';

	let loading = $state(true);
	let loadError = $state('');
	let chinese = $state(false);
	let base = $state.raw<ReviewSettings | null>(null);
	let form = $state<ReviewForm | null>(null);
	let saving = $state(false);
	let saveError = $state('');
	let saved = $state(false);
	let savedTimer: ReturnType<typeof setTimeout> | undefined;

	$effect(() => {
		if (!browser) return;
		let cancelled = false;
		Promise.all([getProfile(), getReviewSettings()])
			.then(([profile, settings]) => {
				if (cancelled) return;
				chinese = primarySubtag(targetTagOf(profile)) === 'zh';
				base = settings;
				form = formOf(settings);
				loading = false;
			})
			.catch((cause) => {
				if (cancelled) return;
				loadError = cause instanceof Error ? cause.message : 'Could not read the review options.';
				loading = false;
			});
		return () => {
			cancelled = true;
			clearTimeout(savedTimer);
		};
	});

	const orderHint = $derived(REVIEW_ORDERS.find((o) => o.value === form?.reviewOrder)?.hint ?? '');

	async function save(event: SubmitEvent) {
		event.preventDefault();
		if (!form || !base || saving) return;
		saveError = '';
		saved = false;
		const parsed = settingsOf(form, base, chinese);
		if (!parsed.ok) {
			saveError = parsed.error;
			return;
		}
		saving = true;
		try {
			await setReviewSettings(parsed.settings);
			base = await getReviewSettings();
			form = formOf(base);
			saved = true;
			clearTimeout(savedTimer);
			savedTimer = setTimeout(() => (saved = false), 1800);
		} catch (cause) {
			saveError = cause instanceof Error ? cause.message : 'Could not save the review options.';
		} finally {
			saving = false;
		}
	}
</script>

<svelte:head>
	<title>Sapling · Review options</title>
</svelte:head>

<main class="shell shell-broad">
	<header class="topbar ll-rise">
		<BackLink href="/review" label="Back to Review" />
		<div class="identity">
			<p class="eyebrow">Review</p>
			<h1>Options</h1>
		</div>
	</header>

	{#if loading}
		<div class="loading"><Spinner /></div>
	{:else if loadError || !form}
		<section class="card"><p class="error" role="alert">{loadError}</p></section>
	{:else}
		<form class="options" onsubmit={save} novalidate>
			<div class="spread">
				<section class="card ll-rise">
					<h2>Words deck</h2>
					<div class="field">
						<label class="label" for="opt-new">New cards per day</label>
						<input
							id="opt-new"
							class="input number"
							type="text"
							inputmode="numeric"
							bind:value={form.newPerDay}
						/>
					</div>
					<div class="field">
						<label class="label" for="opt-reviews">Reviews per day</label>
						<input
							id="opt-reviews"
							class="input number"
							type="text"
							inputmode="numeric"
							placeholder="No limit"
							bind:value={form.reviewsPerDay}
						/>
						<p class="hint">
							Blank for no limit. While the limit holds reviews back, no new cards are added.
						</p>
					</div>
					<fieldset class="field">
						<legend class="label">Review order</legend>
						<div class="choices">
							{#each REVIEW_ORDERS as order (order.value)}
								<label class="choice" class:selected={form.reviewOrder === order.value}>
									<input type="radio" value={order.value} bind:group={form.reviewOrder} />
									{order.label}
								</label>
							{/each}
						</div>
						<p class="hint">{orderHint}</p>
					</fieldset>
					{#if chinese}
						<div class="field writing">
							<label class="label" for="opt-writing-new">Writing: new characters per day</label>
							<input
								id="opt-writing-new"
								class="input number"
								type="text"
								inputmode="numeric"
								bind:value={form.writingNewPerDay}
							/>
						</div>
					{/if}
				</section>

				<section class="card ll-rise" style="animation-delay: 60ms">
					<h2>Cards</h2>
					<p class="hint intro">
						Retention is how sure you want to be of remembering a card when it comes back, from
						{RETENTION_MIN}% to {RETENTION_MAX}%: higher means more reviews.
					</p>
					{#each WORD_TEMPLATES as template (template)}
						{@const fields = form.templates[template]}
						{@const label = TEMPLATE_LABELS[template]}
						<fieldset class="template">
							<legend>{label.name}</legend>
							<p class="hint what">{label.what}</p>
							<div class="row">
								<div class="field">
									<label class="label" for="opt-{template}-retention">Retention %</label>
									<input
										id="opt-{template}-retention"
										class="input number"
										type="text"
										inputmode="numeric"
										bind:value={form.templates[template].retention}
									/>
								</div>
								{#if template !== 'read'}
									<div class="field">
										<label class="label" for="opt-{template}-days">Starts after</label>
										<div class="days">
											<input
												id="opt-{template}-days"
												class="input number"
												type="text"
												inputmode="decimal"
												disabled={!fields.on}
												bind:value={form.templates[template].days}
											/>
											<span class="unit">days</span>
										</div>
									</div>
								{/if}
							</div>
							<label class="toggle">
								<input type="checkbox" bind:checked={form.templates[template].on} />
								{template === 'read'
									? 'New words get this card'
									: 'Add once the word is this many days stable on Read'}
							</label>
						</fieldset>
					{/each}
				</section>
			</div>

			<div class="save">
				{#if saveError}
					<p class="error" role="alert">{saveError}</p>
				{:else if saved}
					<p class="saved" role="status">Saved.</p>
				{/if}
				<button type="submit" class="btn btn-primary" disabled={saving}>Save</button>
			</div>
		</form>
	{/if}
</main>

<style>
	/* Width and the side gutter are the global `.shell`'s; only the vertical
	   rhythm is this route's. */
	.shell {
		display: flex;
		flex-direction: column;
		gap: var(--gap);
		padding-block: 1.5rem 4rem;
	}

	.loading {
		display: grid;
		place-items: center;
		min-height: 50dvh;
	}

	.topbar {
		display: flex;
		align-items: center;
		gap: 0.75rem;
	}

	.identity {
		min-width: 0;
		flex: 1;
	}

	.eyebrow {
		margin: 0;
		color: color-mix(in srgb, var(--accent) 65%, var(--text-muted));
		font-size: 0.72rem;
		font-weight: 700;
		letter-spacing: 0.14em;
		text-transform: uppercase;
	}

	.topbar h1 {
		margin: 0;
		font-size: 1.55rem;
		line-height: 1.1;
	}

	.options {
		display: flex;
		flex-direction: column;
		gap: var(--gap);
	}

	h2 {
		margin: 0 0 1rem;
		font-size: 1.08rem;
	}

	fieldset {
		margin: 0;
		padding: 0;
		border: 0;
		min-width: 0;
	}

	fieldset.field > legend.label {
		padding: 0;
		margin-bottom: 0.4rem;
		font-weight: 700;
		font-size: 0.74rem;
		letter-spacing: 0.09em;
		text-transform: uppercase;
		color: var(--text-muted);
	}

	/* Counts are a few digits: the input is bounded, never the column's width. */
	.number {
		max-width: 8rem;
	}

	.choices {
		display: flex;
		flex-wrap: wrap;
		gap: 0.5rem;
	}

	/* The Settings page's chips, as radios so the keyboard moves between them. */
	.choice {
		display: inline-flex;
		align-items: center;
		padding: 0.35rem 0.8rem;
		border: 1px solid var(--border-strong);
		border-radius: 999px;
		background: var(--surface);
		color: var(--text-muted);
		font-size: 0.83rem;
		font-weight: 500;
		cursor: pointer;
	}

	.choice input {
		position: absolute;
		opacity: 0;
		pointer-events: none;
	}

	.choice:hover {
		border-color: var(--text-muted);
		color: var(--text);
	}

	.choice.selected {
		border-color: var(--primary);
		background: var(--primary-soft);
		color: var(--text);
		font-weight: 700;
	}

	.choice:has(input:focus-visible) {
		box-shadow: var(--ring);
	}

	.hint {
		max-width: var(--measure);
	}

	.intro {
		margin: -0.5rem 0 1rem;
	}

	.writing {
		padding-top: 1rem;
		border-top: 1px solid var(--border);
	}

	.template {
		padding-block: 1rem;
		border-top: 1px solid var(--border);
	}

	.template legend {
		float: left;
		width: 100%;
		padding: 0;
		font-weight: 700;
	}

	.what {
		clear: both;
		margin: 0.1rem 0 0.75rem;
	}

	.row {
		display: flex;
		flex-wrap: wrap;
		gap: 0 1.25rem;
	}

	.row .field {
		margin-bottom: 0.6rem;
	}

	.days {
		display: flex;
		align-items: center;
		gap: 0.5rem;
	}

	.unit {
		color: var(--text-muted);
		font-size: 0.9rem;
	}

	.toggle {
		display: flex;
		align-items: center;
		gap: 0.5rem;
		font-size: 0.9rem;
	}

	.save {
		display: flex;
		align-items: center;
		justify-content: flex-end;
		gap: 1rem;
	}

	.save p {
		margin: 0;
	}

	.saved {
		color: var(--text-muted);
	}

	.error {
		color: var(--danger);
	}
</style>
