---
bump: patch
---

### Changed
- Configuration now uses the published `lino-arguments` crate (0.5.0, Links
  Platform's unified configuration library) instead of the temporary in-tree
  copy under `lib/rust/lino_args/` (removed, ~1,600 lines). The typed getters
  the upstream crate does not provide yet (`getenv_u64`, `getenv_decimal`) live
  in `trader_bot::config` alongside the re-exports, and the `.lenv` auto-load
  search order (`--lenv` argument → `LENV_FILE` → current directory → home)
  is preserved. MSRV remains 1.85 (verified with `cargo +1.85.0 check --locked`).
