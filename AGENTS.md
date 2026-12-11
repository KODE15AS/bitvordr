# AGENTS.md — bitvordr

Fasit for hvordan vi jobber er RAVEN-normene i `KODE15AS/raven-platform`
(README «RAVEN-normer»). Følg dem; ikke gjenta dem her.

## Denne tjenesten

Start med `handover/HANDOVER.md` (målbildet) og den nyeste daterte
handoveren i `handover/` (tilstanden).

- **Bygg og start:** `docker compose up -d --build`
- **Sjekk:** `bash sjekk.sh`. Den skal være grønn før noe committes.
- **Prøveutgave:** `compose.prove.yaml` (prøvelager i minnet, port 8503 og 8504).

## Hemmeligheter

- Skriv aldri ut tokenet eller en verdi: ikke `cat .env`, ikke
  `docker exec … cat /run/secrets/…`, ikke i logger, prøver eller
  commit-meldinger. Bare navn, lengder og svarkoder.
- Tokenet kommer bare inn med `hent.py` (norm «kontoer»), aldri limt inn i
  chatten.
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
