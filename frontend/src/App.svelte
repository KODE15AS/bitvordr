<script lang="ts">
  import { onMount, setContext } from 'svelte'
  import { api, ApiFeil, UTLOGGET } from './lib/api'
  import { alleNavn, antall, grupper, kjenteDrengir } from './lib/navn'
  import type { Meg, Modus, Oversikt, Par } from './lib/typer'
  import Gruppe from './komponenter/Gruppe.svelte'
  import { LAAST_GRUNN } from './komponenter/Laast.svelte'
  import ParRad from './komponenter/ParRad.svelte'
  import Skjema from './komponenter/Skjema.svelte'

  type Fane = 'drengir' | 'tjenester' | 'navn'
  type Utfylt = { consumer: string; service: string; par: string; lesbar: string; nøkkel: number }

  let modus = $state<Modus | null>(null)
  let oversikt = $state<Oversikt | null>(null)
  const UTLOGGET_MEG: Meg = { innlogget: false, navn: '', har_rettighet: false, passkey: false, kan_skrive: false }
  let meg = $state<Meg>(UTLOGGET_MEG)
  let feil = $state<string | null>(null)
  let fane = $state<Fane>('drengir')
  let teller = 0
  let utfylt = $state<Utfylt>({ consumer: '', service: '', par: 'USER', lesbar: '', nøkkel: 0 })

  const drengir = $derived(oversikt ? grupper(oversikt.par, 'consumer') : [])
  const tjenester = $derived(oversikt ? grupper(oversikt.par, 'service') : [])
  const kjente = $derived(oversikt ? kjenteDrengir(oversikt.par) : [])
  // Prøveutgaven ('full') skriver uten innlogging. På den åpne siden avgjør Kontakter.
  const prove = $derived(modus?.modus === 'full')
  const kanSkrive = $derived(prove || meg.kan_skrive)
  // Hvorfor handlingene er låst. Vises på de grå knappene og over skjemaet.
  const grunn = $derived(
    !meg.innlogget
      ? 'Logg inn for å lagre og installere hemmeligheter.'
      : !meg.har_rettighet
        ? 'Du har ikke rettigheten til å lagre og installere hemmeligheter.'
        : 'Du er logget inn med kode på SMS. Logg ut, og logg inn igjen med passkey.',
  )
  setContext(LAAST_GRUNN, () => grunn)
  const navneliste = $derived(oversikt ? alleNavn(oversikt.par) : [])

  const faner = $derived([
    { id: 'drengir' as Fane, tittel: 'Drengir', sub: antall(drengir.length, 'drengr', 'drengir') },
    { id: 'tjenester' as Fane, tittel: 'Tjenester', sub: antall(tjenester.length, 'tjeneste', 'tjenester') },
    { id: 'navn' as Fane, tittel: 'Navn og ny hemmelighet', sub: antall(navneliste.length, 'navn', 'navn') },
  ])

  function åpne(consumer: string, service: string, par = 'USER', lesbar = '') {
    utfylt = { consumer, service, par, lesbar, nøkkel: ++teller }
    fane = 'navn'
    requestAnimationFrame(() => document.querySelector('.bv-skjema')?.scrollIntoView({ behavior: 'smooth', block: 'start' }))
  }
  const nyFraRad = (p: Par) => åpne(p.consumer, p.service, p.lesbar_type, p.lesbar?.verdi ?? '')

  type Del = { tittel: string; avsnitt: string[]; punkter: [string, string][] }
  type Kort = { nr: string; tittel: string; ingress: string; avsnitt: string[]; punkter?: [string, string][]; videre?: Del }

  const kort: Kort[] = [
    {
      nr: '01',
      tittel: 'Synlig lås',
      ingress: 'Vi gjemmer ikke dørlåsen. Akkurat som en vanlig hengelås henger arkitekturen og kildekoden til Bitvordr helt åpent på GitHub.',
      avsnitt: [
        'Mange forsøker å skape digital sikkerhet ved å gjemme selve døren og låsen i håp om at ingen finner dem. Vi gjør det motsatte. En skikkelig hengelås henger helt synlig på porten, hvor du kan se konstruksjonen, mekanismen og hvor den sitter, uten å kunne dirke den opp.',
        'Filosofien vår bygger på Kerckhoffs’ prinsipp: Et system skal være sikkert selv om en angriper kjenner hele arkitekturen og hver eneste linje med kildekode. Derfor ligger koden og systemdesignet til Bitvordr åpent på GitHub, og navnene på hemmelighetene vises åpent her. Åpenheten gjør løsningen pedagogisk og etterprøvbar, og motiverer alle brukerne våre til å forstå og bruke Bitvordr. Det gir reell beskyttelse, også når autonome agenter allerede har lest hele kodebasen.',
      ],
    },
    {
      nr: '02',
      tittel: 'Hemmelig nøkkel',
      ingress: 'Når dørlåsen er synlig for alle, er det kun selve nøkkelen som gir adgang, og kun nøkkelen som gjemmes.',
      avsnitt: [
        'Når hele konstruksjonen rundt låsen er offentlig, er det selve nøkkelen som utgjør hele sikkerhetsbarrieren. Det betyr at nøkkelen aldri kan ligge i nærheten av låsen.',
        'Derfor skal det ikke finnes passord, API-nøkler eller tokens i kildekoden, i Git eller i .env-filer. Masterkopien ligger hos Bitwarden. Etter at en verdi er lagt inn, vises den aldri igjen på skjermen. Drengen som trenger den, får den som en låst fil som bare den selv kan lese, utenfor Git, og leser den inn i arbeidsminnet (RAM) når den starter. Bitvordr skriver aldri verdiene i logger eller feilmeldinger.',
      ],
    },
    {
      nr: '03',
      tittel: 'Målbevisste agenter',
      ingress: 'Målbevisste agenter finner menneskelige snarveier på mikrosekunder. Smidige systemer uten manuelle passord fjerner bakveiene før de oppstår.',
      avsnitt: [
        'Den største trusselen i moderne sikkerhet er sjelden selve låsen, men bakveiene og de åpne vinduene som oppstår når sikkerhet blir tungvint for folk. Når systemer er kronglete, tyr mennesker til snarveier: gjenglemte .env-filer, regneark med hemmeligheter eller gjenbruk av manuelle passord. Målbevisste, autonome agenter med onde hensikter skanner kontinuerlig og finner slike menneskelige glipper på mikrosekunder.',
        'Derfor mener vi at brukervennlighet og åpenhet er helt avgjørende for ekte sikkerhet. Når verktøyene er smidige, intuitive og enkle å bruke riktig, blir de faktisk brukt, og behovet for usikre nødløsninger forsvinner av seg selv. Prinsippene våre:',
      ],
      punkter: [
        [
          'Sentralisert hemmelighetshåndtering med Bitvordr',
          'Vi samler alle hemmeligheter som krysser grensen ut av plattformen i ett knutepunkt, med faste navn og én fast vei ut til drengene. Det gir ett oversiktlig kontrollpunkt: en ny nøkkel lagres ett sted og installeres på Raven med ett trykk.',
        ],
        [
          'Ingen hemmeligheter i kode eller .env',
          'Vi tillater ikke passord i kildekode, Git eller .env-filer. Hemmelighetene installeres som låste filer hos drengen som bruker dem, og leses inn i arbeidsminnet (RAM) når drengen starter.',
        ],
        [
          'Klargjort for kortlivede hemmeligheter',
          'Der tjenesten tillater det, bruker vi maskinelle tokens som lages på nytt ved hver bruk og varer i minutter eller timer, slik vi gjør med GitHub-appen og Tailscale. Fanger noen opp et slikt token, utløper det av seg selv i løpet av kort tid.',
        ],
      ],
      videre: {
        tittel: 'Fremtidens nøkler blir en strømmetjeneste for serienøkler',
        avsnitt: [
          'Bitvordr med låste filer er første steg. Kortlivede tokens er andre. Målet er at nøklene ikke skal ligge stille hos drengene i det hele tatt, men strømme fra Bitvordr rett inn i minnet. Slik ser vi for oss neste trinn:',
        ],
        punkter: [
          [
            'gRPC-strømmer fremfor statiske filer',
            'I stedet for filer på disk og tunge nettverksprotokoller som WebRTC skal maskin-til-maskin-sikkerheten bygge på vedvarende, toveis gRPC-strømmer over HTTP/2, sikret med mTLS og post-kvante nøkkelutveksling. Det gir minimal forsinkelse og strømmer ferske nøkler rett inn i containernes RAM (tmpfs), uten at de noen gang treffer disken.',
          ],
          [
            'Kryptografisk skralle (key ratcheting)',
            'Hver nøkkel i strømmen utledes matematisk fra den forrige via en kryptografisk skralle, etter samme prinsipp som Signal-protokollen. Stjeler en angriper én nøkkel fra minnet, er den verdiløs ved neste puls. Den kan ikke brukes til å regne seg bakover til tidligere nøkler, og fordi strømmen jevnlig blander inn ferskt nøkkelmateriale, heller ikke fremover til de neste.',
          ],
          [
            'Kontinuerlig bekreftelse, automatisk lås',
            'Tjenesten må hele tiden kvittere for neste brikke i serien over strømmen. Brytes forbindelsen eller takten, slettes nøklene fra minnet og tilgangen stenges umiddelbart. Resultatet er et selvrensende forsvar i konstant bevegelse.',
          ],
        ],
      },
    },
  ]

  let dialog = $state<HTMLDialogElement>()
  let valgtKort = $state<Kort | null>(null)
  function lesMer(k: Kort) {
    valgtKort = k
    dialog?.showModal()
  }

  async function hentMeg() {
    if (prove) return
    try {
      meg = await api.hent<Meg>('api/meg')
    } catch {
      meg = UTLOGGET_MEG
    }
  }

  async function last() {
    feil = null
    try {
      modus = await api.hent<Modus>('api/modus')
      await hentMeg()
      oversikt = await api.hent<Oversikt>('api/oversikt')
    } catch (e) {
      feil = e instanceof ApiFeil ? e.message : 'Noe gikk galt.'
    }
  }

  onMount(() => {
    last()
    // Innloggingen kan ha endret seg i en annen fane, eller økten kan være over.
    window.addEventListener('focus', hentMeg)
    window.addEventListener(UTLOGGET, hentMeg)
    return () => {
      window.removeEventListener('focus', hentMeg)
      window.removeEventListener(UTLOGGET, hentMeg)
    }
  })
