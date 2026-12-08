use azalea_buf::AzBuf;
use azalea_registry::identifier::Identifier;
use azalea_protocol_macros::ServerboundConfigPacket;
use crate::common::length_prefixed_nbt::LengthPrefixedNbt;

#[derive(AzBuf, Clone, Debug, PartialEq, ServerboundConfigPacket)]
pub struct ServerboundCustomClickAction {
    pub id: Identifier,
    pub payload: LengthPrefixedNbt,
}
