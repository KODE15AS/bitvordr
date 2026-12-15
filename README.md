# bitvordr

Bitvordr eier veien en hemmelighet går fra tjenesten den kommer fra, til
drengen som bruker den. Masterkopien ligger i Bitwarden Secrets Manager,
utenfor raven. Bitvordr legger hemmeligheter inn der, gir oversikt over dem
og leverer dem som filer til drengene. Bitvordr viser aldri en verdi.

## Lenker

| Hva | Tilgang | URL |
|---|---|---|
| GitHub-repo | 🔒 | https://github.com/KODE15AS/bitvordr |
| Web-UI | 🌐 Åpen for lesing. Lagring og levering krever innlogging gjennom Kontakter | https://bitvordr.kode15.app (upstream `10.5.0.22:8505`) |
| Healthcheck | 🔒 | `docker exec bitvordr bitvordr helse` |
| Bitwarden Secrets Manager | 🔒 | https://vault.bitwarden.com (organisasjon KODE15, «Prosjekt Bitvordr») |

🌐 = internett · 🔒 = internt (verten eller innlogging hos leverandøren)

## Hva dette er

En drengr: ett repo, én container (`bitvordr`). Rust-backend (axum og
Bitwardens SDK `bitwarden` med funksjonen `secrets`) og Svelte 5-flate i
`frontend/`, bygget inn i programmet. Målbildet og beslutningene står i
[`handover/HANDOVER.md`](handover/HANDOVER.md).

Programmet har én lytter i drift, port 8000 i containeren. Den publiseres
på servernettet (`10.5.0.22:8505`), der `rutr-gateway` når den for
`bitvordr.kode15.app`. Containeren står ikke på `drengr-nett`.

- **Lesing er åpen for alle:** oversikten med navn, lesbare verdier, datoer
  og leveringsstatus. Hemmelige verdier vises aldri.
- **Lagring og levering krever innlogging gjennom Kontakter** (Jørn
  15.12.2026, erstatter Tailscale Serve på 8447). Personen må ha
  rettigheten `bitvordr:skriv` og være logget inn med passkey. Kode på SMS
  gir ikke skriving. Se «Innlogging».

Prøveutgaven (`LAGER=minne`) har i tillegg port 8001, som skriver uten
innlogging mot prøvelageret i minnet. Den lytteren startes aldri i drift,
og `sjekk.sh` stopper et oppsett som åpner den.

## Innlogging

Bitvordr er offentlig OIDC-klient hos Kontakter (kode og PKCE, ingen
hemmelighet), etter `kontakter/docs/koble-til-kontakter.md`. Koden står i
`src/innlogging.rs`.

| Adresse | Hva |
|---|---|
| `GET oidc/logg-inn` | sender nettleseren til Kontakter |
| `GET oidc/tilbake` | tar imot koden, henter tokenet og lager økten |
| `GET oidc/logg-ut` | avslutter økten og logger ut av Kontakter |
| `GET api/meg` | `{"innlogget", "navn", "har_rettighet", "passkey", "kan_skrive"}` |

- **Økten** ligger i minnet og følger kaken `__Host-bv_okt` (`Secure`,
  `HttpOnly`, `SameSite=Lax`). En omstart logger alle ut. Økten varer
  høyst så lenge tilgangstokenet fra Kontakter, én time.
- **Før hvert skrivende kall** spør Bitvordr Kontakter på nytt
  (`oidc/userinfo`). En rettighet som er tatt ut av rollen, en sluttid som
  er passert og «logg ut overalt» virker derfor med en gang. Svarer ikke
  Kontakter, avvises kallet og økten avsluttes.
- **Passkey** leses fra `amr` i ID-tokenet (`hwk`) ved innlogging og står
  fast i økten. Den som har logget inn med kode på SMS, må logge ut og
  logge inn igjen med passkey for å skrive.
- **Skrivende kall må komme fra siden selv:** `Origin` skal være
  `https://bitvordr.kode15.app`, og headeren `X-Bitvordr: 1` må være med.
- **Rettigheten** `bitvordr:skriv` er registrert i Kontakter og ligger i
  rollen «Jørn impersonated» (Jørn 15.12.2026). Super admin bestemmer
  hvilke roller som har den. Kontakters egne rettigheter
  (`kontakter:alt`) gir ikke skriving i Bitvordr.
- **Loggen** sier hvem som lagret og bestilte levering (person-ID og navn
  fra Kontakter), aldri verdier.

Oppsettet står i `compose.yaml`: `OIDC_UTSTEDER`, `OIDC_KLIENT`,
`OIDC_TILBAKE` og `OIDC_RETTIGHET`.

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
Bitwarden. `127.0.0.1:8503` skriver uten innlogging (bare prøveutgaven),
og `127.0.0.1:8504` er den åpne siden slik den er i drift:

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

| Kall | Hvem | Svar |
|---|---|---|
| `GET api/modus` | alle | `{"modus": "web" \| "full", "lager", "koblet"}`. `full` er prøveutgaven |
| `GET api/meg` | alle | se «Innlogging» |
| `GET api/struktur` | alle | `{"drengir": [{"navn", "medlemmer"}], "tjenester": […], "navn": [navn, …]}` |
| `GET api/oversikt` | alle | `{"par": [par, …], "utenfor_standard"}` |
| `POST api/lagre` | innlogget | `{"lagret": [navn, …], "generert"}` |
| `POST api/lever` | innlogget | `{"ordre", "til"}`. Tar `{"consumer", "service", "par", "til"?}` |
| `GET lever/ordrer?vent=` | socket | ordrene med verdiene, bare for leveringsskriptet |
| `POST lever/kvitter` | socket | `{"id", "ok", "melding"?, "ider"}` |
| `GET healthz` | alle | `Bitvordr lever.` |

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
