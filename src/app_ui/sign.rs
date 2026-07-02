use crate::AppSW;

use alloc::format;
use ledger_device_sdk::include_gif;
use ledger_device_sdk::io::Comm;
use ledger_device_sdk::nbgl::{Field, NbglGlyph, NbglReview};

pub fn ui_display_message<const N: usize>(
    comm: &mut Comm<N>,
    message: &[u8],
) -> Result<bool, AppSW> {
    let size_str = format!("{} bytes", message.len());

    // Show first 32 bytes as hex preview (works with any binary content).
    let preview_len = message.len().min(32);
    let preview_str = format!("0x{}", hex::encode(&message[..preview_len]));

    let my_fields = [
        Field {
            name: "Size",
            value: size_str.as_str(),
        },
        Field {
            name: "Message",
            value: preview_str.as_str(),
        },
    ];

    #[cfg(target_os = "apex_p")]
    const FERRIS: NbglGlyph = NbglGlyph::from_include(include_gif!("glyphs/crab_48x48.png", NBGL));
    #[cfg(any(target_os = "stax", target_os = "flex"))]
    const FERRIS: NbglGlyph = NbglGlyph::from_include(include_gif!("glyphs/crab_64x64.gif", NBGL));
    #[cfg(any(target_os = "nanosplus", target_os = "nanox"))]
    const FERRIS: NbglGlyph = NbglGlyph::from_include(include_gif!("icons/crab_14x14.gif", NBGL));

    let review = NbglReview::new()
        .titles("Review message", "", "Sign message")
        .glyph(&FERRIS);

    Ok(review.show(comm, &my_fields))
}
