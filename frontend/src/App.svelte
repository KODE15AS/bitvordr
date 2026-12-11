<script lang="ts">
  import { onMount } from 'svelte'
  import { api, ApiFeil } from './lib/api'
  import { alleNavn, antall, grupper } from './lib/navn'
  import type { Modus, Oversikt, Par, Struktur } from './lib/typer'
  import Gruppe from './komponenter/Gruppe.svelte'
  import ParRad from './komponenter/ParRad.svelte'
  import Skjema from './komponenter/Skjema.svelte'

  type Fane = 'drengir' | 'tjenester' | 'navn'
  type Åpent = { consumer: string; service: string; par: string; roter: boolean; nøkkel: number }

  let modus = $state<Modus | null>(null)
  let oversikt = $state<Oversikt | null>(null)
  let struktur = $state<Struktur | null>(null)
  let feil = $state<string | null>(null)
  let fane = $state<Fane>('drengir')
  let skjema = $state<Åpent | null>(null)

  const drengir = $derived(oversikt ? grupper(oversikt.par, 'consumer') : [])
  const tjenester = $derived(oversikt ? grupper(oversikt.par, 'service') : [])
  const navneliste = $derived(oversikt ? alleNavn(oversikt.par) : [])
  const full = $derived(modus?.modus === 'full')

  const faner = $derived([
    { id: 'drengir' as Fane, tittel: 'Drengir', sub: antall(full ? drengir.length : (struktur?.drengir.length ?? 0), 'drengr', 'drengir') },
    { id: 'tjenester' as Fane, tittel: 'Tjenester', sub: antall(full ? tjenester.length : (struktur?.tjenester.length ?? 0), 'tjeneste', 'tjenester') },
    ...(full ? [{ id: 'navn' as Fane, tittel: 'Navn og ny hemmelighet', sub: antall(navneliste.length, 'navn', 'navn') }] : []),
  ])

  let teller = 0
  function åpne(consumer: string, service: string, par = 'USER', roter = false) {
    skjema = { consumer, service, par, roter, nøkkel: ++teller }
    requestAnimationFrame(() => document.querySelector('.bv-skjema')?.scrollIntoView({ behavior: 'smooth', block: 'start' }))
  }
  const roter = (p: Par) => åpne(p.consumer, p.service, p.lesbar_type, true)

  async function last() {
    feil = null
    try {
      modus = await api.hent<Modus>('api/modus')
      if (modus.modus === 'full') oversikt = await api.hent<Oversikt>('api/oversikt')
      else struktur = await api.hent<Struktur>('api/struktur')
    } catch (e) {
      feil = e instanceof ApiFeil ? e.message : 'Noe gikk galt.'
    }
  }

  onMount(last)
</script>

<header class="k15-header">
  <a href="https://kode15.app" aria-label="Til startsiden kode15.app">
    <img class="k15-logo" src="kode15-app-logo.png" alt="KODE15.app" />
  </a>
</header>

