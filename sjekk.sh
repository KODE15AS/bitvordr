#!/usr/bin/env bash
# Sjekken: statiske prøver, bygging (svelte-check, vitest, Vite og Rust) og
# Rust-prøvene mot prøvelageret. Grønn når den avslutter med 0. Bruker aldri
# .env, tokenet eller Bitwarden.
set -uo pipefail
cd "$(dirname "$0")"

BILDE="bitvordr-sjekk:latest"
LOGG=$(mktemp)

rydd() {
  docker image rm -f "$BILDE" >/dev/null 2>&1 || true
  rm -f "$LOGG"
}
trap rydd EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

rod() {
  tail -n 60 "$LOGG"
  echo "Sjekken er rød: $1"
  exit 1
}

statisk() {
  local feil=0
  if grep -rnE "src=\"/|href=\"/|fetch\('/|'/api" frontend/index.html frontend/src; then
    echo "Adresse fra roten i flaten (bruk relative adresser)."; feil=1
  fi
  if grep -rhoE 'var\(--[a-z0-9-]+' frontend/src | grep -v -- '--k15-'; then
    echo "var(--…) som ikke er --k15-."; feil=1
  fi
  local compose
  compose=$(grep -vE '^\s*#' compose.yaml)
  local fasit=../raven-platform/webprofil-kode15/kode15.css
  if [ -f "$fasit" ] && ! cmp -s web/kode15.css "$fasit"; then
    echo "web/kode15.css er ikke lik fasiten i raven-platform."; feil=1
  fi
  if [ -n "$(git ls-files .env secrets)" ]; then
    echo ".env eller secrets/ er i Git."; feil=1
  fi
  git check-ignore -q .env || { echo ".env er ikke utelatt fra Git."; feil=1; }
  git check-ignore -q secrets/x || { echo "secrets/ er ikke utelatt fra Git."; feil=1; }
  if grep -qE 'env_file|BWS_ACCESS_TOKEN:' <<<"$compose"; then
    echo "compose.yaml gir tokenet som miljøvariabel. Det skal være en secret."; feil=1
  fi
  grep -q 'environment: BWS_ACCESS_TOKEN' <<<"$compose" || { echo "compose.yaml mangler secreten bws_token."; feil=1; }
  if grep -E ':8001"?\s*$' <<<"$compose"; then
    echo "compose.yaml publiserer port 8001. Den skriver uten innlogging og finnes bare i prøveutgaven."; feil=1
  fi
  if grep -E ':8000"?\s*$' <<<"$compose" | grep -vE '"(127.0.0.1|10.5.0.22):'; then
    echo "compose.yaml publiserer port 8000 utenfor 127.0.0.1 og servernettet."; feil=1
  fi
  if grep -q 'drengr-nett' <<<"$compose"; then
    echo "compose.yaml har drengr-nett: der når andre drenger lytteren utenom rutr-gateway."; feil=1
  fi
  if grep -qE '^\s*LAGER:' <<<"$compose"; then
    echo "compose.yaml setter LAGER. Prøvelageret åpner skriving uten innlogging på 8001."; feil=1
  fi
  if [ "$(grep -c 'Modus::Full' src/main.rs)" != 1 ] || ! grep -B8 'Modus::Full' src/main.rs | grep -q 'if prove {'; then
    echo "src/main.rs: lytteren uten innlogging (Modus::Full) skal bare startes med prøvelageret."; feil=1
  fi
  if grep -rnE '\.(update|delete)\(' src; then
    echo "Kode som overskriver eller sletter i lageret."; feil=1
  fi
  git check-ignore -q data/x && git check-ignore -q run/x || { echo "data/ eller run/ er ikke utelatt fra Git."; feil=1; }
  if grep -nE 'print\(.*verdi' leverer/leverer.py; then
    echo "leverer.py skriver ut en verdi."; feil=1
  fi
  python3 scripts/bestill.py sjekk || { echo "Registeret har filer som ikke følger formatet (scripts/bestill.py)."; feil=1; }
  grep -q 'FLATER: https://kontakter.kode15.app$' <<<"$compose" || { echo "compose.yaml: FLATER skal være akkurat https://kontakter.kode15.app."; feil=1; }
  [ "$(grep -m1 '^## ' README.md)" = "## Lenker" ] || { echo "README.md: «## Lenker» må være første ##-overskrift."; feil=1; }
  return $feil
}

echo "== Statiske prøver"
statisk >"$LOGG" 2>&1 || rod "de statiske prøvene feilet."
echo "Statiske prøver: i orden."

echo "== Leveringsskriptet (python3 -m unittest)"
(cd leverer && python3 -m unittest -q test_leverer) >"$LOGG" 2>&1 || rod "prøvene til leverer.py feiler."
grep -E '^Ran ' "$LOGG" || true

echo "== Bygger (svelte-check, vitest, Vite og Rust)"
docker build --progress=plain --target prove -t "$BILDE" . >"$LOGG" 2>&1 \
  || rod "koden bygger ikke (svelte-check, vitest, Vite eller cargo)."
grep -E 'svelte-check found|Tests +[0-9]+ passed' "$LOGG" | sed -E 's/^#[0-9]+ [0-9.]+ //' || true

echo "== cargo test"
docker run --rm --network none "$BILDE" cargo test --release --locked >"$LOGG" 2>&1 \
  || rod "en Rust-prøve feiler (cargo test)."
grep -E '^test result' "$LOGG" || true

echo "Sjekken er grønn: koden bygger, og prøvene går."
