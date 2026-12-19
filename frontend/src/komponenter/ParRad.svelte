<script lang="ts">
  import { api, ApiFeil } from '../lib/api'
  import { dato, erLedd, leveringsmerke, mangler, mottakere } from '../lib/navn'
  import type { Par } from '../lib/typer'
  import Laast from './Laast.svelte'

  type Props = { par: Par; kjente: string[]; laast: boolean; onny: (p: Par) => void; onendret: () => void }
  let { par, kjente, laast, onny, onendret }: Props = $props()

  const mangel = $derived(mangler(par))
  const reserver = $derived((par.hemmelig?.versjoner ?? 1) - 1)
  const delt = $derived(par.consumer === 'shared')

  // En delt hemmelighet: hvem den skal til, velges i en meny. Øverst står
  // de registeret sier skal ha den, nederst «Ny drengr» med et fritt felt.
  const NY = '+ny'
  const m = $derived(mottakere(par, kjente))
  let valg = $state('')
  let nyTil = $state('')
  let velgTil = $state(false)
  const til = $derived(valg === NY ? nyTil.trim() : valg)
  const til_ok = $derived(til !== '' && til !== 'shared' && erLedd(til))
  // Registeret nevner ikke denne drengen for denne hemmeligheten.
  const uventet = $derived(til_ok && !m.bestilt.includes(til) && !m.har.includes(til))
  let sender = $state(false)
  let feil = $state<string | null>(null)
  let installertTil = $state<string | null>(null)

  const ferdig = $derived(
    installertTil !== null && par.leveringer.some((l) => l.til === installertTil && l.tilstand === 'levert' && l.gjeldende),
  )

  async function lever() {
    if (delt && !velgTil) {
      valg = m.bestilt[0] ?? ''
      nyTil = ''
      velgTil = true
      return
    }
    sender = true
    feil = null
    try {
      await api.post('api/lever', { consumer: par.consumer, service: par.service, par: par.lesbar_type, til: delt ? til : null })
      installertTil = delt ? til : par.consumer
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
  <td class="bv-navnecelle"><code><span>{par.consumer}/</span><wbr /><span>{par.service}/</span><wbr /><span>{par.lesbar_type}</span></code>
    {#if par.lesbar?.verdi}<span class="bv-mobil-beskrivelse">{par.lesbar.verdi}</span>{/if}
  </td>
  <td>
    {#if par.lesbar?.verdi}{par.lesbar.verdi}{:else}<span class="bv-tom">Ingen lesbar verdi</span>{/if}
  </td>
  <td>
    <div class="bv-leveringer">
    {#if mangel}
      <span class="bv-merke bv-gul">Ufullstendig par: mangler {mangel}.</span>
    {:else if par.hemmelig}
      <span class="bv-merke bv-gronn">Lagret {dato(par.hemmelig.opprettet)}</span>
      {#if reserver > 0}<span class="bv-merke">{reserver} i reserve</span>{/if}
    {/if}
    {#each par.leveringer as l (l.til)}
      {@const m = leveringsmerke(l)}
      <span class="bv-merke {m.klasse}" title={delt ? `Til ${l.til}` : undefined}>{delt ? `${l.til}: ` : ''}{m.tekst}</span>
    {:else}
      {#if !delt || m.bestilt.length === 0}<span class="bv-merke">Ikke levert</span>{/if}
    {/each}
    {#if delt}
      {#each m.bestilt as t (t)}
        <span class="bv-merke bv-gul" title="Registeret sier at {t} skal ha denne">{t}: bestilt, ikke levert</span>
      {/each}
    {/if}
    {#if ferdig}<span class="bv-etter" role="status">Levert til {installertTil}. Start {installertTil} på nytt for å ta den i bruk.</span>{/if}
    {#if feil}<span class="bv-merke bv-gul" role="alert">{feil}</span>{/if}
    </div>
  </td>
  <td class="bv-hoyre bv-knapper">
    {#if velgTil}
      <div class="bv-velg">
        <label for="til-{par.service}-{par.lesbar_type}">Installer <code>{par.consumer}/{par.service}</code> hos</label>
        <select id="til-{par.service}-{par.lesbar_type}" class="bv-til" bind:value={valg}>
          <option value="" disabled>Velg drengr</option>
          {#if m.bestilt.length}
            <optgroup label="Bestilt, ikke levert">
              {#each m.bestilt as t (t)}<option value={t}>{t}</option>{/each}
            </optgroup>
          {/if}
          {#if m.har.length}
            <optgroup label="Har den fra før (lever på nytt)">
              {#each m.har as t (t)}<option value={t}>{t}</option>{/each}
            </optgroup>
          {/if}
          {#if m.andre.length}
            <optgroup label="Andre drengir">
              {#each m.andre as t (t)}<option value={t}>{t}</option>{/each}
            </optgroup>
          {/if}
          <option value={NY}>Ny drengr …</option>
        </select>
        {#if valg === NY}
          <!-- svelte-ignore a11y_autofocus -->
          <input class="bv-til" bind:value={nyTil} placeholder="navnet på drengen" aria-label="Navnet på den nye drengen" spellcheck="false" autocapitalize="off" autofocus />
        {/if}
        {#if uventet}
          <span class="bv-merke bv-gul" role="status">Registeret sier ikke at {til} skal ha {par.service}.</span>
        {/if}
      </div>
    {/if}
    <div class="bv-knapperad">
    <Laast {laast} side="foran">
      <button
        type="button"
        class="k15-btn k15-btn-secondary"
        disabled={laast || !!mangel || sender || (velgTil && !til_ok)}
        onclick={lever}>{velgTil && til_ok ? `Installer hos ${til}` : 'Installer på Raven'}</button
      >
      {#if velgTil}
        <button type="button" class="bv-lenke" onclick={() => (velgTil = false)}>Avbryt</button>
      {:else}
        <button type="button" class="k15-btn k15-btn-secondary" disabled={laast} onclick={() => onny(par)}>+ Ny</button>
      {/if}
    </Laast>
    </div>
  </td>
</tr>
