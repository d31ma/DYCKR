# Migration note: product error-code prefixes (YCKR, 2026-12-02)

Decision record: `docs/adr/0001-product-error-code-prefixes.md`.

## What changes

Error codes no longer start with `TY`. Each code starts with the prefix of the product whose crate holds it. The
four digits do not change.

| Old | New | Product |
|---|---|---|
| `TY` + 4 digits, reported by KWYCKR | `KW` + the same 4 digits | KWYCKR (Tac, frontend) |
| `TY` + 4 digits, reported by KYCKR | `KY` + the same 4 digits | KYCKR (Yon, backend) |
| `TY` + 4 digits, reported by a YCKR crate | `YC` + the same 4 digits | YCKR (shared crates, `yckr` engine CLI) |
| `TY` + 4 digits, reported by BYCKR | `BY` + the same 4 digits | BYCKR (storage) |

Example: `TY1302` (cannot bind a port) is `KW1302` when the page server reports it and `YC1302` when `yckr-serve`
reports it.

- `TY` codes have no aliases. Text such as `TY1302` no longer parses as a `DiagnosticCode`.
- ADRs and released changelog entries keep `TY` as they were written.

## Contracts

| Contract | Old | New | What changed |
|---|---|---|---|
| diagnostics | v1 | v2 | code pattern `^(KW|KY|YC|BY)[0-9]{4}$`; `contract_version` 2 |
| handler-protocol | v1 | v2 | error code pattern as above; `protocol_version` 2 in every frame |
| hot-update | v1 | v2 | `contract_version` 2; the diagnostics report inside it is diagnostics v2 |

There is no deprecation window. Version 1 stays in `api/` for the old products. New products speak version 2
only, and a v2 reader rejects a v1 document. The fixtures in `api/<contract>/v2/fixtures/` show what v2 accepts
and rejects, including a `TY` code.

## For code that uses YCKR

- `DiagnosticCode` carries a `Product`. Build a code with `Product::Kwyckr.code(1302)` (or `Kyckr`, `Yckr`,
  `Byckr`); it returns `None` above 9999. `DiagnosticCode::PREFIX` and `DiagnosticCode::from_number` are gone.
- `yckr_core::failure::diagnostic` takes a whole `DiagnosticCode` as its first argument. YCKR's own calls use
  `Failure::yckr_code(number)`.
- `DiagnosticReport::v1`, `HotUpdate::v1` and `HandlerCancel::v1` are now `v2`. The handler request and response
  builders write `protocol_version` 2.
- `HandlerProtocolError::CHECK_REJECTED` is `KY2205`.
- A handler adapter must write `"protocol_version": 2` in every frame, including the `ready` frame.
