# Handover — Bitvordr

Levende dokument etter norm «handover» (`raven-platform/README.md`):
spesifikasjonen vi bygger etter, med avhuking etter hvert som punktene
leveres.

Grunnlag: Jørns «2026-12-10 Oppstart full Bitvordr drengr Rev 0» og
MythBusters-gjennomgangen av den i Chat 0 (11.12.2026). Der dokumentet og
denne fila er uenige, gjelder denne fila.

## Hva dette er

Bitvordr eier veien en hemmelighet går fra tjenesten den kommer fra, til
drengen som bruker den. Masterkopien ligger i **Bitwarden Secrets Manager**,
utenfor raven. Bitvordr legger hemmeligheter inn der, gir oversikt over
dem, og leverer dem som filer til drengene. Bitvordr viser aldri en verdi.

Bitvordr erstatter drengen `bitwarden` (Vaultwarden og et Next.js-panel),
som ble bygget på feil premiss: et selvhostet menneske-hvelv på den samme
serveren det skal gjenreise.

## Beslutninger (Jørn, 11.12.2026)

1. **Masterkopi i Bitwarden Secrets Manager.** Organisasjon `KODE15`,
   prosjekt **«Prosjekt Bitvordr»**, maskinkonto «Raven API». Gratisplanen
   gir tre prosjekter og tre maskinkontoer, så alle hemmelighetene til
   Bitvordr ligger i dette ene prosjektet. Bitvordr bruker én maskinkonto;
   én holdes av til Ravto og én i reserve.
2. **Bare Bitvordr har tilgangstokenet.** Ingen andre drenger eller agenter
   snakker med Secrets Manager.
3. **Én hemmelighet tilhører én drengr.** Unntak bare når tjenesten tillater
   ett token eller én bruker totalt. Da ligger den én gang under
   forbrukeren `shared`, aldri som kopier.
4. **Hemmeligheter overskrives aldri.** Rotasjon lager en ny oppføring med
   samme navn. Den nyeste (opprettelsesdato) gjelder. Den gamle beholdes
   som reserve til den nye er levert og i bruk, og slettes deretter av Jørn.
5. **Alltid i par:** et lesbart navn og en hemmelig verdi (se Typer).
6. **Levering som filer, ikke miljøvariabler.** Miljøvariabler synes i
   `docker inspect` og `env`.
7. **Ingen uthenting i UI-et.** Jørn leser verdier direkte i Bitwarden.
   UI-et viser navn, aldri verdier.
8. **Normal drift trenger ikke Bitwarden.** Secrets Manager brukes bare ved
   oppsett og rotasjon. Leverte filer holder drengene i gang om Bitwarden
   er nede.
9. **Tilgang:** offentlig lesing. Lagring og levering krever innlogging
   gjennom Kontakter med passkey og rettigheten `bitvordr:skriv` (Jørn
   15.12.2026, se Tilgang). Før det gikk all skriving over Tailscale.
10. **Felles innlogging for alle drenger** er besluttet som retning, og blir
    en egen plattformnorm (peker til `raven-platform` og `nokkel`
    11.12.2026). Bitvordr venter ikke på den.
11. **Bare hemmeligheter som krysser grensen ut** (Jørn 14.12.2026):
    eksterne tjenester, webhooks inn utenfra, innlogging på utstyr og nett
    som mennesker bruker, og databasepassord så lenge `postgres` og
    `mariadb` er felles drenger. Tokens mellom drenger, signeringsnøkler og
    hemmeligheter inne i én drengr fases ut. Fasit og utfasingsliste: norm
    «kontoer» i `raven-platform`.

## Navnestandard

`<consumer>/<service>/<TYPE>`

- **consumer:** drengen som bruker hemmeligheten, lik reponavnet
  (`postgres`, `web-gateway`, `nokkel`), eller `shared`.
