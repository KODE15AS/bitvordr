# bitvordr

Bitvordr eier veien en hemmelighet går fra tjenesten den kommer fra, til
drengen som bruker den. Masterkopien ligger i Bitwarden Secrets Manager,
utenfor raven. Bitvordr legger hemmeligheter inn der, gir oversikt over dem
og leverer dem som filer til drengene. Bitvordr viser aldri en verdi.

## Lenker

| Hva | Tilgang | URL |
|---|---|---|
| GitHub-repo | 🔒 | https://github.com/KODE15AS/bitvordr |
| Web-UI (full, skriving) | 🔒 | https://cadify104raven.tail14de1b.ts.net:8447 (Tailscale), og http://127.0.0.1:8502 på raven |
| Web-UI (lesemodus) | 👁 Lesemodus på web | https://bitvordr.kode15.app (upstream `10.5.0.22:8505`) |
| Healthcheck | 🔒 | `docker exec bitvordr bitvordr helse` |
| Bitwarden Secrets Manager | 🔒 | https://vault.bitwarden.com (organisasjon KODE15, «Prosjekt Bitvordr») |

🌐 = internett · 👁 = lesemodus på web · 🔒 = internt (Tailscale eller verten)

## Hva dette er

En drengr: ett repo, én container (`bitvordr`). Rust-backend (axum og
Bitwardens SDK `bitwarden` med funksjonen `secrets`) og Svelte 5-flate i
`frontend/`, bygget inn i programmet. Målbildet og beslutningene står i
[`handover/HANDOVER.md`](handover/HANDOVER.md).

Programmet har to lyttere. Hvilken lytter et kall kommer inn på, avgjør hva
det får gjøre:

| Port i containeren | Modus | Hva |
|---|---|---|
| 8000 | les | Bare strukturen: hvilke drenger og tjenester som har hemmeligheter. Ingen datoer, ingen lesbare navn, ingen skriving |
| 8001 | full | Oversikten over parene og skjemaet for nye hemmeligheter og rotasjon |

8001 publiseres bare på `127.0.0.1:8502` og nås over Tailscale (8447):
der er skrivemodus. 8000 publiseres på servernettet (`10.5.0.22:8505`), der
`web-gateway` når den for `bitvordr.kode15.app`: der er lesemodus.
Containeren står ikke på `drengr-nett`, fordi andre drenger der ville nådd
8001 direkte. Innlogging med super admin erstatter dette senere (etappe 5).

Lageret kan bare liste og lage. Det finnes ingen kode som overskriver eller
sletter en hemmelighet: rotasjon lager en ny oppføring med samme navn, og
den nyeste gjelder.

## Kjøre og sjekke

```sh
docker compose up -d --build   # bygg og start
bash sjekk.sh                  # statiske prøver, bygging og prøvene
```

Prøveutgaven har et prøvelager i minnet og bruker verken `.env` eller
Bitwarden. Full flate på `127.0.0.1:8503`, lesemodus på `127.0.0.1:8504`:

```sh
docker compose -f compose.prove.yaml -p bitvordr-prove up -d --build
docker compose -f compose.prove.yaml -p bitvordr-prove down
```

## Konfigurasjon (`.env`)

`.env` ligger ikke i Git. `.env.example` viser formen. Verdien legges inn
med `raven-platform/ops/hemmelighet-inn/hent.py` (norm «kontoer»).

| Variabel | Hva |
|---|---|
| `BWS_ACCESS_TOKEN` | tilgangstokenet til maskinkontoen «Raven API». Compose monterer det som `/run/secrets/bws_token`; det blir aldri en miljøvariabel i containeren |

Prosjektet i Secrets Manager finnes ved navn (`BWS_PROSJEKT` i
`compose.yaml`, «Prosjekt Bitvordr»). Uten gyldig token starter tjenesten,
svarer 503 på oversikten og prøver å koble til på nytt.

## API

Alle svar er JSON. Feil er `{"feil": "…"}`.

| Kall | Lytter | Svar |
|---|---|---|
| `GET api/modus` | begge | `{"modus": "les" \| "full", "lager", "koblet"}` |
| `GET api/struktur` | begge | `{"drengir": [{"navn", "medlemmer"}], "tjenester": […]}` |
| `GET api/oversikt` | full | `{"par": [par, …], "utenfor_standard"}` |
| `POST api/lagre` | full | `{"lagret": [navn, …], "generert"}` |
| `GET healthz` | begge | `Bitvordr lever.` |

`POST api/lagre` krever headeren `X-Bitvordr: 1` og tar
`{"consumer", "service", "par", "lesbar"?, "verdi"?, "generer"?}`. `par`
er parets lesbare type (`USER`, `API-KEY`, `TOKEN-NAME`, `SECRET-NAME`,
`KEY-NAME`). Uten `lesbar` gjelder den lesbare verdien som ligger der
(rotasjon). Genererte verdier er 40 tegn A–Z, a–z og 0–9.

## Backup

Bitvordr har ikke eget volum og ingen data i containeren. Masterkopien er
Bitwarden Secrets Manager. `.env` ligger utenfor Git, og tokenet har
masterkopi i Bitwarden.