</script>

<header class="k15-header">
  <a href="https://kode15.app" aria-label="Til startsiden kode15.app">
    <img class="k15-logo" src="kode15-app-logo.png" alt="KODE15.app" />
  </a>
  {#if modus && !prove}
    <div class="bv-konto">
      {#if meg.innlogget}
        <a class="bv-konto-navn" href="https://kontakter.kode15.app" title="Din innlogging i Kontakter">{meg.navn || 'Innlogget'}</a>
        <a class="k15-btn k15-btn-secondary" href="oidc/logg-ut">Logg ut</a>
      {:else}
        <a class="k15-btn k15-btn-secondary" href="oidc/logg-inn">Logg inn</a>
      {/if}
    </div>
  {/if}
</header>

<main class="bv-side">
  <!-- Brødsmulene begynner med en gaffel: det er to veier hit, fra
       hoveddomenet kode15.no og fra driftsdomenet kode15.app. -->
  <nav class="k15-smuler" aria-label="Brødsmuler">
    <span class="gaffel" role="group" aria-label="To veier hit">
      <a href="https://kode15.no">kode15.no</a>
      <a href="https://kode15.app">kode15.app</a>
    </span>
    <svg class="gaffelstrek" viewBox="0 0 30 36" aria-hidden="true">
      <path d="M1 9 C 15 9, 13 18, 27 18" />
      <path d="M1 27 C 15 27, 13 18, 27 18" />
      <circle cx="27" cy="18" r="2.5" />
    </svg>
    <span class="naa" aria-current="page">Bitvordr</span>
  </nav>

  <section class="bv-helt">
    <span class="k15-kicker">Drengr · Hemmeligheter</span>
    <h1>Bitvordr</h1>
    <p class="bv-helt-linje">Du legger inn verdien, systemet tar over. Ingen passord på avveie, og ingenting vises på skjerm.</p>

    <img class="bv-helt-bilde" src="bitvordr.jpg" alt="Bitvordr: en hvelvdør med runer og KODE15-ruten i midten" />

    <p class="bv-helt-ingress">
      Bitvordr holder masterkopien trygt i Bitwarden Secrets Manager i skyen og gir deg oversikt over nøkkelnavnene.
      Verdiene installeres som låste filer hos drengen som bruker dem, slik at de aldri blir liggende i kildekode, logger
      eller gjenglemte .env-filer.
    </p>
    <ol class="bv-steg">
      {#each kort as k (k.nr)}
        <li>
          <button type="button" class="bv-kort" onclick={() => lesMer(k)} aria-haspopup="dialog">
            <span class="k15-nummer">{k.nr}</span>
            <h2>{k.tittel}</h2>
            <p>{k.ingress}</p>
            <span class="bv-les-mer">Les mer</span>
          </button>
        </li>
      {/each}
    </ol>
  </section>

  <dialog class="bv-dialog" bind:this={dialog} onclick={(e) => e.target === dialog && dialog?.close()} onclose={() => (valgtKort = null)}>
    {#if valgtKort}
      <div class="bv-dialog-topp">
        <h2><span class="k15-nummer">{valgtKort.nr}</span> {valgtKort.tittel}</h2>
        <button type="button" class="k15-btn k15-btn-secondary" onclick={() => dialog?.close()}>Lukk</button>
      </div>
      {#each valgtKort.avsnitt as a, i (i)}<p>{a}</p>{/each}
      {#if valgtKort.punkter}
        <ul>
          {#each valgtKort.punkter as [t, tekst] (t)}<li><strong>{t}:</strong> {tekst}</li>{/each}
        </ul>
      {/if}
      {#if valgtKort.videre}
        <h3 class="bv-dialog-del">{valgtKort.videre.tittel}</h3>
        {#each valgtKort.videre.avsnitt as a, i (i)}<p>{a}</p>{/each}
        <ul>
          {#each valgtKort.videre.punkter as [t, tekst] (t)}<li><strong>{t}:</strong> {tekst}</li>{/each}
        </ul>
        <p class="bv-dialog-merknad">
          Strømmen og skrallen gjelder veien fra Bitvordr inn til drengene. Eksterne tjenester som Fiken og Tailscale
          bestemmer selv hvordan nøklene deres ser ut; der bruker vi kortlivede tokens så langt tjenesten tillater det.
          Mellom drengene skal det ikke trenges hemmeligheter i det hele tatt: der er det rutr som vet hvem som kaller.
        </p>
      {/if}
      {#if valgtKort.nr === '01'}
        <p><a href="https://github.com/KODE15AS/bitvordr" target="_blank" rel="noopener">Kildekoden til Bitvordr på GitHub</a></p>
      {/if}
    {/if}
  </dialog>

  {#if modus}
    <p class="bv-status">
      {#if modus.koblet}
        <span class="bv-merke bv-gronn">{modus.lager}</span>
      {:else}
        <span class="bv-merke bv-gul">Ikke koblet til {modus.lager}</span>
      {/if}
      {#if prove}
        <span class="bv-merke bv-gul">Prøveutgave uten innlogging</span>
      {:else if meg.kan_skrive}
        <span class="bv-merke bv-gronn">Innlogget med passkey</span>
      {/if}
    </p>
    {#if !prove}
      <p class="bv-lesemodus">
        Legg inn eller bytt en hemmelighet med veiviseren i
        <a href="https://kontakter.kode15.app/#/tilgang/hemmeligheter">Kontakter, under Tilgangsstyring og Hemmeligheter</a>.
        Den viser hva hemmeligheten brukes til, installerer den og sjekker at drengen er frisk etterpå.
      </p>
    {/if}
    {#if !kanSkrive}
      <p class="bv-lesemodus">
        {#if !meg.innlogget}
          Alle kan se oversikten. For å lagre og installere hemmeligheter må du
          <a href="oidc/logg-inn">logge inn gjennom Kontakter</a> med passkey.
        {:else if !meg.har_rettighet}
          Du er logget inn, men har ikke rettigheten til å lagre og installere hemmeligheter. Du ser det samme som alle
          andre.
        {:else}
          Du er logget inn med kode på SMS. For å lagre og installere hemmeligheter må du logge inn med passkey.
          <a href="oidc/logg-ut">Logg ut</a>, og logg inn igjen med passkey.
        {/if}
      </p>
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
              utfylt = { consumer: '', service: '', par: 'USER', lesbar: '', nøkkel: ++teller }
            }}
          >
            <span class="k15-tab-title">{f.tittel}</span>
            <span class="k15-tab-sub">{f.sub}</span>
          </button>
        {/each}
      </div>

      <div class="k15-tab-panels">
        <div class="k15-tab-panel active bv-panel" role="tabpanel">
          {#if oversikt}
            {#if fane === 'navn'}
              {#key utfylt.nøkkel}
                <Skjema
                  consumer={utfylt.consumer}
                  service={utfylt.service}
                  par={utfylt.par}
                  lesbar={utfylt.lesbar}
                  tjenester={tjenester.map(([t]) => t)}
                  laast={!kanSkrive}
                  onlagret={last}
                />
              {/key}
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
                  laast={!kanSkrive}
                  onny={() => (fane === 'drengir' ? åpne(navn, '') : åpne('', navn))}
                >
                  <table class="bv-tabell">
                    <thead>
                      <tr>
                        <th>{fane === 'drengir' ? 'Tjeneste' : 'Drengr'}</th>
                        <th>Navn</th>
                        <th>Bitwarden</th>
                        <th>Levert</th>
                        <th></th>
                      </tr>
                    </thead>
                    <tbody>
                      {#each liste as p (`${p.consumer}/${p.service}/${p.lesbar_type}`)}
                        <ParRad par={p} {vis} {kjente} laast={!kanSkrive} onny={nyFraRad} onendret={last} />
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
