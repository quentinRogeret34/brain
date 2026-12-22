#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."

REPO=quentinRogeret34/brain
VERSION=$(jq -r .version crates/app/tauri.conf.json)
TAG="v$VERSION"
SIGNING_KEY="$HOME/.tauri/brain-updater.key"
GOOGLE_ENV="$HOME/.tauri/brain-google.env"
BUNDLE=target/release/bundle
DIST=target/dist
SIGS=target/dist-sigs

die() {
  echo "Erreur : $*" >&2
  exit 1
}

build() {
  [ "$(uname -sm)" = "Darwin arm64" ] || die "la compilation demande un Mac Apple Silicon."
  [ -f "$SIGNING_KEY" ] || die "clé de signature introuvable : $SIGNING_KEY"
  [ -f "$GOOGLE_ENV" ] || die "identifiants Google introuvables : $GOOGLE_ENV (BRAIN_GOOGLE_CLIENT_ID=... et BRAIN_GOOGLE_CLIENT_SECRET=...)"
  [ "$(tr -d '\n' < "$SIGNING_KEY.pub")" = "$(jq -r .plugins.updater.pubkey crates/app/tauri.conf.json)" ] ||
    die "$SIGNING_KEY ne correspond pas à la clé publique de tauri.conf.json."

  set -a
  . "$GOOGLE_ENV"
  set +a
  : "${BRAIN_GOOGLE_CLIENT_ID:?}" "${BRAIN_GOOGLE_CLIENT_SECRET:?}"
  TAURI_SIGNING_PRIVATE_KEY=$(cat "$SIGNING_KEY")
  export TAURI_SIGNING_PRIVATE_KEY TAURI_SIGNING_PRIVATE_KEY_PASSWORD=""
  # CI=true builds the .dmg without driving the Finder.
  export CI=true
  # Panic messages would otherwise ship the home folder path in the public binaries.
  export RUSTFLAGS="--remap-path-prefix=$HOME=/home"
  export CFLAGS="-ffile-prefix-map=$HOME=/home" CXXFLAGS="-ffile-prefix-map=$HOME=/home"

  echo "Compilation de Brain $VERSION pour macOS"
  rm -rf "$DIST" "$SIGS" "$BUNDLE/dmg" "$BUNDLE/macos"
  mkdir -p "$DIST" "$SIGS" crates/app/binaries
  cargo build --release -p brain-mcp
  cp target/release/brain-mcp crates/app/binaries/brain-mcp-aarch64-apple-darwin
  (cd crates/app && npx -y @tauri-apps/cli@2 build --bundles app,dmg --config '{"bundle":{"externalBin":["binaries/brain-mcp"]}}')

  local bin="$BUNDLE/macos/Brain.app/Contents/MacOS"
  grep -aqF "$BRAIN_GOOGLE_CLIENT_ID" "$bin/brain-app" || die "les identifiants Google ne sont pas dans l'app."
  ! grep -aqF "$HOME" "$bin/brain-app" "$bin/brain-mcp" || die "les binaires contiennent le chemin $HOME."

  cp "$BUNDLE/dmg/Brain_${VERSION}_aarch64.dmg" "$DIST/"
  cp "$BUNDLE/macos/Brain.app.tar.gz" "$DIST/Brain-macos-arm64.app.tar.gz"
  cp "$BUNDLE/macos/Brain.app.tar.gz.sig" "$SIGS/macos.sig"
  tar --no-mac-metadata --uid 0 --gid 0 --uname root --gname wheel \
    -czf "$DIST/brain-mcp-macos-arm64.tar.gz" -C "$bin" brain-mcp
  echo "Fichiers macOS prêts dans $DIST"
}

release_exists() {
  gh release view "$TAG" -R "$REPO" > /dev/null 2>&1
}

