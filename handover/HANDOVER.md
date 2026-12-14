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
9. **Tilgang:** offentlig lesing, all skriving over Tailscale inntil felles
   innlogging er i drift (se Tilgang).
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
- Drengen tar en ny verdi i bruk først når den startes på nytt. Flaten sier
  fra om det når leveringen er ferdig. Hemmeligheten prøves ikke mot
  tjenesten (strøket 12.12.2026, kolonnen «Prøvd» er fjernet).

## Web-UI

- `https://bitvordr.kode15.app`, logo `kode15-app-logo.png`.
- Svelte 5 og TypeScript i frontend, Rust i backend (norm «stack»).
  `kode15.css` kopieres inn, og bare `--k15-*`-tokens brukes
  (norm «web-profil»). Brødsmuler som standard.
- Tre faner, med antall i undertittelen:
  1. **Drengir:** én sammenleggbar gruppe per drengr.
  2. **Tjenester:** én sammenleggbar gruppe per tjeneste.
  3. **Navn og ny hemmelighet:** en ryddig liste over alle navn, og
     skjemaet for å legge inn. I lesemodus heter fanen «Navn» og viser
     bare listen.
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

- **Nå:** lesemodus på web i `web-gateway` (bare GET/HEAD, headeren
  `X-K15-Modus: les` skjuler knappene). Offentlig visning er identisk
  med visningen over Tailscale: navn, lesbare verdier, datoer, reserver
  og leveringsstatus (besluttet av Jørn 12.12.2026, Kerckhoffs: alt
  rundt låsen er åpent, bare verdiene er nøkkelen). Handlingene er grået
  ut med forklaringen «Handlinger i Bitvordr er bare tilgjengelige over
  Tailscale.» «Åpne full modus» blir aktiv når nettleseren når
  `BITVORDR_FULL_URL`, altså når den er på tailnettet. All skriving og
  levering over Tailscale; den lesende lytteren har ikke rutene.
- **Senere:** felles innlogging gjennom `nokkel`, rollen «super admin» fra
  `kontakter`. Da gjelder:
  - Skriving fra offentlig URL krever registrert enhet og kode, ikke bare
    SMS.
  - Levering til en drengr går som bestilling (norm «bestilling»), eller
    holdes over Tailscale.
  - Tildeling av «super admin» i `kontakter` logges og varsles til
    Sikkerhetssjefen.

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
- [ ] Før skrivemodus flyttes ut av Tailscale (etappe 5): meld fra til
      Sikkerhetssjefen, som vurderer lesemodus-blokken på nytt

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

- [ ] API eller MCP for agenter: lage, levere, liste navn
- [ ] Databaseeksempelet med `postgres` gjennomført ende til ende

### Etappe 4 — pensjonering og norm

- [ ] Drengen `bitwarden` slettet (repo, containere, volum) som bestilling
- [ ] Pekere til den gamle drengen fjernet i `raven-monitor`,
      `web-gateway` og `sikkerhetssjef`
- [ ] Norm «kontoer» skrevet om i `raven-platform`

### Etappe 5 — felles innlogging

- [ ] Kobles på når normen og `nokkel` er klare

## Tekniske valg (Chat 1, 11.12.2026)

- **SDK:** Bitwardens crate `bitwarden` 2.1.0 (repo `sdk-sm`, funksjonen
  `secrets`), låst med `=2.1.0`. `bitwarden-sm` 4.x ligger i
  `sdk-internal` og er ikke ment for bruk utenfra. Organisasjonen ligger
  på bitwarden.com (US), som er standarden i SDK-en.
- **«Nyeste gjelder» krever verdiene.** `list_by_project` gir bare id og
  navn. Opprettelsesdatoen kommer bare med `get_by_ids`, som også gir
  verdien. Hemmelige verdier nullstilles (`zeroize`) straks de er lest.
  Listen gjenbrukes i 60 sekunder.
- **To lyttere i stedet for en header.** Port 8000 gir den samme
  oversikten, men har ikke rutene for å lagre og levere (12.12.2026; før
  det bare strukturen). Port 8001 gir alt og publiseres bare på
  `127.0.0.1:8502`. Lesemodusen hviler ikke på `X-K15-Modus`.
- **Tokenet er en Compose-secret** fra `BWS_ACCESS_TOKEN` i `.env`, montert
  som `/run/secrets/bws_token`. Det synes ikke i `env` eller
  `docker inspect` (prøvd). Prisen er at containeren ikke kan ha
  `read_only`, for Compose kopierer slike secrets inn i containeren.
  Containeren kjører som 1000:1000 (samme som leveringsskriptet, for
  socketen i `run/`), uten Linux-rettigheter og med
  `no-new-privileges`.
- **Tilgang inntil felles innlogging (Jørn 11.12.2026):** Tailscale gir
  skrivemodus (8447 til 8001 på `127.0.0.1:8502`), web gir lesemodus
  (`bitvordr.kode15.app` gjennom `web-gateway` til 8000 på
  `10.5.0.22:8505`, raven-monitor-mønsteret). Containeren står ikke på
  `drengr-nett`.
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

- **11.12.2026:** oppstartsdokumentet (Dropbox) inneholdt det gyldige
  tilgangstokenet til maskinkontoen «Raven API». Det ble skrevet ut i
  Chat 0. Tokenet regnes som lekket og må tilbakekalles og byttes. Lenken
  skal slettes. Jørn besluttet samme dag at byttet tas når Bitvordr er i
  drift. Til da er risikoen akseptert, og det lekkede tokenet brukes i
  utviklingen.
- **11.12.2026 (Chat 1):** Jørn laget et nytt token direkte i Bitwarden og
  overførte det med hent-flyten. Det lekkede tokenet er ikke i bruk på
  raven.
