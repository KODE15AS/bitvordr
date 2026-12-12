# Handover 1 → 2: Bitvordr

Dato: 2026-12-12. Chat 1 gikk over 11. og 12. desember. Chat 2 åpnes i
`~/dev/bitvordr` på raven og starter med «les handover».

Målbildet er `HANDOVER.md`. Denne fila er tilstanden.

## Hva Chat 1 gjorde

- Bygde etappe 1 og 2: Rust-backend mot Secrets Manager, Svelte-flaten,
  to lyttere (8000 les, 8001 full), leveringskøen og leveringsskriptet
  `bitvordr-leverer` på verten.
- Flyttet alle drengir inn i Bitvordr i fire runder, etter
  `2026-12-11-kartlegging-hemmeligheter.md`. Hver flytting ble prøvd mot
  tjenesten, og `.env`-linjene og filene under `~/.config/` ble fjernet.
  Underveis:
  - `bitvordr-leverer` finner repoer med store bokstaver (`WifiOmada`).
  - `raven-platform/ops/github-app-token/mint-token.sh` velger
    installasjonen etter organisasjon (`KODE15AS`, eller `GH_ORG`).
  - FortiGate bruker to Tailscale OAuth-klienter (`tailscale-les`,
    `tailscale-acl`) som ikke utløper. Den gamle API-nøkkelen er slettet.
- Gjennomførte Jørns testrapport (12.12.2026):
  - forsiden har nye tekster og tre kort med popup, som åpnes ved klikk
    hvor som helst på kortet og har hover som `k15-rute`;
  - «+ Ny» på grupper og rader hopper til «Navn og ny hemmelighet» med det
    som er kjent ferdig utfylt;
  - «Roter» er erstattet av «+ Ny», «Lever» heter «Installer på Raven»;
  - tjenesten velges fra en nedtrekksmeny;
  - kolonnen «Prøvd» er fjernet.
- Gjorde åpent web (`bitvordr.kode15.app`) identisk med Tailscale-visningen,
  etter Jørns beslutning. Handlingene er grået ut med en forklaring, og
  «Åpne full modus» blir aktiv når nettleseren når tailnettet.
- Kort 03 har fått avsnittet «Fremtidens nøkler blir en strømmetjeneste
  for serienøkler», skrevet som neste steg og ikke som noe som finnes.

## Tilstand

- Bitvordr er i drift. `sjekk.sh` er grønn, alt er pushet til `main`.
- Tailscale (full): `https://cadify104raven.tail14de1b.ts.net:8447/`.
  Åpent web (les): `https://bitvordr.kode15.app`.
- Om lag 100 navn i «Prosjekt Bitvordr».
- Den gamle drengen `bitwarden` kjører fortsatt. Ikke rør den før etappe 4.

## Slik virker knappene (forklart for Jørn)

- **Lagre** legger verdien i Bitwarden og ingen andre steder.
- **Installer på Raven** skriver fila `secrets/<tjeneste>/<TYPE>` hos
  drengen. Beskjeden «Levert. Start <drengr> på nytt for å ta den i bruk.»
  kommer når merket blir «Levert».
- Drengen tar den nye verdien i bruk først når den startes på nytt
  (`docker compose up -d --force-recreate`). Skript på verten leser fila
  ved neste kjøring.

## Neste steg

1. Første ekte «Installer på Raven» etter endringene: sjekk at beskjeden
   «Levert. Start … på nytt» kommer. Prøveutgaven har ingen levering, så
   den er ikke sett.
2. Sjekk «Åpne full modus» grå med «Krever Tailscale», for eksempel fra
   mobilen med Tailscale av.
3. Oppryddingen for Jørn i kartleggingen (gamle `.env.bak`, `age.key`,
   TLS-nøkler, EPP-koder, `studio15` i mariadb).
4. Etappe 2 som står åpent: filrettigheter for drenger som kjører som en
   annen bruker enn `cadify`, og journalføring av levering.
5. Etappe 3 (API eller MCP for agenter) og etappe 4 (pensjonere
   `bitwarden`).

## Feller

- Prøveutgaven skal startes med eget prosjektnavn:
  `docker compose -f compose.prove.yaml -p bitvordr-prove up -d --build`.
  Uten `-p` deler den prosjekt og nettverk med den ekte containeren.
- Chrome uten skjerm oppgir at den mangler mus (`hover: none`), så hover
  vises ikke på skjermbilder uten at reglene tvinges på.
- Bitvordr kan ikke slette. Gamle eller trukne hemmeligheter slettes av
  Jørn i Bitwarden-hvelvet, med eksakt navn og ID fra agenten.
- Tekster på den åpne siden skal tåle en MythBusters (norm «mythbusters»):
  beskriv det som finnes i nåtid, og det som kommer, som neste steg.
