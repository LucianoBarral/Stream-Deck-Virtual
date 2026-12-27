<script>
  import AppPicker from './AppPicker.svelte';
  import { api } from './lib/api.js';
  import { levelName, levelTarget, levelValue } from './lib/levels.js';

  /** Escolhe o que um knob, slider ou ação controla: som, brilho, um programa ou uma fonte do OBS. */
  let { target, onpick } = $props();
  let inputs = $state.raw([]);
  api.obs().then((o) => (inputs = o.inputs), console.error);

  let levels = $derived.by(() => {
    const list = ['masterVolume', 'mic', 'brightness', ...inputs.map((obs) => ({ obs }))].map((t) => [levelValue(t), levelName(t)]);
    const now = levelValue(target);
    // Uma fonte do OBS fechado continua na lista enquanto estiver escolhida.
    return target.obs !== undefined && !list.some(([v]) => v === now) ? [...list, [now, levelName(target)]] : list;
  });
</script>

<AppPicker label="O que controlar" sounds {levels} value={levelValue(target)} onpick={(v) => onpick(levelTarget(v))} />
