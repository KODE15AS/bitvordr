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
- [ ] **studio15/kontroll-server** (trolig erstattet av KODE15.studio: studio15.cloud sender til kode15.studio, ingen logg på tre døgn; venter på Jørn): github-app (`~/.config/studio15/github-app.pem`, `deploy-keys/`), litellm (`LITELLM_MASTER_KEY`), `INTERN_NOKKEL`, database (`DB_PASSORD`)
- [ ] **studio15/proxy** (samme som over): anthropic (`ANTHROPIC_API_KEY`), litellm (`LITELLM_MASTER_KEY`), database (`LLM_DB_PASSORD`)
- [ ] **studio15-light** (AVVIKLET 07.11.2026, flyttes ikke; se opprydding): anthropic (`ANTHROPIC_API_KEY`), litellm (`LITELLM_MASTER_KEY`), github-app (`GITHUB_APP_ID` + nøkkelfil), `S15L_TOKEN_SECRET`, turn (`TURN_PASSORD`)
- [x] **ravnkodr**: github-app (`GITHUB_APP_ID`), opper (`secrets/opper_api_key`).
      Flyttet 11.12.2026 (ravnkodr `5f69eae`): `shared/opper` (samme nøkkel som `LLM_API_KEY` i cadifai)
      og `shared/github-kode15-raven-git` (KEY-NAME = App ID, KEY-FILE = nøkkelen; samme app som
      raven-platform). Prøvd: GitHub-token laget, Opper 200.

### Runde 4: infrastruktur

- [ ] **fortigate**: admin (`FORTIGATE_ADMIN_USER`, `FORTIGATE_ADMIN_PASS`), api (`TF_VAR_fortigate_api_token`), lesetoken (`FORTIGATE_READ_TOKEN`), tailscale (`TAILSCALE_API_TOKEN`)
- [ ] **WifiOmada**: omada (`OMADA_ADMIN_USER`, `OMADA_ADMIN_PASSWORD`), eap650 (`EAP650_ADMIN_USER`, `EAP650_ADMIN_PASSWORD`), wifi (`KODE15_WIFI_PASSWORD`)
- [ ] **postgres**: `POSTGRES_PASSWORD`, `secrets/kontakter.env`
- [ ] **mariadb**: root (`MARIADB_ROOT_PASSWORD`), bruker (`MARIADB_USER`, `MARIADB_PASSWORD`)
- [ ] **wordpress-kode15-no**: database (`WORDPRESS_DB_PASSWORD`)
- [ ] **deploi-dns**: deploi (`DEPLOI_USERNAME`, `DEPLOI_PASSWORD` i `~/.config/mcp/deploi.env`), webhook (`WEBHOOK_SECRET` i `~/.config/mcp/deploi-dns-webhook.env`)
- [ ] **mcp-import**: inwx (`INWX_USERNAME`, `INWX_PASSWORD` i `~/.config/mcp/inwx.env`)
- [ ] **raven-platform**: github-app `kode15-raven-git` (`~/.config/github/kode15-raven-git.app-id` + `.pem`)
- [ ] **raven-project-a-kclaslibrary**: zoo (`ZOO_API_TOKEN`)
- [ ] **raven-project-c-masskette**: zoo (`ZOO_API_TOKEN`)
- [ ] **raven-project-d-stackup**: zoo (`ZOO_API_TOKEN`)
- [ ] **elduro**: `ELDURO_DB_URL`, sjekk først om den inneholder passord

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
- Databasepassordet til kontakter ligger også i `postgres/secrets/kontakter.env`.
  Avgjøres i runde 4: postgres bør lese `kontakter/postgres/PASS` i stedet.
- ZOO: raven-project-a, -c, -d
- LiteLLM master og Anthropic: studio15 (kontroll-server, proxy), studio15-light
- LLM-nøkkel, TURN-passord, Opper: cadifai, studio (TURN også studio15-light)
- GitHub App-nøkler: cadifai, studio, studio15, studio15-light, ravnkodr, raven-platform

## Blir ikke i Bitvordr

- Vanlige innstillinger (`BASE_URL`, `SMS_SENDER`, porter, verter) blir i `.env`.
- `bitvordr/.env` (`BWS_ACCESS_TOKEN`) er Bitvordrs egen nøkkel inn i Bitwarden.

## Opprydding og avgjørelser for Jørn

- [ ] Slett gamle sikkerhetskopier med hemmeligheter: `kodelader/.env.bak-sandkasse-20260821-134816`, `~/.config/wifiomada.env.bak`, `~/.config/ravto-brukere/wifiomada.env.bak`
- [ ] Avklar dublett: `epost/app/.env` har samme nøkler som `epost/.env`
- [ ] Trekk tilbake og slett `~/.config/github/token` og `token-kode15` (94 tegn, trolig gamle Bitwarden-tokener) i etappe 4
- [ ] Legg `age.key` for mariadb og postgres i Bitwarden som masterkopi utenfor raven (leveres ikke)
- [ ] Avgjør TLS-nøklene i `certs/` (studio, studio15-light, cadifai): fornye heller enn å lagre
- [ ] Avgjør EPP-kodene i `~/.config/mcp/` og `~/.config/ravto-brukere/christer.txt`: gyldige inn i Bitvordr, resten slettes