- **service:** tjenesten hemmeligheten gjelder (`tailscale`, `opper`,
  `fortigate`, `postgres-raven`, `postgres-ravto`). Drenger kan også være
  tjenester.
- **TYPE:** én av de ti faste typene under.
- Skråstrek skiller leddene, bindestrek skiller ord inne i et ledd. Bare
  små bokstaver i de to første leddene, store i typen.

Eksempel: `web-gateway/tailscale/TOKEN-VALUE`.

## Typer

Alltid i par. Det lesbare navnet vises i UI-et; verdien vises aldri.

| Lesbart navn | Hemmelig verdi | Brukes til |
|---|---|---|
| `USER` | `PASS` | Brukernavn og passord |
| `API-KEY` | `API-SECRET` | Nøkkel-ID og nøkkelhemmelighet |
| `TOKEN-NAME` | `TOKEN-VALUE` | Navngitt token |
| `SECRET-NAME` | `SECRET-VALUE` | Alt annet med én verdi (webhook-hemmelighet, databasestreng, passord uten bruker) |
| `KEY-NAME` | `KEY-FILE` | Nøkkelfiler (PEM til GitHub-app, SSH, sertifikat) |

## Veier inn

1. **Jørn, i UI-et.** Jørn henter verdien hos tjenesten og limer den inn i
   et skrivefelt i Bitvordr. Verdien går med POST rett til Rust-backenden,
   videre til Secrets Manager, og nullstilles i minnet (`zeroize`).
   UI-et bekrefter bare at den er lagret.
2. **Agenten, gjennom API eller MCP.** Agenten ber Bitvordr *lage* en
   hemmelighet, og Bitvordr genererer verdien selv. Eksempel, ny database:
   agenten ber om `kontakter/postgres-raven/USER` med verdien `kontakter`
   og en generert `PASS`. Bitvordr lagrer paret og leverer det. Et skript
   i `postgres` leser `PASS` fra fil når rollen opprettes. Agenten får bare
   navnet og en kvittering.

Agentens rettigheter: lage, levere og liste navn. Aldri lese, overskrive
eller slette.

## Levering ut

- Bitvordr skriver ikke selv i andre repoer. En «Lever»-knapp (eller et
  API-kall) bestiller levering, og et skript på verten skriver filene.
  Containeren får da ikke skrivetilgang til `~/dev`.
- Filene ligger i `~/dev/<drengr>/secrets/<service>/<TYPE>`, med
  rettighetene 600, og `secrets/` er utelatt fra Git. Drengen monterer dem
  som Compose-secrets.
- Drengen tar en ny verdi i bruk først når den startes på nytt.
  Veiviseren gjør det (Jørn 15.12.2026): leveringsskriptet starter
  containerne som leser filene, venter til de er friske, og setter de
  forrige filene tilbake hvis de ikke blir det. «Installer på Raven» i
  oversikten skriver fortsatt bare filene. Hemmeligheten prøves ikke mot
  tjenesten (strøket 12.12.2026, kolonnen «Prøvd» er fjernet): helsen til
  drengen er prøven.

## Veiviseren (Jørn 15.12.2026)

Skjemaet under «Navn og ny hemmelighet» krevde at mennesket visste navn,
type og mottaker. Veiviseren snur det: den som vet, beskriver, og mennesket
legger bare inn verdien.

- **Hvor:** femte fane under Tilgangsstyring i Kontakter,
  `https://kontakter.kode15.app/#/tilgang/hemmeligheter`. Oversikten per
  drengr blir stående her på `bitvordr.kode15.app`, med lenke til
  veiviseren.
- **To innganger.** «Venter på deg»: en agent har bestilt en hemmelighet
  eller bedt om bytte, i registeret. «I bruk»: administratoren velger selv
  en hemmelighet og bytter den. Det finnes alltid en agent som kjenner
  drengen, så ingen finner på navn i et skjema.
