/*****************************************************************************
 *   Ledger App Boilerplate Rust.
 *   (c) 2023 Ledger SAS.
 *
 *  Licensed under the Apache License, Version 2.0 (the "License");
 *  you may not use this file except in compliance with the License.
 *  You may obtain a copy of the License at
 *
 *      http://www.apache.org/licenses/LICENSE-2.0
 *
 *  Unless required by applicable law or agreed to in writing, software
 *  distributed under the License is distributed on an "AS IS" BASIS,
 *  WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
 *  See the License for the specific language governing permissions and
 *  limitations under the License.
 *****************************************************************************/
use crate::app_ui::sign::ui_display_message;
use crate::slh_dsa_ffi;
use crate::utils::Bip32Path;
use crate::AppSW;
use alloc::vec::Vec;
use ledger_device_sdk::io::{Command, CommandResponse};
use ledger_device_sdk::log;
use ledger_device_sdk::nbgl::{NbglHomeAndSettings, NbglSpinner};

use serde::Deserialize;
use serde_json_core::from_slice;

const MAX_TRANSACTION_LEN: usize = 510;

use ledger_device_sdk::libcall::swap::CreateTxParams;

#[derive(Deserialize)]
pub struct Tx<'a> {
    #[allow(dead_code)]
    nonce: u64,
    pub coin: &'a str,
    pub value: u64,
    #[serde(with = "hex::serde")] // Allows JSON deserialization from hex string
    pub to: [u8; 20],
    pub memo: &'a str,
}

/// Transaction context holding state between APDU chunks.
pub struct TxContext<'a> {
    raw_tx: Vec<u8>,
    path: Bip32Path,
    review_finished: bool,
    pub home: NbglHomeAndSettings,
    /// Swap parameters if running in swap mode.
    /// Used to validate the transaction against the Exchange's request.
    pub swap_params: Option<&'a CreateTxParams>,
}

// Implement constructor for TxInfo with default values
impl<'a> TxContext<'a> {
    // Constructor
    pub fn new() -> TxContext<'a> {
        TxContext {
            raw_tx: Vec::new(),
            path: Default::default(),
            review_finished: false,
            home: Default::default(),
            swap_params: None,
        }
    }

    pub fn new_with_swap(params: &'a CreateTxParams) -> TxContext<'a> {
        TxContext {
            raw_tx: Vec::new(),
            path: Default::default(),
            review_finished: false,
            home: Default::default(),
            swap_params: Some(params),
        }
    }

    // Get review status
    #[allow(dead_code)]
    pub fn finished(&self) -> bool {
        self.review_finished
    }
    // Implement reset for TxInfo
    fn reset(&mut self) {
        self.raw_tx.clear();
        self.path = Default::default();
        self.review_finished = false;
    }
}

/// Handler for the Sign Transaction APDU.
///
/// Receives transaction chunks, parses them, and signs the transaction.
///
/// # Swap Mode
///
/// If `ctx.swap_params` is present:
/// 1. Validates the parsed transaction against the swap parameters (amount, destination).
/// 2. If valid, bypasses the UI and signs immediately.
/// 3. If invalid, returns an error.
pub fn handler_sign_tx<'a, const N: usize>(
    command: Command<'a, N>,
    chunk: u8,
    more: bool,
    ctx: &mut TxContext,
) -> Result<CommandResponse<'a, N>, AppSW> {
    log::debug!("=> handler_sign_tx");
    // Try to get data from command
    let data = command.get_data();
    // First chunk, try to parse the path
    if chunk == 0 {
        log::debug!("Chunk 0: Path parsing");
        // Reset transaction context
        ctx.reset();
        // This will propagate the error if the path is invalid
        ctx.path = data.try_into()?;
        Ok(command.into_response())
    // Next chunks, append data to raw_tx and return or parse
    // the transaction if it is the last chunk.
    } else {
        if ctx.raw_tx.len() + data.len() > MAX_TRANSACTION_LEN {
            return Err(AppSW::TxWrongLength);
        }

        // Append data to raw_tx
        ctx.raw_tx.extend(data);

        // If we expect more chunks, return
        if more {
            ctx.review_finished = false;
            Ok(command.into_response())
        // Otherwise, try to parse the transaction
        } else {
            if let Some(params) = ctx.swap_params {
                let (tx, _): (Tx, usize) =
                    from_slice(&ctx.raw_tx).map_err(|_| AppSW::TxParsingFail)?;
                ctx.review_finished = true;
                if let Err(error) = crate::swap::check_swap_params(params, &tx) {
                    let mut response = command.into_response();
                    error.append_to_response(&mut response)?;
                    Err(AppSW::SwapFail)
                } else {
                    compute_signature_and_append(command.into_response(), ctx)
                }
            } else {
                // UI review bypassed for timing measurements
                // let comm = command.into_comm();
                // if ui_display_message(comm, ctx.raw_tx.as_slice())? {
                //     ctx.review_finished = true;
                //     compute_signature_and_append(comm.begin_response(), ctx)
                // } else {
                //     ctx.review_finished = true;
                //     Err(AppSW::Deny)
                // }

                ctx.review_finished = true;
                compute_signature_and_append(command.into_response(), ctx)
            }
        }
    }
}

// SLH-DSA-SHA2-128s signature = 7856 bytes — too large for heap (8 KB default).
// Placed in BSS so it doesn't consume heap or stack.
static mut SIG_BUF: [u8; 5776] = [0u8; 5776];

fn compute_signature_and_append<'a, const N: usize>(
    mut response: CommandResponse<'a, N>,
    ctx: &mut TxContext,
) -> Result<CommandResponse<'a, N>, AppSW> {
    log::debug!("sign: calling slh_sign");

    // Get param-set pointer via C function (ROPI-safe — no R9-relative addressing).
    let prm = unsafe { slh_dsa_ffi::slh_sha2_custom_params() };

    // SLH-DSA-SHA2-128s SK: sk_seed(16) || sk_prf(16) || pk_seed(16) || pk_root(16) = 64 bytes
    // TODO: derive from BIP32 path; this is a hardcoded test SK.
    let sk: [u8; 64] = [
        0x01,0x02,0x03,0x04,0x05,0x06,0x07,0x08,0x09,0x0a,0x0b,0x0c,0x0d,0x0e,0x0f,0x10,
        0x11,0x12,0x13,0x14,0x15,0x16,0x17,0x18,0x19,0x1a,0x1b,0x1c,0x1d,0x1e,0x1f,0x20,
        0x21,0x22,0x23,0x24,0x25,0x26,0x27,0x28,0x29,0x2a,0x2b,0x2c,0x2d,0x2e,0x2f,0x30,
        0xd2,0x33,0x3f,0x89,0xf1,0x86,0xd2,0x23,0xfd,0x97,0xe0,0xb5,0xc0,0x2a,0xb2,0x14,
    ];

    let sig_buf: &mut [u8; 5776] = unsafe { &mut SIG_BUF };

    NbglSpinner::new().show("Signing...");

    let sig_len = unsafe {
        slh_dsa_ffi::slh_sign(
            sig_buf.as_mut_ptr(),
            ctx.raw_tx.as_ptr(),
            ctx.raw_tx.len(),
            core::ptr::null(), // no context
            0,
            sk.as_ptr(),
            core::ptr::null(), // deterministic (no randomization)
            prm,
        )
    };

    ctx.raw_tx.clear();
    ctx.review_finished = false;

    if sig_len == 0 {
        return Err(AppSW::TxSignFail);
    }

    log::debug!("sign: appending signature");
    response.append(&sig_buf[..sig_len])?;
    Ok(response)
}
