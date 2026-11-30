#!/usr/bin/env bash
# Downloads the local NLP model into backend/models/. Run once per machine (dev laptop, EC2).
# Default: multilingual-e5-base (~280 MB, best on the held-out test). Pass "small" for the
# lighter model (~135 MB, less accurate): ./scripts/download-model.sh small
set -euo pipefail
SIZE="${1:-base}"
NAME="multilingual-e5-$SIZE"
DIR="$(cd "$(dirname "$0")/.." && pwd)/models/$NAME"
BASE="https://huggingface.co/Xenova/$NAME/resolve/main"
mkdir -p "$DIR"
curl -fL -o "$DIR/model.onnx" "$BASE/onnx/model_quantized.onnx"
curl -fL -o "$DIR/tokenizer.json" "$BASE/tokenizer.json"
echo "Model ready in $DIR"
