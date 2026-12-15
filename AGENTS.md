# AGENTS.md — bitvordr

## Slik jobber vi på RAVEN

Fasit er **RAVEN-normene** i `/home/cadify/dev/raven-platform/README.md`,
seksjonen `## RAVEN-normer`. Les dem i kilden ved chat-start og før
beslutninger de berører, så det alltid er siste versjon som gjelder.

Normene skal **aldri kopieres inn her**, heller ikke som sammendrag. Denne
fila inneholder bare det som er spesifikt for bitvordr, og peker til
normene ved navn (for eksempel norm «kontoer»).

## Denne tjenesten

Start med `handover/HANDOVER.md` (målbildet) og den nyeste daterte
handoveren i `handover/` (tilstanden).

- **Bygg og start:** `docker compose up -d --build`
- **Sjekk:** `bash sjekk.sh`. Den skal være grønn før noe committes.
- **Prøveutgave:** `compose.prove.yaml` (prøvelager i minnet, port 8503 og 8504).

## Hva som hører hjemme i Bitvordr

Bare hemmeligheter som krysser grensen ut av plattformen: eksterne
tjenester, webhooks inn utenfra, innlogging på utstyr og nett som mennesker
bruker, og databasepassord så lenge `postgres` og `mariadb` er felles
drenger. Ikke tokens mellom drenger (Øst-Vest), signeringsnøkler eller
hemmeligheter mellom containerne i én drengr. Legg ikke inn nye slike;
de som finnes, fases ut etter norm «kontoer».

## Registeret og bestillinger

- Hvert par har en beskrivelse i `register/<consumer>/<service>/<PAR>.json`:
  hva det brukes til, og hvor verdien kommer fra. Aldri verdier.
- Trenger en drengr en ny hemmelighet, eller må en byttes, bestiller
  agenten den med `scripts/bestill.py` (se README) og committer fila. Da
  står den under «Venter på deg» i veiviseren
  (https://kontakter.kode15.app/#/tilgang/hemmeligheter), og et menneske
  legger inn verdien. Agenten ser eller håndterer aldri verdien.
- Veiviseren ligger i `kontakter` og kaller API-et her fra nettleseren.
  Endres API-et, endres `kontakter/frontend/src/lib/bitvordr.ts` samtidig.

## Hemmeligheter

- Skriv aldri ut tokenet eller en verdi: ikke `cat .env`, ikke
  `docker exec … cat /run/secrets/…`, ikke i logger, prøver eller
  commit-meldinger. Bare navn, lengder og svarkoder.
- Bitvordrs eget token (Bitwarden → maskinkonto Raven API) kan ikke
  leveres av Bitvordr selv. Det kommer bare inn med
  `raven-platform/ops/hemmelighet-inn/hent.py`, aldri limt inn i chatten.
- Lageret skal bare kunne liste og lage. Legg ikke inn kall som overskriver
  eller sletter (`sjekk.sh` stopper det).
- Rør ikke den gamle drengen `bitwarden` før etappe 4.
- Leveringsskriptet skriver bare navn, mottaker og utfall. Les aldri
  leverte filer under `secrets/` (sjekk lengde og rettigheter med `stat`).
- `run/` og `data/` er utelatt fra Git og har 700.

## Websiden

- **Relative adresser.** Skriv `api/oversikt`, ikke `/api/oversikt`.
- **Web-profilen:** `web/kode15.css` er en kopi av fasiten i
  `raven-platform/webprofil-kode15/` og endres ikke her. Egen CSS bruker
  bare `--k15-*`.