<main class="bv-side">
  <nav class="k15-smuler" aria-label="Brødsmuler">
    <a href="https://kode15.app">kode15.app</a>
    <span class="skille">/</span>
    <span class="naa" aria-current="page">Bitvordr</span>
  </nav>

  <section class="bv-helt">
    <span class="k15-kicker">Drengr · Hemmeligheter</span>
    <h1>Bitvordr</h1>
    <p class="bv-helt-linje">Verdien går inn. Den kommer aldri ut igjen på skjermen.</p>

    <img class="bv-helt-bilde" src="bitvordr.jpg" alt="Bitvordr: en hvelvdør med runer og KODE15-ruten i midten" />

    <p class="bv-helt-ingress">
      Masterkopien ligger i Bitwarden Secrets Manager, utenfor raven. Bitvordr legger hemmeligheter inn der, viser
      navnene og leverer verdiene som filer til drengene.
    </p>
    <ol class="bv-steg">
      <li>
        <span class="k15-nummer">01 · Inn</span>
        <p>Lim inn verdien, eller la Bitvordr generere den. Den lagres i Bitwarden og vises aldri igjen.</p>
      </li>
      <li>
        <span class="k15-nummer">02 · Oversikt</span>
        <p>Navnene vises per drengr og tjeneste, med dato og reserver. Et ufullstendig par markeres gult.</p>
      </li>
      <li>
        <span class="k15-nummer">03 · Ut</span>
        <p>Bitvordr leverer verdien som fil til drengen og prøver den mot tjenesten.</p>
      </li>
    </ol>
  </section>

  {#if modus}
    <p class="bv-status">
      {#if modus.koblet}
        <span class="bv-merke bv-gronn">{modus.lager}</span>
      {:else}
        <span class="bv-merke bv-gul">Ikke koblet til {modus.lager}</span>
      {/if}
      {#if !full}<span class="bv-merke">Lesemodus</span>{/if}
    </p>
    {#if !full}
      <p class="bv-lesemodus">Lesemodus. Skriving gjøres over Tailscale.</p>
    {/if}
  {/if}

  {#if feil}
    <p class="bv-merke bv-gul" role="alert">{feil}</p>
  {/if}

  {#if modus}
    <div class="k15-tabs">
      <div class="k15-tab-buttons" role="tablist" aria-label="Visninger">
        {#each faner as f (f.id)}
          <button
            class="k15-tab-btn"
            class:active={fane === f.id}
            role="tab"
            type="button"
            aria-selected={fane === f.id}
            tabindex={fane === f.id ? 0 : -1}
            onclick={() => {
              fane = f.id
              skjema = null
            }}
          >
            <span class="k15-tab-title">{f.tittel}</span>
            <span class="k15-tab-sub">{f.sub}</span>
          </button>
        {/each}
      </div>

      <div class="k15-tab-panels">
        <div class="k15-tab-panel active bv-panel" role="tabpanel">
          {#if skjema && full}
            {#key skjema.nøkkel}
              <Skjema
                consumer={skjema.consumer}
                service={skjema.service}
                par={skjema.par}
                roter={skjema.roter}
                onlagret={last}
                onlukk={() => (skjema = null)}
              />
            {/key}
          {/if}

          {#if !full && struktur}
            {@const liste = fane === 'drengir' ? struktur.drengir : struktur.tjenester}
            {#each liste as g (g.navn)}
              <Gruppe tittel={g.navn} antall={fane === 'drengir' ? antall(g.medlemmer.length, 'tjeneste', 'tjenester') : antall(g.medlemmer.length, 'drengr', 'drengir')}>
                <ul class="bv-liste">
                  {#each g.medlemmer as m (m)}<li><code>{m}</code></li>{/each}
                </ul>
              </Gruppe>
            {:else}
              <p>Ingen hemmeligheter ennå.</p>
            {/each}
          {:else if full && oversikt}
            {#if fane === 'navn'}
              {#if !skjema}<Skjema onlagret={last} />{/if}
              {#if oversikt.utenfor_standard > 0}
                <p class="bv-merke bv-gul">
                  {oversikt.utenfor_standard} navn i prosjektet følger ikke standarden og vises ikke.
                </p>
              {/if}
              <ul class="bv-liste bv-navneliste">
                {#each navneliste as n (n)}<li><code>{n}</code></li>{/each}
              </ul>
            {:else}
              {@const vis = fane === 'drengir' ? 'service' : 'consumer'}
              {#each fane === 'drengir' ? drengir : tjenester as [navn, liste] (navn)}
                <Gruppe
                  tittel={navn}
                  antall={`${liste.length} par`}
                  onny={() => (fane === 'drengir' ? åpne(navn, '') : åpne('', navn))}
                >
                  <table class="bv-tabell">
                    <thead>
                      <tr>
                        <th>{fane === 'drengir' ? 'Tjeneste' : 'Drengr'}</th>
                        <th>Lesbart navn</th>
                        <th>Bitwarden</th>
                        <th>Levert</th>
                        <th>Prøvd</th>
                        <th></th>
                      </tr>
                    </thead>
                    <tbody>
                      {#each liste as p (`${p.consumer}/${p.service}/${p.lesbar_type}`)}
                        <ParRad par={p} {vis} onroter={roter} onendret={last} />
                      {/each}
                    </tbody>
                  </table>
                </Gruppe>
              {:else}
                <p>Ingen hemmeligheter ennå. Legg inn den første under «Navn og ny hemmelighet».</p>
              {/each}
            {/if}
          {/if}
        </div>
      </div>
    </div>
  {/if}
</main>
