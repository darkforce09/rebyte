#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
DST="$(cd "${SCRIPT_DIR}/.." && pwd)"
SRC="${1:-/home/Samuel/projects/disk_2/arma/arma_3/a3-cpp}"

if [[ ! -d "${SRC}/crates/rebyte" ]]; then
  echo "error: source does not look like a3-cpp: ${SRC}" >&2
  exit 1
fi

echo "Syncing rebyte tooling"
echo "  from: ${SRC}"
echo "  to:   ${DST}"

# Workspace and toolchain root files
for f in \
  Cargo.toml \
  Cargo.lock \
  rust-toolchain.toml \
  clippy.toml \
  rustfmt.toml \
  .editorconfig \
  .gitattributes
do
  cp -a "${SRC}/${f}" "${DST}/${f}"
done

# Directories synced verbatim
mkdir -p "${DST}/.cargo" "${DST}/.github/workflows"
rsync -a --delete "${SRC}/.cargo/" "${DST}/.cargo/"
rsync -a --delete "${SRC}/.github/workflows/" "${DST}/.github/workflows/"
rsync -a --delete "${SRC}/crates/" "${DST}/crates/"
rsync -a --delete "${SRC}/tools/" "${DST}/tools/"
rsync -a --delete "${SRC}/native/" "${DST}/native/"
rsync -a --delete --exclude='status/' "${SRC}/documentation/" "${DST}/documentation/"

if command -v cargo >/dev/null 2>&1; then
  (cd "${DST}" && CARGO_BUILD_JOBS=4 cargo xtask code-map)
fi

echo
echo "Sync complete. Git status:"
git -C "${DST}" status --short
