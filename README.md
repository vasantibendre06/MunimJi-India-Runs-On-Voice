# MunimJi — voice khata for Indian shops

## Run with Docker (one command)

```bash
docker compose up --build
```

Then open **http://localhost:3000**. Sign in with the demo number **9999999999** — the login code is shown on
screen (no SMS needed). Any other number creates a new, empty shop.

- No secret keys are needed. Optional settings: copy `.env.example` to `.env` (not required).
- First build takes a while (Rust compile + public model downloads ≈ 330 MB); later starts are fast.
- Services: `web` (app, port 3000) · `backend` (API, port 4000, also used by the phone app) ·
  `dynamodb` (DynamoDB Local, data kept in a Docker volume) · `xlit` (spelling of new item names).
- The wake word "MunimJi" needs a Picovoice key and is off without it (Settings shows that); hold the mic to speak.
