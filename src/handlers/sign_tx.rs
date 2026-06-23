use crate::app_ui::sign::ui_display_message;
use crate::slh_dsa_ffi;
use crate::utils::Bip32Path;
use crate::AppSW;
use alloc::vec::Vec;
use ledger_device_sdk::io::{Command, CommandResponse};
use ledger_device_sdk::log;
use ledger_device_sdk::nbgl::{NbglHomeAndSettings, NbglSpinner};

const MAX_TRANSACTION_LEN: usize = 510;

pub struct TxContext {
    raw_tx: Vec<u8>,
    path: Bip32Path,
    review_finished: bool,
    pub home: NbglHomeAndSettings,
}

impl TxContext {
    pub fn new() -> TxContext {
        TxContext {
            raw_tx: Vec::new(),
            path: Default::default(),
            review_finished: false,
            home: Default::default(),
        }
    }

    pub fn finished(&self) -> bool {
        self.review_finished
    }

    fn reset(&mut self) {
        self.raw_tx.clear();
        self.path = Default::default();
        self.review_finished = false;
    }
}

pub fn handler_sign_tx<'a, const N: usize>(
    command: Command<'a, N>,
    chunk: u8,
    more: bool,
    ctx: &mut TxContext,
) -> Result<CommandResponse<'a, N>, AppSW> {
    log::debug!("=> handler_sign_tx");
    let data = command.get_data();

    if chunk == 0 {
        log::debug!("Chunk 0: Path parsing");
        ctx.reset();
        ctx.path = data.try_into()?;
        Ok(command.into_response())
    } else {
        if ctx.raw_tx.len() + data.len() > MAX_TRANSACTION_LEN {
            return Err(AppSW::TxWrongLength);
        }

        ctx.raw_tx.extend(data);

        if more {
            ctx.review_finished = false;
            Ok(command.into_response())
        } else {
            let comm = command.into_comm();
            if ui_display_message(comm, ctx.raw_tx.as_slice())? {
                ctx.review_finished = true;
                compute_signature_and_append(comm.begin_response(), ctx)
            } else {
                ctx.review_finished = true;
                Err(AppSW::Deny)
            }

            // ctx.review_finished = true;
            // compute_signature_and_append(command.into_response(), ctx)
        }
    }
}

// SLH-DSA signature buffer placed in BSS to avoid consuming heap/stack.
static mut SIG_BUF: [u8; 5776] = [0u8; 5776];

fn compute_signature_and_append<'a, const N: usize>(
    mut response: CommandResponse<'a, N>,
    ctx: &mut TxContext,
) -> Result<CommandResponse<'a, N>, AppSW> {
    log::debug!("sign: calling slh_sign");

    let prm = unsafe { slh_dsa_ffi::slh_sha2_custom_params() };

    // TODO: derive SK from BIP32 path; this is a hardcoded test SK.
    let sk: [u8; 64] = [
        0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0x0c, 0x0d, 0x0e,
        0x0f, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1a, 0x1b, 0x1c,
        0x1d, 0x1e, 0x1f, 0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2a,
        0x2b, 0x2c, 0x2d, 0x2e, 0x2f, 0x30, 0xd2, 0x33, 0x3f, 0x89, 0xf1, 0x86, 0xd2, 0x23,
        0xfd, 0x97, 0xe0, 0xb5, 0xc0, 0x2a, 0xb2, 0x14,
    ];

    let sig_buf: &mut [u8; 5776] = unsafe { &mut SIG_BUF };

    NbglSpinner::new().show("Signing...");

    let sig_len = unsafe {
        slh_dsa_ffi::slh_sign(
            sig_buf.as_mut_ptr(),
            ctx.raw_tx.as_ptr(),
            ctx.raw_tx.len(),
            core::ptr::null(),
            0,
            sk.as_ptr(),
            core::ptr::null(),
            prm,
        )
    };

    ctx.raw_tx.clear();
    ctx.review_finished = true;

    if sig_len == 0 {
        return Err(AppSW::TxSignFail);
    }

    log::debug!("sign: appending signature");
    response.append(&sig_buf[..sig_len])?;
    Ok(response)
}
