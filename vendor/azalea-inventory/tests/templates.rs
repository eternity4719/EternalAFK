//! 永恒挂机改动:26.1 的 ItemStackTemplate 编码(按服务端 ItemContainerContents / BundleContents 的 STREAM_CODEC 拼字节)

use std::io::Cursor;

use azalea_buf::AzBuf;
use azalea_inventory::{
    ItemStack,
    components::{BundleContents, Container},
};
use azalea_registry::builtin::ItemKind;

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
