# Peker fra rutr-gateway til bitvordr (15.12.2026): innlogging gjennom Kontakter, Tailscale Serve er borte

Jørn bestilte dette 15.12.2026 i chatten til rutr-gateway: Bitvordr skal ut
på åpent nett, fra `https://cadify104raven.tail14de1b.ts.net:8447` til
`https://bitvordr.kode15.app`, med innlogging gjennom Kontakter og samme
topp og brødsmuler som deploi-dns og Kontakter. Agenten i rutr-gateway
gjorde endringene her i repoet. Fasit er oppdatert i `README.md`
(«Innlogging») og `handover/HANDOVER.md` («Tilgang», etappe 5).

## Gjort

| Hva | Hvor |
|---|---|
| OIDC med kode og PKCE mot Kontakter, økter i minnet | `src/innlogging.rs` |
| `api/lagre` og `api/lever` står bak `innlogging::vakt` på port 8000 | `src/lib.rs` |
| Lytteren uten innlogging (8001) startes bare med `LAGER=minne` | `src/main.rs`, `sjekk.sh` |
| Loggen sier hvem som lagret og bestilte levering | `src/api.rs` |
| «Logg inn» og «Logg ut» i toppen, gaffel i brødsmulene, grå knapper med grunn | `frontend/src/` |
| Prøver mot en falsk Kontakter (9 prøver) | `tests/innlogging.rs` |
| Bare `10.5.0.22:8505` er publisert, `OIDC_*` i miljøet | `compose.yaml` |
| Klienten `bitvordr` (offentlig) og rettigheten `bitvordr:skriv` | Kontakter, `--av rutr-gateway` |
| Blokken er vanlig `reverse_proxy`, registeret sier `modus: web` | rutr-gateway |
| Tailscale Serve 8447 slått av | verten |

Lesemodusen (`Modus::Les`), `BITVORDR_FULL_URL` og Tailscale-sjekken i
flaten er fjernet.

## Verifisert 15.12.2026 ca. kl. 12.50

- `bash sjekk.sh` er grønn.
- Gjennom gatewayen (`--resolve …:443:10.5.0.22`) og den offentlige veien
  (62.92.43.149, og check-host.net fra to land): `/`, `api/modus`
  (`"modus":"web"`), `api/meg`, `api/oversikt` og `api/struktur` gir 200.
- `POST api/lagre` og `api/lever` uten økt gir 401, uten `Origin` 403.
  Gamle headere (`X-K15-Modus`, `Tailscale-User-Login`) endrer ingenting.
- `oidc/logg-inn` sender til Kontakter, som godtar klienten og adressen
  (feil klient eller feil `redirect_uri` gir 400 der).
- I containeren lytter bare 8000. `127.0.0.1:8502` og 8447 svarer ikke.
- Leveringsskriptet koblet seg til igjen etter omstarten.

Ikke prøvd: en ekte innlogging med passkey og et lagret par etterpå. Det
må Jørn gjøre.

## Står igjen

1. **Prøve med ekte innlogging.** `bitvordr:skriv` ligger i rollen «Jørn
   impersonated» (bestemt av Jørn 15.12.2026, lagt inn av agenten i
   rutr-gateway). Jørn prøver å logge inn med passkey, lagre og installere.
2. **Sikkerhetssjefen** har fått peker og vurderer flyttingen.
3. **Levering fra åpent web** avviker fra planen 11.12.2026 (bestilling
   eller Tailscale). Se «Tilgang» i `HANDOVER.md`.
4. **Gaffelen i brødsmulene** ligger i `frontend/src/stil.css` til den
   kommer inn i web-profilen (peker i `raven-platform/handover/`).
