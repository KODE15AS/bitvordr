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
| 8000 | les | Den samme oversikten som 8001, med lesbare verdier, datoer og leveringsstatus. Ingen skriving og ingen levering: knappene er grået ut |
| 8001 | full | Oversikten, og i tillegg lagring og levering |

8001 publiseres bare på `127.0.0.1:8502` og nås over Tailscale (8447):
der er skrivemodus. 8000 publiseres på servernettet (`10.5.0.22:8505`), der
`web-gateway` når den for `bitvordr.kode15.app`: der er lesemodus.
Containeren står ikke på `drengr-nett`, fordi andre drenger der ville nådd
8001 direkte. Innlogging med super admin erstatter dette senere (etappe 5).

Lageret kan bare liste og lage. Det finnes ingen kode som overskriver eller
sletter en hemmelighet: rotasjon lager en ny oppføring med samme navn, og
den nyeste gjelder.

## Levering

«Installer på Raven» i flaten (`POST api/lever`) legger en ordre i køen: navn og mottaker,
aldri verdi. Leveringsskriptet på verten (`leverer/leverer.py`) henter
ordrene med verdiene over Unix-socketen `run/leverer.sock` (rettighetene 600 i en
mappe med 700, ikke publisert på noe nett), skriver filene og kvitterer.
Containeren har ikke skrivetilgang til `~/dev`.

- Filene blir `~/dev/<drengr>/secrets/<service>/<TYPE>`, begge sidene av
  paret, skrevet atomisk med rettighetene 600 i mapper med 700.
- Skriptet leverer bare til roten av et Git-repo under `~/dev` der
  `secrets/` er utelatt fra Git, og følger ikke symbolske lenker.
- Delte hemmeligheter (`shared`) leveres til drengen som velges i flaten.
- Kø og status ligger i `data/tilstand.json`, uten verdier. Flaten viser
  *levert* med dato, og gult når en nyere versjon i Bitwarden ikke er levert.
- Drengen monterer filene som Compose-secrets (`secrets:` med `file:`).
  Filene eies av `cadify` med 600, så en container som kjører som en annen
  bruker enn root eller 1000, når dem ikke.

Skriptet kjører som systemtjeneste. Installeres én gang med sudo:

```sh
sudo cp ~/dev/bitvordr/leverer/bitvordr-leverer.service /etc/systemd/system/ \
  && sudo systemctl daemon-reload && sudo systemctl enable --now bitvordr-leverer
journalctl -u bitvordr-leverer -f   # bare navn, mottaker og utfall
```

Uten tjenesten kan køen tømmes for hånd: `python3 leverer/leverer.py en-gang`.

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
| `GET api/modus` | begge | `{"modus": "les" \| "full", "lager", "koblet", "full_url"}`. `full_url` kommer fra `BITVORDR_FULL_URL` |
| `GET api/struktur` | begge | `{"drengir": [{"navn", "medlemmer"}], "tjenester": […], "navn": [navn, …]}` |
| `GET api/oversikt` | begge | `{"par": [par, …], "utenfor_standard"}` |
| `POST api/lagre` | full | `{"lagret": [navn, …], "generert"}` |
| `POST api/lever` | full | `{"ordre", "til"}`. Tar `{"consumer", "service", "par", "til"?}` |
| `GET lever/ordrer?vent=` | socket | ordrene med verdiene, bare for leveringsskriptet |
| `POST lever/kvitter` | socket | `{"id", "ok", "melding"?, "ider"}` |
| `GET healthz` | begge | `Bitvordr lever.` |

`POST api/lagre` krever headeren `X-Bitvordr: 1` og tar
`{"consumer", "service", "par", "lesbar"?, "verdi"?, "generer"?}`. `par`
er parets lesbare type (`USER`, `API-KEY`, `TOKEN-NAME`, `SECRET-NAME`,
`KEY-NAME`). Uten `lesbar` gjelder den lesbare verdien som ligger der
(rotasjon). Genererte verdier er 40 tegn A–Z, a–z og 0–9.

## Backup

Bitvordr har ingen hemmeligheter på disk utenom tokenet. Masterkopien er
Bitwarden Secrets Manager. `data/tilstand.json` har bare kø og
leveringsstatus; går den tapt, leveres parene på nytt. `.env` ligger utenfor Git, og tokenet har
masterkopi i Bitwarden.
