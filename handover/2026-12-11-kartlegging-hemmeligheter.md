# Kartlegging: alle hemmeligheter som skal inn i Bitvordr (11.12.2026)

Levende liste. Oppdateres hver gang en drengr er flyttet. Kun navn på
nøkler, aldri verdier. Kilde: `.env`-filer, `secrets/`, `certs/` og
`~/.config/` på raven.

Huk av en drengr når hemmelighetene ligger i Bitwarden, er levert som filer
til `secrets/`, drengen leser dem derfra, og linjene er fjernet fra `.env`.

## Flyttes inn i Bitvordr

### Runde 1: GatewayAPI-trioen

- [x] **kontakter**: postgres (`DATABASE_URL`), gatewayapi (`GATEWAYAPI_TOKEN`), intern (`TJENESTE_TOKEN`).
      Flyttet 11.12.2026 (kontakter `e2b298e`, `8e0f56b`): `kontakter/postgres/USER+PASS`,
      `kontakter/gatewayapi/TOKEN-*`, `kontakter/tjeneste/TOKEN-*`. Passordet er tatt ut av
      `DATABASE_URL` og settes inn fra fil. SMS ikke prøvesendt.
- [x] **nokkel**: gatewayapi (`GATEWAYAPI_TOKEN`), regnskapssjef (`REGNSKAPSSJEF_API_TOKEN`), hendelser (`HENDELSER_TOKEN`).
      Flyttet 11.12.2026 (nokkel `3ac0571`): `shared/gatewayapi`, `shared/regnskapssjef-nokkel`,
      `nokkel/hendelser`. Hendelser 200/401 og synk mot regnskapssjef prøvd. Jørn prøvde 11.12.2026: SMS kom, mobil registrert, port åpnet.
- [x] **kodelader**: nexi (`NEXI_SECRET_KEY`, `NEXI_CHECKOUT_KEY`), vipps (`VIPPS_CLIENT_ID`, `VIPPS_CLIENT_SECRET`, `VIPPS_SUBSCRIPTION_KEY`, `VIPPS_WEBHOOK_SECRET`), webhook (`WEBHOOK_AUTH`), gatewayapi (`GATEWAYAPI_TOKEN`).
      Flyttet 11.12.2026 (kodelader `4c0fd8b`): `kodelader/nexi` (API-KEY/API-SECRET),
      `kodelader/vipps` (API-KEY/API-SECRET), `kodelader/vipps-subscription`, `kodelader/vipps-webhook`,
      `kodelader/webhook`, `kodelader/ocpp`, `shared/gatewayapi`. Funnet underveis:
      `OCPP_STASJONER` har ladernes passord og er flyttet (CSMS i containeren `kodelader-csms`).
      Vipps-nøklene prøvd mot apitest (200). `.env` hadde 664, rettet til 600.

### Runde 2: økonomi og e-post

- [x] **regnskapssjef**: fiken (`FIKEN_API_TOKEN`), inexchange (`INEXCHANGE_API_KEY`, `INEXCHANGE_WEBHOOK_SECRET`), nokkel (`NOKKEL_API_TOKEN`).
      Flyttet 11.12.2026 (regnskapssjef `5a6a321`): `regnskapssjef/fiken`, `shared/regnskapssjef-nokkel`.
      Fiken-tokenet brukes av skriptene på verten (cron), som leser `secrets/` via `felles.env()`;
      bare nokkel-tokenet går inn i containeren. InExchange-nøklene er tomme, ingenting å flytte.
      Prøvd: Fiken 200, person-API 200/401, utføreren startet uten feil.
- [x] **epost**: imap/smtp (`EPOST_PASSORD_REGNSKAP`, `EPOST_PASSORD_FIKEN_API`).
      Flyttet 11.12.2026 (epost `e62bd89`): `epost/regnskap` og `epost/fiken-api` (USER/PASS).
      Passordene er også fjernet fra dubletten `app/.env`. Begge postboksene logger inn (200).

### Runde 3: studio-familien

- [x] **cadifai**: llm (`LLM_API_KEY`), github-app (`GITHUB_APP_ID` + `certs/cadifai-prosjektrepoer.pem`), `CDFY_TOKEN_SECRET`, `CDFY_SESJON_SECRET`, turn (`TURN_PASSORD`), opper (`OPPER_MANAGEMENT_KEY`).
      Flyttet 11.12.2026 (cadifai `23fe2b6`): `shared/opper`, `cadifai/github-app` (KEY-NAME/KEY-FILE),
      `cadifai/token`, `cadifai/sesjon`, `cadifai/turn` (USER/PASS), `shared/opper-management` (lagret, ikke levert:
      ingen kode bruker den ennå). Lobbyen leser `<NAVN>_FIL` og setter TURN-passordet inn i `ICE_SERVERS`;
      coturn leser passordet fra fil og kjører som 1000:1000. TURN-passordet ble rotert (det gamle havnet i
      en verktøyutskrift). Prøvd: GitHub-appen klar, sesjonsvarselet borte, TURN godtar nytt og avviser feil passord.
