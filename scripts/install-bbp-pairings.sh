#!/usr/bin/env bash
# Build and install the Apache-2.0 bbpPairings v6.0.0 engine for exact
# FIDE Dutch pairing. The engine remains a separate executable; OpenSwissManager
# invokes it through its documented TRF(x)-style command-line interface.
set -euo pipefail

VERSION="v6.0.0"
# Commit referenced by the annotated upstream v6.0.0 tag. Verifying the
# checkout protects the build against a moved or compromised mutable tag.
EXPECTED_COMMIT="16a000f9811de322b0e835d5643198226165b5a9"
ROOT="${XDG_DATA_HOME:-$HOME/.local/share}/openswissmanager/bbpPairings"
BUILD_DIR="$ROOT/src"
mkdir -p "$ROOT"

verify_commit() {
  local revision="$1"
  local commit
  commit="$(git -C "$BUILD_DIR" rev-parse "$revision")"
  if [ "$commit" != "$EXPECTED_COMMIT" ]; then
    echo "bbpPairings source commit mismatch: expected $EXPECTED_COMMIT for $VERSION, got $commit" >&2
    exit 1
  fi
}

if [ ! -d "$BUILD_DIR/.git" ]; then
  rm -rf "$BUILD_DIR"
  git clone --depth 1 --branch "$VERSION" https://github.com/BieremaBoyzProgramming/bbpPairings "$BUILD_DIR"
  verify_commit 'HEAD^{commit}'
else
  git -C "$BUILD_DIR" fetch --depth 1 origin "refs/tags/$VERSION"
  verify_commit 'FETCH_HEAD^{commit}'
  git -C "$BUILD_DIR" checkout -q FETCH_HEAD
fi

CXX_BIN="${CXX:-}"
if [ -z "$CXX_BIN" ]; then
  for candidate in g++-16 g++-15 g++-14 g++-13 g++; do
    if command -v "$candidate" >/dev/null 2>&1; then
      CXX_BIN="$candidate"
      break
    fi
  done
fi
if [ -z "$CXX_BIN" ]; then
  echo "No C++20 compiler found. Install GCC 13+ or set CXX=/path/to/g++." >&2
  exit 1
fi

# Use a conservative flag set instead of the upstream maintainer flags: some
# upstream warnings are GCC-version-specific, while macOS' g++ is often clang.
make -C "$BUILD_DIR" clean >/dev/null 2>&1 || true
make -C "$BUILD_DIR" -j"${JOBS:-4}" CXX="$CXX_BIN" \
  optional_cxxflags='-std=c++20 -O3 -DNDEBUG -DVERSION_INFO=\"v6.0.0\"'
cp "$BUILD_DIR/bbpPairings.exe" "$ROOT/bbpPairings.exe"
chmod +x "$ROOT/bbpPairings.exe"

cat <<MSG
Installed bbpPairings $VERSION:
  $ROOT/bbpPairings.exe

OpenSwissManager auto-detects this managed installation. You can also set:
  export BBP_PAIRINGS="$ROOT/bbpPairings.exe"

Use it explicitly with:
  swiss-manager pair TOURNAMENT_ID --engine bbp
MSG
