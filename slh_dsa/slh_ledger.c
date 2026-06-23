/*
 * Ledger-specific helpers for accessing SLH-DSA parameter sets.
 *
 * The C library is compiled with -fropi so all reads of .rodata symbols
 * (including slh_dsa_sha2_128s) use PC-relative addressing.  Rust's RWPI
 * code-gen would instead use R9-relative addressing for extern "C" statics,
 * which is wrong because R9 points to the BSS base, not the flash base.
 *
 * These tiny wrapper functions let Rust obtain the correct pointer to
 * slh_dsa_sha2_128s via a C call — no R9 involved.
 */

#include "slh_dsa.h"

const slh_param_t *slh_sha2_128s_params(void)
{
    return &slh_dsa_sha2_128s;
}

const slh_param_t *slh_sha2_custom_params(void)
{
    return &slh_dsa_custom;
}
