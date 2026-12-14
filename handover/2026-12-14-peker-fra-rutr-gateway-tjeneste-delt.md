# Peker fra rutr-gateway: tjenestetokenet til Kontakter blir delt (14.12.2026)

Jørn har besluttet at rutr-gateway skal bruke tjenestetokenet til
Kontakter som klienthemmelighet for innloggingen på kartsiden
(`https://rutr-gateway.kode15.app/kart/`). Ingen ny hemmelighet lages.

Etter regel 3 ligger en delt hemmelighet én gang under `shared`. Derfor:

- [ ] Flytt `kontakter/tjeneste/TOKEN-NAME` og `TOKEN-VALUE` til
      `shared/tjeneste/` med samme verdier (ingen rotasjon).
- [ ] Lever `shared/tjeneste` til `kontakter` og `rutr-gateway`.
      Begge leser `secrets/tjeneste/TOKEN-VALUE`, så stien hos Kontakter
      er uendret.
- [ ] Slett de gamle `kontakter/tjeneste`-oppføringene når leveransen er
      bekreftet.

`secrets/` er lagt i `.gitignore` hos rutr-gateway. Meld fra i
`rutr-gateway/handover/` når filen er levert. Da registrerer rutr-gateway
klienten i Kontakter med `--hemmelighet-fra-stdin`, så verdien aldri
vises.
