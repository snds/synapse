---
title: Idempotency keys belong to the client
triggers: [idempotency key, retry safety]
---

# Idempotency keys belong to the client

## For future agent

- **TL;DR:** A server-made idempotency key can't protect a retry the client makes after a timeout. The client must send it.
- **As of:** 2026-10-18 (dated)

Triggers: `idempotency key`, `retry safety`
