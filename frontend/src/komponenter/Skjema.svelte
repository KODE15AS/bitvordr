<script lang="ts">
  import { untrack } from 'svelte'
  import { api, ApiFeil } from '../lib/api'
  import { EKSEMPEL, erLedd, forhandsvis, makker, PAR, TYPEINFO } from '../lib/navn'
  import type { Lagret } from '../lib/typer'

  type Props = {
    consumer?: string
    service?: string
    par?: string
    roter?: boolean
    onlagret: () => void
    onlukk?: () => void
  }
  let { consumer = '', service = '', par = 'USER', roter = false, onlagret, onlukk }: Props = $props()

  // Feltene starter med verdiene skjemaet ble åpnet med, og redigeres her.
  let c = $state(untrack(() => consumer))
  let s = $state(untrack(() => service))
  let p = $state(untrack(() => par))
  let lesbar = $state('')
  let verdi = $state('')
  let generer = $state(false)
  let sender = $state(false)
  let melding = $state<{ tekst: string; feil: boolean } | null>(null)

  const hemmelig = $derived(makker(p))
  const erFil = $derived(hemmelig === 'KEY-FILE')
  const info = $derived(TYPEINFO[p])
  const gyldig = $derived(erLedd(c) && erLedd(s) && (roter || lesbar.trim() !== '') && (generer || verdi.trim() !== ''))

  $effect(() => {
    if (erFil) generer = false
  })

  async function lagre(e: SubmitEvent) {
    e.preventDefault()
    if (!gyldig || sender) return
    sender = true
    melding = null
    try {
      const svar = await api.post<Lagret>('api/lagre', {
        consumer: c,
        service: s,
        par: p,
        lesbar: lesbar.trim() || null,
        verdi: generer ? null : verdi,
        generer,
      })
      melding = {
        tekst: svar.generert ? 'Lagret. Verdien er generert og kan ikke vises.' : 'Lagret. Verdien kan ikke vises igjen.',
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
  <div class="bv-skjema-topp">
    <h3>{roter ? 'Roter' : 'Ny hemmelighet'}</h3>
    {#if onlukk}
      <button type="button" class="k15-btn k15-btn-secondary" onclick={onlukk}>Lukk</button>
    {/if}
  </div>

  <div class="bv-felter">
    <label>
      <span>Drengr</span>
      <input bind:value={c} placeholder={EKSEMPEL.consumer} spellcheck="false" autocapitalize="off" readonly={roter} />
    </label>
    <label>
      <span>Tjeneste</span>
      <input bind:value={s} placeholder={EKSEMPEL.service} spellcheck="false" autocapitalize="off" readonly={roter} />
    </label>
  </div>

  <div class="bv-navn" aria-label="Navnene som lagres">
    {#each [p, hemmelig] as typ (typ)}
      <code>
        {#each forhandsvis(c, s, typ) as ledd, i (i)}{#if i > 0}<span class="bv-skille">/</span>{/if}<span
            class:bv-eksempel={ledd.eksempel}
            class:bv-type={i === 2}>{ledd.tekst}</span
          >{/each}
      </code>
    {/each}
  </div>

  <div class="bv-typer" role="group" aria-label="Type">
    {#each PAR as [l, h] (l)}
      <button
        type="button"
        class="k15-btn {p === l ? 'k15-btn-primary' : 'k15-btn-secondary'}"
        aria-pressed={p === l}
        disabled={roter && p !== l}
        onclick={() => (p = l)}>{l} / {h}</button
      >
    {/each}
  </div>

  <p class="bv-typeinfo" aria-live="polite">{info.beskrivelse}</p>

  <label>
    <span>{p}{roter ? ' (tomt: behold det som ligger der)' : ''}</span>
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

  <div class="bv-handling">
    <button type="submit" class="k15-btn k15-btn-primary" disabled={!gyldig || sender}>Lagre</button>
    {#if melding}
      <span class={melding.feil ? 'bv-merke bv-gul' : 'bv-merke bv-gronn'} role="status">{melding.tekst}</span>
    {/if}
  </div>
</form>
