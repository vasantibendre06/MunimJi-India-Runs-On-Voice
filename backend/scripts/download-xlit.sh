#!/usr/bin/env bash
# Downloads the Hindi→Roman transliteration model (AI4Bharat IndicXlit, CTranslate2 build, ~44 MB)
# into backend/models/indicxlit/. Run once per machine, inside the xlit virtualenv.
set -euo pipefail
DIR="$(cd "$(dirname "$0")/.." && pwd)/models/indicxlit"
python - "$DIR" <<'PY'
import sys
from huggingface_hub import snapshot_download
snapshot_download("Singla0009/all-indic-transliteration", local_dir=sys.argv[1], allow_patterns=["indicxlit_indic_en_ct2_fp32/*"])
print("model ready in", sys.argv[1])
PY