check_ready() {
  [ -z "$(git status --porcelain)" ] || die "des changements ne sont pas commités."
  [ "$(git branch --show-current)" = main ] || die "la branche courante n'est pas main."
  git fetch --quiet --tags origin
  [ "$(git rev-parse HEAD)" = "$(git rev-parse origin/main)" ] || die "main n'est pas synchronisée avec GitHub."
  grep -q "^version = \"$VERSION\"" Cargo.toml || die "Cargo.toml et tauri.conf.json n'ont pas la même version."
  grep -q "^## $VERSION " CHANGELOG.md || die "CHANGELOG.md n'a pas de section $VERSION."
  ! release_exists || die "la release $TAG existe déjà. Change la version avant de publier."
  if git rev-parse -q --verify "refs/tags/$TAG" > /dev/null; then
    git diff --quiet "$TAG" HEAD -- . ':!site' || die "le code a changé depuis le tag $TAG."
  fi

  local ci
  ci=$(gh run list -R "$REPO" --workflow ci.yml --commit "$(git rev-parse HEAD)" -L 1 --json databaseId -q '.[0].databaseId // empty')
  [ -n "$ci" ] || die "aucune CI trouvée pour le dernier commit."
  echo "Attente de la CI"
  gh run watch "$ci" -R "$REPO" --exit-status --interval 20 > /dev/null || die "la CI a échoué : gh run view $ci"
}

fetch_linux() {
  local run="" job="" tries=0
  while [ -z "$run" ]; do
    [ $((tries += 1)) -le 24 ] || die "le workflow de release n'a pas démarré."
    sleep 5
    run=$(gh run list -R "$REPO" --workflow release.yml --branch "$TAG" -L 1 --json databaseId -q '.[0].databaseId // empty')
  done
  echo "Attente du build Linux sur GitHub (run $run)"
  until [[ "$job" == completed* ]]; do
    [ -z "$job" ] || sleep 20
    job=$(gh run view "$run" -R "$REPO" --json jobs -q '.jobs[] | select(.name | startswith("Linux")) | "\(.status) \(.conclusion)"') || job="inconnu"
  done
  [ "$job" = "completed success" ] || die "le build Linux a échoué : gh run view $run"
  gh run download "$run" -R "$REPO" -n brain-linux-x86_64 -D "$DIST"
  mv "$DIST/Brain-linux-x86_64.AppImage.sig" "$SIGS/linux.sig"

  # Left running, the workflow would publish the same release a second time.
  gh run cancel "$run" -R "$REPO" > /dev/null 2>&1 || true
  until [ "$(gh run view "$run" -R "$REPO" --json status -q .status)" = completed ]; do sleep 5; done
}

publish() {
  local base="https://github.com/$REPO/releases/download/$TAG" notes="$SIGS/notes.md"
  jq -n \
    --arg version "$VERSION" \
    --arg date "$(date -u +%Y-%m-%dT%H:%M:%SZ)" \
    --arg mac_sig "$(cat "$SIGS/macos.sig")" \
    --arg mac_url "$base/Brain-macos-arm64.app.tar.gz" \
    --arg linux_sig "$(cat "$SIGS/linux.sig")" \
    --arg linux_url "$base/Brain-linux-x86_64.AppImage" \
    '{version: $version, pub_date: $date, notes: "Voir CHANGELOG.md", platforms: {
      "darwin-aarch64": {signature: $mac_sig, url: $mac_url},
      "linux-x86_64": {signature: $linux_sig, url: $linux_url}
    }}' > "$DIST/latest.json"
  awk '/^ *body: \|/ {body = 1; next} body && (/^            / || /^$/) {print substr($0, 13); next} body {exit}' \
    .github/workflows/release.yml > "$notes"
  [ -s "$notes" ] || die "texte de release introuvable dans release.yml."

  ! release_exists || die "la release $TAG a été publiée entre-temps par GitHub."
  gh release create "$TAG" "$DIST"/* -R "$REPO" --draft --verify-tag --title "Brain $TAG" --generate-notes --notes-file "$notes"
  diff \
    <(gh release view "$TAG" -R "$REPO" --json assets -q '.assets[] | "\(.digest | sub("sha256:"; ""))  \(.name)"' | sort) \
    <(cd "$DIST" && shasum -a 256 -- * | sort) ||
    die "les fichiers envoyés diffèrent des fichiers locaux. La release reste en brouillon."
  gh release edit "$TAG" -R "$REPO" --draft=false --latest
}

deploy() {
  check_ready
  build
  if ! git rev-parse -q --verify "refs/tags/$TAG" > /dev/null; then git tag "$TAG"; fi
  git push --quiet origin "refs/tags/$TAG"
  fetch_linux
  publish
  echo "Brain $VERSION est publiée."
}

case "${1:-}" in
  build | deploy) "$1" ;;
  *) die "usage : scripts/release.sh build|deploy" ;;
esac
