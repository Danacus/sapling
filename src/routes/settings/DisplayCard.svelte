<script lang="ts">
	import {
		applyTheme,
		getListeningMode,
		getOcrModelSize,
		getRomanizationMode,
		getThemeMode,
		setListeningMode,
		setOcrModelSize,
		setRomanizationMode,
		setThemeMode
	} from '$lib/prefs';
	import Chips from '$lib/ui/Chips.svelte';
	import SectionCard from '$lib/ui/SectionCard.svelte';
	import SwitchRow from '$lib/ui/SwitchRow.svelte';

	let theme = $state(getThemeMode());
	let romanization = $state(getRomanizationMode());
	let ocrSize = $state(getOcrModelSize());
	let listening = $state(getListeningMode());
</script>

<SectionCard title="Display" icon="eye" delay={110}>
	<div class="field">
		<span class="label">Appearance</span>
		<Chips
			label="Appearance"
			options={[
				{ value: 'system', label: 'System' },
				{ value: 'light', label: 'Light' },
				{ value: 'dark', label: 'Dark' }
			]}
			value={theme}
			onchange={(mode) => {
				theme = mode;
				setThemeMode(mode);
				applyTheme(mode);
			}}
		/>
		<p class="hint">System follows this device's appearance.</p>
	</div>

	<div class="field">
		<span class="label">Pronunciation (romanization)</span>
		<Chips
			label="Pronunciation (romanization)"
			options={[
				{ value: 'off', label: 'Off' },
				{ value: 'on', label: 'On' },
				{ value: 'adaptive', label: 'Adaptive' }
			]}
			value={romanization}
			onchange={(mode) => {
				romanization = mode;
				setRomanizationMode(mode);
			}}
		/>
		<p class="hint">Adaptive fades the reading as a word sticks.</p>
	</div>

	<div class="field">
		<span class="label">Reading printed pages</span>
		<Chips
			label="Reading printed pages"
			options={[
				{ value: 'mobile', label: 'Fast' },
				{ value: 'server', label: 'Accurate' }
			]}
			value={ocrSize}
			onchange={(size) => {
				ocrSize = size;
				setOcrModelSize(size);
			}}
		/>
		<p class="hint">
			How a scanned page is read on this device. Accurate misreads less, but downloads 170 MB once
			and takes several times longer a page.
		</p>
	</div>

	<SwitchRow
		label="Listening challenges"
		hint="Some prompts are spoken instead of shown."
		checked={listening}
		onchange={(on) => {
			listening = on;
			setListeningMode(on);
		}}
	/>
</SectionCard>