- [x] **studio**: llm (`LLM_API_KEY`), github-app (`GITHUB_APP_ID` + nøkkelfil), `K15S_TOKEN_SECRET`, turn (`TURN_PASSORD`), opper (`OPPER_MANAGEMENT_KEY`).
      Flyttet 11.12.2026 (studio `0571752`): `studio/opper` (egen nøkkel), `studio/github-app` (vaktmester),
      `studio/token`, `studio/turn`, `shared/opper-management`. Samme mønster som cadifai.
      Prøvd: vaktmesteren klar, TURN riktig/feil, Opper 200.
- [x] **studio15** (kontroll-server og proxy): PENSJONERT 11.12.2026 etter Jørns valg. Repoet var alt
      arkivert på GitHub. Hemmelighetene er arkivert i Bitwarden (`studio15/github-app`, `deploy-testelev`,
      `litellm`, `intern`, `mariadb`, `anthropic`, `llm-db`; kontrollert ved levering og sammenligning),
      containerne er tatt ned, og `.env`-filene og `~/.config/studio15/` er slettet. Peker til web-gateway
      (`99c6cb5`): wildcard-blokken for `*.studio15.cloud` og `on_demand_tls`-ask kan fjernes.
- [x] **studio15-light** (Slettet 15 des 2026 v Jørn): avviklet 07.11.2026. `.env` slettet 11.12.2026 uten arkiv (Jørns valg).
- [x] **ravnkodr**: github-app (`GITHUB_APP_ID`), opper (`secrets/opper_api_key`).
      Flyttet 11.12.2026 (ravnkodr `5f69eae`): `shared/opper` (samme nøkkel som `LLM_API_KEY` i cadifai)
      og `shared/github-kode15-raven-git` (KEY-NAME = App ID, KEY-FILE = nøkkelen; samme app som
      raven-platform). Prøvd: GitHub-token laget, Opper 200.

### Runde 4: infrastruktur

Ferdig 11.–12.12.2026. Alle er prøvd mot tjenesten etter flyttingen, og `.env` eller
filene under `~/.config/` er slettet eller strippet.

- [x] **raven-project-a, -c, -d** (Slettet 15 des 2026 v Jørn): `shared/zoo` (a `c80e815`, c `360ee91`, d `662b605`).
      Masskette eksporterer tokenet fra secret-fila foran `zoo`/`uvicorn`. Zoo `/user` 200.
- [x] **mariadb**: `mariadb/root` (`2840ab7`). `MARIADB_ROOT_PASSWORD_FILE`; `backup-db.sh`
      bruker `MYSQL_PWD` fra fila. Brukeren `studio15` i `.env` var bare init-verdi (arkivert som
      `studio15/mariadb`). Backup kjørt og grønn.
- [x] **wordpress-kode15-no**: `wordpress-kode15-no/mariadb` (`1050620`). Entrypoint leser fila som
      root og eksporterer; PHP kjører som www-data. erbium.no 200.
- [x] **elduro**: `elduro/mariadb` (`afda1b8`). URL-en er nå uten passord; `ELDURO_DB_PASSORD_FIL`.
- [x] **postgres**: `postgres/postgres` (`e4f9d69`). Entrypoint-innpakning (postgres leser
      passordet både som root og som postgres). `sjekk.sh` grønn med egen prøvepassordfil.
      `secrets/kontakter.env` slettet (lik `kontakter/postgres`).
- [x] **deploi-dns**: `deploi-dns/deploi` og `deploi-dns/webhook` (`b31706c`). Sync mot Deploi
      (14 domener) og webhook-signatur prøvd.
- [x] **mcp-import** (Slettet 15 des 2026 v Jørn): `mcp-import/inwx` (`e90cfe0`). INWX-innlogging 1000.
- [x] **fortigate**: `fortigate/admin`, `terraform`, `ui-les`, `tailscale` (`db13736`). Kjøreskriptet
      lagrer nye API-nøkler rett i Bitvordr (faller tilbake til `.env` hvis Bitvordr ikke svarer).
      Konfig via containeren, terraform-token og Tailscale-status prøvd.
- [x] **WifiOmada**: `wifiomada/omada`, `eap650`, `kode15-wifi` (`3810570`). Signal-arbeidet fra
      09.11 ble først committet som det var (`6ba5d67`, Jørns valg). Signal kjører som 1000:1000.
      Leveringen finner nå repo-mapper med store bokstaver (bitvordr `b127cd3`).
