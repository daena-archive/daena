//! A small set of world-space anchors shared by Studio and print.
use super::AtlasTerrain;
use crate::overlay::AuthoredFeature;
use daena_physical::{hydro_claim, landmass_claim};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, serde::Serialize)]
pub struct MapLabel {
    pub id: String,
    pub text: String,
    pub point: [i32; 2],
}

impl AtlasTerrain {
    /// Rank by area in native cells, with stable cell ids breaking ties.
    /// No viewport, tile or month enters the choice of an anchor.
    fn natural_labels(&self) -> Vec<MapLabel> {
        let s = self.surface();
        let mut labels = Vec::new();
        let mut add = |id, text, cell| {
            labels.push(MapLabel {
                id,
                text,
                point: s.center_microdegrees(cell),
            })
        };
        let mut masses = BTreeMap::new();
        for (i, &id) in s.landmass_id.iter().enumerate() {
            if id == super::TOOL_SURFACE_NONE || s.ocean(i as u32) {
                continue;
            }
            let (area, top) = masses.entry(id).or_insert((0u32, i));
            *area += 1;
            if s.elevation_mm[i] > s.elevation_mm[*top] {
                *top = i;
            }
        }
        let mut masses: Vec<_> = masses.into_iter().collect();
        masses.sort_unstable_by_key(|&(id, (size, _))| (Reverse(size), id));
        for (i, (id, (_, cell))) in masses.into_iter().take(16).enumerate() {
            add(
                landmass_claim::canonical_landmass_id(id),
                format!("Landmass {}", i + 1),
                cell as u32,
            );
        }
        let mut lakes: Vec<_> = s.lakes.iter().filter(|lake| lake.has_water).collect();
        lakes.sort_unstable_by_key(|l| (Reverse(l.cell_count), l.minimum_cell));
        for (i, lake) in lakes.into_iter().take(32).enumerate() {
            add(
                hydro_claim::canonical_lake_id(lake.minimum_cell),
                format!("Lake {}", i + 1),
                lake.minimum_cell,
            );
        }
        let mut rivers: Vec<_> = s.rivers.iter().filter(|r| !r.cells.is_empty()).collect();
        rivers.sort_unstable_by_key(|r| {
            (
                Reverse(r.strahler_order),
                Reverse(r.cells.len()),
                r.source_cell,
            )
        });
        for (i, r) in rivers.into_iter().take(32).enumerate() {
            add(
                hydro_claim::canonical_river_id(r.source_cell),
                format!("River {}", i + 1),
                r.cells[r.cells.len() / 2],
            );
        }
        labels
    }

    pub fn map_labels(&self, overlays: &[AuthoredFeature]) -> Vec<MapLabel> {
        let mut ids = BTreeSet::new();
        let mut labels = Vec::new();
        for feature in overlays.iter().filter(|f| f.kind == "map-label") {
            if let (Some(text), Some(&point)) = (&feature.label, feature.path.first()) {
                if ids.insert(feature.id.as_str()) {
                    labels.push(MapLabel {
                        id: feature.id.clone(),
                        text: text.clone(),
                        point,
                    });
                }
            }
        }
        labels.extend(
            self.labels
                .get_or_init(|| self.natural_labels())
                .iter()
                .filter(|l| !ids.contains(l.id.as_str()))
                .cloned(),
        );
        labels
    }
}