- **Tre steg.** 1 Hva og hvorfor (formål, kilde, hvem som bruker den, navn
  i Bitwarden). 2 Verdien (limes inn, eller lages av Bitvordr når vi eier
  den selv). 3 Ta i bruk (lagre, skrive filene, starte på nytt, sjekke
  helsen), med sjekkliste mens det skjer.
- **Registeret** (`register/`, i Git, aldri verdier) er kilden til steg 1
  og til bestillingene. `scripts/bestill.py` skriver og sjekker det.
  Alle 50 parene som fantes 15.12.2026, er beskrevet.
- **Avgjort av agenten mens Jørn var ute (15.12.2026), til vurdering:**
  1. *Hva er «frisk»?* Helsesjekken til containeren. Uten helsesjekk: den
     har gått i ti sekunder uten å starte på nytt, og veiviseren sier at
     mer kan den ikke se. Svarer ikke helsesjekken innen 150 sekunder, er
     utfallet «ikke bekreftet», og verdien blir stående.
  2. *Hva skjer når drengen ikke blir frisk?* De forrige filene skrives
     tilbake og containerne startes på nytt. I Bitwarden legges den
     forrige verdien inn som nyeste, så lageret og filene er enige og
     ingenting slettes. Etter et vellykket bytte kan administratoren
     angre på samme måte. Første gang en hemmelighet legges inn, finnes
     det ikke noe å gå tilbake til.
  3. *Kritiske drengir.* Omstart av `postgres`, `mariadb`, `rutr-gateway`
     og `kontakter` må bekreftes ved å skrive drengens navn. Bitvordr
     håndhever det, ikke bare flaten. `bitvordr` startes aldri på nytt av
     leveringsskriptet.
- **Hva alle ser:** formålet står på den åpne siden sammen med navnene.
  Kilden, bestillingene og ønsker om bytte (med grunn) gis bare til den
  som er logget inn og har `bitvordr:skriv`. Avgjort av agenten
  15.12.2026: «tokenet sto i en logg» skal ikke stå åpent før det er
  byttet. Registeret ligger i Git, så repoet må forbli privat, eller
  grunnen holdes ute av fila.
- **Delte hemmeligheter** installeres hos én drengr om gangen og stopper
  ved den første som ikke blir frisk. Den drengen får de forrige filene
  tilbake, men Bitwarden rulles ikke tilbake: andre drengir kan ha tatt
  den nye verdien i bruk. Oversikten viser da leveringen som feilet.
- **Tilgang:** som før. `bitvordr:skriv` og passkey, og Bitvordr spør
  Kontakter før hvert skrivende kall. Fanen ligger under Tilgangsstyring,
  som bare super admin ser. Hvem flere som skal inn, følger pekeren om
  adminroller.

## Web-UI

- `https://bitvordr.kode15.app`, logo `kode15-app-logo.png`.
- Svelte 5 og TypeScript i frontend, Rust i backend (norm «stack»).
  `kode15.css` kopieres inn, og bare `--k15-*`-tokens brukes
  (norm «web-profil»). Brødsmuler som standard.
- Tre faner, med antall i undertittelen:
  1. **Drengir:** én sammenleggbar gruppe per drengr.
  2. **Tjenester:** én sammenleggbar gruppe per tjeneste.
  3. **Navn og ny hemmelighet:** en ryddig liste over alle navn, og
     skjemaet for å legge inn.
- Toppen har «Logg inn» og «Logg ut» (gjennom Kontakter) til høyre.
  Brødsmulene begynner med gaffelen: to veier hit, fra kode15.no og
  kode15.app (samme løsning som i Kontakter).
- Hvert par vises på én rad med fullt navn og den lesbare verdien, og to
  tilstander: *lagret i Bitwarden* og *levert til drengen* (dato).
  Ufullstendige par markeres gult. Signalskalaen i profilen gjenbrukes for
  helse, og gjenbruken føres inn i profilen.
