//! Static substrate shared by present and historical tool surfaces.

use super::{worldgen, Material, ToolSurface};
use rayon::prelude::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TectonicSetting {
    ContinentalInterior,
    OceanicInterior,
    Collision,
    Subduction,
    VolcanicArc,
    Rift,
    Spreading,
    Transform,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SurfaceGeology {
    pub material: Material,
    pub setting: TectonicSetting,
    /// Relative structural emphasis for shading, 0..=255. Not a hazard score.
    pub emphasis: u8,
}

impl SurfaceGeology {
    fn at(t: &worldgen::Tectonics, i: usize) -> Self {
        use worldgen::BoundaryKind;
        use TectonicSetting::*;
        let mut result = Self {
            material: t.material[i],
            setting: if t.crust[i] == 1 {
                ContinentalInterior
            } else {
                OceanicInterior
            },
            emphasis: 0,
        };
        // Only the connected overriding plate has an arc. Hotspots and
        // young seafloor can also be volcanic, even far from an arc.
        if let Some((front, offset)) = t.arc_front(i).filter(|&(_, d)| d < 1.) {
            result.setting = VolcanicArc;
            result.emphasis = emphasis(offset as f32, front.convergence_m_yr);
        }
        let Some(edge) = t.boundaries.get(t.boundary_record[i] as usize) else {
            return result;
        };
        // Visual envelopes in metres based on the engine's broad collision
        // core, narrower rift flanks and localised strike-slip deformation.
        let continental = edge.crust_a == 1 && edge.crust_b == 1;
        let (setting, reach) = match edge.kind {
            BoundaryKind::Convergent if continental => (Collision, 350_000.),
            BoundaryKind::Convergent => (Subduction, 120_000.),
            BoundaryKind::Divergent if continental => (Rift, 120_000.),
            BoundaryKind::Divergent => (Spreading, 120_000.),
            BoundaryKind::Transform => (Transform, 100_000.),
        };
        let distance = t.d_boundary[i] / reach;
        if distance < 1. {
            // The outer arc can overlap a trench or another contact,
            // especially on small plates. Keep the stronger relief signal.
            // A cell on the contact itself always reports that contact.
            let strength = emphasis(
                distance,
                edge.convergence_m_yr.abs().max(edge.shear_m_yr.abs()),
            );
            if distance == 0. || strength >= result.emphasis {
                result.setting = setting;
            }
            result.emphasis = result.emphasis.max(strength);
        }
        result
    }
}

fn emphasis(distance: f32, speed_m_yr: f32) -> u8 {
    let fade = 1. - distance * distance * (3. - 2. * distance);
    (255. * fade * (speed_m_yr / 0.05).clamp(0., 1.)).round() as u8
}

/// Three bytes per tectonic cell, independent of terrain refinement.
#[derive(Debug)]
pub(super) struct GeologyMap {
    grid: worldgen::CubeSphere,
    cells: Box<[SurfaceGeology]>,
}

impl GeologyMap {
    pub(super) fn new(t: &worldgen::Tectonics, radius: f64) -> Self {
        let grid = worldgen::CubeSphere::new(t.n, radius).expect("validated tectonic grid");
        let cells = (0..grid.cell_count())
            .into_par_iter()
            .map(|i| SurfaceGeology::at(t, i))
            .collect();
        Self { grid, cells }
    }

    pub(super) fn heap_bytes(&self) -> usize {
        std::mem::size_of_val(&*self.cells)
    }

    #[cfg(test)]
    pub(super) fn synthetic(grid: &worldgen::CubeSphere) -> Self {
        let cell = SurfaceGeology {
            material: Material::Sediment,
            setting: TectonicSetting::OceanicInterior,
            emphasis: 0,
        };
        Self {
            grid: grid.clone(),
            cells: vec![cell; grid.cell_count()].into(),
        }
    }
}

impl ToolSurface {
    /// Nearest native material for inspection, without blending categories.
    pub fn geology_at(&self, direction: [f64; 3]) -> SurfaceGeology {
        self.geology.cells[self.geology.grid.cell_at(direction) as usize]
    }

    /// Native face resolution before terrain refinement.
    pub fn geology_resolution(&self) -> u32 {
        self.geology.grid.n
    }

    /// Filter appearance at the native scale, including across cube faces.
    pub fn geology_stencil(
        &self,
        direction: impl Into<worldgen::CubePoint>,
    ) -> ([SurfaceGeology; 4], [f64; 4]) {
        let (cells, weights) = self.geology.grid.bilinear_stencil(direction);
        (cells.map(|i| self.geology.cells[i as usize]), weights)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_plates_keep_local_contacts_even_inside_a_volcanic_belt() {
        let settings = worldgen::WorldSettings {
            resolution: 32,
            radius_m: 1_500_000.,
            tectonic_activity: 2.,
            ..Default::default()
        };
        let t = worldgen::generate_tectonics(&settings, &mut worldgen::NoProgress).unwrap();
        let mut overlaps = 0;
        for edge in &t.boundaries {
            let cell = edge.cell as usize;
            if !t.arc_front(cell).is_some_and(|(_, d)| d < 1.) {
                continue;
            }
            let rock = SurfaceGeology::at(&t, cell);
            assert_ne!(rock.setting, TectonicSetting::VolcanicArc);
            assert!(
                rock.emphasis
                    >= emphasis(0., edge.convergence_m_yr.abs().max(edge.shear_m_yr.abs()))
            );
            overlaps += 1;
        }
        assert!(overlaps > 0);
    }

    #[test]
    fn refined_materials_follow_the_native_parent_on_every_face() {
        let settings = worldgen::WorldSettings {
            resolution: 32,
            radius_m: 15_000_000.,
            tectonic_activity: 0.2,
            ..Default::default()
        };
        let t = worldgen::generate_tectonics(&settings, &mut worldgen::NoProgress).unwrap();
        let map = GeologyMap::new(&t, settings.radius_m);
        assert_eq!(map.heap_bytes(), 3 * t.material.len());
        for scale in [2, 4] {
            let fine = worldgen::CubeSphere::new(t.n * scale, settings.radius_m).unwrap();
            for cell in 0..fine.cell_count() as u32 {
                let (face, x, y) = fine.decode(cell);
                let parent = map.grid.id(face, x / scale, y / scale);
                let native = map.grid.cell_at(fine.position(cell));
                assert_eq!(native, parent);
                assert_eq!(
                    map.cells[native as usize].material,
                    t.material[parent as usize]
                );
            }
        }
    }
}
