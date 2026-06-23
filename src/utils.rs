use alloc::vec::Vec;

use crate::AppSW;

/// BIP32 derivation path stored as a vector of u32 components.
#[derive(Default)]
pub struct Bip32Path(Vec<u32>);

impl AsRef<[u32]> for Bip32Path {
    fn as_ref(&self) -> &[u32] {
        &self.0
    }
}

impl TryFrom<&[u8]> for Bip32Path {
    type Error = AppSW;

    /// Constructs a [`Bip32Path`] from APDU-encoded bytes.
    ///
    /// Format: first byte = number of path components, then 4 bytes per component (big-endian u32).
    fn try_from(data: &[u8]) -> Result<Self, Self::Error> {
        if data.is_empty() || (data[0] as usize * 4 != data.len() - 1) {
            return Err(AppSW::WrongApduLength);
        }

        Ok(Bip32Path(
            data[1..]
                .chunks(4)
                .map(|chunk| u32::from_be_bytes(chunk.try_into().unwrap()))
                .collect(),
        ))
    }
}
