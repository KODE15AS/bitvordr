"""Prøvene til leveringsskriptet. Kjøres av sjekk.sh: python3 -m unittest."""
import contextlib
import io
import json
import os
import stat
import subprocess
import tempfile
import unittest
from unittest import mock

import leverer

VERDI = "verdi-som-aldri-skal-skrives-ut"


def repo(dev, navn, ignorer=True):
    sti = os.path.join(dev, navn)
    os.makedirs(sti)
    subprocess.run(["git", "init", "-q", sti], check=True)
    if ignorer:
        with open(os.path.join(sti, ".gitignore"), "w") as f:
            f.write("secrets/\n")
    return sti


class Prover(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.dev = self.tmp.name
        leverer.DEV = self.dev
        self.kvitteringer = []
        self.steg = []

        def kall(metode, sti, kropp=None, **_):
            (self.kvitteringer if sti == "/lever/kvitter" else self.steg).append(kropp)

        self.kall = mock.patch.object(leverer, "kall", kall)
        self.kall.start()

    def tearDown(self):
        self.kall.stop()
        self.tmp.cleanup()

    def ordre(self, til="kontakter"):
        return {
            "id": "o1",
            "navn": "kontakter/postgres-raven/USER",
            "til": til,
            "ider": ["a", "b"],
            "filer": [
                {"sti": "postgres-raven/USER", "verdi": "kontakter"},
                {"sti": "postgres-raven/PASS", "verdi": VERDI},
            ],
        }

    def lever(self, ordre):
        ut = io.StringIO()
        with contextlib.redirect_stdout(ut):
            leverer.lever(ordre)
        self.assertNotIn(VERDI, ut.getvalue())
        return ut.getvalue()

    def test_skriver_filene_med_600_i_mapper_med_700(self):
        r = repo(self.dev, "kontakter")
        self.lever(self.ordre())
        pass_fil = os.path.join(r, "secrets/postgres-raven/PASS")
        with open(pass_fil) as f:
            self.assertEqual(f.read(), VERDI)
        self.assertEqual(stat.S_IMODE(os.stat(pass_fil).st_mode), 0o600)
        self.assertEqual(stat.S_IMODE(os.stat(os.path.join(r, "secrets")).st_mode), 0o700)
        self.assertEqual(stat.S_IMODE(os.stat(os.path.join(r, "secrets/postgres-raven")).st_mode), 0o700)
        self.assertEqual(self.kvitteringer, [{"id": "o1", "ok": True, "ider": ["a", "b"]}])
        self.assertEqual(subprocess.run(["git", "-C", r, "status", "--porcelain"], capture_output=True, text=True).stdout.strip(), "?? .gitignore")

    def test_finner_repo_med_store_bokstaver(self):
        r = repo(self.dev, "WifiOmada")
        self.lever(self.ordre(til="wifiomada"))
        self.assertTrue(os.path.isfile(os.path.join(r, "secrets/postgres-raven/PASS")))

    def test_flere_treff_uten_hensyn_til_store_bokstaver_avvises(self):
        repo(self.dev, "WifiOmada")
        repo(self.dev, "WIFIOMADA")
        self.lever(self.ordre(til="wifiomada"))
        self.assertFalse(self.kvitteringer[0]["ok"])

    def test_ny_levering_erstatter_den_gamle(self):
        r = repo(self.dev, "kontakter")
        self.lever(self.ordre())
        o = self.ordre()
        o["filer"][1]["verdi"] = "ny"
        self.lever(o)
        with open(os.path.join(r, "secrets/postgres-raven/PASS")) as f:
            self.assertEqual(f.read(), "ny")
        self.assertEqual(sorted(os.listdir(os.path.join(r, "secrets/postgres-raven"))), ["PASS", "USER"])

    def test_avviser_repo_uten_secrets_i_gitignore(self):
        r = repo(self.dev, "kontakter", ignorer=False)
        ut = self.lever(self.ordre())
        self.assertFalse(os.path.exists(os.path.join(r, "secrets")))
        self.assertFalse(self.kvitteringer[0]["ok"])
        self.assertIn("ikke utelatt fra Git", self.kvitteringer[0]["melding"])
        self.assertIn("Ikke levert", ut)

    def test_avviser_ukjent_mottaker_og_ugyldige_stier(self):
        self.lever(self.ordre(til="finnes-ikke"))
        self.assertFalse(self.kvitteringer[-1]["ok"])
        self.lever(self.ordre(til="../etc"))
        self.assertFalse(self.kvitteringer[-1]["ok"])
        repo(self.dev, "kontakter")
        o = self.ordre()
        o["filer"][1]["sti"] = "../../x/PASS"
        self.lever(o)
        self.assertFalse(self.kvitteringer[-1]["ok"])
        self.assertFalse(os.path.exists(os.path.join(self.dev, "x")))

    def test_folger_ikke_symbolske_lenker(self):
        r = repo(self.dev, "kontakter")
        utenfor = os.path.join(self.dev, "utenfor")
        os.makedirs(utenfor)
        os.symlink(utenfor, os.path.join(r, "secrets"))
        self.lever(self.ordre())
        self.assertFalse(self.kvitteringer[-1]["ok"])
        self.assertEqual(os.listdir(utenfor), [])


class FalskDocker:
    """Containere som leser filene sine ved omstart, slik Docker ville gjort.

    `frisk(navn, innhold)` avgjør helsen ut fra det containeren leste da
    den sist startet. Verdiene skrives aldri ut."""

    def __init__(self, containere, frisk, helsesjekk=True):
        self.containere = containere  # navn -> liste med monterte stier
        self.frisk = frisk
        self.helsesjekk = helsesjekk
        self.lest = {}
        self.omstarter = []

    def les(self, navn):
        innhold = []
        for sti in self.containere[navn]:
            for rot, _, filer in os.walk(sti) if os.path.isdir(sti) else [(os.path.dirname(sti), [], [os.path.basename(sti)])]:
                for f in sorted(filer):
                    with open(os.path.join(rot, f)) as fil:
                        innhold.append(fil.read())
        self.lest[navn] = innhold

    def __call__(self, *args, **_):
        svar = mock.Mock(returncode=0, stdout="")
        if args[:2] == ("ps", "-q"):
            svar.stdout = "\n".join(self.containere)
        elif args[0] == "restart":
            self.omstarter.append(args[1])
            self.les(args[1])
        elif args[:2] == ("inspect", "--format"):
            navn = args[3]
            ok = self.frisk(navn, self.lest.get(navn, []))
            tilstand = {"Running": ok or self.helsesjekk, "Restarting": False, "StartedAt": str(len(self.omstarter))}
            if self.helsesjekk:
                tilstand["Health"] = {"Status": "healthy" if ok else "unhealthy"}
            svar.stdout = json.dumps(tilstand)
        elif args[0] == "inspect":
            svar.stdout = json.dumps(
                [{"Name": "/" + n, "Mounts": [{"Type": "bind", "Source": s} for s in self.containere[n]]} for n in args[1:]]
            )
        return svar


class Omstart(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.dev = self.tmp.name
        leverer.DEV = self.dev
        self.kvitteringer = []
        self.steg = []

        def kall(metode, sti, kropp=None, **_):
            (self.kvitteringer if sti == "/lever/kvitter" else self.steg).append(kropp)

        self.lapper = [
            mock.patch.object(leverer, "kall", kall),
            mock.patch.object(leverer, "VENT_STABIL", 0),
            mock.patch.object(leverer.time, "sleep", lambda _: None),
        ]
        for lapp in self.lapper:
            lapp.start()
        self.repo = repo(self.dev, "kontakter")
        self.pass_fil = os.path.join(self.repo, "secrets/postgres-raven/PASS")

    def tearDown(self):
        for lapp in self.lapper:
            lapp.stop()
        self.tmp.cleanup()

    def ordre(self, verdi=VERDI, omstart=True):
        return {
            "id": "o1",
            "navn": "kontakter/postgres-raven/USER",
            "til": "kontakter",
            "ider": ["a", "b"],
            "omstart": omstart,
            "filer": [
                {"sti": "postgres-raven/USER", "verdi": "kontakter"},
                {"sti": "postgres-raven/PASS", "verdi": verdi},
            ],
        }

    def lever(self, ordre, docker):
        ut = io.StringIO()
        with mock.patch.object(leverer, "docker", docker), contextlib.redirect_stdout(ut):
            leverer.lever(ordre)
        self.assertNotIn(VERDI, ut.getvalue())
        self.assertNotIn(VERDI, json.dumps(self.kvitteringer + self.steg))
        return self.kvitteringer[-1]

    def innhold(self):
        with open(self.pass_fil) as f:
            return f.read()

    def test_starter_bare_containerne_som_leser_filene(self):
        docker = FalskDocker(
            {
                "kontakter": [self.pass_fil],
                "kontakter-hjelper": [os.path.join(self.repo, "secrets/postgres-raven")],
                "ravnkodr": [self.dev],
                "annen": [os.path.join(self.repo, "secrets/gatewayapi/TOKEN-VALUE")],
                "nabo": [os.path.join(self.dev, "nabo/secrets/postgres-raven/PASS")],
            },
            lambda navn, lest: True,
        )
        k = self.lever(self.ordre(), docker)
        self.assertEqual(docker.omstarter, ["kontakter", "kontakter-hjelper"])
        self.assertEqual(k, {"id": "o1", "ok": True, "ider": ["a", "b"], "omstart": {"containere": ["kontakter", "kontakter-hjelper"], "helse": "frisk"}})
        self.assertEqual([s["steg"] for s in self.steg], ["skriver", "omstart"])
        self.assertEqual(self.innhold(), VERDI)

    def test_uten_omstart_rores_ikke_docker(self):
        docker = mock.Mock(side_effect=AssertionError("Docker skal ikke kalles"))
        k = self.lever(self.ordre(omstart=False), docker)
        self.assertEqual(k, {"id": "o1", "ok": True, "ider": ["a", "b"]})

    def test_ingen_leser_filene(self):
        docker = FalskDocker({"ravnkodr": [self.dev]}, lambda navn, lest: True)
        k = self.lever(self.ordre(), docker)
        self.assertEqual(k["omstart"], {"containere": [], "helse": "ingen"})
        self.assertTrue(k["ok"])
        self.assertEqual(docker.omstarter, [])

    def test_bitvordr_startes_aldri_pa_nytt(self):
        docker = FalskDocker({"bitvordr": [self.pass_fil]}, lambda navn, lest: True)
        k = self.lever(self.ordre(), docker)
        self.assertEqual((k["omstart"]["helse"], docker.omstarter), ("ingen", []))

    def test_uten_helsesjekk_holder_det_at_den_gar(self):
        docker = FalskDocker({"kontakter": [self.pass_fil]}, lambda navn, lest: True, helsesjekk=False)
        k = self.lever(self.ordre(), docker)
        self.assertEqual(k["omstart"], {"containere": ["kontakter"], "helse": "kjorer"})

    def test_ikke_frisk_setter_tilbake_de_forrige_filene(self):
        docker = FalskDocker({"kontakter": [self.pass_fil]}, lambda navn, lest: "gammel" in lest)
        self.lever(self.ordre(verdi="gammel"), docker)
        self.assertEqual(self.kvitteringer[-1]["omstart"]["helse"], "frisk")
        k = self.lever(self.ordre(), docker)
        self.assertEqual(k["ok"], False)
        self.assertEqual(k["omstart"], {"containere": ["kontakter"], "helse": "rullet_tilbake"})
        self.assertEqual(k["melding"], "kontakter ble ikke frisk med den nye verdien.")
        self.assertNotIn("ider", k)
        self.assertEqual(self.innhold(), "gammel")
        self.assertEqual(stat.S_IMODE(os.stat(self.pass_fil).st_mode), 0o600)
        # Startet på nytt med den nye, og en gang til med den forrige.
        self.assertEqual(docker.omstarter, ["kontakter"] * 3)
        self.assertEqual(self.steg[-1]["steg"], "tilbake")
        self.assertEqual(docker.lest["kontakter"], ["gammel"])

    def test_container_som_stopper_uten_helsesjekk_rulles_tilbake(self):
        docker = FalskDocker({"kontakter": [self.pass_fil]}, lambda navn, lest: "gammel" in lest, helsesjekk=False)
        self.lever(self.ordre(verdi="gammel"), docker)
        with mock.patch.object(leverer.time, "monotonic", mock.Mock(side_effect=range(0, 10000, 31))):
            k = self.lever(self.ordre(), docker)
        self.assertEqual(k["omstart"]["helse"], "rullet_tilbake")
        self.assertEqual(self.innhold(), "gammel")

    def test_forste_installasjon_har_ingenting_a_ga_tilbake_til(self):
        docker = FalskDocker({"kontakter": [os.path.join(self.repo, "secrets/postgres-raven")]}, lambda navn, lest: False)
        k = self.lever(self.ordre(), docker)
        self.assertEqual(k["ok"], True)
        self.assertEqual(k["omstart"]["helse"], "syk")
        self.assertIn("ble ikke frisk etter omstart", k["melding"])
        self.assertEqual(self.innhold(), VERDI)

    def test_heller_ikke_frisk_med_den_forrige(self):
        docker = FalskDocker({"kontakter": [self.pass_fil]}, lambda navn, lest: False)
        self.lever(self.ordre(verdi="gammel", omstart=False), docker)
        k = self.lever(self.ordre(), docker)
        self.assertEqual(k["omstart"]["helse"], "rullet_tilbake")
        self.assertIn("heller ikke frisk med den forrige", k["melding"])
        self.assertEqual(self.innhold(), "gammel")

    def test_docker_som_ikke_svarer_gir_usikker_og_filene_blir_liggende(self):
        def docker(*args, **_):
            raise subprocess.TimeoutExpired("docker", 1)

        k = self.lever(self.ordre(), docker)
        self.assertEqual((k["ok"], k["omstart"]["helse"]), (True, "usikker"))
        self.assertIn("omstarten kunne ikke fullføres", k["melding"])
        self.assertEqual(self.innhold(), VERDI)

    def test_helsesjekk_som_ikke_svarer_gir_usikker(self):
        class Treg(FalskDocker):
            def __call__(self, *args, **kw):
                svar = super().__call__(*args, **kw)
                if args[:2] == ("inspect", "--format"):
                    svar.stdout = json.dumps({"Running": True, "Restarting": False, "StartedAt": "1", "Health": {"Status": "starting"}})
                return svar

        docker = Treg({"kontakter": [self.pass_fil]}, lambda navn, lest: True)
        with mock.patch.object(leverer.time, "monotonic", mock.Mock(side_effect=range(0, 100000, 60))):
            k = self.lever(self.ordre(), docker)
        self.assertEqual((k["ok"], k["omstart"]["helse"]), (True, "usikker"))


if __name__ == "__main__":
    unittest.main()