- Skjemaet: «+ Ny» på en gruppe hopper til «Navn og ny hemmelighet» med
  drengen eller tjenesten utfylt. «+ Ny» på en rad fyller ut drengr,
  tjeneste, par og den lesbare verdien; da gjenstår bare den nye hemmelige
  verdien. Tjenesten velges fra en nedtrekksmeny eller skrives inn som ny. Typen
  velges med én knapp per par. Det ferdige navnet vises mens det bygges.
  Det lesbare navnet er synlig tekst; verdien er et tomt, maskert felt
  uten autofyll og stavekontroll, som tømmes etter lagring. Lagring legger
  verdien bare i Bitwarden. «Installer på Raven» på raden leverer den.
- Komponenter som mangler i `webprofil-kode15` (sammenleggbar gruppe,
  tett tabell, statusmerke, skrivefelt) legges inn i profilen, ikke lokalt.
- Tekst etter skrivestilen: «Lim inn verdien.», «Lagret. Verdien kan ikke
  vises igjen.», «Ufullstendig par: mangler TOKEN-VALUE.»
- PC først, men lesbar på mobil.

## Tilgang

- **Nå (Jørn 15.12.2026):** én åpen side, `bitvordr.kode15.app` gjennom
  `rutr-gateway`. Tailscale Serve på 8447 og lytteren uten innlogging er
  tatt bort.
  - **Lesing er åpen for alle** og viser det samme som før: navn, lesbare
    verdier, datoer, reserver og leveringsstatus (Jørn 12.12.2026,
    Kerckhoffs: alt rundt låsen er åpent, bare verdiene er nøkkelen).
  - **Lagring og levering** krever innlogging gjennom Kontakter. Personen
    må ha rettigheten `bitvordr:skriv` og være logget inn med passkey:
    «registrert enhet og kode, ikke bare SMS» (Jørn 11.12.2026). Bitvordr
    spør Kontakter på nytt før hvert skrivende kall.
  - Uten dette er handlingene grået ut, og hover sier hvorfor: ikke
    innlogget, mangler rettigheten, eller logget inn med kode på SMS.
  - Rettigheten ligger i rollen «Jørn impersonated» (Jørn 15.12.2026).
    Super admin bestemmer hvilke roller som har den. Rollen «Super
    admin» i Kontakter har faste rettigheter og kan ikke få den, så den
    gir ikke skriving her.
- **Hvem som skal ha tilgang (Jørn 15.12.2026):** super admin,
  firma-admin bare i KODE15, og nye adminroller som «kontakt-admin». I
  dag har bare rollen «Jørn impersonated» rettigheten. Kontakter kan ikke
  gi den til de faste rollene og skiller ikke rettigheter på firma, så
  det venter på svar fra Kontakter
  (`kontakter/handover/2026-12-15-peker-fra-rutr-gateway-admin-roller-og-bitvordr.md`).
- **Avvik fra 11.12.2026, til vurdering:** da var planen at levering til
  en drengr skulle gå som bestilling (norm «bestilling») eller holdes
  over Tailscale. Nå følger «Installer på Raven» lagringen ut på åpent
  web, bak samme innlogging. Sikkerhetssjefen har fått peker
  (`sikkerhetssjef/handover/2026-12-15-peker-fra-rutr-gateway-bitvordr-skriving-med-innlogging.md`).
- **Ikke gjort:** tildeling av rollen som gir `bitvordr:skriv`, logges i
  Kontakter, men varsles ikke til Sikkerhetssjefen ennå.

## Etapper

### Etappe 0 — avklaring (Chat 0, 11.12.2026)

- [x] Repo `KODE15AS/bitvordr` opprettet av Jørn og klonet til
      `~/dev/bitvordr` på raven
- [x] Oppstartsdokumentet gjennomgått med MythBusters, beslutningene over
      avklart
