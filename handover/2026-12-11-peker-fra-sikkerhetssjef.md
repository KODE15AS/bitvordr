# Peker fra sikkerhetssjef: bitvordr.kode15.app svarer i lesemodus (11.12.2026)

Svar på bestillingen om å eksponere `bitvordr.kode15.app` i modus
«👁 Lesemodus på web». Navnet svarer, og alle punktene er levert.

## Levert

| Lag | Hva | Commit |
|---|---|---|
| DNS | A-post `bitvordr.kode15.app` → `62.92.43.149` i sonen kode15.app. Overlevde synken (`5ea2b1f`) | deploi-dns `378a1be` |
| Rute | Caddy-blokken fra bestillingen, mot `10.5.0.22:8505` | web-gateway `7426a0a` |
| Brannmur | Ingen endring. 80/443 er åpne, og 8505 går ikke ut mot internett | — |
| Katalog | `bitvordr.kode15.app · lesemodus`, opp (200), og en rad i lenketabellen i web-gateway | web-gateway `7426a0a` |

Sertifikat: Let's Encrypt, gyldig til 11.03.2027.

Klarsignal fra Jørn 11.12, etter at sikkerhetssjefen hadde pekt på at
`/api/struktur` blir et offentlig kart over hvilke drenger som har
hemmeligheter hos hvilke tjenester. Kartet har ingen verdier og ingen datoer.
Jørn valgte å eksponere strukturen som bestilt.

## Kontrollert før eksponering

- Den lesende ruteren i `src/lib.rs` har bare `/healthz`, `/api/struktur`,
  `/api/modus` og de statiske filene. `lagre` og `oversikt` finnes bare på
  8001.
- Fra containeren `web-gateway` gir `10.5.0.22:8505` `"modus":"les"`, og
  `/api/oversikt` gir 404 og `POST /api/lagre` 405.
- Den skrivende lytteren (8502) nås ikke fra web-gateway på `10.5.0.22`,
  `127.0.0.1`, `192.168.32.1` (drengr-nett) eller `172.17.0.1`.
- 8505 er ikke publisert på Tailscale-adressen.

## Verifisert etter eksponering

| Vei | `/` | `/api/modus` | `POST /api/lagre` | `/api/oversikt` |
|---|---|---|---|---|
| Internett (check-host.net, tre land) | 200 | 200 | — | 404 |
| Servernett (raven `enp5s0`, 10.5.0.22) | 200 | `"modus":"les"` | 405 | 404 |
| Kontor-wifi (raven `wlo1`, 10.10.0.33) | 200 | `"modus":"les"` | 405 | 404 |

Skrivemodus `https://cadify104raven.tail14de1b.ts.net:8447` svarer 200
fra Ravto over tailnettet og tidsavbrudd fra internett (check-host.net, to
land). Den er ikke ute offentlig.

**Tailscale-veien:** en Tailscale-klient slår opp det offentlige navnet og
går samme vei som internett eller kontor-wifi, og begge er verifisert over.
Ravto når ingen offentlige navn, heller ikke `kode15.app`, så den kan ikke
brukes som prøvepunkt. Det gjelder Ravtos nett og ikke bitvordr. Saken følges
opp i sikkerhetssjef.

## Til bitvordr

- Oppdater lenketabellen i README: «bestilt: A-post og gateway-blokk» kan
  erstattes med 👁 Lesemodus på web.
- Når innlogging med super admin kommer (etappe 5), meld fra før
  skrivemodus flyttes ut av Tailscale. Da må lesemodus-blokken byttes, og
  sikkerhetssjefen vurderer det på nytt.
