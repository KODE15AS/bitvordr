<script lang="ts">
  import { getContext, untrack } from 'svelte'
  import { api, ApiFeil } from '../lib/api'
  import { EKSEMPEL, erLedd, forhandsvis, makker, PAR, TYPEINFO } from '../lib/navn'
  import type { Lagret } from '../lib/typer'
  import Laast, { LAAST_GRUNN } from './Laast.svelte'

  type Props = {
    consumer?: string
    service?: string
    par?: string
    lesbar?: string
    tjenester: string[]
    laast: boolean
    onlagret: () => void
  }
  let { consumer = '', service = '', par = 'USER', lesbar: lesbarFra = '', tjenester, laast, onlagret }: Props = $props()

  const NY = '__ny'
  const grunn = getContext<() => string>(LAAST_GRUNN)

  // Feltene starter med verdiene skjemaet ble åpnet med, og redigeres her.
  let c = $state(untrack(() => consumer))
  let s = $state(untrack(() => service))
  let p = $state(untrack(() => par))
  let lesbar = $state(untrack(() => lesbarFra))
  let nyTjeneste = $state(untrack(() => tjenester.length === 0 || (service !== '' && !tjenester.includes(service))))
  let verdi = $state('')
  let generer = $state(false)
  let sender = $state(false)
  let melding = $state<{ tekst: string; feil: boolean } | null>(null)

  const hemmelig = $derived(makker(p))
  const erFil = $derived(hemmelig === 'KEY-FILE')
  const info = $derived(TYPEINFO[p])
  const gyldig = $derived(erLedd(c) && erLedd(s) && lesbar.trim() !== '' && (generer || verdi.trim() !== ''))

  $effect(() => {
    if (erFil) generer = false
  })

  function velgTjeneste(v: string) {
    nyTjeneste = v === NY
    s = nyTjeneste ? '' : v
  }

  async function lagre(e: SubmitEvent) {
    e.preventDefault()
    if (laast || !gyldig || sender) return
    sender = true
    melding = null
    try {
      const svar = await api.post<Lagret>('api/lagre', {
        consumer: c,
        service: s,
        par: p,
        lesbar: lesbar.trim(),
        verdi: generer ? null : verdi,
        generer,
      })
      melding = {
        tekst: `${svar.generert ? 'Lagret. Verdien er generert og kan ikke vises.' : 'Lagret. Verdien kan ikke vises igjen.'} Drengen får den først når du trykker «Installer på Raven» på raden.`,
        feil: false,
      }
      onlagret()
    } catch (err) {
      melding = { tekst: err instanceof ApiFeil ? err.message : 'Noe gikk galt.', feil: true }
    } finally {
      verdi = ''
      if (!melding?.feil) lesbar = ''
      sender = false
    }
  }
</script>

<form class="bv-skjema k15-card" onsubmit={lagre} autocomplete="off">
  <h3>Ny hemmelighet</h3>
  {#if laast}<p class="bv-laast-linje">{grunn()} Her ser du skjemaet, men kan ikke fylle det ut.</p>{/if}

  <fieldset class="bv-skjema-felt" disabled={laast}>

  <div class="bv-felter">
    <label>
      <span>Drengr</span>
      <input bind:value={c} placeholder={EKSEMPEL.consumer} spellcheck="false" autocapitalize="off" />
    </label>
    <div class="bv-felt">
      <label>
        <span>Tjeneste</span>
        {#if tjenester.length > 0}
          <select value={nyTjeneste ? NY : s} onchange={(e) => velgTjeneste(e.currentTarget.value)}>
            {#if !nyTjeneste && s === ''}<option value="" disabled>Velg tjeneste</option>{/if}
            {#each tjenester as t (t)}<option value={t}>{t}</option>{/each}
            <option value={NY}>Ny tjeneste …</option>
          </select>
        {/if}
      </label>
      {#if nyTjeneste}
        <input
          bind:value={s}
          placeholder={EKSEMPEL.service}
          aria-label="Navn på ny tjeneste"
          spellcheck="false"
          autocapitalize="off"
        />
      {/if}
    </div>
  </div>

  <p class="bv-typeinfo" aria-live="polite">{info.beskrivelse}</p>

  <div class="bv-typer" role="group" aria-label="Type">
    {#each PAR as [l, h] (l)}
      <button
        type="button"
        class="k15-btn {p === l ? 'k15-btn-primary' : 'k15-btn-secondary'}"
        aria-pressed={p === l}
        onclick={() => (p = l)}>{l} / {h}</button
      >
    {/each}
  </div>

  <label>
    <span>{p}</span>
    <input bind:value={lesbar} placeholder={info.lesbar} spellcheck="false" autocapitalize="off" />
  </label>

  <label>
    <span>{hemmelig}</span>
    {#if erFil}
      <textarea
        class="bv-maskert"
        bind:value={verdi}
        rows="5"
        placeholder="Lim inn verdien."
        spellcheck="false"
        autocapitalize="off"
        autocomplete="off"
        data-1p-ignore
        data-lpignore="true"
        data-bwignore
      ></textarea>
    {:else}
      <input
        type="password"
        bind:value={verdi}
        placeholder={generer ? 'Genereres av Bitvordr.' : 'Lim inn verdien.'}
        disabled={generer}
        spellcheck="false"
        autocapitalize="off"
        autocomplete="new-password"
        data-1p-ignore
        data-lpignore="true"
        data-bwignore
      />
    {/if}
  </label>

  {#if !erFil}
    <label class="bv-avkryss">
      <input type="checkbox" bind:checked={generer} />
      <span>Generer verdien</span>
    </label>
  {/if}

  <div class="bv-navn" aria-label="Navnene som lagres">
    <span class="bv-navn-forklaring">
      Lagres i Bitwarden under disse navnene. «Installer på Raven» legger dem som filer i
      <code>secrets/{s || EKSEMPEL.service}/</code> hos drengen.
    </span>
    {#each [p, hemmelig] as typ (typ)}
      <code>
        {#each forhandsvis(c, s, typ) as ledd, i (i)}{#if i > 0}<span class="bv-skille">/</span>{/if}<span
            class:bv-eksempel={ledd.eksempel}
            class:bv-type={i === 2}>{ledd.tekst}</span
          >{/each}
      </code>
    {/each}
  </div>

  </fieldset>

  <div class="bv-handling">
    <Laast {laast} side="venstre">
      <button type="submit" class="k15-btn k15-btn-primary" disabled={laast || !gyldig || sender}>Lagre</button>
    </Laast>
    {#if melding}
      <span class={melding.feil ? 'bv-merke bv-gul' : 'bv-merke bv-gronn'} role="status">{melding.tekst}</span>
    {/if}
  </div>
</form>
