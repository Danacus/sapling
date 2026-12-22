<!--
	The desktop shell has no back button, so every route but the root and onboarding needs one. A
	fixed parent, because a deep link has no history.
-->
<script lang="ts">
	import Icon from './Icon.svelte';

	let { href, label }: { href: string; label: string } = $props();
</script>

<a class="back" {href} aria-label={label}><Icon name="back" /></a>

<style>
	.back {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		flex: 0 0 auto;
		width: 2.25rem;
		height: 2.25rem;
		border: 1px solid var(--border);
		border-radius: var(--radius);
		background: var(--surface);
		color: var(--text-muted);
		text-decoration: none;
		transition:
			border-color 0.15s ease,
			background 0.15s ease,
			color 0.15s ease;
	}

	.back:hover {
		border-color: var(--border-strong);
		background: var(--surface-alt);
		color: var(--text);
	}
</style>
