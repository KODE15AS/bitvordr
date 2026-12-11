<script lang="ts">
  import { api, ApiFeil } from '../lib/api'
  import { dato, leveringsmerke, mangler } from '../lib/navn'
  import type { Par } from '../lib/typer'

  type Props = { par: Par; vis: 'consumer' | 'service'; onroter: (p: Par) => void; onendret: () => void }
  let { par, vis, onroter, onendret }: Props = $props()

  const mangel = $derived(mangler(par))
  const reserver = $derived((par.hemmelig?.versjoner ?? 1) - 1)
  const delt = $derived(par.consumer === 'shared')

  let til = $state('')
  let velgTil = $state(false)
  let sender = $state(false)
  let feil = $state<string | null>(null)

  async function lever() {
    if (delt && !velgTil) {
      velgTil = true
      return
    }
    sender = true
    feil = null
    try {
      await api.post('api/lever', { consumer: par.consumer, service: par.service, par: par.lesbar_type, til: delt ? til : null })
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
  <td>
    <div class="bv-leveringer">
    {#each par.leveringer as l (l.til)}
      {@const m = leveringsmerke(l)}
      <span class="bv-merke {m.klasse}" title={delt ? `Til ${l.til}` : undefined}>{delt ? `${l.til}: ` : ''}{m.tekst}</span>
    {:else}
      <span class="bv-merke">Ikke levert</span>
    {/each}
    {#if feil}<span class="bv-merke bv-gul" role="alert">{feil}</span>{/if}
    </div>
  </td>
  <td><span class="bv-merke">Ikke prøvd</span></td>
  <td class="bv-hoyre bv-knapper">
    {#if velgTil}
      <input class="bv-til" bind:value={til} placeholder="drengr" aria-label="Lever til drengr" spellcheck="false" autocapitalize="off" />
    {/if}
    <button type="button" class="k15-btn k15-btn-secondary" disabled={!!mangel || sender || (velgTil && !til)} onclick={lever}
      >Lever</button
    >
    <button type="button" class="k15-btn k15-btn-secondary" onclick={() => onroter(par)}>Roter</button>
  </td>
</tr>
