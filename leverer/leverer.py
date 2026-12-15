#!/usr/bin/env python3
"""Leveringsskriptet til Bitvordr. Kjører på verten, ikke i containeren.

Henter ordrene med verdiene over Unix-socketen til Bitvordr, skriver
~/dev/<drengr>/secrets/<service>/<TYPE> og kvitterer. Skriver aldri ut en
verdi: bare navn, mottaker og utfall.

En ordre med omstart tar også verdien i bruk: containerne som har montert
filene, startes på nytt, og skriptet venter til de er friske. Blir de ikke
det, settes de forrige filene tilbake, og containerne startes på nytt en
gang til. Containere som ikke leser filene, røres ikke.

Bruk:
  leverer.py           går til det stoppes (systemd-tjenesten)
  leverer.py en-gang   leverer det som ligger i køen, og avslutter

Miljø:
  BITVORDR_SOCKET       socketen (standard ~/dev/bitvordr/run/leverer.sock)
  BITVORDR_DEV          mappen med drengene (standard ~/dev)
  BITVORDR_VENT_FRISK   sekunder helsesjekken får på å bli grønn (standard 150)
  BITVORDR_VENT_STABIL  sekunder en container uten helsesjekk må gå (standard 10)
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
VENT_FRISK = int(os.environ.get("BITVORDR_VENT_FRISK", "150"))
VENT_STABIL = int(os.environ.get("BITVORDR_VENT_STABIL", "10"))
# Bitvordr selv startes aldri på nytt herfra: da forsvinner kanalen kvitteringen går over.
ALDRI_OMSTART = {"bitvordr"}
# Fra best til verst. Den verste containeren avgjør.
HELSER = ["frisk", "kjorer", "usikker", "syk"]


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


def les_gammel(repo, rel):
    """Innholdet som ligger der nå, eller None. Holdes bare i minnet."""
    try:
        with open(os.path.join(repo, "secrets", rel), encoding="utf-8") as f:
            return f.read()
    except (OSError, UnicodeDecodeError):
        return None


def docker(*args, tidsavbrudd=120):
    return subprocess.run(["docker", *args], capture_output=True, text=True, timeout=tidsavbrudd)


def lesere(repo, stier):
    """Kjørende containere som har montert en av filene, eller en mappe
    under secrets/ som filene ligger i. En container som har hele repoet
    eller ~/dev montert, regnes ikke: den leser ikke hemmeligheten."""
    secrets = os.path.realpath(os.path.join(repo, "secrets"))
    filer = [os.path.realpath(os.path.join(secrets, rel)) for rel in stier]
    ider = docker("ps", "-q").stdout.split()
    if not ider:
        return []
    svar = docker("inspect", *ider)
    if svar.returncode != 0:
        raise Avvist("kunne ikke spørre Docker om containerne")
    navn = []
    for c in json.loads(svar.stdout):
        for m in c.get("Mounts") or []:
            kilde = os.path.realpath(m.get("Source") or "")
            if m.get("Type") != "bind" or not (kilde == secrets or kilde.startswith(secrets + os.sep)):
                continue
            if any(fil == kilde or fil.startswith(kilde + os.sep) for fil in filer):
                navn.append(c["Name"].lstrip("/"))
                break
    return sorted(navn)


def tilstand(navn):
    svar = docker("inspect", "--format", "{{json .State}}", navn, tidsavbrudd=20)
    if svar.returncode != 0:
        return None
    return json.loads(svar.stdout)


def vent_frisk(navn):
    """Venter til containeren er frisk. Svarer «frisk» (helsesjekken er
    grønn), «kjorer» (ingen helsesjekk, men den har gått i VENT_STABIL
    sekunder uten å starte på nytt), «usikker» (helsesjekken har ikke svart
    innen VENT_FRISK) eller «syk»."""
    start = time.monotonic()
    startet = None
    while True:
        s = tilstand(navn)
        if s is None:
            return "syk"
        helse = (s.get("Health") or {}).get("Status")
        if helse == "healthy":
            return "frisk"
        if helse == "unhealthy":
            return "syk"
        brukt = time.monotonic() - start
        if s.get("Running") and not s.get("Restarting"):
            if startet is None:
                startet = (s.get("StartedAt"), time.monotonic())
            elif startet[0] != s.get("StartedAt"):
                return "syk"  # Den har stoppet og startet igjen av seg selv.
            if helse is None and time.monotonic() - startet[1] >= VENT_STABIL:
                return "kjorer"
        elif startet is not None or brukt > 30:
            return "syk"  # Den gikk, og stoppet. Eller den kom aldri opp.
        if brukt > VENT_FRISK:
            return "usikker" if helse is not None else "syk"
        time.sleep(1)


def start_pa_nytt(containere):
    """Starter containerne på nytt én etter én. Svarer med den verste helsen."""
    verst = "frisk"
    for navn in containere:
        if docker("restart", navn).returncode != 0:
            return "syk"
        helse = vent_frisk(navn)
        if HELSER.index(helse) > HELSER.index(verst):
            verst = helse
        if helse == "syk":
            break
    return verst


def steg(ordre, navn, containere=()):
    """Sier fra til Bitvordr hvor langt ordren er kommet. Feil her stopper ingenting."""
    try:
        kall("POST", "/lever/steg", {"id": ordre["id"], "steg": navn, "containere": list(containere)}, tidsavbrudd=10)
    except (OSError, RuntimeError, ValueError):
        pass


def ta_i_bruk(ordre, repo, gamle):
    """Starter containerne som leser filene, på nytt, og venter til de er
    friske. Svarer med (ok, melding, omstart) til kvitteringen."""
    til = ordre["til"]
    stier = [f["sti"] for f in ordre["filer"]]
    containere = [c for c in lesere(repo, stier) if c not in ALDRI_OMSTART]
    if not containere:
        return True, None, {"containere": [], "helse": "ingen"}
    hvem = " og ".join(containere)
    steg(ordre, "omstart", containere)
    print(f"Starter på nytt hos {til}: {hvem}.", flush=True)
    helse = start_pa_nytt(containere)
    if helse != "syk":
        return True, None, {"containere": containere, "helse": helse}
    if any(g is None for g in gamle.values()):
        # Første gang filene skrives: det finnes ikke noe å gå tilbake til.
        return True, f"{hvem} ble ikke frisk etter omstart.", {"containere": containere, "helse": "syk"}
    steg(ordre, "tilbake", containere)
    print(f"Ikke frisk hos {til}. Setter tilbake de forrige filene.", flush=True)
    for rel, gammel in gamle.items():
        skriv(repo, rel, gammel)
    etter = start_pa_nytt(containere)
    melding = f"{hvem} ble ikke frisk med den nye verdien."
    if etter == "syk":
        melding += f" {hvem} er heller ikke frisk med den forrige. Se på drengen."
    return False, melding, {"containere": containere, "helse": "rullet_tilbake"}


def lever(ordre):
    navn, til = ordre["navn"], ordre["til"]
    gamle = {}
    try:
        repo = sjekk_mottaker(til)
        omstart = bool(ordre.get("omstart"))
        if omstart:
            gamle = {fil["sti"]: les_gammel(repo, fil["sti"]) for fil in ordre["filer"]}
        steg(ordre, "skriver")
        for fil in ordre["filer"]:
            skriv(repo, fil["sti"], fil["verdi"])
        kvittering = {"id": ordre["id"], "ok": True, "ider": ordre["ider"]}
        print(f"Levert: {navn} til {til}.", flush=True)
    except (Avvist, OSError) as e:
        melding = str(e) if isinstance(e, Avvist) else f"kunne ikke skrive filene ({e.__class__.__name__})"
        kvittering = {"id": ordre["id"], "ok": False, "melding": melding[:1].upper() + melding[1:] + "."}
        print(f"Ikke levert: {navn} til {til}: {melding}.", flush=True)
        omstart = False
    finally:
        for fil in ordre.get("filer", []):
            fil["verdi"] = None
    if omstart:
        try:
            ok, melding, utfall = ta_i_bruk(ordre, repo, gamle)
        except (Avvist, OSError, subprocess.SubprocessError, ValueError) as e:
            # Filene er skrevet, men Docker svarte ikke. Da vet vi ikke hvordan det står til.
            ok, utfall = True, {"containere": [], "helse": "usikker"}
            melding = f"Filene er skrevet, men omstarten kunne ikke fullføres ({e.__class__.__name__}). Se på drengen."
        finally:
            for rel in gamle:
                gamle[rel] = None
        kvittering["ok"] = ok
        kvittering["omstart"] = utfall
        if not ok:
            # De forrige filene ligger der igjen, så de nye oppføringene er ikke levert.
            del kvittering["ider"]
        if melding:
            kvittering["melding"] = melding
        print(f"Omstart hos {til}: {utfall['helse']}.", flush=True)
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
