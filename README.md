# mailtm-rust-playground

mail.tm temporary email API — monolithic example for the Rust Playground.

Paste [`mailtm_playground.rs`](mailtm_playground.rs) into https://play.rust-lang.org and add these dependencies via **Tools → Add dependency**:

- `reqwest` (features: `blocking`, `json`)
- `serde` (derive)
- `serde_json`

## API reference

Hydra / JSON-LD API documentation: https://api.mail.tm/docs.jsonld

## What it covers

| Endpoint | Purpose |
|---|---|
| `GET /domains` | list available email domains |
| `POST /accounts` | create an account |
| `POST /token` | obtain a Bearer token |
| `GET /me` | current account info |
| `GET /messages` | list messages (Hydra collection) |
| `GET /messages/{id}` | retrieve one message |
| `PATCH /messages/{id}` | update a message (mark seen) |
| `GET /messages/{id}/source` | raw message source |
| `DELETE /accounts/{id}` | delete the account |

Hydra details handled: `hydra:member` collections, full-path `@id`s, RFC 7807 error bodies.
