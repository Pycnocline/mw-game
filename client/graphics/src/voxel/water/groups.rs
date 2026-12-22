//! 水面通道的绑定组：静止世界一对，每个会动的格子各一对，只差原点缓冲和摆放。
use super::{Behind, Planar, Water, Waves};
use crate::voxel::VoxelRenderer;
use wgpu::*;

impl VoxelRenderer {
    pub(super) fn water_groups(
        &self,
        device: &Device,
        (waves, behind, planar): (&Waves, &Behind, &Planar),
        depth: &Texture,
        [origins, place]: [&Buffer; 2],
    ) -> [BindGroup; 2] {
        let [color, below, after] =
            [&behind.color, &behind.depth, depth].map(|t| t.create_view(&Default::default()));
        [&below, &after].map(|last| {
            let net = BindingResource::TextureView(&waves.net);
            let resources = [
                origins.as_entire_binding(),
                BindingResource::TextureView(&color),
                BindingResource::TextureView(&below),
                BindingResource::TextureView(&waves.view),
                BindingResource::Sampler(&waves.sampler),
                waves.table.as_entire_binding(),
                BindingResource::TextureView(last),
                place.as_entire_binding(),
            ];
            let entries: Vec<_> = (0..)
                .zip(resources.into_iter().chain(planar.resources()).chain([net]))
                .map(|(binding, resource)| BindGroupEntry { binding, resource })
                .collect();
            device.create_bind_group(&BindGroupDescriptor {
                label: Some("water"),
                layout: &self.layouts.water,
                entries: &entries,
            })
        })
    }

    /// 给还没有的格子补建。
    pub(super) fn fill_space_groups(&mut self, device: &Device, water: &Water, depth: &Texture) {
        let maps = (&water.waves, &water.behind, &water.planar);
        let missing = self.spaces.all.iter().filter(|(_, s)| s.water.is_none());
        let made: Vec<_> = missing
            .map(|(id, s)| {
                let groups = self.water_groups(device, maps, depth, s.buffers());
                (*id, groups)
            })
            .collect();
        for (id, groups) in made {
            if let Some(space) = self.spaces.all.get_mut(&id) {
                space.water = Some(groups);
            }
        }
    }
}
