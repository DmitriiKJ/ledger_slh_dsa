/* Host-side helper: compute the UXMSS auth path for q=1 using the
 * hardcoded test key (seed=[0x01..0x10], pk.seed=[0x21..0x30]).
 *
 * Build from the repo root:
 *   clang -I shrincs/include -I shrincs -std=c99 \
 *         tools/compute_auth.c \
 *         shrincs/sha256_impl.c shrincs/address.c shrincs/hash.c \
 *         shrincs/wots_c.c shrincs/uxmss.c \
 *         -o tools/compute_auth && tools/compute_auth
 */
#include <stdio.h>
#include <string.h>
#include <arpa/inet.h>  /* htonl / ntohl used by wots_c.c */

#include "uxmss.h"
#include "hash.h"

int main(void)
{
    /* Same seeds as hardcoded in src/handlers/sign_tx.rs */
    static const uint8_t sk_seed[N] = {
        0x01,0x02,0x03,0x04,0x05,0x06,0x07,0x08,
        0x09,0x0a,0x0b,0x0c,0x0d,0x0e,0x0f,0x10
    };
    static const uint8_t pk_seed[N] = {
        0x21,0x22,0x23,0x24,0x25,0x26,0x27,0x28,
        0x29,0x2a,0x2b,0x2c,0x2d,0x2e,0x2f,0x30
    };

    /* Reproduce the exact hash_ctx setup from shrincs_sign_stateful */
    uint8_t adrs[32] = {0};
    SHA256_CTX hash_ctx;
    SHA256_Init(&hash_ctx);
    sha256_add_to_ctx(&hash_ctx, pk_seed, N);
    sha256_add_to_ctx(&hash_ctx, adrs, 32);
    sha256_add_to_ctx(&hash_ctx, adrs, 16);

    setLayerAddress(adrs, 0);
    setTreeAddress(adrs, 0, 0);

    /* q=1 → auth path is exactly 1*N = 16 bytes */
    uint8_t auth[N];
    fprintf(stderr, "Computing auth path for q=1 (HSF=%u wots_pk_gen calls)...\n", HSF);
    uxmss_auth_path(sk_seed, &hash_ctx, adrs, 1, auth);

    printf("/* Auth path for q=1 — paste into sign_tx.rs */\n");
    printf("const SHRINCS_AUTH_Q1: [u8; %u] = [", N);
    for (unsigned i = 0; i < N; i++) {
        printf("0x%02x", auth[i]);
        if (i < N - 1) printf(",");
    }
    printf("];\n");

    return 0;
}
