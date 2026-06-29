// Opaque C struct — never constructed in Rust, only passed as a const pointer to C functions.
#[repr(C)]
pub struct SlhParamT {
    _data: [u8; 0],
    _marker: core::marker::PhantomData<(*mut u8, core::marker::PhantomPinned)>,
}

extern "C" {
    // Returns &slh_dsa_sha2_128s using C ROPI (PC-relative) addressing.
    // Do NOT reference slh_dsa_sha2_128s directly from Rust: Rust uses R9-relative
    // addressing for extern "C" statics, but R9 = BSS base, not flash base.
    pub fn slh_sha2_128s_params() -> *const SlhParamT;
    pub fn slh_sha2_custom_params() -> *const SlhParamT;

    pub fn slh_sign(
        sig: *mut u8,
        m: *const u8,
        m_sz: usize,
        ctx: *const u8,
        ctx_sz: usize,
        sk: *const u8,
        addrnd: *const u8,
        prm: *const SlhParamT,
    ) -> usize;

    pub fn slh_sig_sz(prm: *const SlhParamT) -> usize;

    // sha2_512: single-call SHA-512; md receives 64 bytes.
    pub fn sha2_512(md: *mut u8, m: *const u8, m_sz: usize);

    pub fn slh_keygen_internal(
        sk: *mut u8,
        pk: *mut u8,
        sk_seed: *const u8,
        sk_prf: *const u8,
        pk_seed: *const u8,
        prm: *const SlhParamT,
    ) -> i32;
}
