<script lang="ts">
	import Icon from '$lib/ui/Icon.svelte';
	import IconButton from '$lib/ui/IconButton.svelte';
	import {
		SORTS,
		TEMPLATE_LABELS,
		type SortKey,
		type WordQuery,
		type WordTemplate
	} from '$lib/words/view';

	let {
		query = $bindable(),
		template = $bindable(),
		templates,
		sorting
	}: {
		query: WordQuery;
		template: WordTemplate;
		/** The cards these words have. */
		templates: readonly WordTemplate[];
		/** Which card to read and in what order: only the list has either. */
		sorting: boolean;
	} = $props();

	const sortKeys = Object.keys(SORTS) as SortKey[];
	const descending = $derived(query.dir === 'desc');
</script>

<div class="controls">
	<div class="search">
		<span class="mark"><Icon name="search" /></span>
		<input
			class="input"
			type="search"
			autocomplete="off"
			bind:value={query.search}
			aria-label="Search your words"
			placeholder="Search term, meaning, reading…"
		/>
		{#if query.search !== ''}
			<span class="clear">
				<IconButton icon="close" label="Clear search" onclick={() => (query.search = '')} />
			</span>
		{/if}
	</div>

	{#if sorting}
		<label class="choice">
			<span class="caps">Card</span>
			<select class="input" bind:value={template}>
				{#each templates as option (option)}
					<option value={option}>{TEMPLATE_LABELS[option]}</option>
				{/each}
			</select>
		</label>

		<div class="choice">
			<label class="caps" for="word-sort">Sort</label>
			<select id="word-sort" class="input" bind:value={query.sort}>
				{#each sortKeys as key (key)}
					<option value={key}>{SORTS[key].label}</option>
				{/each}
			</select>
			<span class="dir" class:descending>
				<IconButton
					icon="up"
					framed
					label="Sort descending"
					aria-pressed={descending}
					title={descending ? 'Descending — largest first' : 'Ascending — smallest first'}
					onclick={() => (query.dir = descending ? 'asc' : 'desc')}
				/>
			</span>
		</div>
	{/if}
</div>

<style>
	.controls {
		display: flex;
		flex-direction: column;
		gap: 0.6rem;
		flex: 1 1 16rem;
	}

	.search {
		position: relative;
	}

	.search .input {
		padding-inline: 2.4rem;
	}

	/* Some engines draw a clear button of their own. */
	.search .input::-webkit-search-cancel-button {
		display: none;
	}

	.mark,
	.clear {
		position: absolute;
		top: 50%;
		display: flex;
		transform: translateY(-50%);
	}

	.mark {
		left: 0.75rem;
		color: var(--text-muted);
		pointer-events: none;
	}

	.clear {
		right: 0.3rem;
	}

	.choice {
		display: flex;
		align-items: center;
		gap: 0.5rem;
	}

	.choice .input {
		flex: 1 1 auto;
		min-width: 0;
		padding-block: 0.55rem;
		font-size: 0.92rem;
		font-weight: 600;
	}

	.dir {
		display: flex;
	}

	.dir :global(.ico) {
		transition: transform 0.18s ease;
	}

	.dir.descending :global(.ico) {
		transform: rotate(180deg);
	}

	@media (min-width: 48rem) {
		.controls {
			flex-direction: row;
			flex-wrap: wrap;
			gap: 0.6rem 1.25rem;
		}

		.search {
			flex: 1 1 16rem;
			max-width: 24rem;
		}
	}
</style>