- [x] Pekere til `raven-platform` og `nokkel` om felles innlogging
- [x] «Prosjekt Bitvordr» laget i Secrets Manager av Jørn (11.12.2026).
      Prosjekt-ID og maskinkontoens tilgang til prosjektet sjekkes i
      etappe 1.
- [x] Nytt tilgangstoken til «Raven API» laget av Jørn direkte i Bitwarden
      og overført med hent-flyten (Chat 1). Det er ikke kompromittert og
      brukes permanent.
- [x] Det lekkede tokenet og alle kompromitterte hemmeligheter slettet i
      Bitwarden, og token-fila slettet i Dropbox (Jørn 11.12.2026)

### Etappe 1 — grunnmur

- [x] README med `## Lenker`, `AGENTS.md`, `compose.yaml`, `.env.example`
      (Chat 1)
- [x] Rust-backend mot Secrets Manager (Chat 1). Bygget og prøvd mot
      prøvelageret.
- [x] Tokenet levert etter hemmelighet-inn-flyten, og backenden prøvd mot
      «Prosjekt Bitvordr»: lesing og skriving virker (Chat 1). Prøveparet
      `bitvordr/prove/SECRET-NAME` og `SECRET-VALUE` blir liggende til
      alt er på plass, og slettes da av Jørn.
- [x] Liste navn, lage par, regelen «nyeste gjelder» (Chat 1)
- [x] Svelte-flate med de tre fanene (Chat 1)
- [x] `tailscale serve` på 8447 til `127.0.0.1:8502` (Chat 1)
- [x] Lesende port for gatewayen på `10.5.0.22:8505`, prøvd fra
      `web-gateway` (Chat 1)
- [x] `bitvordr.kode15.app` i lesemodus, levert av Sikkerhetssjefen
      (`2026-12-11-peker-fra-sikkerhetssjef.md`) og verifisert (Chat 1)
- [x] Bitvordr i Drengr-menyen på startsiden kode15.app (KODE15AS
      `6c65cbe`)
- [x] Flaten etter Jørns testrapport 12.12.2026 (Chat 1): nye forsidetekster
      med «Les mer», «+ Ny» fyller ut skjemaet, «Installer på Raven»,
      nedtrekksmeny for tjeneste, «Prøvd» fjernet
- [x] Åpent web identisk med Tailscale-visningen, handlingene låst og
      «Åpne full modus» når nettleseren når tailnettet (Jørn 12.12.2026)
- [x] Før skrivemodus flyttes ut av Tailscale (etappe 5): meldt fra til
      Sikkerhetssjefen 15.12.2026 med peker (se Tilgang). Vurderingen
      deres står igjen
- [x] Innlogging gjennom Kontakter for lagring og levering, og
      `bitvordr.kode15.app` som eneste vei inn (agenten i rutr-gateway,
      Jørn 15.12.2026). Tailscale Serve 8447 og port 8502 er borte

### Etappe 2 — levering

- [x] Leveringsbestilling: «Lever» i UI-et (og `POST api/lever`) skriver en
      ordre (navn og drengr, aldri verdi) i en kø Bitvordr eier (Chat 1)
- [x] Leveringsskript på verten (`leverer/leverer.py`): henter verdiene
      over Unix-socketen `run/leverer.sock` og skriver
      `~/dev/<drengr>/secrets/<service>/<TYPE>` atomisk med 600 (Chat 1).
      Prøvd mot Bitwarden med prøveparet levert til `bitvordr`.
- [x] Systemtjenesten `bitvordr-leverer` installert og aktiv (Jørn,
      11.12.2026)
- [ ] Filrettigheter som fungerer når drengen kjører som en annen bruker
      enn `cadify`, uten å åpne filene for andre
- [x] Tilstanden *levert* (dato) i oversikten, og gult når en nyere
      versjon i Bitwarden ikke er levert (Chat 1)
- [x] ~~Prøving mot tjenesten etter levering~~ Strøket av Jørn
      12.12.2026. Hver flytting ble i stedet prøvd for hånd mot tjenesten.
