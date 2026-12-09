<script>
  import { tr } from '../i18n.js';
  import Icon from './Icon.svelte';

  /** Choix parmi les labels que portent réellement les nœuds : on coche, on ne tape rien (pas de faute de frappe possible). */
  let { value = $bindable([]), options = [], label = '' } = $props();

  // Un label déjà retenu mais qu'aucun nœud ne porte reste visible et décochable.
  const all = $derived([...new Set([...options, ...value])].sort());

  function toggle(l) {
    value = value.includes(l) ? value.filter((x) => x !== l) : [...value, l];
  }
</script>

{#if all.length}
  <div class="picker" role="group" aria-label={label}>
    {#each all as l (l)}
      {@const on = value.includes(l)}
      <button type="button" class="opt" class:on aria-pressed={on} onclick={() => toggle(l)}>
        {#if on}<Icon name="check" size={12} stroke={2.5} />{/if}{l}
      </button>
    {/each}
  </div>
{:else}
  <p class="none">{tr("Aucun label sur les nœuds pour l'instant. Ajoutez-en depuis la page Nœuds (« Modifier les labels »).")}</p>
{/if}

<style>
  .picker { display: flex; flex-wrap: wrap; gap: 0.4rem; }
  .opt { appearance: none; display: inline-flex; align-items: center; gap: 0.3rem; height: 1.8rem; padding: 0 0.7rem; border: 1px solid var(--border-strong); border-radius: 999px; background: var(--surface); color: var(--text-2); font: inherit; font-size: 0.75rem; font-family: var(--mono); cursor: pointer; }
  .opt:hover { background: var(--surface-2); color: var(--text); }
  .opt.on { background: color-mix(in srgb, var(--ring) 14%, var(--surface)); border-color: var(--ring); color: var(--text); }
  .opt:focus-visible { outline: 2px solid var(--ring); outline-offset: 2px; }
  .none { margin: 0; color: var(--text-3); font-size: 0.8125rem; line-height: 1.45; }
</style>
