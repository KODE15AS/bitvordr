#!/usr/bin/env python3
"""Bestiller eller beskriver en hemmelighet i registeret til Bitvordr.

Agenten som trenger en hemmelighet, finner ikke på verdien og ber ikke
noen lime den inn i en chat. Den skriver hva hemmeligheten skal brukes
til og hvor verdien kommer fra, her. Da dukker den opp under «Venter på
deg» i veiviseren (Kontakter, Tilgangsstyring, Hemmeligheter), og et
menneske legger inn verdien. Registeret inneholder aldri en verdi.

Bruk:
  bestill.py <consumer>/<service>/<PAR> --formal "…" --kilde "…" --av "…"
      [--lesbar "…"] [--generer] [--til drengr,drengr]
  bestill.py <consumer>/<service>/<PAR> --bytt --grunn "…" --av "…"
  bestill.py sjekk

  <PAR> er parets lesbare type: USER, API-KEY, TOKEN-NAME, SECRET-NAME
  eller KEY-NAME. Finnes fila fra før, endres bare feltene som er med.

  --formal   én setning: hva drengen bruker hemmeligheten til
  --kilde    hvor verdien kommer fra, og hvordan en ny lages
  --lesbar   forslag til den lesbare siden (brukernavn, navn på tokenet)
  --generer  verdien er vår egen, så Bitvordr kan lage den
  --til      bare for shared: drengene som skal ha filene
  --bytt     be om at verdien byttes (med --grunn)
  --av       hvem som bestiller, for eksempel «agenten i kontakter»
  sjekk      prøver alle filene i registeret (brukes av sjekk.sh)

Etterpå: commit fila i bitvordr-repoet. Veiviseren viser bestillingen
med en gang fila ligger der.
"""
import argparse
import datetime
import json
import os
import re
import sys

REGISTER = os.environ.get("BITVORDR_REGISTER", os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "register"))
LEDD = re.compile(r"^[a-z0-9]+(-[a-z0-9]+)*$")
PAR = ["USER", "API-KEY", "TOKEN-NAME", "SECRET-NAME", "KEY-NAME"]
FELT = {"formal", "kilde", "generer", "lesbar", "til", "av", "dato", "bytt", "bytt_grunn"}
FORMAL_MAKS, KILDE_MAKS, LESBAR_MAKS = 200, 1000, 500


def en_linje(s):
    return "\n" not in s and "\r" not in s


def sjekk(consumer, service, par, b):
    """Feilene i én beskrivelse. Samme regler som src/register.rs."""
    feil = []
    if not (LEDD.match(consumer) and len(consumer) <= 60):
        feil.append(f"ugyldig drengr «{consumer}»")
    if not (LEDD.match(service) and len(service) <= 60):
        feil.append(f"ugyldig tjeneste «{service}»")
    if par not in PAR:
        feil.append(f"«{par}» er ikke den lesbare siden i et par ({', '.join(PAR)})")
    if not isinstance(b, dict):
        return feil + ["innholdet er ikke et JSON-objekt"]
    ukjent = sorted(set(b) - FELT)
    if ukjent:
        feil.append(f"ukjente felt: {', '.join(ukjent)}")
    formal = b.get("formal")
    if not isinstance(formal, str) or not formal.strip():
        feil.append("formal mangler")
    elif len(formal.strip()) > FORMAL_MAKS or not en_linje(formal.strip()):
        feil.append(f"formal må være én linje på høyst {FORMAL_MAKS} tegn")
    kilde = b.get("kilde", "")
    if not isinstance(kilde, str) or len(kilde) > KILDE_MAKS:
        feil.append(f"kilde må være tekst på høyst {KILDE_MAKS} tegn")
    lesbar = b.get("lesbar")
    if lesbar is not None and (not isinstance(lesbar, str) or not lesbar.strip() or len(lesbar) > LESBAR_MAKS or not en_linje(lesbar)):
        feil.append(f"lesbar må være én linje på høyst {LESBAR_MAKS} tegn")
    if not isinstance(b.get("generer", False), bool):
        feil.append("generer må være true eller false")
    elif b.get("generer") and par == "KEY-NAME":
        feil.append("en nøkkelfil kan ikke genereres")
    til = b.get("til", [])
    if not isinstance(til, list) or any(not isinstance(t, str) or not LEDD.match(t) or t == "shared" for t in til):
        feil.append("til må være en liste med drengir")
    elif til and consumer != "shared":
        feil.append("til gjelder bare delte hemmeligheter (shared)")
    if not isinstance(b.get("av", ""), str):
        feil.append("av må være tekst")
    if b.get("dato") is not None:
        try:
            datetime.date.fromisoformat(b["dato"])
        except (TypeError, ValueError):
            feil.append("dato må være ÅÅÅÅ-MM-DD")
    if b.get("bytt") is not None:
        try:
            if datetime.datetime.fromisoformat(str(b["bytt"]).replace("Z", "+00:00")).tzinfo is None:
                raise ValueError
        except ValueError:
            feil.append("bytt må være et tidspunkt med tidssone (RFC 3339)")
    grunn = b.get("bytt_grunn")
    if grunn is not None and (not isinstance(grunn, str) or len(grunn) > FORMAL_MAKS or not en_linje(grunn)):
        feil.append(f"bytt_grunn må være én linje på høyst {FORMAL_MAKS} tegn")
    return feil


