//! Static surface lithology. Coefficients are relative model parameters,
//! not measured properties of individual rock samples.

use crate::{CubeSphere, Tectonics, WorldError};
use rayon::prelude::*;
use std::sync::Arc;

/// Stable IDs for the exposed material before landscape evolution.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Material {
    Crystalline = 0,
    Volcanic = 1,
    Sandstone = 2,
    Shale = 3,
    Sediment = 4,
}

#[derive(Clone, Copy)]
pub(crate) struct Hillslope {
    pub critical: f32,
    pub diffusion: f32,
}

struct Properties {
    incision: f32,
    slope: Hillslope,
}

const fn properties(incision: f32, critical: f32, diffusion: f32) -> Properties {
    Properties {
        incision,
        slope: Hillslope {
            critical,
            diffusion,
        },
    }
}

// Relative to the world's K, S_c and integrated diffusion step respectively.
// See docs/plans/world-engine-realism.md for scales and uncertainty.
const TABLE: [Properties; 5] = [
    properties(0.70, 1.25, 0.65), // crystalline basement
    properties(0.95, 1.10, 0.85), // volcanic rock
    properties(0.85, 1.00, 1.00), // resistant sandstone
    properties(1.25, 0.80, 1.35), // weak shale
    properties(1.60, 0.60, 1.80), // unconsolidated cover
];

impl Material {
    pub(crate) fn incision(self) -> f32 {
        TABLE[self as usize].incision
    }
}

/// Material at each terrain cell, stored once per tectonic cell. Refining
/// the grid by a power of two repeats each label in both face directions.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MaterialMap {
    ids: Arc<[Material]>,
    // Strip these low bits from both x and y to find the parent.
    shift: u32,
    column_mask: usize,
}

impl MaterialMap {
    pub(crate) fn new(ids: Arc<[Material]>, src_n: u32, dst_n: u32) -> Self {
        debug_assert!(src_n <= dst_n);
        Self {
            ids,
            shift: (dst_n / src_n).ilog2(),
            column_mask: src_n as usize - 1,
        }
    }

    #[inline]
    fn source(&self, cell: usize) -> usize {
        // Rows are contiguous across faces. Remove the low y bits
        // from the row offset and the low x bits from the column.
        let col = (cell >> self.shift) & self.column_mask;
        let row = (cell >> (2 * self.shift)) & !self.column_mask;
        row | col
    }

    /// Plate and crust labels share the same parent as the rock. Only
    /// the final surface needs these expanded arrays.
    pub(crate) fn expand_labels(&self, labels: &[u8]) -> Vec<u8> {
        if self.shift == 0 {
            return labels.to_vec();
        }
        (0..self.iter().len())
            .into_par_iter()
            .map(|i| labels[self.source(i)])
            .collect()
    }

    /// Iterate over the expanded grid in cell order without allocating it.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = &Material> {
        (0..(self.ids.len() << (2 * self.shift))).map(|i| &self[i])
    }
}

impl std::ops::Index<usize> for MaterialMap {
    type Output = Material;
    #[inline]
    fn index(&self, cell: usize) -> &Material {
        &self.ids[self.source(cell)]
    }
}

/// Only grids below the tectonic resolution need mixed properties.
pub(crate) enum Slopes {
    Resolved(MaterialMap),
    Mixed(Vec<Hillslope>),
}

impl Slopes {
    #[inline]
    pub fn at(&self, cell: usize) -> Hillslope {
        match self {
            Self::Resolved(ids) => TABLE[ids[cell] as usize].slope,
            Self::Mixed(values) => values[cell],
        }
    }

    pub fn into_ids(self) -> MaterialMap {
        match self {
            Self::Resolved(ids) => ids,
            Self::Mixed(_) => unreachable!("final grid resolves the tectonic grid"),
        }
    }

    pub fn fastest() -> f64 {
        TABLE
            .iter()
            .map(|p| f64::from(p.slope.diffusion))
            .fold(0.0, f64::max)
    }
}

/// One source for all three coefficients. Preserve sharp contacts on finer
/// grids. On coarser grids integrate all children in a fixed order, using
/// their spherical areas rather than sampling a single representative rock.
pub(crate) fn sample(
    src: &CubeSphere,
    tectonics: &Tectonics,
    dst: &CubeSphere,
    cancelled: &dyn Fn() -> bool,
) -> Result<(Vec<f32>, Slopes), WorldError> {
    if tectonics.material.len() != src.cell_count() || tectonics.k_rock.len() != src.cell_count() {
        return Err(WorldError::Internal(
            "material field length mismatch".into(),
        ));
    }
    if src.n <= dst.n {
        let ids = MaterialMap::new(tectonics.material.clone(), src.n, dst.n);
        if src.n == dst.n {
            return Ok((tectonics.k_rock.clone(), Slopes::Resolved(ids)));
        }
        let mut rock = vec![0.0; dst.cell_count()];
        let chunk = crate::scaled_chunk(1_048_576);
        for (block, ks) in rock.chunks_mut(chunk).enumerate() {
            if cancelled() {
                return Err(WorldError::Cancelled);
            }
            ks.par_iter_mut().enumerate().for_each(|(offset, k)| {
                *k = tectonics.k_rock[ids.source(block * chunk + offset)];
            });
        }
        return Ok((rock, Slopes::Resolved(ids)));
    }

    let mut rock = vec![0.0; dst.cell_count()];
    let scale = src.n / dst.n;
    let mut mixed = vec![
        Hillslope {
            critical: 0.0,
            diffusion: 0.0
        };
        dst.cell_count()
    ];
    rock.par_iter_mut()
        .zip(&mut mixed)
        .enumerate()
        .for_each(|(cell, (k, slope))| {
            let (face, x, y) = dst.decode(cell as u32);
            let (mut area, mut incision, mut critical, mut diffusion) = (0.0, 0.0, 0.0, 0.0);
            for j in y * scale..(y + 1) * scale {
                for i in x * scale..(x + 1) * scale {
                    let child = src.id(face, i, j);
                    let a = src.area_m2(child);
                    let idx = child as usize;
                    let props = TABLE[tectonics.material[idx] as usize].slope;
                    area += a;
                    incision += a * f64::from(tectonics.k_rock[idx]);
                    critical += a * f64::from(props.critical);
                    diffusion += a * f64::from(props.diffusion);
                }
            }
            *k = (incision / area) as f32;
            slope.critical = (critical / area) as f32;
            slope.diffusion = (diffusion / area) as f32;
        });
    Ok((rock, Slopes::Mixed(mixed)))
}
