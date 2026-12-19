# Handover 2 → 3: Bitvordr

Dato: 2026-12-19. Chat 2 er samme chat som skrev handover 1 → 2, og
fortsatte 14. og 19.12. Andre chatter har i samme tidsrom bygget
innloggingen gjennom Kontakter og veiviseren (15.12); de står i
`README.md` og i Git-loggen, ikke her.

## Hva Chat 2 gjorde

- **Bare hemmeligheter som krysser grensen ut (14.12).** Ingen tokens
  mellom drenger, ingen signeringsnøkler, ingen hemmeligheter inne i én
  drengr. Databasepassordene blir til `postgres` og `mariadb` ikke lenger
  er felles drenger. Står i norm «kontoer» og «rutr»
  (`raven-platform/README.md`), i `AGENTS.md`, i beslutning 11 i
  `HANDOVER.md` og i kort 03 på siden. Prompt for utfasingen ble gitt til
  `rutr-gateway`, som har laget `X-Rutr-Drengr`.
- **`token-kode15` slettet (19.12).** Det var en PAT som skulle utløpe
  24.12. Jørn slettet den på GitHub (svarer 401), og fila ble makulert.
  Agentene bruker GitHub-appen (`raven-platform/ops/github-app-token/mint-token.sh`)
  og SSH. Står i `raven-platform/docs/kontoer/github.md` og i
  `2026-12-11-kartlegging-hemmeligheter.md`.
- **`shared/blogeditor-wordpress` avlyst (19.12).** Den gikk bare mellom
  Blogeditor og WordPress. WordPress kjenner i stedet igjen Blogeditor på
  `X-Rutr-Drengr` fra rutr-gateway. `rutr-gateway`, `wordpress-kode15-no`
  og `blogeditor` har gjort sin del, og skriving til kode15.no er prøvd.
  Merknad i `2026-12-15-peker-fra-blogeditor-opper-og-wordpress.md`.
- **Tabellen (19.12, Jørns skjermbilde).** Kolonnene er Navn (hele navnet),
  Beskrivelse (den lesbare verdien) og Status (lagret og levert i én
  kolonne). «Installer på Raven» og «+ Ny» står over hverandre. Faste
  bredder holder kolonnene på linje i alle gruppene. På mobil står
  beskrivelsen under navnet.

## Tilstand

- Bitvordr er i drift på `https://bitvordr.kode15.app`. `sjekk.sh` er
  grønn, alt er pushet til `main`.
- Lagring og levering krever innlogging gjennom Kontakter med passkey og
  `bitvordr:skriv`. Tailscale Serve på 8447 er borte (15.12).
- Den gamle drengen `bitwarden` kjører fortsatt. Ikke rør den før etappe 4.

## Neste steg

1. Mobil: knappene i tabellen nås bare ved å rulle sidelengs i gruppen.
   Jørn har fått tilbud om å legge dem under raden.
2. Utfasingen av interne hemmeligheter etter norm «kontoer», én forbindelse
   om gangen når erstatningen virker. Pekere til de andre drengene gis
   senere (Jørn 14.12).
3. Peker til `blogeditor`: prøvepassordene i
   `secrets/prove-wordpress-admin/` er 644 i en mappe med 755. Lokale
   prøvepassord, ikke plattformhemmeligheter.
4. Det som står åpent fra handover 1 → 2: oppryddingen i kartleggingen,
   etappe 2 (filrettigheter for drenger som ikke kjører som `cadify`),
   etappe 3 og 4.

## Feller

- En bestilling fra en annen drengr kan være skrevet før en norm ble endret.
  Sjekk at den hører hjemme i Bitvordr (`AGENTS.md`) før Jørn får stegene.
- Prøveutgaven starter med tomt lager. Legg inn prøvepar på `8503`
  (`api/lagre` med `X-Bitvordr: 1` og `Origin`) før skjermbilder.
- Hver gruppe er sin egen `<table>`. Kolonnebredder må settes fast
  (`table-layout: fixed`), ellers står de ulikt fra gruppe til gruppe.
- Søk aldri i gamle chatlogger etter navnet på et token: treffet kan
  skrive ut verdien (skjedde 19.12 med `token-kode15`).
