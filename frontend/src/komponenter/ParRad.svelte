<script lang="ts">
  import { api, ApiFeil } from '../lib/api'
  import { dato, leveringsmerke, mangler } from '../lib/navn'
  import type { Par } from '../lib/typer'
  import Laast from './Laast.svelte'

  type Props = { par: Par; vis: 'consumer' | 'service'; laast: boolean; onny: (p: Par) => void; onendret: () => void }
  let { par, vis, laast, onny, onendret }: Props = $props()

  const mangel = $derived(mangler(par))
  const reserver = $derived((par.hemmelig?.versjoner ?? 1) - 1)
  const delt = $derived(par.consumer === 'shared')

  let til = $state('')
  let velgTil = $state(false)
  let sender = $state(false)
  let feil = $state<string | null>(null)
  let installertTil = $state<string | null>(null)

  const ferdig = $derived(
    installertTil !== null && par.leveringer.some((l) => l.til === installertTil && l.tilstand === 'levert' && l.gjeldende),
  )

  async function lever() {
    if (delt && !velgTil) {
      velgTil = true
      return
    }
    sender = true
    feil = null
    try {
      await api.post('api/lever', { consumer: par.consumer, service: par.service, par: par.lesbar_type, til: delt ? til : null })
      installertTil = delt ? til.trim() : par.consumer
      velgTil = false
      onendret()
      setTimeout(onendret, 3000)
    } catch (e) {
      feil = e instanceof ApiFeil ? e.message : 'Noe gikk galt.'
    } finally {
      sender = false
    }
  }
</script>

<tr class:bv-ufullstendig={mangel}>
  <td><code>{par[vis]}</code></td>
  <td>
    <code>{par.consumer}/{par.service}/{par.lesbar_type}</code>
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
  <td>
    <div class="bv-leveringer">
    {#each par.leveringer as l (l.til)}
      {@const m = leveringsmerke(l)}
      <span class="bv-merke {m.klasse}" title={delt ? `Til ${l.til}` : undefined}>{delt ? `${l.til}: ` : ''}{m.tekst}</span>
    {:else}
      <span class="bv-merke">Ikke levert</span>
    {/each}
    {#if ferdig}<span class="bv-etter" role="status">Levert. Start {installertTil} på nytt for å ta den i bruk.</span>{/if}
    {#if feil}<span class="bv-merke bv-gul" role="alert">{feil}</span>{/if}
    </div>
  </td>
  <td class="bv-hoyre bv-knapper">
    {#if velgTil}
      <input class="bv-til" bind:value={til} placeholder="drengr" aria-label="Installer hos drengr" spellcheck="false" autocapitalize="off" />
    {/if}
    <Laast {laast} side="foran">
      <button
        type="button"
        class="k15-btn k15-btn-secondary"
        disabled={laast || !!mangel || sender || (velgTil && !til)}
        onclick={lever}>Installer på Raven</button
      >
      <button type="button" class="k15-btn k15-btn-secondary" disabled={laast} onclick={() => onny(par)}>+ Ny</button>
    </Laast>
  </td>
</tr>