- [x] Første drengr flyttet fra `.env` til `secrets/`: `kontakter`
      11.12.2026 (Chat 1)
- [x] Alle drengir flyttet i runde 1–4, etter
      `2026-12-11-kartlegging-hemmeligheter.md` (Chat 1, 11.–12.12.2026).
      Oppryddingen for Jørn står åpen der.
- [ ] Journalføring av levering og prøving (navn og kvittering)

### Etappe 3 — agentveien

- [x] Agenten bestiller, mennesket legger inn: registeret og
      `scripts/bestill.py` (agenten i rutr-gateway, 15.12.2026)
- [x] Veiviseren i Kontakter med omstart, helsesjekk, tilbakerulling og
      angring. Prøvd ende til ende mot prøvelageret med en prøvecontainer:
      ny, bytte, angring og tilbakerulling (15.12.2026)
- [ ] Jørn prøver veiviseren mot Bitwarden med prøveparet
      `bitvordr/prove/SECRET-NAME`
- [ ] Skjemaet under «Navn og ny hemmelighet» tas bort når veiviseren har
      vært i bruk en stund (Jørn avgjør)
- [ ] Bestilling og bytte journalføres (norm «journalføring»)
- [ ] API eller MCP for agenter: lage, levere, liste navn
- [ ] Databaseeksempelet med `postgres` gjennomført ende til ende

### Etappe 4 — pensjonering og norm

- [ ] Drengen `bitwarden` slettet (repo, containere, volum) som bestilling
- [ ] Pekere til den gamle drengen fjernet i `raven-monitor`,
      `web-gateway` og `sikkerhetssjef`
- [ ] Norm «kontoer» skrevet om i `raven-platform`

### Etappe 5 — felles innlogging

- [x] Koblet på Kontakter 15.12.2026: offentlig OIDC-klient `bitvordr`,
      rettigheten `bitvordr:skriv`, passkey kreves for å skrive
- [x] `bitvordr:skriv` lagt i rollen «Jørn impersonated» av agenten i
      rutr-gateway, bestemt av Jørn 15.12.2026
- [ ] Jørn prøver: logge inn med passkey, lagre et par og installere det
- [ ] Sikkerhetssjefen vurderer flyttingen (peker 15.12.2026)
- [ ] Levering som bestilling (norm «bestilling»), hvis Jørn fortsatt vil
      ha det når skrivingen står bak innlogging

## Tekniske valg (Chat 1, 11.12.2026)

- **SDK:** Bitwardens crate `bitwarden` 2.1.0 (repo `sdk-sm`, funksjonen
  `secrets`), låst med `=2.1.0`. `bitwarden-sm` 4.x ligger i
  `sdk-internal` og er ikke ment for bruk utenfra. Organisasjonen ligger
  på bitwarden.com (US), som er standarden i SDK-en.
- **«Nyeste gjelder» krever verdiene.** `list_by_project` gir bare id og
  navn. Opprettelsesdatoen kommer bare med `get_by_ids`, som også gir
  verdien. Hemmelige verdier nullstilles (`zeroize`) straks de er lest.
  Listen gjenbrukes i 60 sekunder.
- **Lytteren avgjør, ikke en header.** Port 8000 er den åpne siden, der
  rutene for å lagre og levere står bak innloggingen (`innlogging::vakt`).
  Port 8001 skriver uten innlogging og startes bare med prøvelageret
  (`LAGER=minne`); `sjekk.sh` stopper `LAGER` og port 8001 i
  `compose.yaml`. Ingenting hviler på `X-K15-Modus`.
- **Innloggingen bruker samme reqwest og rustls som Bitwardens SDK**, med
  rotsertifikatene fra systemet (`rustls-tls-native-roots`). Kontakter nås
  på den offentlige adressen fra containeren.
