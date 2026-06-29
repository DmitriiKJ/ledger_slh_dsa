import sys
import time
from ledgercomm import Transport

transport = Transport(interface="hid")  # USB HID

def send_apdu(cla, ins, p1, p2, data=b""):
    sw, response = transport.exchange(cla, ins, p1, p2, cdata=data)
    print(f"SW={hex(sw)}, response={response.hex()}")
    return sw, response

EXPECTED_LEN = 64  # SK = sk_seed || sk_prf || pk_seed || pk_root (4 × n, n=16)

print("Generating SLH-DSA keys...")

t0 = time.perf_counter()
for i in range(10):

    sw, response = send_apdu(0xE0, 0x07, 0x00, 0x00, i.to_bytes(32, "big"))
    dt = time.perf_counter() - t0

    if len(response) != EXPECTED_LEN:
        print(f"WARNING: unexpected length {len(response)} != {EXPECTED_LEN}")
        sys.exit(1)

    print(f"SLH-DSA keygen: {dt*1000/(i+1):9.1f} ms")
