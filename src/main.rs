#![no_std]
#![no_main]

mod utils;
mod app_ui {
    pub mod menu;
    pub mod sign;
}
mod handlers {
    pub mod gen_key;
    pub mod get_version;
    pub mod sign_tx;
}

mod slh_dsa_ffi;

use app_ui::menu::ui_menu_main;
use handlers::{
    gen_key::handler_gen_key,
    get_version::handler_get_version,
    sign_tx::{handler_sign_tx, TxContext},
};
use ledger_device_sdk::io::{self, init_comm, ApduHeader, Comm, Command, Reply, StatusWords};

ledger_device_sdk::set_panic!(ledger_device_sdk::exiting_panic);

// Required for using String, Vec, format!...
extern crate alloc;

ledger_device_sdk::define_comm!(COMM, 10000);

const P2_SIGN_TX_LAST: u8 = 0x00;
const P2_SIGN_TX_MORE: u8 = 0x80;
const P1_SIGN_TX_START: u8 = 0x00;
const P1_SIGN_TX_MAX: u8 = 0x03;

#[repr(u16)]
#[derive(Clone, Copy, PartialEq)]
pub enum AppSW {
    Deny = 0x6985,
    WrongP1P2 = 0x6A86,
    InsNotSupported = 0x6D00,
    ClaNotSupported = 0x6E00,
    CommError = 0x6F00,
    TxDisplayFail = 0xB001,
    TxWrongLength = 0xB004,
    TxSignFail = 0xB008,
    VersionParsingFail = 0xB00A,
    KeyGenFail = 0xB00B,
    WrongApduLength = StatusWords::BadLen as u16,
    Ok = 0x9000,
}

impl From<AppSW> for Reply {
    fn from(sw: AppSW) -> Reply {
        Reply(sw as u16)
    }
}

impl From<io::CommError> for AppSW {
    fn from(_e: io::CommError) -> Self {
        AppSW::CommError
    }
}

#[derive(Debug)]
pub enum Instruction {
    GetVersion,
    GetAppName,
    GenKey,
    SignTx { chunk: u8, more: bool },
}

impl TryFrom<ApduHeader> for Instruction {
    type Error = AppSW;

    fn try_from(value: ApduHeader) -> Result<Self, Self::Error> {
        match (value.ins, value.p1, value.p2) {
            (3, 0, 0) => Ok(Instruction::GetVersion),
            (4, 0, 0) => Ok(Instruction::GetAppName),
            (7, 0, 0) => Ok(Instruction::GenKey),
            (6, P1_SIGN_TX_START, P2_SIGN_TX_MORE)
            | (6, 1..=P1_SIGN_TX_MAX, P2_SIGN_TX_LAST | P2_SIGN_TX_MORE) => {
                Ok(Instruction::SignTx {
                    chunk: value.p1,
                    more: value.p2 == P2_SIGN_TX_MORE,
                })
            }
            (3 | 4 | 6 | 7, _, _) => Err(AppSW::WrongP1P2),
            (_, _, _) => Err(AppSW::InsNotSupported),
        }
    }
}

fn show_home_if_needed<const N: usize>(
    _comm: &mut Comm<N>,
    ins: &Instruction,
    tx_ctx: &mut TxContext,
) {
    // Return to home after a completed sign or keygen (a spinner was shown meanwhile).
    if matches!(ins, Instruction::GenKey)
        || (matches!(ins, Instruction::SignTx { .. }) && tx_ctx.finished())
    {
        tx_ctx.home.show_and_return();
    }
}

#[no_mangle]
extern "C" fn sample_main(_arg0: u32) {
    normal_main();
}

pub fn normal_main() {
    let comm = init_comm(&COMM);
    comm.set_expected_cla(0xe0);

    let mut tx_ctx = TxContext::new();
    tx_ctx.home = ui_menu_main(comm);
    tx_ctx.home.show_and_return();

    loop {
        let command = comm.next_command();
        let decoded = command.decode::<Instruction>();
        let Ok(ins) = decoded else {
            let _ = comm.send(&[], decoded.unwrap_err());
            continue;
        };

        match handle_apdu(command, &ins, &mut tx_ctx) {
            Ok(reply) => {
                let _ = reply.send(AppSW::Ok);
            }
            Err(sw) => {
                let _ = comm.send(&[], sw);
            }
        }
        show_home_if_needed(comm, &ins, &mut tx_ctx);
    }
}

fn handle_apdu<'a, const N: usize>(
    command: Command<'a, N>,
    ins: &Instruction,
    ctx: &mut TxContext,
) -> Result<io::CommandResponse<'a, N>, AppSW> {
    match ins {
        Instruction::GetAppName => {
            let mut response = command.into_response();
            response.append(env!("CARGO_PKG_NAME").as_bytes())?;
            Ok(response)
        }
        Instruction::GetVersion => handler_get_version(command),
        Instruction::GenKey => handler_gen_key(command),
        Instruction::SignTx { chunk, more } => handler_sign_tx(command, *chunk, *more, ctx),
    }
}