- **Økter i minnet.** En omstart av containeren logger alle ut.
- **Tokenet er en Compose-secret** fra `BWS_ACCESS_TOKEN` i `.env`, montert
  som `/run/secrets/bws_token`. Det synes ikke i `env` eller
  `docker inspect` (prøvd). Prisen er at containeren ikke kan ha
  `read_only`, for Compose kopierer slike secrets inn i containeren.
  Containeren kjører som 1000:1000 (samme som leveringsskriptet, for
  socketen i `run/`), uten Linux-rettigheter og med
  `no-new-privileges`.
- **Tilgang (Jørn 15.12.2026):** `bitvordr.kode15.app` gjennom
  `rutr-gateway` til 8000 på `10.5.0.22:8505`. Containeren står ikke på
  `drengr-nett`. Fra 11.12 til 15.12.2026 ga Tailscale skrivemodus (8447
  til 8001 på `127.0.0.1:8502`) og web lesemodus.
- **Bitvordrs eget token** er nytt, laget direkte i Bitwarden og overført
  med `hent.py` (Jørn 11.12.2026). Det brukes permanent.

## Åpne spørsmål

- Hvordan leveres hemmeligheter til drenger på Ravto?
- Når en agent selv får en verdi fra et API (for eksempel et token som
  lages ved et kall), må den gi verdien videre til Bitvordr uten å skrive
  den ut. Hvordan det håndheves, er ikke avklart.
- «Agenten kan aldri lese» håndheves ikke av rettigheter: leverte filer og
  `.env` eies av `cadify`, samme bruker som agentene kjører som (norm
  «bestilling»: kapabilitet, ikke konvensjon).
- Sammenleggbar gruppe, tett tabell, statusmerke og skrivefelt ligger
  foreløpig i `frontend/src/stil.css` og skal inn i `webprofil-kode15`.
- Laging og rotasjon skal journalføres (norm «journalføring»), med navn og
  kvittering, aldri verdi.

## Hendelser

### 19.12.2026: feil hemmelighet levert til blogeditor

Jørn skulle levere `shared/opper` til `blogeditor`. Feltet for drengr var
fri tekst, det gjorde tabellen bredere enn kortet, og knappen havnet
delvis utenfor. Kl. 15.34 ble `shared/opper-management` levert i stedet
(raden under). Filene ligger i `blogeditor/secrets/opper-management/`,
som ikke er montert i containeren. Oppdaget av agenten i `rutr-gateway`
samme time, i leveringsloggen.

Rettet i flaten samme dag (`ParRad.svelte`, `navn.ts`): meny i stedet for
fri tekst, med den bestilte drengen valgt på forhånd, navnet på
hemmeligheten over menyen, knappen «Installer hos <drengr>», «Avbryt»,
og en advarsel når registeret ikke nevner drengen. Menyen står over
knappene, så raden ikke blir bredere.

Ryddet samme dag etter klarsignal fra Jørn: filene i
`blogeditor/secrets/opper-management/` er slettet, og oppføringen er tatt
ut av `data/tilstand.json` (Bitvordr stoppet mens fila ble rettet, for
tilstanden holdes i minnet). Nøkkelen var aldri montert i en container.

Åpent: Bitvordr kan ikke trekke tilbake en levering. Det ble gjort for
hånd her.

- **11.12.2026:** oppstartsdokumentet (Dropbox) inneholdt det gyldige
  tilgangstokenet til maskinkontoen «Raven API». Det ble skrevet ut i
  Chat 0. Tokenet regnes som lekket og må tilbakekalles og byttes. Lenken
  skal slettes. Jørn besluttet samme dag at byttet tas når Bitvordr er i
  drift. Til da er risikoen akseptert, og det lekkede tokenet brukes i
  utviklingen.
- **11.12.2026 (Chat 1):** Jørn laget et nytt token direkte i Bitwarden og
  overførte det med hent-flyten. Det lekkede tokenet er ikke i bruk på
  raven.
