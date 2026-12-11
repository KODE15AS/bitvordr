<script lang="ts">
  import { dato, mangler } from '../lib/navn'
  import type { Par } from '../lib/typer'

  type Props = { par: Par; vis: 'consumer' | 'service'; onroter: (p: Par) => void }
  let { par, vis, onroter }: Props = $props()

  const mangel = $derived(mangler(par))
  const reserver = $derived((par.hemmelig?.versjoner ?? 1) - 1)
</script>

<tr class:bv-ufullstendig={mangel}>
  <td><code>{par[vis]}</code></td>
  <td>
    <code>{par.lesbar_type}</code>
    {#if par.lesbar?.verdi}<span class="bv-lesbar">{par.lesbar.verdi}</span>{/if}
  </td>
  <td>
    {#if mangel}
      <span class="bv-merke bv-gul">Ufullstendig par: mangler {mangel}.</span>
    {:else if par.hemmelig}
      <span class="bv-merke bv-gronn">Lagret {dato(par.hemmelig.opprettet)}</span>
      {#if reserver > 0}<span class="bv-merke">{reserver} i reserve</span>{/if}
    {/if}
  </td>
  <td><span class="bv-merke">Ikke levert</span></td>
  <td><span class="bv-merke">Ikke prøvd</span></td>
  <td class="bv-hoyre">
    <button type="button" class="k15-btn k15-btn-secondary" onclick={() => onroter(par)}>Roter</button>
  </td>
</tr>
