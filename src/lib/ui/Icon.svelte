<script lang="ts">
	import { ICONS, type IconName } from './icons';

	let { name, size }: { name: IconName; /** Any CSS length; 1.2rem by default. */ size?: string } =
		$props();
</script>

<svg class="ico" viewBox="0 0 24 24" aria-hidden="true" style:width={size} style:height={size}
	>{@html ICONS[name]}</svg
>
