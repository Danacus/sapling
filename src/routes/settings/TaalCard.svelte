<!-- Stores the connect code. Pushing has its own triggers in `$lib/remotes`. -->
<script lang="ts">
	import {
		BAD_CODE,
		clearTaalCode,
		getTaalCode,
		lastTaalOutcome,
		pushTaal,
		setTaalCode,
		type TaalRecord
	} from '$lib/taal';
	import { Action } from '$lib/ui/action.svelte';
	import InlineStatus from '$lib/ui/InlineStatus.svelte';
	import SectionCard from '$lib/ui/SectionCard.svelte';

	let connected = $state(getTaalCode() !== undefined);
	let last = $state.raw(lastTaalOutcome());
	let code = $state('');
	const sending = new Action();

	const connect = () =>
		sending.run(async () => {
			if (setTaalCode(code) === undefined) throw new Error(BAD_CODE);
			code = '';
			connected = true;
			await pushTaal();
			last = lastTaalOutcome();
		});

	function disconnect() {
		clearTaalCode();
		connected = false;
		last = undefined;
		sending.clear();
	}

	function statusLine(record: TaalRecord | undefined): string {
		if (!record) return 'Not sent yet.';
		if (record.status === 'refused') return record.message;
		const landed = record.okAt ? `Last sent ${new Date(record.okAt).toLocaleString()}.` : '';
		return record.status === 'ok'
			? `${landed} ${record.message}`.trim()
			: `${record.message} Will try again. ${landed}`.trim();
	}
</script>

<SectionCard title="Taal" icon="trophy" delay={200}>
	{#if connected}
		<div class="field">
			<span class="label">Study time</span>
			<p class="hint">
				Your reading, conversations, practice and reviews count in your Taal challenge.
			</p>
			<p class="state" class:bad={last?.status === 'refused' || last?.status === 'invalid'}>
				{sending.busy ? 'Sending to Taal…' : statusLine(last)}
			</p>
			<div class="actions-row">
				<button type="button" class="btn btn-ghost" onclick={disconnect}>Disconnect</button>
			</div>
		</div>
	{/if}

	<div class="field">
		<label class="label" for="settings-taal-code">
			{connected ? 'Replace the Taal code' : 'Taal code'}
		</label>
		<p class="hint">In Taal: Settings → Connected apps → Connect. Paste the code here.</p>
		<input
			id="settings-taal-code"
			class="input"
			bind:value={code}
			oninput={() => sending.clear()}
			autocomplete="off"
			spellcheck="false"
		/>
		<div class="actions-row">
			<button
				type="button"
				class="btn btn-primary"
				onclick={connect}
				disabled={sending.busy || code.trim() === ''}
			>
				Connect
			</button>
			<InlineStatus status={sending.status} message={sending.message} />
		</div>
	</div>
</SectionCard>

<style>
	.state {
		margin: 0.4rem 0 0;
		font-size: 0.9rem;
	}

	.bad {
		color: var(--danger);
	}
</style>
