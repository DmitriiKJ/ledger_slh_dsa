# import sys
# sys.path.insert(0, "/app/tests/application_client")

# import struct
# import json
# import requests

# SPECULOS_URL = "http://localhost:5000"

# def send_apdu(cla: int, ins: int, p1: int, p2: int, data: bytes = b"") -> bytes:
#     apdu = bytes([cla, ins, p1, p2, len(data)]) + data
#     resp = requests.post(f"{SPECULOS_URL}/apdu", json={"data": apdu.hex()}, timeout=30)
#     resp.raise_for_status()
#     raw = bytes.fromhex(resp.json()["data"])
#     sw = int.from_bytes(raw[-2:], "big")
#     print(f"  APDU {apdu.hex()} -> SW={hex(sw)}")
#     return raw

# def pack_bip32_path(path: str) -> bytes:
#     # "m/44'/1'/0'/0/0" -> bytes
#     parts = path.lstrip("m/").split("/")
#     result = bytes([len(parts)])
#     for part in parts:
#         hardened = part.endswith("'")
#         index = int(part.rstrip("'"))
#         if hardened:
#             index |= 0x80000000
#         result += struct.pack(">I", index)
#     return result

# PATH = "m/44'/1'/0'/0/0"
# TRANSACTION = json.dumps({
#     "nonce": 1,
#     "coin": "SHRINCS",
#     "value": 777,
#     "to": "de0b295669a9fd93d5f28d9ec85e40f4cb697bae",
#     "memo": "test"
# }).encode("utf-8")

# print("Sending chunk 0 (BIP32 path)...")
# send_apdu(0xE0, 0x06, 0x00, 0x80, pack_bip32_path(PATH))

# print("Sending final chunk (transaction) — confirm on emulator screen...")
# response = send_apdu(0xE0, 0x06, 0x01, 0x00, TRANSACTION)

# sw = int.from_bytes(response[-2:], "big")
# if sw == 0x9000:
#     print("Signed! Signature:", response[:-2].hex())
# elif sw == 0x6985:
#     print("Rejected by user.")
# else:
#     print(f"Error: {hex(sw)}")


import sys
# sys.path.insert(0, "/app/tests/application_client")

import struct
from ledgercomm import Transport
import time

# SPECULOS_URL = "http://localhost:5000"
transport = Transport(interface="hid")  # USB HID

# def send_apdu(cla: int, ins: int, p1: int, p2: int, data: bytes = b"") -> bytes:
#     apdu = bytes([cla, ins, p1, p2, len(data)]) + data
#     resp = requests.post(f"{SPECULOS_URL}/apdu", json={"data": apdu.hex()}, timeout=30)
#     resp.raise_for_status()
#     raw = bytes.fromhex(resp.json()["data"])
#     sw = int.from_bytes(raw[-2:], "big")
#     print(f"  APDU {apdu.hex()} -> SW={hex(sw)}")
#     return raw

def send_apdu(cla, ins, p1, p2, data=b""):
    sw, response = transport.exchange(cla, ins, p1, p2, cdata=data)
    print(f"SW={hex(sw)}, response={response.hex()}")
    return sw, response

def pack_bip32_path(path: str) -> bytes:
    # "m/44'/1'/0'/0/0" -> bytes
    parts = path.lstrip("m/").split("/")
    result = bytes([len(parts)])
    for part in parts:
        hardened = part.endswith("'")
        index = int(part.rstrip("'"))
        if hardened:
            index |= 0x80000000
        result += struct.pack(">I", index)
    return result

PATH = "m/44'/1'/0'/0/0"
# Raw bytes to sign — can be anything
MESSAGE = bytes([0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08,
                 0x09, 0x0a, 0x0b, 0x0c, 0x0d, 0x0e, 0x0f, 0x10])

print("Sending chunk 0 (BIP32 path)...")
# send_apdu(0xE0, 0x06, 0x00, 0x80, pack_bip32_path(PATH))
send_apdu(0xE0, 0x06, 0x00, 0x80, pack_bip32_path("m/44'/1'/0'/0/0"))

print("Sending message to sign...")

#5776
EXPECTED_LEN = 7856

t0 = time.perf_counter()
for i in range(30):

    sw, response = send_apdu(0xE0, 0x06, 0x01, 0x00, i.to_bytes(32, "big"))
    dt = time.perf_counter() - t0

    if len(response) != EXPECTED_LEN:
        print(f"WARNING: unexpected length {len(response)} != {EXPECTED_LEN}")
        sys.exit(1)

    print(f"SLH-DSA-SHA2-128s: {dt*1000/(i+1):9.1f} ms")

# # if sw == 0x9000:
# #     sig = response  # ledgercomm returns data without SW
# #     # Expected: N(sl=16) + WOTS_SIGN_LEN(1060) + 1*N(auth=16) = 1092 bytes
# #     print(f"Signed! Signature length: {len(sig)} bytes (expected {EXPECTED_LEN})")
# #     print(f"Signature (hex): {sig.hex()}")
# #     if len(sig) != EXPECTED_LEN:
# #         print(f"WARNING: unexpected length {len(sig)} != {EXPECTED_LEN}")
# # elif sw == 0x6985:
# #     print("Rejected by user.")
# # else:
# #     print(f"Error: {hex(sw)}")

