# Development

## Set up

You need Rust 1.94.1 or later, Node.js 22 or later, pnpm, and [Tauri's system packages](https://v2.tauri.app/start/prerequisites/).

```sh
pnpm install
pnpm tauri dev      # the page is on port 1446
pnpm tauri build    # installers in src-tauri/target/release/bundle
```

## Test files

Some Rust tests need fixture fonts. Make them once:

```sh
bash scripts/ci-setup.sh
```

It downloads openly licensed fonts from fixed versions and checks them. Then it makes renamed and damaged fonts from them. Everything goes to `.fixtures`, which git ignores.

## Checks

```sh
pnpm lint
pnpm typecheck
pnpm headers        # licence header in every source file
pnpm test
cd src-tauri
cargo clippy --all-targets -- -D warnings
cargo test
```

`tests/safety.rs` really turns fonts on, for the current user and only its own "TC Fixture" fonts. It turns them off again even when a test fails.

## Tests in the real app

These drive the debug build through its web view and work **on Windows only**. Run `cargo build` in `src-tauri` first.

| Command | What it covers |
| --- | --- |
| `node e2e/run.mjs` | All features. Compares the user's font list before and after |
| `node e2e/jobs.mjs` | A client job from files to handover |
| `node e2e/limits.mjs` | Stopping a scan, a missing folder, a locked PDF. Needs Python with pypdf |
| `node e2e/access.mjs` | axe-core, keyboard, contrast themes, 200% |
| `node e2e/sizes.mjs` | Clipped controls and faint text at four window sizes |
| `node e2e/screens.mjs` | Pictures of every screen |
| `node e2e/big.mjs <folder>` | Times a large library in the release build |

Two settings help with testing. `TYPECHEST_DATA_DIR` keeps the data in another folder. `TYPECHEST_TEST_PICK` answers file dialogs, in debug builds only.

## After changing dependencies

Run `node tools/notices.mjs`. It lists every component with its licence and fails if one cannot be combined with AGPL-3.0.

The look of the app is described in [DESIGN.md](../DESIGN.md).
