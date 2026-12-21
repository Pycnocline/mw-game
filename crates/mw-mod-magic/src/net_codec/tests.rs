//! 旧格式谐质网络存档仍能读入。
use super::*;

/// 按旧版字节手工拼出：一个没连任何东西的转换口。v1 没有谐罐段，v2 起有空的谐罐段。
fn old_save(version: u8) -> Vec<u8> {
    let none = Default::default();
    let mut port = vec![kind_code(PortKind::Converter), 0];
    put_amounts(&mut port, &none);
    if version > NO_TANKS {
        port.push(0);
    }
    port.extend([NONE, 0]);
    put_amounts(&mut port, &none);
    put_amounts(&mut port, &none);
    port.push(0);
    let mut bytes = vec![version];
    bytes.extend(7u64.to_le_bytes());
    bytes.push(0);
    bytes.extend(0u32.to_le_bytes());
    if version > NO_TANKS {
        bytes.extend(0u32.to_le_bytes());
    }
    // v3 起多管段表与泵表。
    if version > NO_PIPES {
        bytes.extend(0u32.to_le_bytes());
        bytes.extend(0u32.to_le_bytes());
    }
    // v4 起多工作台表，这里放一张空闲的工作台。
    if version > NO_BENCHES {
        let mut bench = vec![0];
        put_amounts(&mut bench, &none);
        bench.extend([0, 0]);
        bench.extend(0u32.to_le_bytes());
        bench.extend([0; 4]);
        bytes.extend(1u32.to_le_bytes());
        put_pos(&mut bytes, BlockPos::new(4, 2, 3));
        put_block(&mut bytes, &bench);
    }
    bytes.extend(1u32.to_le_bytes());
    put_pos(&mut bytes, BlockPos::new(1, 2, 3));
    put_block(&mut bytes, &port);
    bytes
}

#[test]
fn saves_from_earlier_versions_still_load() {
    for version in [NO_TANKS, NO_PIPES, NO_BENCHES, NO_CHEST] {
        let net = EssenceNet::decode(&old_save(version)).unwrap();
        assert_eq!((net.settled, net.ports.len()), (7, 1), "v{version}");
        let again = EssenceNet::decode(&net.encode()).unwrap();
        assert_eq!(again.ports.len(), 1, "v{version}");
    }
}
