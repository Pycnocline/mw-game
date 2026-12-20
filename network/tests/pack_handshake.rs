//! 必需玩法包清单联机握手集成测试：覆盖 QUIC 与 TCP 双传输、纯底座、外观包差异与全类型拒绝。

use anyhow::Result;
use aws_lc_rs::digest::{digest as aws_digest, SHA256};
use mw_network::{
    authority::{
        hash_ticket, AuthorityConfig, AuthorityGrants, AuthorityService, HandshakeReply, LiveClient,
    },
    identity::Identity,
    trust::Trust,
    Mode, Server,
};
use mw_runtime::{
    PackManifest, PackRequirements, RequiredPack, RequirementMismatch, SemVer, ENGINE_VERSION,
};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_session::PlayerId;
use mw_world::{BlockDef, Chunk, ChunkPos, Registry};
use std::path::Path;

const TICKET: [u8; 32] = [9; 32];

fn make_save(dir: &Path) -> Result<()> {
    let mut reg = Registry::new();
    reg.register(BlockDef::solid("base:stone", 1))
        .map_err(|e| anyhow::anyhow!(e))?;
    let mut store = DirStore::create(dir.to_path_buf(), &reg, WorldMeta::default())?;
    store.put(ChunkPos::new(0, 0, 0), &Chunk::default());
    store.flush()?;
    Ok(())
}

fn grants() -> AuthorityGrants {
    let mut g = AuthorityGrants::new();
    g.grant(hash_ticket(&TICKET), PlayerId(1), 1, ChunkPos::new(0, 0, 0))
        .unwrap();
    g
}

fn empty_req() -> PackRequirements {
    PackRequirements::empty(ENGINE_VERSION)
}

const fn manifest(id: &'static str, version: SemVer) -> PackManifest {
    PackManifest {
        id,
        version,
        engine_min: ENGINE_VERSION,
        deps: &[],
        conflicts: &[],
        namespaces: &[],
        domains: &[],
    }
}

#[test]
fn pack_requirements_sha256_matches_aws_lc_rs() {
    let req = PackRequirements::from_entries(
        ENGINE_VERSION,
        vec![
            RequiredPack::new("combat", ENGINE_VERSION),
            RequiredPack::new("farm", SemVer::new(0, 2, 1)),
        ],
    );
    let expected = aws_digest(&SHA256, &req.canonical_bytes());
    assert_eq!(req.digest.as_slice(), expected.as_ref());
}

