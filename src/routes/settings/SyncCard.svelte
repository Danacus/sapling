<!--
  The store picks up a changed phrase or switch when it opens, so both take
  effect on the next boot and the card offers a reload.
-->
<script lang="ts">
	import {
		BAD_PHRASE,
		clearSyncPhrase,
		formatPhrase,
		getSyncPhrase,
		isSyncAvailable,
		isSyncEnabled,
		pairDevice,
		setSyncEnabled
	} from '$lib/sync';
	import { Action } from '$lib/ui/action.svelte';
	import InlineStatus from '$lib/ui/InlineStatus.svelte';
	import SectionCard from '$lib/ui/SectionCard.svelte';
	import SwitchRow from '$lib/ui/SwitchRow.svelte';

	import SyncConnection from './SyncConnection.svelte';

	let enabled = $state(isSyncEnabled());
	let phrase = $state(getSyncPhrase());
	/** The phrase is a credential, so it is covered until asked for. */
	let revealed = $state(false);
	let other = $state('');
	/** Following a different library asks first. */
	let confirming = $state(false);
	let needsReload = $state(false);
	const change = new Action();

	function reread() {
		enabled = isSyncEnabled();
		phrase = getSyncPhrase();
	}

	function toggle(on: boolean) {
		return change.run(() => {
			// Turning off keeps the phrase, so turning on again rejoins the library.
			setSyncEnabled(on);
			reread();
			if (enabled !== on) {
				throw new Error('This browser will not let the app store the pairing phrase.');
			}
			needsReload = true;
			return on ? 'Sync on after reload.' : 'Sync off after reload.';
		});
	}

	async function copyPhrase(phrase: string) {
		try {
			await navigator.clipboard.writeText(formatPhrase(phrase));
			change.succeed('Phrase copied.');
		} catch {
			revealed = true;
			change.fail('Could not copy — the phrase is shown above.');
		}
	}

	function pair() {
		if (phrase !== undefined && !confirming) {
			confirming = true;
			return;
		}
		return change.run(async () => {
			const outcome = await pairDevice(other);
			if (outcome.message === BAD_PHRASE) throw new Error(BAD_PHRASE);
			reread();
			other = '';
			confirming = false;
			needsReload = true;
			// The phrase is stored either way; the next cycle retries a failed one.
			if (!outcome.ok) {
				throw new Error(`Paired, but the first sync failed: ${outcome.message ?? 'unknown error'}`);
			}
			return 'Paired and synced. Reload to see the library.';
		});
	}

	/** Only the pairing: the words on this device stay. */
	function unpair() {
		clearSyncPhrase();
		reread();
		revealed = false;
		confirming = false;
		needsReload = true;
		change.succeed('This device is no longer paired.');
	}
</script>

<SectionCard title="Sync" icon="sync" delay={200}>
	{#if !isSyncAvailable()}
		<p class="hint">This build has no sync server; everything stays on this device.</p>
	{:else}
		<SwitchRow
			label="Sync this device"
			hint="Your words and reviews reach every device you pair."
			checked={enabled}
			onchange={toggle}
		/>

		{#if enabled && phrase}
			{#key phrase}<SyncConnection {phrase} />{/key}
		{/if}

		{#if phrase}
			<div class="field">
				<span class="label">Pairing phrase</span>
				<p class="hint">Treat it like a password.</p>
				<p class="phrase" class:covered={!revealed}>
					{revealed ? formatPhrase(phrase) : '•••••-•••••-•••••-•••••'}
				</p>
				<div class="actions-row">
					<button type="button" class="btn btn-ghost" onclick={() => (revealed = !revealed)}>
						{revealed ? 'Hide' : 'Show'}
					</button>
					<button type="button" class="btn" onclick={() => phrase && copyPhrase(phrase)}>
						Copy
					</button>
					<button type="button" class="btn btn-ghost" onclick={unpair}>Unpair</button>
				</div>
			</div>
		{/if}

		<div class="field">
			<label class="label" for="settings-pairing-phrase">Pair with another device</label>
			<input
				id="settings-pairing-phrase"
				class="input"
				bind:value={other}
				oninput={() => (confirming = false)}
				placeholder="ABCDE-FGHJK-MNPQR-STVWX"
				autocomplete="off"
				spellcheck="false"
			/>
			{#if confirming}
				<p class="hint">
					This device will follow that library instead, and everything on it joins that library.
				</p>
			{/if}
			<div class="actions-row">
				<button
					type="button"
					class="btn btn-primary"
					onclick={pair}
					disabled={change.busy || other.trim() === ''}
				>
					{change.busy ? 'Pairing…' : confirming ? 'Yes, pair' : 'Pair this device'}
				</button>
			</div>
		</div>

		<div class="actions-row">
			{#if needsReload}
				<button type="button" class="btn btn-primary" onclick={() => location.reload()}>
					Reload now
				</button>
			{/if}
			<InlineStatus status={change.status} message={change.message} />
		</div>
	{/if}
</SectionCard>

<style>
	/* Read off one screen and typed into another, so the groups stay countable. */
	.phrase {
		margin: 0.4rem 0 0;
		font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
		font-size: 1.05rem;
		letter-spacing: 0.08em;
		word-break: break-all;
	}

	.phrase.covered {
		color: var(--text-muted);
	}
</style>
