#!/usr/bin/env python3
"""Leveringsskriptet til Bitvordr. Kjører på verten, ikke i containeren.

Henter ordrene med verdiene over Unix-socketen til Bitvordr, skriver
~/dev/<drengr>/secrets/<service>/<TYPE> og kvitterer. Skriver aldri ut en
verdi: bare navn, mottaker og utfall.

Bruk:
  leverer.py           går til det stoppes (systemd-tjenesten)
  leverer.py en-gang   leverer det som ligger i køen, og avslutter

Miljø:
  BITVORDR_SOCKET  socketen (standard ~/dev/bitvordr/run/leverer.sock)
  BITVORDR_DEV     mappen med drengene (standard ~/dev)
"""
import http.client
import json
import os
import re
import socket
import subprocess
import sys
import time

HJEM = os.path.expanduser("~")
SOCKET = os.environ.get("BITVORDR_SOCKET", os.path.join(HJEM, "dev/bitvordr/run/leverer.sock"))
DEV = os.environ.get("BITVORDR_DEV", os.path.join(HJEM, "dev"))
LEDD = re.compile(r"^[a-z0-9]+(-[a-z0-9]+)*$")
TYPE = re.compile(r"^[A-Z]+(-[A-Z]+)?$")


class Kanal(http.client.HTTPConnection):
    """HTTP over Unix-socketen."""

    def __init__(self, sti, tidsavbrudd):
        super().__init__("bitvordr", timeout=tidsavbrudd)
        self.sti = sti

    def connect(self):
        self.sock = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        self.sock.settimeout(self.timeout)
        self.sock.connect(self.sti)


def kall(metode, sti, kropp=None, tidsavbrudd=40):
    k = Kanal(SOCKET, tidsavbrudd)
    try:
        hoder = {"Content-Type": "application/json"} if kropp is not None else {}
        k.request(metode, sti, body=json.dumps(kropp) if kropp is not None else None, headers=hoder)
        svar = k.getresponse()
        data = svar.read()
        if svar.status != 200:
            raise RuntimeError(f"Bitvordr svarte {svar.status} på {sti}.")
        return json.loads(data)
    finally:
        k.close()


class Avvist(Exception):
    pass


def sjekk_mottaker(til):
    """Mappen til drengen, når den er et Git-repo der secrets/ er utelatt."""
    if not LEDD.match(til):
        raise Avvist(f"ugyldig drengr «{til}»")
    repo = os.path.join(DEV, til)
    if not os.path.isdir(repo):
        # Drengnavnet er alltid små bokstaver; noen repo-mapper er det ikke (WifiOmada).
        treff = [n for n in os.listdir(DEV) if n.lower() == til and os.path.isdir(os.path.join(DEV, n))]
        if len(treff) != 1:
            raise Avvist(f"fant ikke {repo}")
        repo = os.path.join(DEV, treff[0])
    i_repo = subprocess.run(["git", "-C", repo, "rev-parse", "--show-toplevel"], capture_output=True, text=True)
    if i_repo.returncode != 0 or os.path.realpath(i_repo.stdout.strip()) != os.path.realpath(repo):
        raise Avvist(f"{repo} er ikke roten i et Git-repo")
    if subprocess.run(["git", "-C", repo, "check-ignore", "-q", "secrets/x"], capture_output=True).returncode != 0:
        raise Avvist(f"secrets/ er ikke utelatt fra Git i {til}")
    sporet = subprocess.run(["git", "-C", repo, "ls-files", "secrets"], capture_output=True, text=True)
    if sporet.stdout.strip():
        raise Avvist(f"{til} har filer under secrets/ i Git")
    return repo


def mappe_700(sti):
    os.makedirs(sti, mode=0o700, exist_ok=True)
    if os.path.islink(sti) or not os.path.isdir(sti):
        raise Avvist(f"{sti} er ikke en vanlig mappe")
    os.chmod(sti, 0o700)


def skriv(repo, rel, verdi):
    """Skriver fila atomisk med 600. Følger ikke symbolske lenker."""
    service, typ = rel.split("/", 1)
    if not LEDD.match(service) or not TYPE.match(typ):
        raise Avvist(f"ugyldig sti «{rel}»")
    secrets = os.path.join(repo, "secrets")
    mappe_700(secrets)
    mappe = os.path.join(secrets, service)
    mappe_700(mappe)
    mål = os.path.join(mappe, typ)
    if os.path.islink(mål):
        raise Avvist(f"{mål} er en symbolsk lenke")
    midl = f"{mål}.ny-{os.getpid()}"
    fd = os.open(midl, os.O_WRONLY | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW, 0o600)
    try:
        with os.fdopen(fd, "w", encoding="utf-8") as f:
            f.write(verdi)
            f.flush()
            os.fsync(f.fileno())
        os.replace(midl, mål)
    except BaseException:
        try:
            os.unlink(midl)
        except OSError:
            pass
        raise


def lever(ordre):
    navn, til = ordre["navn"], ordre["til"]
    try:
        repo = sjekk_mottaker(til)
        for fil in ordre["filer"]:
            skriv(repo, fil["sti"], fil["verdi"])
        kvittering = {"id": ordre["id"], "ok": True, "ider": ordre["ider"]}
        print(f"Levert: {navn} til {til}.", flush=True)
    except (Avvist, OSError) as e:
        melding = str(e) if isinstance(e, Avvist) else f"kunne ikke skrive filene ({e.__class__.__name__})"
        kvittering = {"id": ordre["id"], "ok": False, "melding": melding[:1].upper() + melding[1:] + "."}
        print(f"Ikke levert: {navn} til {til}: {melding}.", flush=True)
    finally:
        for fil in ordre.get("filer", []):
            fil["verdi"] = None
    kall("POST", "/lever/kvitter", kvittering)


def runde(vent):
    ordrer = kall("GET", f"/lever/ordrer?vent={vent}")["ordrer"]
    for ordre in ordrer:
        lever(ordre)
    return len(ordrer)


def main():
    os.umask(0o077)
    if sys.argv[1:] == ["en-gang"]:
        runde(0)
        return
    if sys.argv[1:]:
        print(__doc__, file=sys.stderr)
        sys.exit(2)
    pause = 2
    while True:
        try:
            runde(25)
            pause = 2
        except (OSError, RuntimeError, ValueError) as e:
            print(f"Bitvordr svarer ikke ({e.__class__.__name__}). Prøver igjen om {pause} s.", flush=True)
            time.sleep(pause)
            pause = min(pause * 2, 60)


if __name__ == "__main__":
    main()