#[tokio::test]
async fn handshake_accepts_match_empty_and_different_appearance_on_both_transports() -> Result<()> {
    for mode in [Mode::Quic, Mode::Tcp] {
        // 1) 纯底座（空清单）匹配通过，且不发布在线玩家。
        let tmp = tempfile::tempdir()?;
        make_save(tmp.path())?;
        let policy = grants();
        let auth = AuthorityService::open(AuthorityConfig::new(tmp.path(), policy.clone()))?;
        let id = Identity::load_or_create(&tmp.path().join("id"))?;
        let server = Server::bind("127.0.0.1:0".parse()?, mode, &id)
            .await?
            .with_authority(auth.clone());
        let addr = server.local_addr();
        let pin = id.fingerprint();
        let task = tokio::spawn(server.run());

        let client = LiveClient::new(addr, Trust::Pinned(pin.clone()), TICKET);
        let empty = PackRequirements::empty(ENGINE_VERSION);
        let (_, reply) = client
            .handshake_packs(mode, &empty, Some("appearance-alpha"))
            .await?;
        assert_eq!(
            reply,
            HandshakeReply::Accepted {
                server: empty.clone(),
            }
        );
        assert!(auth.roster()?.players.is_empty());
        assert_eq!(auth.placements()?, 0);

        // 空包列表下底座版本不符仍须拒绝。
        let bad_eng = PackRequirements::empty(SemVer::new(0, 3, 0));
        let (_, eng_reply) = client.handshake_packs(mode, &bad_eng, None).await?;
        assert_eq!(
            eng_reply,
            HandshakeReply::Rejected {
                mismatch: RequirementMismatch::EngineVersion {
                    expected: ENGINE_VERSION,
                    actual: SemVer::new(0, 3, 0),
                },
                server: empty,
            }
        );

        // 被封禁的玩家在握手阶段即被拒绝，与其他请求的准入一致。
        policy.ban(PlayerId(1));
        assert!(client
            .handshake_packs(mode, &empty_req(), None)
            .await
            .is_err());
        task.abort();

        // 2) 非空必需包清单：外观包不同仍可进入；缺包、多包、版本/顺序不符均拒绝。
        let tmp2 = tempfile::tempdir()?;
        make_save(tmp2.path())?;
        let mut cfg = AuthorityConfig::new(tmp2.path(), grants());
        cfg.packs = vec![
            manifest("farm", ENGINE_VERSION),
            manifest("combat", ENGINE_VERSION),
        ];
        let auth2 = AuthorityService::open(cfg)?;
        let expected_req = auth2.requirements().clone();
        let id2 = Identity::load_or_create(&tmp2.path().join("id"))?;
        let server2 = Server::bind("127.0.0.1:0".parse()?, mode, &id2)
            .await?
            .with_authority(auth2.clone());
        let addr2 = server2.local_addr();
        let pin2 = id2.fingerprint();
        let task2 = tokio::spawn(server2.run());

        let client2 = LiveClient::new(addr2, Trust::Pinned(pin2), TICKET);
        for look in [None, Some("look-pack-a"), Some("look-pack-b")] {
            let (_, ok_reply) = client2.handshake_packs(mode, &expected_req, look).await?;
            assert!(matches!(ok_reply, HandshakeReply::Accepted { .. }));
        }

        let missing = PackRequirements::from_entries(
            ENGINE_VERSION,
            vec![RequiredPack::new("combat", ENGINE_VERSION)],
        );
        let (_, r) = client2.handshake_packs(mode, &missing, None).await?;
        assert!(matches!(
            r,
            HandshakeReply::Rejected {
                mismatch: RequirementMismatch::MissingPack { .. },
                ..
            }
        ));

        let extra = PackRequirements::from_entries(
            ENGINE_VERSION,
            vec![
                RequiredPack::new("combat", ENGINE_VERSION),
                RequiredPack::new("farm", ENGINE_VERSION),
                RequiredPack::new("husbandry", ENGINE_VERSION),
            ],
        );
        let (_, r) = client2.handshake_packs(mode, &extra, None).await?;
        assert!(matches!(
            r,
            HandshakeReply::Rejected {
                mismatch: RequirementMismatch::UnexpectedPack { .. },
                ..
            }
        ));

        let bad_ver = PackRequirements::from_entries(
            ENGINE_VERSION,
            vec![
                RequiredPack::new("combat", ENGINE_VERSION),
                RequiredPack::new("farm", SemVer::new(0, 2, 9)),
            ],
        );
        let (_, r) = client2.handshake_packs(mode, &bad_ver, None).await?;
        assert!(matches!(
            r,
            HandshakeReply::Rejected {
                mismatch: RequirementMismatch::VersionMismatch { .. },
                ..
            }
        ));

        let bad_order = PackRequirements::from_entries(
            ENGINE_VERSION,
            vec![
                RequiredPack::new("farm", ENGINE_VERSION),
                RequiredPack::new("combat", ENGINE_VERSION),
            ],
        );
        let (_, r) = client2.handshake_packs(mode, &bad_order, None).await?;
        assert!(matches!(
            r,
            HandshakeReply::Rejected {
                mismatch: RequirementMismatch::OrderMismatch { .. },
                ..
            }
        ));

        // 篡改摘要的载荷必须在解码阶段被拒收。
        let mut tampered = expected_req.clone();
        tampered.digest[0] ^= 0x55;
        assert!(client2
            .handshake_packs(mode, &tampered, None)
            .await
            .is_err());

        // 所有被拒握手都不得登记在线玩家或执行任何命令。
        assert!(auth2.roster()?.players.is_empty());
        assert_eq!(auth2.placements()?, 0);
        task2.abort();
    }
    Ok(())
}
