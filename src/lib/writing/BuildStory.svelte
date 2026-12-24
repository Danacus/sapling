<!-- Why a finished character is built as it is, and what else the learner knows with its parts. -->
<script lang="ts">
	import type { CharacterBuild } from '$lib/types';

	let {
		build,
		character,
		reading,
		tag
	}: {
		build: CharacterBuild;
		character: string;
		reading: string | null;
		tag: string | undefined;
	} = $props();

	const parts = $derived(
		build.parts.filter((part, i, all) => all.findIndex((p) => p.part === part.part) === i)
	);
</script>

<div class="story">
	<ul>
		{#each parts as { part, role, meaning, reading: sound } (part)}
			<li>
				<span class="glyph" lang={tag}>{part}</span>
				<span>
					{#if role === 'sound' && sound}
						<strong>{sound}</strong>, a hint at the sound{reading ? ` ${reading}` : ''}
					{:else if role === 'sound'}
						a hint at the sound
					{:else if role === 'meaning' && meaning}
						<strong>{meaning}</strong>, for the meaning
					{:else}
						{meaning ?? 'a part with no meaning of its own'}
					{/if}
				</span>
			</li>
		{/each}
	</ul>
	{#if build.hint}<p class="hint">To remember {character}: {build.hint}.</p>{/if}
	{#if build.kin.length > 0}
		<p class="caps">You also know</p>
		<ul>
			{#each build.kin as { word, meaning, character: other, part } (other)}
				<li>
					<span class="word" lang={tag}>
						{#each Array.from(word) as c, i (i)}<span class:shared={c === other}>{c}</span>{/each}
					</span>
					<span>{meaning} <span class="with">with <span lang={tag}>{part}</span></span></span>
				</li>
			{/each}
		</ul>
	{/if}
</div>

<style>
	.story {
		display: grid;
		gap: 0.7rem;
		width: min(100%, 26rem);
	}

	ul {
		display: grid;
		gap: 0.45rem;
		margin: 0;
		padding: 0;
		list-style: none;
	}

	li {
		display: flex;
		align-items: baseline;
		gap: 0.7rem;
	}

	p {
		margin: 0;
	}

	.glyph,
	.word {
		flex: 0 0 auto;
		font-size: 1.5rem;
		line-height: 1.2;
	}

	.shared {
		color: var(--primary-strong);
	}

	.with {
		color: var(--text-muted);
		white-space: nowrap;
	}
</style>
