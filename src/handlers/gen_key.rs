use crate::slh_dsa_ffi;
use crate::AppSW;
use ledger_device_sdk::io::{Command, CommandResponse};
use ledger_device_sdk::log;
use ledger_device_sdk::nbgl::NbglSpinner;

// n = 16 for slh_dsa_custom; SK = sk_seed || sk_prf || pk_seed || pk_root (4 × n)
pub const SK_LEN: usize = 64;
const PK_LEN: usize = 32;
const N: usize = 16;

pub fn handler_gen_key<'a, const BUF: usize>(
    command: Command<'a, BUF>,
) -> Result<CommandResponse<'a, BUF>, AppSW> {
    log::debug!("=> handler_gen_key");

    let data = command.get_data();
    if data.len() != 32 {
        return Err(AppSW::WrongApduLength);
    }

    let mut input = [0u8; 32];
    input.copy_from_slice(data);

    let mut hash = [0u8; 64];
    unsafe {
        slh_dsa_ffi::sha2_512(hash.as_mut_ptr(), input.as_ptr(), input.len());
    }

    let sk_seed = &hash[0..N];
    let sk_prf = &hash[N..2 * N];
    let pk_seed = &hash[2 * N..3 * N];

    let prm = unsafe { slh_dsa_ffi::slh_sha2_128s_params() };

    let mut sk = [0u8; SK_LEN];
    let mut pk = [0u8; PK_LEN];

    NbglSpinner::new().show("Generating key...");

    let ret = unsafe {
        slh_dsa_ffi::slh_keygen_internal(
            sk.as_mut_ptr(),
            pk.as_mut_ptr(),
            sk_seed.as_ptr(),
            sk_prf.as_ptr(),
            pk_seed.as_ptr(),
            prm,
        )
    };

    // Zero derived seed bytes before returning.
    hash.iter_mut().for_each(|b| *b = 0);

    if ret != 0 {
        return Err(AppSW::KeyGenFail);
    }

    log::debug!("keygen: appending sk");
    let mut response = command.into_response();
    response.append(&sk)?;
    Ok(response)
}
