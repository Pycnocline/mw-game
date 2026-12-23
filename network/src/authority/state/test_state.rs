//! 发布测试用的最小宿主。
use super::*;
use mw_session::Config as SessionConfig;
impl AuthorityState {
    pub(in crate::authority) fn for_test(
        world: World,
        blocks: Arc<NameTable>,
        items: Arc<NameTable>,
        publications: Arc<RwLock<BTreeMap<ChunkPos, Arc<Publication>>>>,
        published_drops: BTreeMap<ChunkPos, BTreeMap<u64, Entity>>,
    ) -> Self {
        let initial_ms = world.now_ms();
        let last_terrain_rev = world.revision(TERRAIN_ID).unwrap_or(0);
        let last_drops_rev = world.revision(DROPS_ID).unwrap_or(0);
        Self {
            chat: Default::default(),
            bells: Default::default(),
            campfires: Default::default(),
            casting: Default::default(),
            area: Default::default(),
            sculpt: Default::default(),
            news: Default::default(),
            angling: super::super::fishing::Angling::new(0, true),
            world_info: (0, 1, "standard".into()),
            dims: Default::default(),
            cur_dim: mw_worldgen::dimension::DimensionId::main(),
            parked: Default::default(),
            dim_spawns: Default::default(),
            voyage: Default::default(),
            sleepers: Default::default(),
            loaders: Default::default(),
            presence: Default::default(),
            players: {
                let (items, recipes) = mw_sandbox::builtin().unwrap();
                super::super::players::Players::new(Arc::new(items), Arc::new(recipes))
            },
            vitals: Default::default(),
            diets: super::super::diet::DietHost::new(
                &mw_sandbox::builtin().unwrap().0,
                mw_mod_diet::Intensity::Relaxed,
                Default::default(),
            ),
            world_seed: 0,
            xp: Default::default(),
            chests: super::super::chests::ChestHost::new(Arc::new(
                mw_sandbox::builtin().unwrap().0,
            )),
            save_dir: std::path::PathBuf::new(),
            resident: Default::default(),
            last_in_window: Default::default(),
            force_loaded: Default::default(),
            spawn: None,
            world,
            pack_history: Default::default(),
            wildlife: Wildlife::open(
                &mut mw_runtime::MemoryStore::default(),
                0,
                0,
                &BTreeSet::new(),
                Default::default(),
            )
            .unwrap(),
            circuit: super::super::circuit::CircuitHost::open(
                &mut mw_runtime::MemoryStore::default(),
                blocks.names(),
            )
            .unwrap(),
            decks: Default::default(),
            drop_field: Default::default(),
            space_drops: Default::default(),
            drop_sim_gate: Default::default(),
            forced_sim_chunks: BTreeSet::new(),
            farm: None,
            husbandry: None,
            combat: None,
            economy: None,
            waypoints: None,
            claims: None,
            factory: None,
            handoff: None,
            sessions: SessionServer::new(SessionConfig::default()),
            srv_sessions: SessionServer::new(SessionConfig::default()),
            srv_world: ServerWorldState::default(),
            block_table: Arc::new(
                super::super::block_table::BlockTable::build(
                    blocks.names(),
                    &mw_sandbox::builtin().unwrap().0,
                )
                .unwrap(),
            ),
            physics: Arc::new(mw_physics::PhysicsRegistry::with_defaults()),
            forces: super::super::forces::ForceHost::new(initial_ms),
            chunk_revs: BTreeMap::new(),
            block_names: blocks.names().to_vec(),
            blocks,
            items,
            grants: AuthorityGrants::new(),
            dirty_chunks: BTreeSet::new(),
            load_tickets: Default::default(),
            dwell: mw_world::DwellTracker::new(mw_world::DEFAULT_DWELL_MS),
            publish_dirty: BTreeSet::new(),
            published_drops,
            published_beams: Default::default(),
            active_players: BTreeMap::new(),
            last_terrain_rev,
            last_drops_rev,
            next_scene_rev: 2,
            encoded_chunks: 0,
            drops_enabled: true,
            explicit_items: true,
            started: Default::default(),
            saving: Default::default(),
            publications,
        }
    }

    pub(in crate::authority) fn add_extra_dim_for_test(
        &mut self,
        id: mw_worldgen::dimension::DimensionId,
        world: World,
        load_tickets: crate::authority::load_tickets::TicketHost,
    ) {
        let wildlife = Wildlife::open(
            &mut mw_runtime::MemoryStore::default(),
            0,
            world.now_ms(),
            &BTreeSet::new(),
            Default::default(),
        )
        .unwrap();
        let circuit = super::super::circuit::CircuitHost::open(
            &mut mw_runtime::MemoryStore::default(),
            &self.block_names,
        )
        .unwrap();
        let chests = super::super::chests::ChestHost::new(Arc::clone(self.chests.items()));
        let slot = dim_slot::DimSlot::new(
            world,
            Arc::new(RwLock::new(BTreeMap::new())),
            chests,
            wildlife,
            (circuit, Default::default(), load_tickets),
            None,
            (Default::default(), Default::default()),
        );
        self.parked.insert(id, slot);
    }
}
