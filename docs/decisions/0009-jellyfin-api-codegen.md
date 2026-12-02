# 0009: Jellyfin API crate is generated from a reduced spec, and tolerates newer servers

Status: accepted (2026-12-02). Implements D6 and plan §6.1. Adds two things the plan does not
mention: only a whitelist of operations is generated, and the generated models are loosened so
that a later server version does not break them.

## Context

D6 asks for models and a low-level client generated from the server's OpenAPI spec, wrapped by a
hand-written `jellyfin` crate. The spec of the minimum supported server (12.4.0, ADR 0007) has 294
paths and 357 schemas. Three properties of it matter for a generator:

- Every JSON body is listed under several media types with the same schema (`application/json`,
  `text/json`, `application/*+json`, and `profile="CamelCase"` / `"PascalCase"` variants).
- Error statuses have different shapes within one operation (an empty 401 next to a
  `ProblemDetails` 404, and a `503 text/html` on everything).
- Nearly every object is marked `additionalProperties: false`, and enums are closed lists.

## Decision

- **Generator: `progenitor` 0.17, builder interface, run by hand.** `tools/codegen` is a standalone
  workspace; `cargo run --manifest-path tools/codegen/Cargo.toml` from the repository root rewrites
  `crates/jellyfin-api/src/generated.rs`, which is checked in. No build script: normal builds do
  not need the generator, and a regeneration shows up as a reviewable diff. Running it twice gives
  the same file.
- **The full spec is checked in unchanged** (`crates/jellyfin-api/spec/jellyfin-12.4.0.json`, only
  re-indented), so endpoints and fields can be checked offline. All reductions happen inside the
  tool at generation time.
- **Only whitelisted operations are generated.** `spec/operations.txt` lists operation ids; the
  tool drops every other operation and every schema they do not reach (82 of 357 for the first
  seven operations, which already come to about 22,900 lines). Using a new endpoint means adding
  a line and regenerating.
- **Only `application/json`, only success responses.** The generator cannot express the mixed
  error shapes as one error type (it panics on them). Without them every non-2xx status comes back
  as an "unexpected response" carrying the status, and the `jellyfin` crate maps it: 401, 403, 404,
  other.
- **Models accept what they do not know.** The tool removes `additionalProperties: false` before
  generating, so unknown fields are ignored instead of rejected, and it adds a
  `#[serde(other)] Unrecognized` variant to every generated enum. Without this, one field or enum
  value added by a later server version makes the whole answer unreadable; a test in
  `crates/jellyfin/tests/client.rs` showed exactly that before the change.
- **No TLS choice in the generated crate.** It depends on `reqwest` without default features; the
  `jellyfin` crate turns on `rustls` natively and nothing on wasm, where the browser's `fetch`
  does TLS.
- **What the spec does not say is taken from the server source and recorded where it is used.**
  So far: the `Authorization` header format, from
  `Jellyfin.Server.Implementations/Security/AuthorizationContext.cs` at v12.4 (see
  `crates/jellyfin/src/identity.rs`). Checked against a real 12.4.0 server: a device name with
  quotes, a comma, a plus sign and a non-ASCII letter arrives intact.

## Testing

- `crates/jellyfin/tests/client.rs`: the wrapper against a mock server replaying answers recorded
  from a real 12.4.0 server. `tests/fixtures/record.py` records them again; the access token is
  replaced with `test-token` before anything is written.
- `crates/jellyfin/tests/live.rs`: the same client against a real server, for what a mock cannot
  prove (that the server accepts the header and query formats). Skipped unless
  `BLITFIN_TEST_SERVER` is set.

## Consequences

- Every field of the generated models is optional, as in the spec. The wrapper decides what a
  missing value means and is the only crate that sees generated types.
- `Unrecognized` exists for reading. Nothing should send it.
- The builder interface also generates a builder per model, which is more than half of the
  generated file. Accepted for now; it costs compile time, not behaviour.
- The tolerance is tested with a made-up answer, not with a real later server version. When one
  exists, run the live test against it.
- Moving the minimum server version means checking in the new spec, changing the path in
  `tools/codegen/src/main.rs`, regenerating and recording the fixtures again.