def sjekk_alle():
    feil = 0
    antall = 0
    for rot, mapper, filer in os.walk(REGISTER):
        mapper.sort()
        for fil in sorted(filer):
            sti = os.path.join(rot, fil)
            rel = os.path.relpath(sti, REGISTER)
            deler = rel.split(os.sep)
            if len(deler) != 3 or not fil.endswith(".json"):
                print(f"{rel}: skal hete <consumer>/<service>/<PAR>.json")
                feil += 1
                continue
            antall += 1
            try:
                with open(sti, encoding="utf-8") as f:
                    b = json.load(f)
            except (OSError, ValueError):
                print(f"{rel}: ikke gyldig JSON")
                feil += 1
                continue
            for melding in sjekk(deler[0], deler[1], fil[: -len(".json")], b):
                print(f"{rel}: {melding}")
                feil += 1
    print(f"Registeret: {antall} filer, {feil} feil.")
    return 1 if feil else 0


def main():
    if sys.argv[1:] == ["sjekk"]:
        sys.exit(sjekk_alle())
    p = argparse.ArgumentParser(description="Bestiller eller beskriver en hemmelighet i registeret til Bitvordr.", add_help=True)
    p.add_argument("navn", help="<consumer>/<service>/<PAR>")
    p.add_argument("--formal")
    p.add_argument("--kilde")
    p.add_argument("--lesbar")
    p.add_argument("--generer", action="store_true", default=None)
    p.add_argument("--til")
    p.add_argument("--bytt", action="store_true")
    p.add_argument("--grunn")
    p.add_argument("--av", required=True)
    a = p.parse_args()

    deler = a.navn.split("/")
    if len(deler) != 3:
        sys.exit("Navnet skal være <consumer>/<service>/<PAR>, for eksempel kontakter/gatewayapi/TOKEN-NAME.")
    consumer, service, par = deler
    if not (LEDD.match(consumer) and LEDD.match(service) and par in PAR):
        sys.exit(f"Ugyldig navn. <PAR> er en av {', '.join(PAR)}; drengr og tjeneste har små bokstaver, tall og bindestrek.")
    sti = os.path.join(REGISTER, consumer, service, par + ".json")
    b = {}
    if os.path.exists(sti):
        with open(sti, encoding="utf-8") as f:
            b = json.load(f)
    for felt, verdi in [("formal", a.formal), ("kilde", a.kilde), ("lesbar", a.lesbar), ("generer", a.generer)]:
        if verdi is not None:
            b[felt] = verdi.strip() if isinstance(verdi, str) else verdi
    if a.til is not None:
        b["til"] = [t.strip() for t in a.til.split(",") if t.strip()]
    b.setdefault("kilde", "")
    b.setdefault("generer", False)
    b["av"] = a.av.strip()
    b["dato"] = datetime.date.today().isoformat()
    if a.bytt:
        b["bytt"] = datetime.datetime.now(datetime.timezone.utc).replace(microsecond=0).isoformat().replace("+00:00", "Z")
        if a.grunn:
            b["bytt_grunn"] = a.grunn.strip()
    elif a.grunn:
        sys.exit("--grunn hører sammen med --bytt.")

    feil = sjekk(consumer, service, par, b)
    if feil:
        sys.exit("Ikke skrevet:\n  " + "\n  ".join(feil))
    os.makedirs(os.path.dirname(sti), exist_ok=True)
    rekkefolge = ["formal", "kilde", "generer", "lesbar", "til", "av", "dato", "bytt", "bytt_grunn"]
    with open(sti, "w", encoding="utf-8") as f:
        json.dump({k: b[k] for k in rekkefolge if k in b}, f, ensure_ascii=False, indent=2)
        f.write("\n")
    print(f"Skrevet: {os.path.relpath(sti, os.path.join(REGISTER, '..'))}")
    print("Commit fila i bitvordr-repoet. Verdien legges inn i veiviseren:")
    print("https://kontakter.kode15.app/#/tilgang/hemmeligheter")


if __name__ == "__main__":
    main()
