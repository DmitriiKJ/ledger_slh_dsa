# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## What this repo is

Ledger hardware-wallet application implementing **SLH-DSA** (FIPS 205, post-quantum stateless hash-based signatures), targeting Nano X, Nano S+, Stax, Flex, and Apex P. It is a `#![no_std]` / `#![no_main]` embedded binary built against `ledger_device_sdk`, forked from the Ledger Rust boilerplate. Nano S is **not** supported.

The SLH-DSA primitive itself is a vendored C implementation in `slh_dsa/`, cross-compiled by `build.rs` and called from Rust through the FFI bindings in `src/slh_dsa_ffi.rs`.

Supported devices are declared in `ledger_app.toml` — read this file rather than hard-coding device names.

## Build, lint, test

All builds run inside the `ghcr.io/ledgerhq/ledger-app-builder/ledger-app-dev-tools:latest` Docker image (or via the Ledger VS Code extension). `cargo build` on the host will not work — there is no host target.

```bash
# Build for a specific device (output: target/<device>/release/app-ledger-slh-dsa)
cargo ledger build nanox          # one of: nanox | nanosplus | stax | flex | apex_p

# Build with debug logging enabled
cargo ledger build nanox -- --features debug -Zunstable-options

# Lint (cargo fmt over ./src)
cargo fmt --check

# Smoke test — runs against a real device over USB HID (pip install ledgercomm)
python test_slh_dsa.py
```

Notes:
- `.cargo/config.toml` sets `apex_p` as the **default cargo target**; commands without an explicit `--target` or `cargo ledger build <device>` will build for Apex P.
- Toolchain is pinned in `rust-toolchain.toml`; `build-std` is required for `core`/`alloc`.

## Architecture

### APDU dispatch

1. `Comm` receives an APDU with `CLA=0xe0`; wrong-CLA APDUs are rejected automatically by the SDK (`comm.set_expected_cla(0xe0)`).
2. `Instruction::try_from(ApduHeader)` in `src/main.rs` parses `(INS, P1, P2)` into a strongly-typed enum: `GetVersion` (INS 3), `GetAppName` (INS 4), `SignTx` (INS 6), `GenKey` (INS 7). Invalid P1/P2 → `AppSW::WrongP1P2`; unknown INS → `AppSW::InsNotSupported`. **All APDU parameter validation lives here, not in the handlers.**
3. `handle_apdu` routes to a handler in `src/handlers/`. Handlers return `Result<CommandResponse, AppSW>`.
4. `AppSW` (status word enum in `src/main.rs`) is the single source of truth for error codes returned over the wire (e.g. `0x6985` = Deny, `0x9000` = Ok, app-specific codes are `0xB001..0xB00B`).
5. After a completed `SignTx` flow, `show_home_if_needed` re-shows the home screen (`tx_ctx.home.show_and_return()`).

### Key generation (`src/handlers/gen_key.rs`)

`GenKey` takes a 32-byte input, hashes it with SHA-512, and splits the digest into `sk_seed || sk_prf || pk_seed` (n = 16 for SLH-DSA-SHA2-128s). `slh_keygen_internal` produces the 64-byte secret key (`sk_seed || sk_prf || pk_seed || pk_root`), which is returned in the response. Derived seed material is zeroed before returning.

### Signing (`src/handlers/sign_tx.rs`)

`SignTx` uses chunked transmission tracked in `TxContext`:

- `P1=0, P2=0x80` — chunk 0 carries the BIP32 path only and resets the context.
- `P1=1..=3, P2=0x80` — intermediate chunks appended to `raw_tx`.
- `P1=1..=3, P2=0x00` — final chunk; triggers UI review and signing.
- `MAX_TRANSACTION_LEN = 510` is enforced on the accumulator; exceeding it returns `AppSW::TxWrongLength`.

The signature is computed by `slh_sign` (SLH-DSA-SHA2-128s) into a 7856-byte static BSS buffer (`SIG_BUF`) — deliberately not on the heap or stack. An `NbglSpinner` is shown while signing (it takes noticeable time on-device).

**Known limitation:** the secret key used for signing is currently a hardcoded test key (see the `TODO` in `compute_signature_and_append`) — BIP32-based derivation is not wired up yet.

### SLH-DSA C library (`slh_dsa/`, `build.rs`, `src/slh_dsa_ffi.rs`)

- `build.rs` compiles the C sources with `clang` for the device target (`cortex-m35p+nodsp` for all devices except Nano X, which is `cortex-m3`), matching the Ledger SDK flags (`-fropi -frwpi`, soft float, short enums, `-O3`).
- `slh_dsa/slh_ledger.c` is the Ledger-specific glue; the rest is the vendored implementation.
- **ROPI/RWPI gotcha:** never reference C `static`/global data (e.g. parameter sets) directly from Rust via `extern "C"` statics — Rust addresses them R9-relative (BSS base) while they live in flash. Use accessor functions like `slh_sha2_128s_params()` instead, which resolve addresses PC-relative on the C side.

### UI (NBGL)

All supported devices use NBGL:
- Home menu: `NbglHomeAndSettings` in `src/app_ui/menu.rs`; the handle is stored on `TxContext` and re-shown via `home.show_and_return()` after each review.
- Message review: `NbglReview` + `Field` arrays in `src/app_ui/sign.rs`.
- Glyphs are loaded with `include_gif!()` gated by `#[cfg(target_os = "...")]`. `build.rs` pre-processes `icons/crab_14x14.gif` + `icons/mask_14x14.gif` into `glyphs/home_nano_nbgl.png` at compile time.

## Embedded constraints (when editing Rust code)

- `#![no_std]` — `extern crate alloc` is declared in `main.rs`; use `alloc::{vec::Vec, string::String, format}`. Never reference `std::`.
- ~24 KB RAM total. Avoid deep recursion, large stack arrays, and gratuitous `clone()`/`collect()`. Prefer iterators, borrowing, and static buffers for large data (see `SIG_BUF`).
- Handlers return `Result<_, AppSW>` and map SDK errors with `.map_err(|_| AppSW::SomeVariant)`. **Do not** `unwrap()` outside `build.rs`.
- Treat APDU bytes as untrusted input — validate lengths and structure before parsing.
- Secrets derived from the seed must never be stored, exported, or shown to the user. Sensitive buffers should be zeroed after use.
- Use `ledger_device_sdk::log::debug!` liberally around APDU entry points, crypto calls, and parsing — these are the only way to debug on Speculos.
- Any signing flow must be gated by an explicit user-validation screen. Do not introduce blind-signing paths.

## Tools

- `test_slh_dsa.py` (repo root) — smoke test for keygen + signing over USB HID via `ledgercomm`.
- `tools/compute_auth.c` — host-side helper (build with `cc tools/compute_auth.c -o tools/compute_auth`); `tools/get_target_id.py` maps device names to target IDs.

## Ledger AI instructions

`.github/instructions/` carries generic Ledger embedded-app rules (`RUST.instructions.md`, `EMBEDDED.instructions.md`, `TEST.instructions.md`, `REVIEW.instructions.md`). Consult these for cross-repo conventions; this `CLAUDE.md` only documents what is specific to this app. The top-level `AGENTS.md` is a symlink into this directory.
