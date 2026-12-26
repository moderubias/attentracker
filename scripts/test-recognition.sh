#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
bash scripts/fetch-optional-models.sh nanodet
fixture=$(mktemp --suffix=.png)
trap 'rm -f -- "$fixture"' EXIT
curl -fsSL --retry 2 https://raw.githubusercontent.com/scikit-image/scikit-image/v0.24.0/skimage/data/astronaut.png -o "$fixture"
echo "88431cd9653ccd539741b555fb0a46b61558b301d4110412b5bc28b5e3ea6cb5  $fixture" | sha256sum -c -
ATTENT_TEST_PORTRAIT="$fixture" ATTENT_TEST_DYNAMIC_YUNET="$PWD/models/yunet-dynamic.onnx" \
  cargo test --locked -p attent-model --test recognition -- --ignored --nocapture
