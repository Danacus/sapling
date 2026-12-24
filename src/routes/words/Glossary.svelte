<script lang="ts">
	import Icon from '$lib/ui/Icon.svelte';
</script>

<details class="card ll-rise" style="animation-delay: 180ms">
	<summary>
		<Icon name="question" />
		<h2>How to read this page</h2>
		<span class="caret"><Icon name="chevron" size="0.85rem" /></span>
	</summary>
	<hr class="stitch" />
	<dl>
		<div>
			<dt>The garden</dt>
			<dd>
				Every word is a plant. It moves from <strong>Sprouting</strong> to
				<strong>Growing</strong> to <strong>Rooted</strong> with the strength of its Read card, and back
				if you leave it too long. A rooted word flowers, and becomes a tree once its stability reaches
				60 days. A drooping plant with a drop is due for review, a snail marks a leech, and a faded one
				is suspended.
			</dd>
		</div>
		<div>
			<dt>Stability</dt>
			<dd>
				How long the word holds: the days it takes your chance of recalling it to drift down to
				about 90%. Every review you get right after a real gap stretches it.
			</dd>
		</div>
		<div>
			<dt>Read · Characters · Recall · Listen</dt>
			<dd>
				A word's cards, each with its own memory: understanding it with its reading shown, reading
				it without, producing it from its meaning, and hearing it. Read comes in when the word is
				added; the others once read has held for a while. Only a word with a reading has a
				Characters card. Add a card now, or suspend one you never want to see.
			</dd>
		</div>
		<div>
			<dt>Recall chance</dt>
			<dd>
				The estimated probability you would get the word right if it were asked this second. Reviews
				are scheduled to land while it is still around 90%, so words you are on top of sit high.
			</dd>
		</div>
		<div>
			<dt>Strength</dt>
			<dd>
				How mature the word is — stability on a log scale where 30 days counts as fully grown —
				times its recall chance right now. Multiplying is what makes a mature word left untouched
				for a month visibly sag.
			</dd>
		</div>
		<div>
			<dt>New · Learning · Review · Relearning</dt>
			<dd>
				The word's place in the schedule. <strong>New</strong> is waiting for its first outing;
				<strong>Learning</strong> is finding its feet over minutes and days;
				<strong>Review</strong> is on a long interval; <strong>Relearning</strong> is a word that had
				settled, came back wrong, and is being rebuilt.
			</dd>
		</div>
		<div>
			<dt>Lapses</dt>
			<dd>
				How many times a card you had already learned came back wrong. Each one shortens the next
				interval. A card with eight or more is a <strong>leech</strong>: flagged here so you can
				rework or suspend it; nothing suspends it for you.
			</dd>
		</div>
	</dl>
</details>

<style>
	details {
		max-width: none;
	}

	summary {
		display: flex;
		align-items: center;
		gap: 0.6rem;
		color: var(--text-muted);
		list-style: none;
		cursor: pointer;
	}

	summary::-webkit-details-marker {
		display: none;
	}

	summary:hover {
		color: var(--text);
	}

	h2 {
		margin: 0;
		font-size: 0.95rem;
	}

	.caret {
		display: flex;
		margin-left: auto;
	}

	[open] .caret {
		transform: rotate(90deg);
	}

	dl {
		margin: 0;
	}

	/* A bottom margin: a top one would drop the second column's first entry. */
	div {
		break-inside: avoid;
		max-width: var(--measure);
		margin-bottom: 0.9rem;
	}

	dt {
		font-family: var(--font-display);
		font-size: 0.98rem;
		font-weight: 700;
	}

	dd {
		margin: 0.15rem 0 0;
		font-size: 0.9rem;
		color: var(--text-muted);
	}

	@media (min-width: 48rem) {
		dl {
			columns: 2;
			column-gap: var(--gap);
		}
	}
</style>
