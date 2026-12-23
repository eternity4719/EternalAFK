//! 永恒挂机改动:26.1 的 ItemStackTemplate 编码(按服务端 ItemContainerContents / BundleContents 的 STREAM_CODEC 拼字节)

use std::io::Cursor;

use azalea_buf::AzBuf;
use azalea_inventory::{
    ItemStack,
    components::{Bees, BundleContents, ChargedProjectiles, Container, Recipes},
};
use azalea_registry::builtin::{DataComponentKind, EntityKind, ItemKind};

fn id(kind: ItemKind) -> u8 {
    let mut buf = Vec::new();
    kind.azalea_write(&mut buf).unwrap();
    assert_eq!(buf.len(), 1, "测试用的物品编号要小于 128");
    buf[0]
}

#[test]
fn container_reads_optional_templates() {
    // 3 格:石头 ×5、空、圆石 ×64,后面跟一个字节确认没多读
    let bytes = [3, 1, id(ItemKind::Stone), 5, 0, 0, 0, 1, id(ItemKind::Cobblestone), 64, 0, 0, 0x7f];
    let mut cur = Cursor::new(&bytes[..]);
    let c = Container::azalea_read(&mut cur).unwrap();
    assert_eq!(c.items.len(), 3);
    assert_eq!(c.items[0].kind(), ItemKind::Stone);
    assert_eq!(c.items[0].count(), 5);
    assert_eq!(c.items[1], ItemStack::Empty);
    assert_eq!(c.items[2].kind(), ItemKind::Cobblestone);
    assert_eq!(c.items[2].count(), 64);
    assert_eq!(cur.position() as usize, bytes.len() - 1);

    let mut out = Vec::new();
    c.azalea_write(&mut out).unwrap();
    assert_eq!(out, bytes[..bytes.len() - 1]);
}

#[test]
fn bundle_reads_templates() {
    let bytes = [1, id(ItemKind::Stone), 3, 0, 0];
    let b = BundleContents::azalea_read(&mut Cursor::new(&bytes[..])).unwrap();
    assert_eq!(b.items.len(), 1);
    assert_eq!(b.items[0].kind(), ItemKind::Stone);
    assert_eq!(b.items[0].count(), 3);
}

/// 组件编号(都小于 128)
fn kind(kind: DataComponentKind) -> u8 {
    let mut buf = Vec::new();
    kind.azalea_write(&mut buf).unwrap();
    assert_eq!(buf.len(), 1);
    buf[0]
}

/// 拼一格物品(数量 1、带一个组件),后面跟一格石头 ×7:前一格多读少读一个字节,石头就对不上
fn read_with_next(item: ItemKind, component: DataComponentKind, data: &[u8]) -> ItemStack {
    let mut bytes = vec![1];
    item.azalea_write(&mut bytes).unwrap();
    bytes.extend([1, 0, kind(component)]);
    bytes.extend(data);
    let end = bytes.len();
    bytes.extend([7, id(ItemKind::Stone), 0, 0]);

    let mut cur = Cursor::new(&bytes[..]);
    let stack = ItemStack::azalea_read(&mut cur).unwrap();
    assert_eq!(cur.position() as usize, end);
    assert_eq!(ItemStack::azalea_read(&mut cur).unwrap(), ItemStack::new(ItemKind::Stone, 7));

    let mut out = Vec::new();
    stack.azalea_write(&mut out).unwrap();
    assert_eq!(out, bytes[..end]);
    stack
}

#[test]
fn multishot_crossbow_reads_intangible_arrows() {
    // 多重射击:第一支是真箭,后两支带 intangible_projectile(空的 NBT 复合标签 0a 00)
    let mut arrow = Vec::new();
    ItemKind::Arrow.azalea_write(&mut arrow).unwrap();
    let mut data = vec![3];
    data.extend(&arrow);
    data.extend([1, 0, 0]);
    for _ in 0..2 {
        data.extend(&arrow);
        data.extend([1, 1, 0, kind(DataComponentKind::IntangibleProjectile), 0x0a, 0x00]);
    }
    let stack = read_with_next(ItemKind::Crossbow, DataComponentKind::ChargedProjectiles, &data);
    let charged = stack.get_component::<ChargedProjectiles>().unwrap();
    assert_eq!(charged.items.len(), 3);
    assert!(charged.items.iter().all(|i| i.kind() == ItemKind::Arrow && i.count() == 1));
}

#[test]
fn beehive_reads_occupants() {
    // 一只蜜蜂:实体类型、空 NBT、在巢 100 tick、最少 600 tick
    let mut data = vec![1];
    EntityKind::Bee.azalea_write(&mut data).unwrap();
    data.extend([0x0a, 0x00, 100, 0xd8, 0x04]);
    let stack = read_with_next(ItemKind::BeeNest, DataComponentKind::Bees, &data);
    let bees = stack.get_component::<Bees>().unwrap();
    assert_eq!(bees.occupants[0].entity_data.kind, EntityKind::Bee);
    assert_eq!(bees.occupants[0].min_ticks_in_hive, 600);
}

#[test]
fn nbt_encoded_components() {
    // 知识之书:NBT 字符串列表,一条 "minecraft:stick"
    let mut data = vec![0x09, 0x08, 0, 0, 0, 1, 0, 15];
    data.extend(b"minecraft:stick");
    let stack = read_with_next(ItemKind::KnowledgeBook, DataComponentKind::Recipes, &data);
    assert_eq!(stack.get_component::<Recipes>().unwrap().recipes, vec!["minecraft:stick".into()]);
    read_with_next(ItemKind::KnowledgeBook, DataComponentKind::Recipes, &[0x09, 0, 0, 0, 0, 0]);
    // 带锁的箱子:NBT 复合标签
    read_with_next(ItemKind::Chest, DataComponentKind::Lock, &[0x0a, 0x00]);
}

#[test]
fn can_break_reads_component_matchers() {
    // 一条谓词:方块、属性、NBT 都没有,两个空的组件条件列表
    read_with_next(ItemKind::Stick, DataComponentKind::CanBreak, &[1, 0, 0, 0, 0, 0]);
}