- [x] **raven-platform**: `shared/github-kode15-raven-git` levert, `mint-token.sh` leser fra
      `secrets/` (`0711e32`). Skriptet tok første installasjon (nå Ravnkodr, 1 repo); velger nå
      KODE15AS eller `GH_ORG` (37 repoer). Appen er installert i alle sju org-er (Jørn 12.12).

## Lærdom ved flytting

- Verdier i `.env` kan stå i anførselstegn. Compose fjerner dem, så de skal
  ikke med inn i Bitwarden. Passordet til `epost/regnskap` fikk dem med og
  ble rettet med en ny versjon 11.12.2026. Jørn slettet den gamle
  versjonen i Bitwarden samme dag.
- Sammenlign alltid leverte filer med verdien drengen faktisk brukte, og prøv
  innlogging mot tjenesten før `.env`-linjen regnes som ferdig.

## Delte hemmeligheter (lagres én gang, leveres til flere)

Om verdiene faktisk er like, sjekkes par for par.

- GatewayAPI: nokkel og kodelader har samme token. Kontakter har sitt eget
  (sjekket med hash 11.12.2026), og det er lagret for seg.
- Databasepassordet til kontakter lå også i `postgres/secrets/kontakter.env`.
  Slettet 11.12.2026; `ny-database.sh` sin fil skal flyttes til Bitvordr og slettes.
- ZOO: raven-project-a, -c, -d
- LiteLLM master og Anthropic: studio15 (kontroll-server, proxy), studio15-light
- LLM-nøkkel, TURN-passord, Opper: cadifai, studio (TURN også studio15-light)
- GitHub App-nøkler: cadifai, studio, studio15, studio15-light, ravnkodr, raven-platform

## Blir ikke i Bitvordr

- Vanlige innstillinger (`BASE_URL`, `SMS_SENDER`, porter, verter) blir i `.env`.
- `bitvordr/.env` (`BWS_ACCESS_TOKEN`) er Bitvordrs egen nøkkel inn i Bitwarden.

## Opprydding og avgjørelser for Jørn

- [ ] Slett gamle sikkerhetskopier med hemmeligheter: `kodelader/.env.bak-sandkasse-20260821-134816`
      (`~/.config/wifiomada.env.bak` slettet 12.12.2026, den var lik `.env`)
- [ ] Avklar dublett: `epost/app/.env` har samme nøkler som `epost/.env`
- [ ] `~/.config/github/token-kode15` er GitHub-PAT-en «Cursor access to kode15as every repo» på kontoen KODE15AS,
      ikke et Bitwarden-token. Pensjonert 19.12.2026: normen peker til `mint-token.sh`. Jørn lar den utløpe
      24.12.2026 (ukjent om den brukes på PC-en); fila på raven slettes etter det.
- [ ] `~/.config/github/token` er en GitHub-PAT for Cadify-org og `Watvedt/Tutorials` (utløper 2027-07-18), ikke et
      Bitwarden-token. Avklares senere: GitHub-appen i Cadify-org i stedet.
- [ ] Legg `age.key` for mariadb og postgres i Bitwarden som masterkopi utenfor raven (leveres ikke)
- [ ] Avgjør TLS-nøklene i `certs/` (studio, studio15-light, cadifai): fornye heller enn å lagre
- [ ] Avgjør EPP-kodene og STW-snapshotene i `~/.config/mcp/`: gyldige inn i Bitvordr, resten slettes
- [x] `~/.config/ravto-brukere/christer.txt`: midlertidig konto som slettes; følges ikke opp (Jørn 12.12.2026)
- [ ] Mariadb: databasen og brukeren `studio15` ligger fortsatt i instansen etter pensjoneringen
- [x] Tailscale: byttet til OAuth-klientene `fortigate/tailscale-les` og `fortigate/tailscale-acl`
      (12.12.2026, fortigate `19c41ae`, `ebfbb6f`), som ikke utløper. Prøvd: statusfanen og `/acl/validate`.
- [x] Den gamle API-nøkkelen `kEK3iQhY8a11CNTRL` er trukket tilbake (Jørn 12.12.2026, svarer 401).
      `fortigate/secrets/tailscale/` og reserveveien i koden er fjernet (fortigate `5f3a9e7`).
- [x] `fortigate/tailscale` (TOKEN-NAME/TOKEN-VALUE) slettet i Bitwarden (Jørn 12.12.2026)
- [x] `fortigate/tailscale-acl` beholdes med `devices:posture_attributes`: Policy File: Write kan
      uansett fjerne posture-kravene (Jørn 12.12.2026). `tailscale-les` beholdes med full lesing.
