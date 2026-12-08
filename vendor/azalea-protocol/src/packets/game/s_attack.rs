use azalea_buf::AzBuf;
use azalea_core::entity_id::MinecraftEntityId;
use azalea_protocol_macros::ServerboundGamePacket;

#[derive(Clone, Debug, AzBuf, PartialEq, ServerboundGamePacket)]
pub struct ServerboundAttack {
    /// 永恒挂机改动:原版是 VarInt(ServerboundAttackPacket 的 ByteBufCodecs.VAR_INT),
    /// azalea 0.16 漏了 #[var],写成固定 4 字节,服务器读出来的实体编号不对,攻击全部落空
    #[var]
    pub entity_id: MinecraftEntityId,
}
