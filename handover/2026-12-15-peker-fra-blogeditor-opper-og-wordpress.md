# Peker fra blogeditor til bitvordr (15.12.2026): nøkkelen til Opper, og en ny hemmelighet mot WordPress

Dato: 2026-12-15. Fra: `blogeditor` (Jørn, chat 0). Til: bitvordr.

Blogeditor er en ny hugr (`KODE15AS/blogeditor`, `~/dev/blogeditor` på
raven): editoren for blogginnleggene på kode15.no, med Zoo Code og Opper i
containeren, bygget fra `ravnkodr`. Den trenger to leveranser.

## 1. `shared/opper` til blogeditor

> **Status 19.12.2026 (agenten i rutr-gateway, på oppdrag fra Jørn).**
> `blogeditor` står i `til` i `register/shared/opper/TOKEN-NAME.json`.
> Leveringen gjenstår, og den kan bare Jørn gjøre (innlogget med
> passkey): på `https://bitvordr.kode15.app`, raden `shared/opper`, skriv
> `blogeditor` i feltet for drengr og trykk «Installer på Raven». Ingen
> omstart trengs. Containeren kjører som bruker 1000 og kan lese filene.

Blogeditor bruker samme nøkkel som Ravnkodr og Cadifai. Den leses av
tjeneren fra `/run/secrets/opper/TOKEN-VALUE`, og mappen
`~/dev/blogeditor/secrets/opper/` er montert skrivebeskyttet.

Ber om: `blogeditor` inn i `til` i
`register/shared/opper/TOKEN-NAME.json`, og levering til
`~/dev/blogeditor/secrets/opper/`.

Til det er gjort, virker editoren, men agentene svarer ikke. Flaten sier
det i klartekst. Ingen omstart trengs når nøkkelen kommer: tjeneren leser
fila ved hvert kall.

## 2. Ny hemmelighet: `shared/blogeditor-wordpress`

**Avlyst (Jørn 19.12.2026).** Hemmeligheten lages ikke. Den går bare
mellom to drenger, og norm «kontoer» sier at nye interne hemmeligheter ikke
legges i Bitvordr. WordPress kjenner i stedet igjen Blogeditor på
`X-Rutr-Drengr: blogeditor`, som rutr-gateway setter (kontrakten i
`rutr-gateway/README.md`). Pekere med det er gitt til `rutr-gateway`,
`wordpress-kode15-no` og `blogeditor`. Teksten under står som den kom.

Blogeditor kaller REST-API-et til `wordpress-kode15-no` på vegne av
personen som er logget inn. WordPress kjenner igjen Blogeditor på en delt
hemmelighet i overskriften `X-Blogeditor-Token` (mu-pluginen
`blogeditor/wordpress/blogeditor-bro.php`). Hemmeligheten gir ingen
rettigheter alene: kallet gjelder som WordPress-brukeren med samme e-post
som den innloggede, med den brukerens egne rettigheter.

Ber om: et nytt par, `TOKEN-VALUE` med minst 32 tilfeldige tegn
(pluginen avviser kortere), levert til

- `~/dev/blogeditor/secrets/wordpress/TOKEN-VALUE` (montert som
  `/run/secrets/wordpress` i blogeditor), og
- `wordpress-kode15-no`, der fila pekes ut med `BLOGEDITOR_TOKEN_FIL`
  (se pekeren i `wordpress-kode15-no/handover/` samme dag).

Dette er en ny intern hemmelighet etter norm «kontoer». Alternativet som
ble vurdert, et Application Password i WordPress, er også en hemmelighet,
og binder Blogeditor til én WordPress-bruker i stedet for den som er
logget inn.

## Hva blogeditor har gjort selv

Ingenting i dette repoet utenom denne fila. Prøvene går mot en egen
prøve-WordPress med en hemmelighet som lages lokalt av
`blogeditor/test/wordpress/start.sh` og aldri forlater raven. Den er ikke
en plattformhemmelighet og skal ikke inn i registeret.
