# SLH-DSA Signing Tool

Ledger device application implementing [SLH-DSA](https://csrc.nist.gov/pubs/fips/205/final) (FIPS 205, post-quantum stateless hash-based signatures). Built in Rust on top of the [Ledger Rust boilerplate](https://github.com/LedgerHQ/app-boilerplate-rust), with a vendored C implementation of SLH-DSA in [slh_dsa/](slh_dsa/).

Supported devices: Nano X, Nano S+, Stax, Flex, Apex P.

## What it does

- **Key generation** (`INS 0x07`) — derives an SLH-DSA-SHA2-128s key pair from a 32-byte input via SHA-512 seed expansion.
- **Message signing** (`INS 0x06`) — receives a message in chunks over APDU, shows it for user review on-device, and returns a 7856-byte SLH-DSA-SHA2-128s signature.

> ⚠️ Experimental. Signing currently uses a hardcoded test secret key — BIP32 derivation is not wired up yet. Do not use with real funds.

## Build

Builds run inside the `ghcr.io/ledgerhq/ledger-app-builder/ledger-app-dev-tools:latest` Docker image (or via the Ledger VS Code extension):

```bash
cargo ledger build nanox          # one of: nanox | nanosplus | stax | flex | apex_p
```

## Test

[test_slh_dsa.py](test_slh_dsa.py) exercises key generation and signing against a real device over USB HID:

```bash
pip install ledgercomm
python test_slh_dsa.py
```
