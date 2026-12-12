"""Prøvene til leveringsskriptet. Kjøres av sjekk.sh: python3 -m unittest."""
import contextlib
import io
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
        self.kall = mock.patch.object(leverer, "kall", lambda m, s, k=None, **_: self.kvitteringer.append(k))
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


if __name__ == "__main__":
    unittest.main()
