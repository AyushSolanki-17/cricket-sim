@AGENTS.md

# Claude-specific notes

- The rules above apply in full. In particular: **read `docs/kb/index.md`
  first, and update `docs/kb` in the same change as any feature, behaviour,
  API, data, workflow or decision change**. Then run
  `pnpm kb:build && pnpm kb:check`.
- `cargo` is not on PATH in non-login shells: run `source ~/.cargo/env`
  first.
