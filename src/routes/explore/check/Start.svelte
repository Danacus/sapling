<script lang="ts">
	import Chips from '$lib/ui/Chips.svelte';
	import MockNote from '$lib/ui/MockNote.svelte';

	let {
		starter,
		busy,
		error,
		topic = $bindable(),
		onstart,
		onswitch
	}: {
		starter: boolean;
		busy: boolean;
		error: string;
		topic: string;
		onstart: () => void;
		onswitch: () => void;
	} = $props();

	const TOPICS = ['Greetings', 'Food', 'Travel', 'Family', 'Work'].map((topic) => ({
		value: topic,
		label: topic
	}));
</script>

<MockNote>
	Offline demo: the words come from a fixed list. Add an API key in
	<a href="/settings">Settings</a> for real ones.
</MockNote>

<section class="card ll-rise" style="animation-delay: 80ms">
	<form
		onsubmit={(event) => {
			event.preventDefault();
			onstart();
		}}
	>
		{#if starter}
			<label class="field">
				<span class="label">Which topic?</span>
				<input
					class="input"
					type="text"
					placeholder="Anything: the kitchen, football, the doctor"
					disabled={busy}
					bind:value={topic}
				/>
			</label>
			<Chips
				label="Suggested topics"
				options={TOPICS}
				value={topic}
				disabled={busy}
				onchange={(preset) => (topic = preset)}
			/>
		{:else}
			<p>
				Tap every word you recognise. Each tap shows its meaning, so you can untap one you got
				wrong. The words you keep join your garden, and the next set gets harder or easier with how
				many you knew.
			</p>
		{/if}
		<button
			type="submit"
			class="btn btn-primary btn-block"
			disabled={busy || (starter && !topic.trim())}
		>
			{busy ? 'Fetching words…' : error ? 'Try again' : starter ? 'Show words' : 'Start'}
		</button>
	</form>
	<p class="hint">
		{#if starter}
			Know a few words already?
			<a href="/explore/check" onclick={onswitch}>Check what you know</a>.
		{:else}
			New to the language?
			<a href="/explore/check?mode=starter" onclick={onswitch}>Start with a topic instead</a>.
		{/if}
	</p>
	{#if error}<p class="error" role="alert">{error}</p>{/if}
</section>

<style>
	.btn-block {
		margin-top: 1.1rem;
	}

	form p {
		margin: 0;
	}

	.hint {
		margin-top: 0.9rem;
		text-align: center;
	}
</style>
