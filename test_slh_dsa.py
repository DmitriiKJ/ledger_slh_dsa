"""Smoke tests for the SLH-DSA Ledger app, run against a real device over USB HID.

Usage: plug in the device, open the app, then:

    pip install ledgercomm
    python test_slh_dsa.py

Signing requires confirming each request on the device screen.
"""

import struct
import sys
import time

from ledgercomm import Transport

CLA = 0xE0
INS_SIGN = 0x06
INS_GEN_KEY = 0x07

P1_SIGN_START = 0x00
P2_SIGN_MORE = 0x80
P2_SIGN_LAST = 0x00

SK_LEN = 64     # SK = sk_seed || sk_prf || pk_seed || pk_root (4 x n, n=16)
SIG_LEN = 7856  # SLH-DSA-SHA2-128s signature size

BIP32_PATH = "m/44'/1'/0'/0/0"


def send_apdu(transport, ins, p1, p2, data=b""):
    sw, response = transport.exchange(CLA, ins, p1, p2, cdata=data)
    print(f"SW={hex(sw)}, response_len={len(response)}")
    return sw, response


def pack_bip32_path(path: str) -> bytes:
    # "m/44'/1'/0'/0/0" -> bytes
    parts = path.lstrip("m/").split("/")
    result = bytes([len(parts)])
    for part in parts:
        index = int(part.rstrip("'"))
        if part.endswith("'"):
            index |= 0x80000000
        result += struct.pack(">I", index)
    return result


def test_gen_key(transport, rounds=10):
    print("Generating SLH-DSA keys...")
    t0 = time.perf_counter()
    for i in range(rounds):
        _, response = send_apdu(transport, INS_GEN_KEY, 0x00, 0x00, i.to_bytes(32, "big"))
        dt = time.perf_counter() - t0
        if len(response) != SK_LEN:
            print(f"WARNING: unexpected length {len(response)} != {SK_LEN}")
            sys.exit(1)
        print(f"SLH-DSA keygen: {dt * 1000 / (i + 1):9.1f} ms")


def test_sign(transport, rounds=30):
    print("Sending chunk 0 (BIP32 path)...")
    send_apdu(transport, INS_SIGN, P1_SIGN_START, P2_SIGN_MORE, pack_bip32_path(BIP32_PATH))

    print("Sending messages to sign — confirm each one on the device screen...")
    t0 = time.perf_counter()
    for i in range(rounds):
        _, response = send_apdu(transport, INS_SIGN, 0x01, P2_SIGN_LAST, i.to_bytes(32, "big"))
        dt = time.perf_counter() - t0
        if len(response) != SIG_LEN:
            print(f"WARNING: unexpected length {len(response)} != {SIG_LEN}")
            sys.exit(1)
        print(f"SLH-DSA-SHA2-128s: {dt * 1000 / (i + 1):9.1f} ms")


if __name__ == "__main__":
    transport = Transport(interface="hid")  # USB HID
    test_gen_key(transport)
    test_sign(transport)
