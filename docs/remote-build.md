# Offload Linux Tauri compilation to a Debian/Ubuntu server

This document describes building the Rust backend on a Linux server and running
it locally on the developer's Arch Linux desktop. The release workflow also builds the frontend remotely. Running
`pnpm tauri dev` on the laptop starts a local Cargo build.

**Compatibility conditions:** both machines must use the same CPU architecture
(e.g. x86_64), and the local machine must provide dynamic libraries required by
the server-built ELF. Building on an older/equal glibc baseline is generally
more portable than building on a newer one. Check `ldd` after transfer.

## 1. Server prerequisites

Here `kiyoromi` is an SSH alias that logs in as root on Debian/Ubuntu. If
your alias uses a non-root user, use `sudo` for `apt-get`. Do not interchange
SSH aliases that connect to different users or home directories.

```bash
ssh kiyoromi 'id -un; . "$HOME/.cargo/env"; rustc --version; cargo --version'
ssh kiyoromi 'apt-get update && apt-get install -y \
  build-essential pkg-config clang libclang-dev libv4l-dev \
  libwebkit2gtk-4.1-dev libayatana-appindicator3-dev \
  librsvg2-dev libssl-dev libxdo-dev patchelf nasm'
```

When `v4l2-sys-mit` fails with "Unable to find libclang", install
`libclang-dev`. In unusual LLVM layouts, set `LIBCLANG_PATH` to the
directory containing `libclang.so`.

## 2. Build in an isolated directory and retrieve the binary

Run this in Bash from the checkout root. The server needs Node, pnpm and
the Rust toolchain. This sends source files and model weights only. The
frontend, Cargo output, temporary files and dependency caches all stay in
a private build directory. The remote trap removes it after transfer,
including on an ordinary command failure. Check the printed path after an
interrupted SSH session.

```bash
set -euo pipefail
bash scripts/fetch-yunet-dynamic.sh
out=app/desktop/src-tauri/target/release
mkdir -p "$out"
binary=$(mktemp "$out/attentracker.XXXXXXXX")
trap 'rm -f -- "$binary"' EXIT
tar cf - Cargo.toml Cargo.lock crates models/yunet{,-dynamic}.onnx \
  assets/icons/icon.jpg \
  app/desktop/{index.html,package.json,pnpm-lock.yaml,pnpm-workspace.yaml,src,tsconfig.json,vite.config.ts} \
  app/desktop/src-tauri/{Cargo.toml,Cargo.lock,src,build.rs,capabilities,tauri.conf.json} |
ssh kiyoromi '
  set -eu
  exec 3>&1 1>&2
  d=$(mktemp -d /var/tmp/attentracker.XXXXXXXX)
  echo "$d"
  trap "cd /; rm -rf -- $d; test ! -e $d" EXIT
  cd "$d"
  export TMPDIR="$d" XDG_CACHE_HOME="$d/cache" CARGO_HOME="$d/cargo" CARGO_BUILD_JOBS=2
  tar xf -
  cd app/desktop
  HOME="$d" pnpm install --store-dir="$d/store" --frozen-lockfile
  HOME="$d" pnpm build
  cd src-tauri
  nice -n 15 cargo build --locked --release --features tauri/custom-protocol
  cat target/release/attentracker-desktop >&3
' > "$binary"
test -s "$binary"
chmod 700 "$binary"
ldd "$binary"
trap - EXIT
echo "$binary"
```

Check for missing shared libraries before starting the new executable.
Each run creates a separate file so the existing executable stays intact.
The embedded UI and models work without Vite or the checkout. Only set
`ATTENT_MODEL_PATH` when testing a compatible model override.

## 3. Development server

To build a debug binary instead, omit `--release --features tauri/custom-protocol`
and copy the executable from `target/debug/`. Start the Vite server on the
laptop with `pnpm --dir app/desktop dev`, then launch that debug binary.
