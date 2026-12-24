# Contributing

Thank you for helping. For a larger change, open an issue first so we can agree on it before you spend time.

## Reporting a problem

Use the [bug form](https://github.com/fabwaseem/typechest/issues/new/choose). If a font or document is read wrongly, say which program made it. **Only attach files you may share.** Most commercial fonts do not allow it, and a client's layout is private. A small file made with an open font is best.

Report security problems [privately](SECURITY.md).

## Changing code

1. Follow [Development](docs/DEVELOPMENT.md) to build and run Typechest.
2. Keep one topic to a pull request.
3. Add a test for what you change.
4. Run the checks:

```sh
pnpm lint
pnpm typecheck
pnpm headers
pnpm test
cd src-tauri
cargo clippy --all-targets -- -D warnings
cargo test
```

## Rules that protect people's fonts

- Never change, move or delete a font file unless the user asked for exactly that.
- Turning a font on must be undone completely by turning it off, also after a crash.
- Read fonts and documents only in the helper process.
- Tests may turn on only fixture fonts, whose names start with "TC Fixture".
- Only openly licensed fonts may be in the repository. Add their licence text and a line in `THIRD-PARTY.md`.

## Licence

Contributions are under AGPL-3.0-only, like the rest of Typechest. New source files start with the licence header. `node tools/headers.mjs --fix` adds it.

Please follow the [code of conduct](CODE_OF_CONDUCT.md).
