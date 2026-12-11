# Handover 0 → 1: Bitvordr

Dato: 2026-12-11. Chat 0 («Bitvordr chat 0 etablere») ble ført fra
`raven-platform` fordi repoet ikke fantes da den startet. Chat 1 åpnes i
`~/dev/bitvordr` på raven og starter med «les handover».

Målbildet er `HANDOVER.md`. Denne fila er tilstanden.

## Hva Chat 0 gjorde

- Leste normene og fant ingen tidligere omtale av Bitvordr. Nærmest er
  «Vordr» i Gardr-arkitekturen, omtalt i
  `ravnkodr/docs/2026-12-04-gardr-og-ravnkodr.md`. Selve Gardr-dokumentet
  ligger ikke på raven.
- Vurderte den gamle drengen `bitwarden`: hvelvet er tomt (databasen er
  urørt siden 8.9.2026, ingen `.env`), panelet har ingen funksjon,
  web-hvelvet virker ikke uten HTTPS, og masterkopien etter norm «kontoer»
  har hele tiden vært Jørns personlige Bitwarden-konto. Jørn ga
  innsigelsene rett, og Bitvordr bygges fra bunnen.
- Klonet `KODE15AS/bitvordr` til `~/dev/bitvordr`.
- Kjørte MythBusters på Jørns oppstartsdokument (Rev 0). Konklusjon:
  Plausible. Beslutningene står i `HANDOVER.md`.
- Skrev pekere om felles innlogging til `raven-platform` og `nokkel`
  (pushet, commit `588190a` og `0c36fb2`).

## Tilstand

- Repoet har bare `README.md` (fra GitHub) og `handover/`. Ingen kode,
  ingen container, ingen `.env`.
- «Prosjekt Bitvordr» finnes i Secrets Manager. Prosjekt-ID og at
  maskinkontoen «Raven API» har tilgang til det, er ikke sjekket.
- Tilgangstokenet ligger ikke på raven. Det skal inn etter
  hemmelighet-inn-flyten (norm «kontoer»), ikke limes inn i chatten.
- Tokenet er lekket (se Hendelser i `HANDOVER.md`). Jørn bytter det når
  Bitvordr er i drift.
- Den gamle drengen `bitwarden` kjører fortsatt (`kode15-vaultwarden`,
  `kode15-bitwarden-admin`). Ikke rør den før etappe 4.

## Neste steg (etappe 1)

1. Les `HANDOVER.md`, så README-ene til `kontakter` og `nokkel` som
   mønster for Rust og Svelte, og `webprofil-kode15/kode15-profil.md`.
2. Velg Rust-SDK for Secrets Manager, og prøv den mot prosjektet med
   tokenet fra `.env`, uten å skrive ut verdier.
3. Lag grunnmuren: README med `## Lenker`, `AGENTS.md`, `compose.yaml`,
   `.env.example`, Rust-backend, Svelte-flate.

## Feller

- Oppstartsdokumentet har to navneformer. Bare
  `<consumer>/<service>/<TYPE>` gjelder; `__`-formen var en skrivefeil, og
  prefikset `drengr-` er strøket.
- Oppstartsdokumentet foreslår miljøvariabler og uthenting i UI-et. Begge
  er forkastet.
- Dokumentet med tokenet skal ikke hentes igjen.
