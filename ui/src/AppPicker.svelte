<script>
  import { onMount } from 'svelte';
  import { api } from './lib/api.js';

  /**
   * Escolhe um programa aberto agora. `empty` é a opção sem programa.
   * `levels` são outras escolhas antes dos programas, como [valor, nome].
   */
  let { label, empty = null, value, hide = [], sounds = false, levels = [], onpick } = $props();
  let open = $state.raw({ windows: [], sounds: [] });

  const name = (exe) => exe.replace(/\.exe$/, '');
  let playing = $derived(sounds ? open.sounds.filter((a) => !hide.includes(a)) : []);
  let others = $derived(open.windows.filter((a) => !hide.includes(a) && !playing.includes(a)));
  let known = $derived(!value || levels.some(([v]) => v === value) || playing.includes(value) || others.includes(value));

  const refresh = async () => (open = await api.programs());
  onMount(refresh);
</script>

<select aria-label={label} {value} onfocus={refresh} onchange={(e) => { const app = e.target.value; e.target.value = value; onpick(app); }}>
  {#if empty}<option value="">{empty}</option>{/if}
  {#each levels as [v, text]}<option value={v}>{text}</option>{/each}
  {#if !known}<option {value}>{name(value)}</option>{/if}
  {#if playing.length}<optgroup label="Com som agora">{#each playing as a}<option value={a}>{name(a)}</option>{/each}</optgroup>{/if}
  {#if others.length}<optgroup label="Abertos agora">{#each others as a}<option value={a}>{name(a)}</option>{/each}</optgroup>{/if}
</select>
