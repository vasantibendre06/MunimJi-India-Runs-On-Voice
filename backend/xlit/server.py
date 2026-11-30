"""Hindi-script → Roman spelling for NEW item names (मिलानो कुकीज़ → milano cookies).

AI4Bharat IndicXlit v1.0 (Indic→English), CTranslate2 build: 44 MB, CPU, offline, MIT.
Runs next to the Rust backend on 127.0.0.1:4100. The backend uses it only to NAME new items;
if this service is down, the backend falls back to its own converter (nothing breaks).

    POST /romanize  {"words": ["मिलानो", "कुकीज़"]}
      → {"results": {"मिलानो": ["milano", "milaano", ...], "कुकीज़": ["cookies", "kukiz", ...]}}
    GET  /health    → {"ok": true}
"""
import json
import os
from functools import lru_cache
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

import ctranslate2

HERE = os.path.dirname(os.path.abspath(__file__))
MODEL_DIR = os.environ.get("XLIT_MODEL_DIR", os.path.join(HERE, "..", "models", "indicxlit", "indicxlit_indic_en_ct2_fp32"))
PORT = int(os.environ.get("XLIT_PORT", "4100"))
# 127.0.0.1 when run next to the backend; 0.0.0.0 inside Docker (other containers connect to it).
HOST = os.environ.get("XLIT_HOST", "127.0.0.1")
CANDIDATES = 4

translator = ctranslate2.Translator(MODEL_DIR, device="cpu")


@lru_cache(maxsize=20000)
def romanize(word: str) -> tuple[str, ...]:
    """Up to CANDIDATES spellings, best first."""
    tokens = ["__hi__"] + list(word)
    res = translator.translate_batch([tokens], beam_size=CANDIDATES, num_hypotheses=CANDIDATES)[0]
    seen, out = set(), []
    for hyp in res.hypotheses:
        s = "".join(hyp).strip().lower()
        if s and s not in seen:
            seen.add(s)
            out.append(s)
    return tuple(out)


class Handler(BaseHTTPRequestHandler):
    def _send(self, code: int, body: dict) -> None:
        data = json.dumps(body, ensure_ascii=False).encode()
        self.send_response(code)
        self.send_header("content-type", "application/json; charset=utf-8")
        self.send_header("content-length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def do_GET(self) -> None:
        self._send(200, {"ok": True}) if self.path == "/health" else self._send(404, {"error": "not found"})

    def do_POST(self) -> None:
        if self.path != "/romanize":
            return self._send(404, {"error": "not found"})
        try:
            body = json.loads(self.rfile.read(int(self.headers.get("content-length", 0))) or b"{}")
            words = [w for w in body.get("words", []) if isinstance(w, str) and w.strip()][:50]
            self._send(200, {"results": {w: list(romanize(w.strip())) for w in words}})
        except Exception as e:  # never crash the service on one bad request
            self._send(400, {"error": str(e)})

    def log_message(self, *_args) -> None:  # quiet
        pass


if __name__ == "__main__":
    print(f"xlit ready on {HOST}:{PORT} (model {MODEL_DIR})", flush=True)
    ThreadingHTTPServer((HOST, PORT), Handler).serve_forever()
