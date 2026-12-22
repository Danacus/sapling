<!--
  Joining an existing library, which must not write a profile: a fresh one would
  win last-writer-wins over the real one on every device.
-->
<script lang="ts">
	import { goto } from '$app/navigation';
	import { isValidPhrase, normalizePhrase, pairDevice } from '$lib/sync';
	import { Action } from '$lib/ui/action.svelte';
	import InlineStatus from '$lib/ui/InlineStatus.svelte';

	let phrase = $state('');
	const valid = $derived(isValidPhrase(normalizePhrase(phrase)));
	const pairing = new Action('Could not pair this device.');

	const pair = () =>
		pairing.run(async () => {
			const outcome = await pairDevice(phrase);
			if (outcome.paired) return goto('/');
			throw new Error(
				outcome.ok
					? 'Nothing there yet — turn sync on for your other device, then try again.'
					: outcome.message
			);
		});
</script>

<section class="card ll-rise" style="animation-delay: 90ms">
	<h2>Already using Sapling on another device?</h2>
	<p class="hint">Find its pairing phrase there under Settings → Sync.</p>

	<label class="field">
		<span class="label">Pairing phrase</span>
		<input
			class="input"
			bind:value={phrase}
			placeholder="ABCDE-FGHJK-MNPQR-STVWX"
			autocomplete="off"
			spellcheck="false"
			disabled={pairing.busy}
		/>
	</label>

	<div class="actions-row">
		<button type="button" class="btn btn-primary" onclick={pair} disabled={!valid || pairing.busy}>
			{pairing.busy ? 'Pairing…' : 'Pair this device'}
		</button>
		<InlineStatus status={pairing.status} message={pairing.message} />
	</div>
</section>

<style>
	h2 {
		font-size: 1.1rem;
	}

	.hint {
		margin: 0 0 1rem;
	}
</style>
