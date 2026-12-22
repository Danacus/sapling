<!-- The stored reading under a line, for languages with no local romanizer. -->
<script lang="ts">
	let {
		reading,
		variant = 'loose'
	}: {
		reading: string;
		variant?: 'loose' | 'tight';
	} = $props();
</script>

<p class="rom {variant}-rom">{reading}</p>

<style>
	.loose-rom {
		margin: 0 0 1.3rem;
		font-size: 1rem;
	}

	.tight-rom {
		margin: 0 0 0.6rem;
		font-size: 1rem;
	}
</style>
