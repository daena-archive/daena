//! Deterministic terrain detail on a canonical [`ToolSurface`](daena_physical::engine::ToolSurface).
//!
//! Elevations stay on the reference datum. Detail is hash-addressed gradient
//! noise in the `"terrain"` domain and fades with the scale-1 ground pixel.
//! Imagery shares monthly temperatures, water budgets and biome ids with the surface.

mod cartography;
pub use cartography::MapLabel;
mod climate;
pub(crate) mod export;
mod geology;
mod imagery;
mod inspect;
mod noise;
mod palette;
mod render;
mod rivers;
mod streams;
mod thematic;
mod tile;
pub use thematic::{Theme, ThemeLegend, ThemeReading};
mod vectors;

use std::sync::{Arc, Mutex};

use daena_physical::engine::{decode_source, CubePoint, ToolSurface, TOOL_SURFACE_NONE};
use daena_physical::PhysicalError;
use rayon::prelude::*;

pub use imagery::render_imagery_pixels;
pub use render::{ground_metres_per_pixel, lon_lat_to_tile, render_pixels};
pub use tile::{render_terrain_tile_png, terrain_style_for, TerrainStyle, TERRAIN_MAX_ZOOM};
pub use vectors::{render_terrain_vector_tile, TerrainVectorLayer, TerrainVectors};

use noise::{
    build_octaves, domain_seed, sample_octave, sample_octave_with_gradient, terrain_seed, Octave,
    RIDGED_NOISE_MEAN,
};

/// Pixel cover. Ice is a paint tint, not a cover.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerrainCover {
    Ocean,
    Lake,
    Land,
}

/// Canonical elevations, relief, and the terrain-domain octaves for one surface.
#[derive(Clone)]
pub struct AtlasTerrain {
    data: Arc<TerrainData>,
    month: Option<daena_physical::engine::OrbitalMonth>,
    marine_temperature: bool,
    projection: crate::projection::AtlasProjection,
    hillshade: bool,
    ice_tint: bool,
}

// All immutable geography and derived stream caches are shared across
// simultaneous Studio views and exports of different orbital months.
#[doc(hidden)]
pub struct TerrainData {
    surface: Arc<ToolSurface>,
    elevation_m: Vec<f32>,
    relief_m: Vec<f32>,
    /// Detail amplitude per canonical cell, interpolated like elevation.
    amplitude_m: Vec<f32>,
    ocean: Vec<u8>,
    wet: Vec<u8>,
    /// Vegetation fraction and forest share the biome stands for, averaged
    /// with the cell's neighbours and quantized to `/255`. Single odd cells in
    /// the biome map would otherwise paint as cell-sized blocks at low zoom.
    veg_smooth: Vec<[u8; 2]>,
    /// Uphill canonical slope at the cell centre, quantized by [`SLOPE_Q`].
    /// Three `i16`s, six bytes. Bilinear of this is the gully direction.
    slope_q: Vec<[i16; 3]>,
    cell_size_m: f64,
    radius_m: f64,
    sea_m: f64,
    sea_level_mm: i32,
    seed: u64,
    octaves: Vec<Octave>,
    /// 0 clear, 1 ice, 2 land ice completely surrounded by land ice.
    ice: Vec<u8>,
    /// Three octaves in the `"ice"` domain. The first two roughen the classified
    /// edge; imagery uses all three for the lobed margin.
    ice_octaves: Vec<Octave>,
    /// One octave in `"ice-sheet"` for the long interior undulation.
    ice_sheet_octaves: Vec<Octave>,
    /// Two octaves in `"ice-surface"`: equilibrium-line dither, then ablation patches.
    ice_surface_octaves: Vec<Octave>,
    /// Three octaves in `"sea-ice"`: margin, floes, leads.
    sea_ice_octaves: Vec<Octave>,
    /// Two octaves in `"patch"`: broad moisture, then tree clumps.
    patch_octaves: Vec<Octave>,
    /// Three octaves in `"micro"` for a few metres of flat-land relief.
    micro_octaves: Vec<Octave>,
    /// Anisotropic downhill octaves in the `"gully"` domain.
    gully_octaves: Vec<Octave>,
    /// `"cover-warp"` octaves: east first, then north, [`COVER_WARP_OCTAVES`] each.
    cover_warp: Vec<Octave>,
    /// Three octaves in `"cover"` that break up vegetation edges.
    cover_octaves: Vec<Octave>,
    /// Brightness grain from `cell/4` down toward the 50 m floor.
    grain_octaves: Vec<Octave>,
    /// Three octaves in `"greenness-hue"`.
    green_hue_octaves: Vec<Octave>,
    /// Two octaves in `"snow"`.
    snow_octaves: Vec<Octave>,
    /// One octave in `"beach"`.
    beach_octaves: Vec<Octave>,
    half: Vec<f64>,
    /// Engine rivers: one centre-line for the carve and the vector tiles.
    rivers: rivers::RiverGeometry,
    /// Per-cell tributary trees. Zoom, cache state, and thread count do not
    /// change a tree.
    labels: std::sync::OnceLock<Vec<MapLabel>>,
    stream_cache: Mutex<streams::StreamCache>,
}

const LAKE_SUPPORT: f64 = 0.25;
const LAKE_BANK_GRADE: f64 = 0.01;

#[derive(Clone, Copy)]
struct LakeSample {
    cell: usize,
    depth: f64,
    bank: f64,
}

impl LakeSample {
    // Positive only below the lake level and inside its footprint.
    fn shore(self) -> f64 {
        self.depth.min(self.bank)
    }
}

#[derive(Clone, Copy, Default)]
struct IceSample {
    extent: f64,
    lead: f64,
    floe: f64,
    thickness_m: Option<f64>,
}

#[derive(Clone, Copy)]
struct TerrainSample {
    height: f64,
    cover: TerrainCover,
    ice: IceSample,
    lake: Option<LakeSample>,
}

impl std::ops::Deref for AtlasTerrain {
    type Target = TerrainData;
    fn deref(&self) -> &TerrainData {
        &self.data
    }
}

impl AtlasTerrain {
    /// A view of the same epoch. Shares terrain, vectors' source data and
    /// the surface across all months. None restores the annual overview.
    #[must_use]
    pub fn for_month(&self, month: Option<daena_physical::engine::OrbitalMonth>) -> Self {
        Self {
            month,
            ..self.clone()
        }
    }

    /// Select the optional sea temperature tint without copying the epoch.
    #[must_use]
    pub fn with_marine_temperature(mut self, enabled: bool) -> Self {
        self.marine_temperature = enabled;
        self
    }

    /// Presentation switches never change climate, surface classes or ice edges.
    #[must_use]
    pub fn with_layers(mut self, roles: &[String]) -> Self {
        self.marine_temperature = roles.iter().any(|r| r == "sea-temperature");
        self.hillshade = !roles.iter().any(|r| r == "no-hillshade");
        self.ice_tint = !roles.iter().any(|r| r == "no-ice");
        self
    }

    /// Snapshot `surface` and seed the terrain domain from `identity` bytes.
    #[must_use]
    pub fn new(surface: Arc<ToolSurface>, identity: &[u8]) -> Self {
        let count = surface.cell_count();
        let mut elevation_m = Vec::with_capacity(count);
        let mut ocean = Vec::with_capacity(count);
        let mut wet = Vec::with_capacity(count);
        for cell in 0..count as u32 {
            let mm = surface.elevation_mm[cell as usize];
            elevation_m.push(mm as f32 / 1000.0);
            ocean.push(u8::from(surface.ocean(cell)));
            wet.push(u8::from(surface.wet_lake(cell)));
        }
        let sea_m = f64::from(surface.sea_level_mm) / 1000.0;
        // Compute eight-neighbour relief independently of the serial surface scan.
        let relief_m: Vec<f32> = (0..count as u32)
            .into_par_iter()
            .map(|cell| {
                let mm = surface.elevation_mm[cell as usize];
                let mut max_delta = 0;
                for neighbor in surface.neighbors(cell) {
                    if neighbor != TOOL_SURFACE_NONE {
                        max_delta =
                            max_delta.max(mm.abs_diff(surface.elevation_mm[neighbor as usize]));
                    }
                }
                (f64::from(max_delta) / 1000.) as f32
            })
            .collect();
        let amplitude_m: Vec<f32> = (0..count)
            .into_par_iter()
            .map(|cell| {
                cell_amplitude(
                    f64::from(elevation_m[cell]),
                    f64::from(relief_m[cell]),
                    ocean[cell] != 0,
                    sea_m,
                ) as f32
            })
            .collect();
        let cell_size_m = surface.cell_size_m();
        let octave_count = octave_count_for(cell_size_m);
        let seed = terrain_seed(identity);
        let octaves = build_octaves(domain_seed(seed, "terrain"), octave_count);
        let ice_octaves = build_octaves(domain_seed(seed, "ice"), 3);
        let ice_sheet_octaves = build_octaves(domain_seed(seed, "ice-sheet"), 1);
        let ice_surface_octaves = build_octaves(domain_seed(seed, "ice-surface"), 2);
        let sea_ice_octaves = build_octaves(domain_seed(seed, "sea-ice"), 3);
        let patch_octaves = build_octaves(domain_seed(seed, "patch"), 2);
        let micro_octaves = build_octaves(domain_seed(seed, "micro"), 3);
        let ice = ice_mask(&surface, &ocean, &wet);
        let veg_smooth = smoothed_vegetation(&surface, &surface.biome_class, &ocean, &wet);
        let gully_octaves = build_octaves(domain_seed(seed, "gully"), octave_count);
        let cover_warp = build_octaves(domain_seed(seed, "cover-warp"), 2 * COVER_WARP_OCTAVES);
        let cover_octaves = build_octaves(domain_seed(seed, "cover"), 3);
        let grain_octaves =
            build_octaves(domain_seed(seed, "grain"), grain_octave_count(cell_size_m));
        let green_hue_octaves = build_octaves(domain_seed(seed, "greenness-hue"), 3);
        let snow_octaves = build_octaves(domain_seed(seed, "snow"), 2);
        let beach_octaves = build_octaves(domain_seed(seed, "beach"), 1);
        let half = (0..octave_count).map(|k| 0.5f64.powi(k as i32)).collect();
        let radius_m = surface.radius_metres();
        let rivers = rivers::RiverGeometry::build(
            &surface,
            &elevation_m,
            &amplitude_m,
            seed,
            cell_size_m,
            radius_m,
            sea_m,
        );
        let slope_q: Vec<[i16; 3]> = (0..count as u32)
            .into_par_iter()
            .map(|cell| {
                quantized_uphill(
                    &surface,
                    &elevation_m,
                    &ocean,
                    &wet,
                    cell,
                    cell_size_m,
                    radius_m,
                )
            })
            .collect();
        Self {
            month: None,
            marine_temperature: false,
            projection: crate::projection::AtlasProjection::WebMercator,
            hillshade: true,
            ice_tint: true,
            data: Arc::new(TerrainData {
                sea_m,
                sea_level_mm: surface.sea_level_mm,
                radius_m,
                surface,
                elevation_m,
                relief_m,
                amplitude_m,
                ocean,
                wet,
                veg_smooth,
                slope_q,
                cell_size_m,
                seed,
                octaves,
                ice,
                ice_octaves,
                ice_sheet_octaves,
                ice_surface_octaves,
                sea_ice_octaves,
                patch_octaves,
                micro_octaves,
                gully_octaves,
                cover_warp,
                cover_octaves,
                grain_octaves,
                green_hue_octaves,
                snow_octaves,
                beach_octaves,
                half,
                rivers,
                labels: Default::default(),
                stream_cache: Mutex::new(streams::StreamCache::new()),
            }),
        }
    }

    /// Decode `bytes`, derive the present or one epoch, and build the terrain.
    ///
    /// Identity is [`crate::spike_identity_from_source`]: daena-atlas has no
    /// daena-core manifest identity. `None`, `Some(0)`, and a solved epoch of
    /// zero use the present surface.
    pub fn from_source(bytes: &[u8], offset_years: Option<i64>) -> Result<Self, PhysicalError> {
        let decoded = decode_source(bytes)?;
        let identity = crate::spike_identity_from_source(bytes);
        let mut progress = daena_physical::NoopProgress;
        let surface = match offset_years {
            None => decoded.derive_tool_surface_present(&mut progress)?,
            Some(offset) => {
                let solve = daena_physical::history::solve_epoch(
                    &decoded,
                    daena_physical::history::HistoricalForcingParameters::default_for_seed(
                        decoded.seed(),
                    ),
                    offset,
                    &daena_physical::NoopProgress,
                )?;
                if solve.normalized_epoch == 0 {
                    decoded.derive_tool_surface_present(&mut progress)?
                } else {
                    decoded.derive_tool_surface_epoch(
                        solve.sea_level_mm,
                        f64::from(solve.temperature_offset_centi_c) / 100.0,
                        &mut progress,
                    )?
                }
            }
        };
        Ok(Self::new(Arc::new(surface), &identity))
    }

    #[must_use]
    pub fn surface(&self) -> &ToolSurface {
        &self.surface
    }

    #[must_use]
    pub fn seed(&self) -> u64 {
        self.seed
    }

    #[must_use]
    pub fn elevation_m(&self) -> &[f32] {
        &self.elevation_m
    }

    #[must_use]
    pub fn relief_m(&self) -> &[f32] {
        &self.relief_m
    }

    #[must_use]
    pub fn sea_level_m(&self) -> f64 {
        self.sea_m
    }

    #[must_use]
    pub fn sea_level_mm(&self) -> i32 {
        self.sea_level_mm
    }

    #[must_use]
    pub fn cell_size_m(&self) -> f64 {
        self.cell_size_m
    }

    #[must_use]
    pub fn radius_m(&self) -> f64 {
        self.radius_m
    }

    // Wet taps already carry the settled basin id. Look up the captured
    // level once per tap instead of retaining a duplicate full-world grid.
    #[inline]
    fn lake_level_mm(&self, cell: usize) -> i32 {
        let id = self.surface.lake_id[cell];
        self.surface
            .lakes
            .get(id as usize)
            .filter(|lake| lake.id == id)
            .or_else(|| self.surface.lake(id))
            .map_or(self.surface.elevation_mm[cell], |lake| lake.level_mm)
    }

    fn lake_support(&self, cell: usize, cells: [u32; 4], weights: [f64; 4]) -> f64 {
        // The shared lake ids include dry basin cells. Count only wet taps.
        let lake = self.surface.lake_id[cell];
        (0..4)
            .filter(|&i| {
                let tap = cells[i] as usize;
                self.wet[tap] != 0 && self.surface.lake_id[tap] == lake
            })
            .map(|i| weights[i])
            .sum()
    }

    /// Intersect the level contour with the interpolated footprint of each
    /// distinct basin. A single wet tap used to flood the entire quad, right
    /// up to a square edge. Only cells of the same lake contribute support.
    fn lake_at(&self, height: f64, cells: [u32; 4], weights: [f64; 4]) -> Option<LakeSample> {
        let mut best: Option<LakeSample> = None;
        for (slot, &id) in cells.iter().enumerate() {
            let cell = id as usize;
            if self.wet[cell] == 0 || weights[slot] <= WEIGHT_EPS {
                continue;
            }
            let support = self.lake_support(cell, cells, weights);
            let sample = LakeSample {
                cell,
                depth: f64::from(self.lake_level_mm(cell)) / 1000. - height,
                bank: (support - LAKE_SUPPORT) * self.cell_size_m * LAKE_BANK_GRADE,
            };
            if best.is_none_or(|b| {
                sample.shore() > b.shore() || (sample.shore() == b.shore() && cell < b.cell)
            }) {
                best = Some(sample);
            }
        }
        best
    }

    /// Detailed elevation in metres at unit direction `p`.
    ///
    /// `ground_m` is the scale-1 ground pixel. Device scale does not enter.
    #[must_use]
    pub fn detailed_elevation(&self, direction: [f64; 3], ground_m: f64) -> f64 {
        self.elevation_parts(unit(direction), ground_m, true, &mut RowDetail::default())
            .height
    }

    /// Detail and class pull without river carving.
    ///
    /// Noise-only checks (cell mean, octave fade) use this so a channel does
    /// not bias them. Rendered pixels go through [`Self::sample_pixel`].
    #[cfg(test)]
    pub(super) fn detailed_elevation_uncarved(&self, direction: [f64; 3], ground_m: f64) -> f64 {
        self.elevation_parts(unit(direction), ground_m, false, &mut RowDetail::default())
            .height
    }

    /// Bytes of the river centre-lines and the per-cell index, including spare capacity.
    #[must_use]
    pub fn river_geometry_bytes(&self) -> usize {
        self.rivers.storage_bytes()
    }

    /// Canonical rivers that produced at least one drawable run.
    #[must_use]
    pub fn river_count(&self) -> usize {
        self.rivers.river_count()
    }

    /// `(longitude, latitude)` in degrees at the midpoint of the longest run.
    ///
    /// `None` selects order 4 and higher. `Some(order)` selects that order.
    #[must_use]
    pub fn river_site(&self, order: Option<u16>) -> Option<(f64, f64)> {
        self.rivers.midpoint_lonlat(order)
    }

    /// Elevation, water class, and ice tint for one direction.
    ///
    /// Bicubic, bilinear, and the class pull share one pair of stencils.
    #[must_use]
    pub fn sample_pixel(&self, direction: [f64; 3], ground_m: f64) -> (f64, TerrainCover, bool) {
        let sample = self.sample_fields(direction, ground_m);
        (sample.height, sample.cover, sample.ice.extent >= 0.5)
    }

    fn sample_fields(&self, direction: [f64; 3], ground_m: f64) -> TerrainSample {
        self.row_fields(direction, ground_m, &mut RowDetail::default())
    }

    fn row_fields(&self, direction: [f64; 3], ground_m: f64, row: &mut RowDetail) -> TerrainSample {
        let p = unit(direction);
        let parts = self.elevation_parts(p, ground_m, true, row);
        self.classify_weights(
            p,
            parts.point,
            parts.height,
            parts.cells,
            parts.weights,
            ground_m,
        )
    }

    fn elevation_parts(
        &self,
        p: [f64; 3],
        ground_m: f64,
        carve: bool,
        row: &mut RowDetail,
    ) -> SampleParts {
        let mut parts = self.sample_parts(p, ground_m, row);
        if carve {
            parts.height = self.carved_height(p, ground_m, &parts);
        }
        self.apply_class_pull(&mut parts.height, p, parts.cells, parts.weights);
        parts
    }

    fn carved_height(&self, p: [f64; 3], ground_m: f64, parts: &SampleParts) -> f64 {
        let carved = self.rivers.carve(
            self.surface(),
            p,
            parts.height,
            parts.relief,
            ground_m,
            parts.nearest,
            parts.wet,
            parts.canon,
            parts.amplitude,
        );
        // A lake can extend beyond its nearest wet cell. Keep submerged
        // terrain intact or the imagery shows a trench past the river mouth.
        // Only check the water footprint where the bed actually cuts terrain.
        if carved >= parts.height {
            return carved;
        }
        // Ease the cut out at the coast over the last metre above
        // sea level. At a lake, use its bank grade over 5% of a cell
        // (at most 10 m vertically), including the footprint boundary.
        let mut shore =
            if parts.height < self.sea_m + 1. && self.ocean_support(parts.cells, parts.weights) {
                self.sea_m - parts.height
            } else {
                -1.
            };
        if let Some(lake) = self.lake_at(parts.height, parts.cells, parts.weights) {
            let band = (0.05 * self.cell_size_m * LAKE_BANK_GRADE).min(10.);
            shore = shore.max(lake.shore() / band);
        }
        if shore >= 0. {
            parts.height
        } else {
            carved + (parts.height - carved) * smoothstep(-1., 0., shore)
        }
    }

    /// Height before and after the river carve, both before the class pull.
    #[cfg(test)]
    pub(super) fn carve_pair(&self, direction: [f64; 3], ground_m: f64) -> (f64, f64) {
        let p = unit(direction);
        let parts = self.sample_parts(p, ground_m, &mut RowDetail::default());
        (parts.height, self.carved_height(p, ground_m, &parts))
    }

    fn sample_parts(&self, p: [f64; 3], ground_m: f64, row: &mut RowDetail) -> SampleParts {
        // Share a projection across the elevation, cover and climate grids.
        let point = CubePoint::from(p);
        let (canon, amplitude) = self.base_fields(p, point);
        let (cells, weights) = self.surface.bilinear_stencil(point);
        let mut relief = 0.0;
        let mut nearest = cells[0];
        let mut nearest_w = -1.0;
        for slot in 0..4 {
            let weight = weights[slot];
            relief += weight * f64::from(self.relief_m[cells[slot] as usize]);
            if weight > nearest_w || (weight == nearest_w && cells[slot] < nearest) {
                nearest_w = weight;
                nearest = cells[slot];
            }
        }
        let wet = self.wet.get(nearest as usize).copied().unwrap_or(0);
        let height = canon
            + amplitude
                * self.detail(
                    p,
                    ground_m,
                    DetailInput {
                        relief,
                        cells,
                        weights,
                        amplitude,
                    },
                    row,
                );
        SampleParts {
            point,
            height,
            canon,
            amplitude,
            relief,
            nearest,
            wet,
            cells,
            weights,
        }
    }

    /// Canonical (no detail) elevation in metres.
    #[must_use]
    pub fn canonical_elevation(&self, direction: [f64; 3]) -> f64 {
        self.canon_and_relief(unit(direction)).0
    }

    /// Water class at `height`, plus whether the pixel paints as ice.
    #[must_use]
    pub fn classify(&self, direction: [f64; 3], height: f64) -> (TerrainCover, bool) {
        let p = unit(direction);
        let point = CubePoint::from(p);
        let (cells, weights) = self.surface.bilinear_stencil(point);
        let sample = self.classify_weights(p, point, height, cells, weights, 0.0);
        (sample.cover, sample.ice.extent >= 0.5)
    }

    fn ocean_support(&self, cells: [u32; 4], weights: [f64; 4]) -> bool {
        (0..4).any(|i| weights[i] > WEIGHT_EPS && self.ocean[cells[i] as usize] != 0)
    }

    fn classify_weights(
        &self,
        p: [f64; 3],
        point: CubePoint,
        height: f64,
        cells: [u32; 4],
        weights: [f64; 4],
        ground_m: f64,
    ) -> TerrainSample {
        let lake = self.lake_at(height, cells, weights);
        let ocean = height < self.sea_m && self.ocean_support(cells, weights);
        let cover = if ocean {
            TerrainCover::Ocean
        } else if lake.is_some_and(|b| b.shore() > 0.) {
            TerrainCover::Lake
        } else {
            TerrainCover::Land
        };
        let ice = match cover {
            TerrainCover::Ocean => imagery::pack_ice(self, p, point, ground_m, cells, weights),
            TerrainCover::Lake => IceSample::default(),
            TerrainCover::Land => {
                let weight = ice_weight_of(self, cells, weights);
                let extent = if weight <= WEIGHT_EPS || weight >= 1. - WEIGHT_EPS {
                    weight
                } else {
                    // The residual follows valleys at a fixed world position.
                    // Pixel-space curvature used to push a one-row depression
                    // across the ice threshold and leave bars in the margin.
                    let mut mean = 0.;
                    let mut relief = 0.;
                    for slot in 0..4 {
                        mean += weights[slot] * f64::from(self.elevation_m[cells[slot] as usize]);
                        relief += weights[slot] * f64::from(self.relief_m[cells[slot] as usize]);
                    }
                    let valley = ((mean - height) / relief.max(20.)).clamp(-0.12, 0.18);
                    let offset = valley + 0.5 - self.ice_threshold(p, ground_m);
                    (weight + 4. * weight * (1. - weight) * offset).clamp(0., 1.)
                };
                IceSample {
                    extent,
                    ..Default::default()
                }
            }
        };
        TerrainSample {
            height,
            cover,
            ice,
            lake,
        }
    }

    /// Ice paints where the bilinear ice weight passes this threshold. Noise
    /// keeps it within `0.5 ± 0.3`, so a cell centre (weight 0 or 1) keeps its
    /// canonical ice, and the edge stops tracing the cell grid.
    ///
    /// Both octaves fade with the pixel size like the terrain octaves. Unfaded,
    /// the cell/8 octave aliased into stray bars of ice at low zoom.
    fn ice_threshold(&self, p: [f64; 3], ground_m: f64) -> f64 {
        let lambdas = [0.5 * self.cell_size_m, 0.125 * self.cell_size_m];
        let coeffs = [0.65, 0.35];
        let mut noise = 0.0;
        for index in 0..2 {
            let fade = octave_fade(lambdas[index], ground_m);
            if fade > 0.0 {
                noise += coeffs[index]
                    * fade
                    * sample_octave(&self.ice_octaves[index], p, self.radius_m / lambdas[index]);
            }
        }
        0.5 + 0.3 * noise
    }

    /// Octaves whose fade is still positive at `ground_m`.
    #[must_use]
    pub fn octave_count(&self, ground_m: f64) -> usize {
        let mut lambda = self.cell_size_m;
        let mut count = 0usize;
        for _ in 0..self.octaves.len() {
            if octave_fade(lambda, ground_m) == 0.0 {
                break;
            }
            count += 1;
            lambda *= 0.5;
        }
        count
    }

    /// Land cell of highest relief within graph distance 2 of an ocean cell.
    /// Ties take the lowest cell id.
    #[must_use]
    pub fn auto_site_cell(&self) -> u32 {
        let count = self.elevation_m.len();
        let mut distance = vec![u8::MAX; count];
        let mut queue = std::collections::VecDeque::new();
        for cell in 0..count {
            if self.ocean[cell] != 0 {
                distance[cell] = 0;
                queue.push_back(cell as u32);
            }
        }
        while let Some(cell) = queue.pop_front() {
            let next = distance[cell as usize];
            if next >= 2 {
                continue;
            }
            for neighbor in self.surface.neighbors(cell) {
                if neighbor == TOOL_SURFACE_NONE {
                    continue;
                }
                if distance[neighbor as usize] == u8::MAX {
                    distance[neighbor as usize] = next + 1;
                    queue.push_back(neighbor);
                }
            }
        }
        let mut best: Option<(u32, f32)> = None;
        for cell in 0..count as u32 {
            let dist = distance[cell as usize];
            if !(1..=2).contains(&dist)
                || self.ocean[cell as usize] != 0
                || self.wet[cell as usize] != 0
            {
                continue;
            }
            let relief = self.relief_m[cell as usize];
            let replace = match best {
                None => true,
                Some((id, best_relief)) => {
                    relief > best_relief || (relief == best_relief && cell < id)
                }
            };
            if replace {
                best = Some((cell, relief));
            }
        }
        best.map(|(cell, _)| cell).unwrap_or(0)
    }

    /// Land cell of `biome` with the most same-biome cells within graph
    /// distance 2. Ties take the lowest cell id. `None` when no land cell has
    /// that biome.
    #[must_use]
    pub fn biome_site_cell(&self, biome: u8) -> Option<u32> {
        let count = self.surface.biome_class.len();
        let mut stamp = vec![0u32; count];
        let mut mark = 1u32;
        let mut best: Option<(u32, u32)> = None;
        let mut nodes = Vec::with_capacity(96);
        let mut dist = Vec::with_capacity(96);
        for cell in 0..count as u32 {
            let index = cell as usize;
            if self.surface.biome_class[index] != biome
                || self.ocean[index] != 0
                || self.wet[index] != 0
            {
                continue;
            }
            let score = self.count_biome_disk(cell, biome, &mut stamp, mark, &mut nodes, &mut dist);
            mark = mark.wrapping_add(1);
            if mark == 0 {
                stamp.fill(0);
                mark = 1;
            }
            let replace = match best {
                None => true,
                Some((best_score, best_id)) => {
                    score > best_score || (score == best_score && cell < best_id)
                }
            };
            if replace {
                best = Some((score, cell));
            }
        }
        best.map(|(_, cell)| cell)
    }

    fn count_biome_disk(
        &self,
        origin: u32,
        biome: u8,
        stamp: &mut [u32],
        mark: u32,
        nodes: &mut Vec<u32>,
        dist: &mut Vec<u8>,
    ) -> u32 {
        nodes.clear();
        dist.clear();
        nodes.push(origin);
        dist.push(0);
        stamp[origin as usize] = mark;
        let mut score = 0u32;
        let mut cursor = 0usize;
        while cursor < nodes.len() {
            let cell = nodes[cursor];
            let depth = dist[cursor];
            cursor += 1;
            if self.surface.biome_class[cell as usize] == biome {
                score += 1;
            }
            if depth == 2 {
                continue;
            }
            for neighbor in self.surface.neighbors(cell) {
                if neighbor == TOOL_SURFACE_NONE || stamp[neighbor as usize] == mark {
                    continue;
                }
                stamp[neighbor as usize] = mark;
                nodes.push(neighbor);
                dist.push(depth + 1);
            }
        }
        score
    }

    fn canon_and_relief(&self, p: [f64; 3]) -> (f64, f64) {
        let point = p.into();
        let (canon, _) = self.base_fields(p, point);
        let (cells, weights) = self.surface.bilinear_stencil(point);
        let mut relief = 0.0;
        for slot in 0..4 {
            relief += weights[slot] * f64::from(self.relief_m[cells[slot] as usize]);
        }
        (canon, relief)
    }

    fn base_fields(&self, p: [f64; 3], point: CubePoint) -> (f64, f64) {
        blend_face_samples(&self.surface, p, point, |q| {
            let (cells, weights) = self.surface.bicubic_stencil(q);
            let mut height = 0.;
            for slot in 0..16 {
                height += weights[slot] * f64::from(self.elevation_m[cells[slot] as usize]);
            }
            (height, self.amplitude_from(cells, weights))
        })
    }

    /// Detail amplitude from the per-cell field on the bicubic stencil.
    ///
    /// The field is smooth in space. An amplitude switched on the interpolated
    /// elevation crossing sea level jumps within a pixel or two on a cliff
    /// coast, and the hillshade draws that step as a line offshore.
    fn amplitude_from(&self, cells: [u32; 16], weights: [f64; 16]) -> f64 {
        let mut amplitude = 0.0;
        for slot in 0..16 {
            amplitude += weights[slot] * f64::from(self.amplitude_m[cells[slot] as usize]);
        }
        amplitude.max(MIN_AMPLITUDE_M)
    }

    #[cfg(test)]
    fn amplitude_at(&self, p: [f64; 3]) -> f64 {
        self.base_fields(p, p.into()).1
    }

    fn detail(&self, p: [f64; 3], ground_m: f64, input: DetailInput, row: &mut RowDetail) -> f64 {
        let DetailInput {
            cells,
            weights,
            amplitude,
            ..
        } = input;
        let (mut sum, land, slope) = self.detail_unsmoothed(p, ground_m, input, row);
        // Zoom-independent: ice weight and canonical slope do not use `ground_m`.
        // The fade bound still holds because the scale is at most 1.
        let scale = self.ice_detail_scale(land, cells, weights, slope);
        sum *= scale;
        if land > 0.5 && slope < MICRO_SLOPE_HI && ice_weight_of(self, cells, weights) < 0.35 {
            let micro = self.micro_metres(p, ground_m, slope);
            if micro != 0.0 {
                sum += micro / amplitude;
            }
        }
        sum
    }

    /// `1` on rock and ice margins, about `0.15` on smooth interior ice.
    ///
    /// Interior means every bilinear parent is a land-ice cell ringed by ice,
    /// so the rough band is about one cell wide. Canonical slope above ~0.6
    /// stays rock (nunataks).
    fn ice_detail_scale(&self, land: f64, cells: [u32; 4], weights: [f64; 4], slope: f64) -> f64 {
        if land <= 0.5 {
            return 1.0;
        }
        let mut interior = 0.0;
        for slot in 0..4 {
            if self.ice[cells[slot] as usize] == 2 {
                interior += weights[slot];
            }
        }
        if interior < 0.45 {
            return 1.0;
        }
        let inside = smoothstep(0.45, 0.85, interior);
        let rock = smoothstep(0.50, 0.70, slope);
        let smooth = inside * (1.0 - rock);
        1.0 - 0.85 * smooth
    }

    /// A few metres at λ 220–1000 m. Zero on slopes above [`MICRO_SLOPE_HI`].
    fn micro_metres(&self, p: [f64; 3], ground_m: f64, slope: f64) -> f64 {
        let flat = 1.0 - smoothstep(MICRO_SLOPE_LO, MICRO_SLOPE_HI, slope);
        if flat == 0.0 || octave_fade(MICRO_LAMBDAS[0], ground_m) == 0.0 {
            return 0.0;
        }
        let mut acc = 0.0;
        for (index, octave) in self.micro_octaves.iter().enumerate() {
            let lambda = MICRO_LAMBDAS[index];
            let fade = octave_fade(lambda, ground_m);
            if fade == 0.0 {
                break;
            }
            acc += MICRO_COEFFS[index] * fade * sample_octave(octave, p, self.radius_m / lambda);
        }
        MICRO_AMP_M * flat * acc
    }

    /// Compare rendered detail against the raw signal on ice, where micro-relief is off.
    #[cfg(test)]
    fn terrain_detail_pair(&self, direction: [f64; 3], ground_m: f64) -> (f64, f64) {
        let p = unit(direction);
        let amplitude = self.base_fields(p, p.into()).1;
        let (cells, weights) = self.surface.bilinear_stencil(p);
        let mut relief = 0.0;
        for slot in 0..4 {
            relief += weights[slot] * f64::from(self.relief_m[cells[slot] as usize]);
        }
        let input = DetailInput {
            relief,
            cells,
            weights,
            amplitude,
        };
        let raw = self
            .detail_unsmoothed(p, ground_m, input, &mut RowDetail::default())
            .0;
        let rendered = self.detail(p, ground_m, input, &mut RowDetail::default());
        (rendered, raw)
    }

    /// [`detail`] without the ice scale and without micro-relief.
    fn detail_unsmoothed(
        &self,
        p: [f64; 3],
        ground_m: f64,
        input: DetailInput,
        row: &mut RowDetail,
    ) -> (f64, f64, f64) {
        let DetailInput {
            relief,
            cells,
            weights,
            amplitude,
        } = input;
        let mountains = smoothstep(400.0, 1500.0, relief);
        let land = land_fraction(self, cells, weights);
        let (slope, down) = if land > WEIGHT_EPS {
            self.bilinear_slope(p, cells, weights)
        } else {
            (0.0, [0.0, 0.0, 0.0])
        };
        let gully_w = if slope > 0.0 {
            GULLY_MIX * smoothstep(GULLY_SLOPE_LO, GULLY_SLOPE_HI, slope) * land
        } else {
            0.0
        };
        let use_gully = gully_w > WEIGHT_EPS;
        // `g_acc` is the gradient of the height detail, in m/m:
        // Σ amplitude · 0.5^j · ∇n_j. The sum is unfaded and undamped, and it
        // uses the isotropic gradient, not the gully term. A rise/run of 0.5
        // halves the next octave. Damping stays ≤ 1, so the octave cap holds.
        let mut g_acc = [0.0; 3];
        let mut sum = 0.0;
        let mut lambda = self.cell_size_m;
        for (index, octave) in self.octaves.iter().enumerate() {
            let fade = octave_fade(lambda, ground_m);
            if fade == 0.0 {
                break;
            }
            let frequency = self.radius_m / lambda;
            let (noise, grad) = sample_octave_with_gradient(octave, p, frequency, lambda);
            let (mut mixed, mixed_grad) = mix_noise_grad(noise, grad, mountains);
            // Cell-scale octaves are low-passed, so a gully there is mostly
            // removed. Keep gullies on the shorter wavelengths, where they read
            // as downhill rills and need no extra centre samples.
            let coarse = index < row.centres.len();
            let mut gully_mixed = 0.0;
            if use_gully && !coarse {
                let warped = stretch_along(p, down, GULLY_STRETCH);
                gully_mixed = mix_noise(
                    sample_octave(&self.gully_octaves[index], warped, frequency),
                    mountains,
                );
            }
            // Wavelengths near the cell size are almost constant across a cell.
            // Subtract the bilinear of that octave at the stencil centres so the
            // cell mean stays on the canonical elevation. Gradients stay unfaded
            // and undamped: fade scales only the contribution below.
            if coarse {
                // Cache only raw noise. Relief, interpolation weights and
                // the river cut still vary independently at every pixel.
                let entry = &mut row.centres[index];
                if entry.0 != Some(cells) {
                    entry.0 = Some(cells);
                    entry.1 = cells
                        .map(|c| sample_octave(octave, self.surface.direction_of(c), frequency));
                }
                let mut low = 0.0;
                for slot in 0..4 {
                    if weights[slot] == 0.0 {
                        continue;
                    }
                    low += weights[slot] * mix_noise(entry.1[slot], mountains);
                }
                mixed -= low;
            }
            let g2 = g_acc[0] * g_acc[0] + g_acc[1] * g_acc[1] + g_acc[2] * g_acc[2];
            let damp = 1.0 / (1.0 + EROSION_K * g2);
            mixed *= damp;
            if use_gully && !coarse {
                mixed = (1.0 - gully_w) * mixed + gully_w * gully_mixed;
            }
            sum += fade * self.half[index] * mixed;
            let weight = amplitude * self.half[index];
            g_acc[0] += weight * mixed_grad[0];
            g_acc[1] += weight * mixed_grad[1];
            g_acc[2] += weight * mixed_grad[2];
            lambda *= 0.5;
        }
        (sum, land, slope)
    }

    /// Bilinear of the cell-centre uphill vectors. Each centre was finite-
    /// differenced at ±0.25 cell, so a pixel does not repeat those bicubics.
    fn bilinear_slope(&self, p: [f64; 3], cells: [u32; 4], weights: [f64; 4]) -> (f64, [f64; 3]) {
        let mut up = [0.0; 3];
        for slot in 0..4 {
            let q = self.slope_q[cells[slot] as usize];
            let weight = weights[slot];
            up[0] += weight * f64::from(q[0]);
            up[1] += weight * f64::from(q[1]);
            up[2] += weight * f64::from(q[2]);
        }
        let scale = 1.0 / SLOPE_Q;
        up[0] *= scale;
        up[1] *= scale;
        up[2] *= scale;
        let radial = up[0] * p[0] + up[1] * p[1] + up[2] * p[2];
        up[0] -= radial * p[0];
        up[1] -= radial * p[1];
        up[2] -= radial * p[2];
        let slope = (up[0] * up[0] + up[1] * up[1] + up[2] * up[2]).sqrt();
        if slope < 1e-8 {
            return (0.0, [0.0, 0.0, 0.0]);
        }
        let inv = 1.0 / slope;
        (slope, [-up[0] * inv, -up[1] * inv, -up[2] * inv])
    }

    /// Near a canonical cell centre, keep the detailed height on that cell's
    /// side of the water line. The clamp is a smooth min or max, so it adds no
    /// crease for the hillshade to draw. A land cell is only lifted where a
    /// water parent could otherwise claim the pixel, so a dry basin keeps its
    /// detail.
    fn apply_class_pull(
        &self,
        height: &mut f64,
        p: [f64; 3],
        stencil_cells: [u32; 4],
        stencil_weights: [f64; 4],
    ) {
        let cell = self.surface.cell_at_direction(p);
        let centre = self.surface.direction_of(cell);
        let dot = (p[0] * centre[0] + p[1] * centre[1] + p[2] * centre[2]).clamp(-1.0, 1.0);
        let cells = dot.acos() * self.radius_m / self.cell_size_m;
        let blend = smoothstep(0.35, 0.15, cells);
        if blend == 0.0 {
            return;
        }
        let index = cell as usize;
        let target = if self.ocean[index] != 0 {
            smooth_min(*height, self.sea_m - CLASS_MARGIN_M, CLASS_SOFTNESS_M)
        } else if self.wet[index] != 0 {
            let level = f64::from(self.lake_level_mm(index)) / 1000.;
            smooth_min(*height, level - CLASS_MARGIN_M, CLASS_SOFTNESS_M)
        } else {
            let mut target = *height;
            for slot in 0..4 {
                if stencil_weights[slot] <= WEIGHT_EPS {
                    continue;
                }
                let parent = stencil_cells[slot] as usize;
                if self.ocean[parent] != 0 {
                    target = target.max(smooth_max(
                        *height,
                        self.sea_m + CLASS_MARGIN_M,
                        CLASS_SOFTNESS_M,
                    ));
                } else if self.wet[parent] != 0 {
                    // A trace of a high lake must not lift a dry neighbour
                    // across the whole interpolation quad. Fade the pull in
                    // before the bank, reaching full strength at the shore.
                    let support = self.lake_support(parent, stencil_cells, stencil_weights);
                    let pull = smoothstep(0., LAKE_SUPPORT, support);
                    let level = f64::from(self.lake_level_mm(parent)) / 1000.;
                    let raised = smooth_max(*height, level + CLASS_MARGIN_M, CLASS_SOFTNESS_M);
                    target = target.max(*height + (raised - *height) * pull);
                }
            }
            target
        };
        *height += blend * (target - *height);
    }

    /// Upper bound on `|h(g1) − h(g0)|` from fade changes alone.
    #[cfg(test)]
    fn fade_delta_bound(&self, direction: [f64; 3], g0: f64, g1: f64) -> f64 {
        let p = unit(direction);
        let amplitude = self.amplitude_at(p);
        let mut lambda = self.cell_size_m;
        let mut sum = 0.0;
        for (index, _) in self.octaves.iter().enumerate() {
            let fade0 = octave_fade(lambda, g0);
            let fade1 = octave_fade(lambda, g1);
            if fade0 == 0.0 && fade1 == 0.0 {
                break;
            }
            sum += (fade1 - fade0).abs() * self.half[index] * octave_cap(lambda, self.cell_size_m);
            lambda *= 0.5;
        }
        amplitude * sum + self.micro_delta_bound(p, g0, g1)
    }

    /// Upper bound on the flat-land micro-relief change between two pixel sizes.
    /// The weights are the same coefficients as [`Self::micro_metres`], and `|n| ≤ 1`.
    #[cfg(test)]
    fn micro_delta_bound(&self, p: [f64; 3], g0: f64, g1: f64) -> f64 {
        let (cells, weights) = self.surface.bilinear_stencil(p);
        let land = land_fraction(self, cells, weights);
        if land <= 0.5 || ice_weight_of(self, cells, weights) >= 0.35 {
            return 0.0;
        }
        let (slope, _) = self.bilinear_slope(p, cells, weights);
        let flat = 1.0 - smoothstep(MICRO_SLOPE_LO, MICRO_SLOPE_HI, slope);
        if flat == 0.0 {
            return 0.0;
        }
        let mut bound = 0.0;
        for (index, lambda) in MICRO_LAMBDAS.iter().enumerate() {
            let fade0 = octave_fade(*lambda, g0);
            let fade1 = octave_fade(*lambda, g1);
            bound += MICRO_COEFFS[index] * (fade1 - fade0).abs();
        }
        MICRO_AMP_M * flat * bound
    }

    #[cfg(test)]
    fn max_detail_abs(&self) -> f64 {
        let mut lambda = self.cell_size_m;
        let mut sum = 0.0;
        for half in &self.half {
            sum += half * octave_cap(lambda, self.cell_size_m);
            lambda *= 0.5;
        }
        sum
    }
}

fn mix_noise(noise: f64, mountains: f64) -> f64 {
    let ridged = (1.0 - 2.0 * noise.abs()) - RIDGED_NOISE_MEAN;
    (1.0 - mountains) * noise + mountains * ridged
}

/// [`mix_noise`] and the gradient of that mix. `grad` is the noise gradient.
fn mix_noise_grad(noise: f64, grad: [f64; 3], mountains: f64) -> (f64, [f64; 3]) {
    let sign = if noise > 0.0 {
        1.0
    } else if noise < 0.0 {
        -1.0
    } else {
        0.0
    };
    let mixed = mix_noise(noise, mountains);
    let scale = (1.0 - mountains) + mountains * (-2.0 * sign);
    (mixed, [grad[0] * scale, grad[1] * scale, grad[2] * scale])
}

fn quantized_uphill(
    surface: &ToolSurface,
    elevation_m: &[f32],
    ocean: &[u8],
    wet: &[u8],
    cell: u32,
    cell_size_m: f64,
    radius_m: f64,
) -> [i16; 3] {
    let index = cell as usize;
    if ocean[index] != 0 || wet[index] != 0 {
        return [0; 3];
    }
    let p = surface.direction_of(cell);
    let (east, north) = tangent_axes(p);
    let ang = 0.25 * cell_size_m / radius_m;
    let step_m = 0.5 * cell_size_m;
    let height = |direction: [f64; 3]| canonical_height(surface, elevation_m, direction);
    let dzdx =
        (height(offset_direction(p, east, ang)) - height(offset_direction(p, east, -ang))) / step_m;
    let dzdy = (height(offset_direction(p, north, ang)) - height(offset_direction(p, north, -ang)))
        / step_m;
    let mut q = [0i16; 3];
    for axis in 0..3 {
        let component = (dzdx * [east[0], east[1], east[2]][axis]
            + dzdy * [north[0], north[1], north[2]][axis])
            * SLOPE_Q;
        q[axis] = component.round().clamp(-32_767.0, 32_767.0) as i16;
    }
    q
}

/// Bicubic taps extrapolated across an edge differ between cube charts.
/// Blend samples just inside each contributing face, including all three
/// at a corner. The band ends before the first row of cell centres.
fn blend_face_samples(
    surface: &ToolSurface,
    p: [f64; 3],
    point: CubePoint,
    sample: impl Fn(CubePoint) -> (f64, f64),
) -> (f64, f64) {
    let a = p.map(f64::abs);
    let band = 0.65 / f64::from(surface.resolution());
    let largest = a[0].max(a[1]).max(a[2]);
    let second = a[0].min(a[1]).max(a[0].max(a[1]).min(a[2]));
    if largest - second >= band {
        return sample(point);
    }
    let mut sum = (0., 0.);
    let mut total = 0.;
    for i in 0..3 {
        if largest - a[i] >= band {
            continue;
        }
        let mut q = p;
        let mut weight = 1.;
        for j in 0..3 {
            let gap = a[i] - a[j];
            if i == j || gap >= band {
                continue;
            }
            weight *= smoothstep(-band, band, gap);
            // Smooth positive part of the gap. Its value and derivative
            // coincide with the original chart at the outer band limit.
            let shift = (band - gap).powi(2) / (8. * band);
            q[i] += shift.copysign(p[i]);
            q[j] -= shift.copysign(p[j]);
        }
        let (height, amplitude) = sample(unit(q).into());
        sum.0 += weight * height;
        sum.1 += weight * amplitude;
        total += weight;
    }
    (sum.0 / total, sum.1 / total)
}

fn canonical_height(surface: &ToolSurface, elevation_m: &[f32], p: [f64; 3]) -> f64 {
    blend_face_samples(surface, p, p.into(), |q| {
        let (cells, weights) = surface.bicubic_stencil(q);
        let mut canon = 0.;
        for slot in 0..16 {
            canon += weights[slot] * f64::from(elevation_m[cells[slot] as usize]);
        }
        (canon, 0.)
    })
    .0
}

/// Each cell's vegetation targets, 40% its own and 60% the mean of its land
/// neighbours, quantized to `/255`. Ocean and lake neighbours are left out:
/// counted as bare, they would strip the vegetation off every coast.
fn smoothed_vegetation(
    surface: &ToolSurface,
    biome: &[u8],
    ocean: &[u8],
    wet: &[u8],
) -> Vec<[u8; 2]> {
    let targets: Vec<(f64, f64)> = biome
        .iter()
        .map(|id| palette::vegetation_targets(*id))
        .collect();
    (0..biome.len() as u32)
        .map(|cell| {
            let own = targets[cell as usize];
            let mut sum = (0.0, 0.0);
            let mut count = 0.0;
            for neighbor in surface.neighbors(cell) {
                if neighbor == TOOL_SURFACE_NONE
                    || ocean[neighbor as usize] != 0
                    || wet[neighbor as usize] != 0
                {
                    continue;
                }
                let other = targets[neighbor as usize];
                sum.0 += other.0;
                sum.1 += other.1;
                count += 1.0;
            }
            let (veg, forest) = if count > 0.0 {
                (
                    0.4 * own.0 + 0.6 * sum.0 / count,
                    0.4 * own.1 + 0.6 * sum.1 / count,
                )
            } else {
                own
            };
            [
                (veg * 255.0).round().clamp(0.0, 255.0) as u8,
                (forest * 255.0).round().clamp(0.0, 255.0) as u8,
            ]
        })
        .collect()
}

fn ice_weight_of(terrain: &AtlasTerrain, cells: [u32; 4], weights: [f64; 4]) -> f64 {
    let mut ice = 0.0;
    for slot in 0..4 {
        if terrain.ice[cells[slot] as usize] != 0 {
            ice += weights[slot];
        }
    }
    ice
}

/// Land ice whose neighbours are all land ice. Ocean ice stays rough: that flag
/// is pack, and the height under it is the seabed.
fn ice_mask(surface: &ToolSurface, ocean: &[u8], wet: &[u8]) -> Vec<u8> {
    (0..surface.cell_count() as u32)
        .map(|cell| {
            let index = cell as usize;
            if !surface.ice(cell) {
                return 0;
            }
            if ocean[index] != 0 || wet[index] != 0 {
                return 1;
            }
            for neighbor in surface.neighbors(cell) {
                if neighbor == TOOL_SURFACE_NONE {
                    return 1;
                }
                let other = neighbor as usize;
                if !surface.ice(neighbor) || ocean[other] != 0 || wet[other] != 0 {
                    return 1;
                }
            }
            2
        })
        .collect()
}

fn land_fraction(terrain: &AtlasTerrain, cells: [u32; 4], weights: [f64; 4]) -> f64 {
    let mut land = 0.0;
    for slot in 0..4 {
        let cell = cells[slot] as usize;
        if terrain.ocean[cell] == 0 && terrain.wet[cell] == 0 {
            land += weights[slot];
        }
    }
    land
}

/// Stretch features along `along` by `stretch` (4 lengthens gullies 4:1).
fn stretch_along(p: [f64; 3], along: [f64; 3], stretch: f64) -> [f64; 3] {
    let k = 1.0 - 1.0 / stretch;
    let d = p[0] * along[0] + p[1] * along[1] + p[2] * along[2];
    unit([
        p[0] - along[0] * d * k,
        p[1] - along[1] * d * k,
        p[2] - along[2] * d * k,
    ])
}

fn offset_direction(p: [f64; 3], axis: [f64; 3], ang: f64) -> [f64; 3] {
    unit([
        p[0] + axis[0] * ang,
        p[1] + axis[1] * ang,
        p[2] + axis[2] * ang,
    ])
}

fn tangent_axes(up: [f64; 3]) -> ([f64; 3], [f64; 3]) {
    let reference = if up[2].abs() < 0.9 {
        [0.0, 0.0, 1.0]
    } else {
        [1.0, 0.0, 0.0]
    };
    let east = unit([
        reference[1] * up[2] - reference[2] * up[1],
        reference[2] * up[0] - reference[0] * up[2],
        reference[0] * up[1] - reference[1] * up[0],
    ]);
    let north = [
        up[1] * east[2] - up[2] * east[1],
        up[2] * east[0] - up[0] * east[2],
        up[0] * east[1] - up[1] * east[0],
    ];
    (east, north)
}

/// `|mixed|` for a raw octave, or `|mixed − bilinear(mixed)|` once the
/// cell-scale low-pass is removed.
#[cfg(test)]
fn octave_cap(lambda: f64, cell_size_m: f64) -> f64 {
    if lambda * 4.0 >= cell_size_m {
        2.0
    } else {
        1.0 + RIDGED_NOISE_MEAN.abs()
    }
}

/// Erosion damper, per (m/m)². A detail slope of 0.5 halves the next octave.
const EROSION_K: f64 = 4.0;

/// Quantization of the uphill slope vector. One unit is `1/SLOPE_Q` rise/run.
const SLOPE_Q: f64 = 8_000.0;

/// Along-slope to across-slope wavelength of the gully octaves.
const GULLY_STRETCH: f64 = 4.0;

/// Greatest share of an octave replaced by the gully term on a steep slope.
const GULLY_MIX: f64 = 0.7;

/// Canonical rise/run where gullies start, and where they reach [`GULLY_MIX`].
const GULLY_SLOPE_LO: f64 = 0.02;
const GULLY_SLOPE_HI: f64 = 0.18;

/// Cover-warp octaves, from four cells down to half a cell.
const COVER_WARP_OCTAVES: usize = 4;

/// Smallest detail amplitude, metres. A shelf keeps this much texture.
const MIN_AMPLITUDE_M: f64 = 4.0;

/// Flat-land micro-relief. A few metres, only while the canonical slope is low.
const MICRO_AMP_M: f64 = 4.0;
const MICRO_SLOPE_LO: f64 = 0.02;
const MICRO_SLOPE_HI: f64 = 0.08;
const MICRO_LAMBDAS: [f64; 3] = [1_000.0, 500.0, 220.0];
const MICRO_COEFFS: [f64; 3] = [0.55, 0.30, 0.15];

/// Detail amplitude of one canonical cell. Land and lake cells scale with
/// relief. Ocean cells scale with relief and fade in with depth, so a shallow
/// shelf stays at the floor.
fn cell_amplitude(elevation: f64, relief: f64, ocean: bool, sea_m: f64) -> f64 {
    if ocean {
        let depth = sea_m - elevation;
        ((0.1 * relief + 8.0).clamp(4.0, 300.0) * smoothstep(0.0, 200.0, depth))
            .max(MIN_AMPLITUDE_M)
    } else {
        (0.2 * relief + 6.0).clamp(6.0, 800.0)
    }
}

/// Bilinear weights below this are numerical leakage, not a real parent.
const WEIGHT_EPS: f64 = 1e-6;

/// Metres a pulled pixel keeps from the water line at a cell centre.
const CLASS_MARGIN_M: f64 = 2.0;

/// Width of the smooth min or max in the class pull, metres.
const CLASS_SOFTNESS_M: f64 = 8.0;

/// Polynomial smooth minimum. It never exceeds `min(a, b)` and is C1.
fn smooth_min(a: f64, b: f64, k: f64) -> f64 {
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k * 0.25
}

/// Polynomial smooth maximum. It is never below `max(a, b)` and is C1.
fn smooth_max(a: f64, b: f64, k: f64) -> f64 {
    -smooth_min(-a, -b, k)
}

fn grain_octave_count(cell_size_m: f64) -> usize {
    let mut count = 0usize;
    let mut lambda = cell_size_m * 0.25;
    while lambda >= 50.0 && count < 16 {
        count += 1;
        lambda *= 0.5;
    }
    count
}

fn octave_count_for(cell_size_m: f64) -> usize {
    let mut count = 0usize;
    let mut lambda = cell_size_m;
    while lambda >= 50.0 && count < 24 {
        count += 1;
        lambda *= 0.5;
    }
    count
}

fn octave_fade(lambda: f64, ground_m: f64) -> f64 {
    if lambda < 50.0 {
        return 0.0;
    }
    smoothstep(1.5 * ground_m, 3.0 * ground_m, lambda)
}

pub(super) fn smoothstep(edge0: f64, edge1: f64, x: f64) -> f64 {
    let t = if edge0 == edge1 {
        if x >= edge1 {
            1.0
        } else {
            0.0
        }
    } else {
        ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0)
    };
    t * t * (3.0 - 2.0 * t)
}

#[derive(Clone, Copy)]
struct DetailInput {
    relief: f64,
    amplitude: f64,
    cells: [u32; 4],
    weights: [f64; 4],
}

/// Scoped to a single terrain scanline. The three coarse octaves have
/// wavelengths of one, one half and one quarter of a cell respectively.
#[derive(Default)]
struct RowDetail {
    centres: [(Option<[u32; 4]>, [f64; 4]); 3],
}

struct SampleParts {
    point: CubePoint,
    height: f64,
    canon: f64,
    amplitude: f64,
    relief: f64,
    nearest: u32,
    wet: u8,
    cells: [u32; 4],
    weights: [f64; 4],
}

fn unit(p: [f64; 3]) -> [f64; 3] {
    let len = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt();
    if len == 0.0 {
        [1.0, 0.0, 0.0]
    } else {
        [p[0] / len, p[1] / len, p[2] / len]
    }
}

#[cfg(test)]
fn seasonal_pack_site(terrain: &AtlasTerrain) -> u32 {
    let surface = terrain.surface();
    let a = 4.try_into().unwrap();
    let b = 10.try_into().unwrap();
    (0..surface.cell_count() as u32)
        .find(|&i| {
            let p = surface.direction_of(i);
            surface.ocean(i)
                && p[2].abs() < 0.99
                && (surface.sea_ice(p, a)[0] >= 0.5) != (surface.sea_ice(p, b)[0] >= 0.5)
        })
        .expect("pack crossing between solstices")
}

#[cfg(test)]
pub(crate) fn terrain_fixture() -> &'static AtlasTerrain {
    tests::fixture()
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, OnceLock};

    use daena_physical::engine::{self, Settings, WorldPreset};
    use daena_physical::{NoopProgress, DEFAULT_RADIUS_METRES};
    use rayon::ThreadPoolBuilder;

    use super::*;
    use crate::style::{self, load_style, AtlasStyle};

    pub(super) fn fixture() -> &'static AtlasTerrain {
        static TERRAIN: OnceLock<AtlasTerrain> = OnceLock::new();
        TERRAIN.get_or_init(|| generated_terrain(WorldPreset::Earthlike))
    }

    fn generated_terrain(preset: WorldPreset) -> AtlasTerrain {
        let settings = Settings::from_parts(
            831_429,
            preset,
            64,
            DEFAULT_RADIUS_METRES,
            0,
            daena_physical::planetary::PlanetaryConfiguration::earth_like(),
        );
        let products = engine::generate(settings, &mut NoopProgress).expect("n=64 world");
        AtlasTerrain::from_source(products.source(), None).expect("terrain")
    }

    // Reuse the original overview's identity for comparisons at fixed detail
    // placement. The live source identity includes the derived climate hashes.
    pub(super) fn reference_terrain() -> &'static AtlasTerrain {
        static TERRAIN: OnceLock<AtlasTerrain> = OnceLock::new();
        TERRAIN.get_or_init(|| {
            AtlasTerrain::new(
                Arc::clone(&fixture().surface),
                b"sha256:c590c64ce0bf70561f54ed6e6b4de10f89d6b65cf5c3e5b57d45c23ace55c214",
            )
        })
    }

    fn relief() -> AtlasStyle {
        load_style(style::RELIEF_STYLE_ID).expect("relief style").0
    }

    const IMAGERY_RASTER_SHA256: &str =
        "6004509c6afd2a2ee3f56ec6ac3f9031e296903bdcc039be74b0bb06db0b3c61";
    const RELIEF_RASTER_SHA256: &str =
        "223abfacf775f7e0b51e0ee5d81f67aefa03bed6d85073e2c43741fd99704ee5";

    fn sha256_hex(bytes: &[u8]) -> String {
        use sha2::{Digest, Sha256};
        Sha256::digest(bytes)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }

    #[test]
    fn river_scanlines_match_individual_samples_across_stencils() {
        let terrain = fixture();
        let mut row = RowDetail::default();
        for zoom in [5, 8, 12] {
            for latitude in [0_f64, 43., 80.] {
                let lat = latitude.to_radians();
                let ground = ground_metres_per_pixel(zoom, lat, terrain.radius_m());
                for step in -200..=200 {
                    let lon = (45. + f64::from(step) * 0.025).to_radians();
                    let p = render::direction_from_lon_lat(lon, lat);
                    let actual = terrain.row_fields(p, ground, &mut row);
                    let expected = terrain.sample_pixel(p, ground);
                    assert_eq!(
                        (actual.height, actual.cover, actual.ice.extent >= 0.5),
                        expected
                    );
                }
            }
        }
    }

    #[test]
    fn raster_tiles_match_the_overview_fixture() {
        // Protect both the historical detail placement and the path from
        // generated source bytes to the current imagery and relief.
        for (terrain, imagery_hash, relief_hash) in [
            (
                reference_terrain(),
                IMAGERY_RASTER_SHA256,
                RELIEF_RASTER_SHA256,
            ),
            (
                fixture(),
                "88bc16765cb546e48c1d26e00a872bcdae1de0c8dbc46c6768991851298c4877",
                "dc4d81aa64aa64c2d9c8754a6492ce99ba102380dcd30285bb44b091ef8996ba",
            ),
        ] {
            let imagery = render_imagery_pixels(terrain, 4, 8 * 256, 8 * 256, 16, 16, 1);
            let shaded = render_pixels(terrain, &relief(), 4, 8 * 256, 8 * 256, 16, 16, 1);
            assert_eq!(
                sha256_hex(&imagery),
                imagery_hash,
                "imagery seed {}",
                terrain.seed
            );
            assert_eq!(
                sha256_hex(&shaded),
                relief_hash,
                "relief seed {}",
                terrain.seed
            );
        }
    }

    fn assert_rgba_eq(left: &[u8], right: &[u8]) {
        assert_eq!(left.len(), right.len(), "rgba length");
        if let Some(index) = left.iter().zip(right.iter()).position(|(a, b)| a != b) {
            panic!(
                "rgba differs at byte {index}: {} vs {}",
                left[index], right[index]
            );
        }
    }

    #[test]
    fn bicubic_through_tool_surface_matches_cell_centres() {
        let terrain = fixture();
        let surface = terrain.surface();
        for cell in 0..surface.cell_count() as u32 {
            let direction = surface.direction_of(cell);
            let (cells, weights) = surface.bicubic_stencil(direction);
            let mut elevation = 0.0;
            let mut weight_sum = 0.0;
            for slot in 0..16 {
                elevation += weights[slot] * f64::from(surface.elevation_mm[cells[slot] as usize]);
                weight_sum += weights[slot];
            }
            let expected = f64::from(surface.elevation_mm[cell as usize]);
            assert!(
                (elevation - expected).abs() < 1e-2,
                "cell {cell} bicubic {elevation} expected {expected}"
            );
            assert!(
                (weight_sum - 1.0).abs() < 1e-9,
                "cell {cell} weights {weight_sum}"
            );
            let (cells, weights) = surface.bilinear_stencil(direction);
            let mut bilinear_sum = 0.0;
            for weight in weights {
                bilinear_sum += weight;
            }
            assert!((bilinear_sum - 1.0).abs() < 1e-9);
            let centre_weight = cells
                .iter()
                .zip(weights)
                .find(|(id, _)| **id == cell)
                .map(|(_, weight)| weight)
                .unwrap_or(0.0);
            assert!(
                centre_weight > 1.0 - 1e-6,
                "cell {cell} bilinear centre weight {centre_weight}"
            );
        }
    }

    #[test]
    fn tile_bytes_do_not_depend_on_the_thread_count() {
        let terrain = fixture();
        let style = relief();
        let once = render_pixels(terrain, &style, 4, 256, 512, 256, 256, 1);
        let twice = render_pixels(terrain, &style, 4, 256, 512, 256, 256, 1);
        assert_rgba_eq(&once, &twice);
        let pool = ThreadPoolBuilder::new()
            .num_threads(1)
            .build()
            .expect("pool");
        let serial = pool.install(|| render_pixels(terrain, &style, 4, 256, 512, 256, 256, 1));
        assert_rgba_eq(&once, &serial);
    }

    #[test]
    fn scale_two_downsample_stays_near_scale_one() {
        let terrain = fixture();
        let style = relief();
        let width = 128u32;
        let height = 96u32;
        let coarse = render_pixels(terrain, &style, 6, 1_024, 768, width, height, 1);
        let fine = render_pixels(terrain, &style, 6, 1_024, 768, width, height, 2);
        let mut acc = 0.0;
        let mut count = 0.0;
        let fine_w = (width * 2) as usize;
        for y in 0..height as usize {
            for x in 0..width as usize {
                let mut average = [0.0; 3];
                for dy in 0..2usize {
                    for dx in 0..2usize {
                        let pixel = ((y * 2 + dy) * fine_w + (x * 2 + dx)) * 4;
                        for channel in 0..3 {
                            average[channel] += f64::from(fine[pixel + channel]);
                        }
                    }
                }
                let coarse_pixel = (y * width as usize + x) * 4;
                for channel in 0..3 {
                    average[channel] /= 4.0;
                    acc += (average[channel] - f64::from(coarse[coarse_pixel + channel])).abs();
                    count += 1.0;
                }
            }
        }
        let mean = acc / count;
        assert!(mean <= 3.0, "mean absolute RGB difference {mean}");
    }

    #[test]
    fn rendered_rectangles_match_adjacent_tiles() {
        let terrain = fixture();
        let style = relief();
        for z in [5u32, 11] {
            assert_seam(terrain, &style, z, 256, 256, 512, 256, false);
            assert_seam(terrain, &style, z, 256, 512, 256, 512, true);
            let world = 256u32 << z;
            assert_seam(terrain, &style, z, world - 256, 256, 512, 256, false);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn assert_seam(
        terrain: &AtlasTerrain,
        style: &AtlasStyle,
        z: u32,
        gx0: u32,
        gy0: u32,
        width: u32,
        height: u32,
        vertical: bool,
    ) {
        let wide = render_pixels(terrain, style, z, gx0, gy0, width, height, 1);
        let (tile_w, tile_h, gx1, gy1) = if vertical {
            (width, height / 2, gx0, gy0 + height / 2)
        } else {
            (width / 2, height, gx0 + width / 2, gy0)
        };
        let first = render_pixels(terrain, style, z, gx0, gy0, tile_w, tile_h, 1);
        let second = render_pixels(terrain, style, z, gx1, gy1, tile_w, tile_h, 1);
        let mut stitched = vec![0u8; wide.len()];
        let tile_bytes_w = tile_w as usize * 4;
        if vertical {
            let row_bytes = width as usize * 4;
            let split = (height / 2) as usize * row_bytes;
            stitched[..split].copy_from_slice(&first);
            stitched[split..].copy_from_slice(&second);
        } else {
            for row in 0..height as usize {
                let wide_row = row * width as usize * 4;
                let tile_row = row * tile_bytes_w;
                stitched[wide_row..wide_row + tile_bytes_w]
                    .copy_from_slice(&first[tile_row..tile_row + tile_bytes_w]);
                stitched[wide_row + tile_bytes_w..wide_row + 2 * tile_bytes_w]
                    .copy_from_slice(&second[tile_row..tile_row + tile_bytes_w]);
            }
        }
        assert_rgba_eq(&wide, &stitched);
    }

    #[test]
    fn zoom_changes_only_by_the_octave_fade() {
        let terrain = fixture();
        let span = terrain.max_detail_abs();
        let mut directions = Vec::new();
        for cell in 0..terrain.surface().cell_count() as u32 {
            let direction = terrain.surface().direction_of(cell);
            let canon = terrain.canonical_elevation(direction);
            let amplitude = terrain.amplitude_at(direction);
            let index = cell as usize;
            let inactive = if terrain.ocean[index] != 0 {
                canon + amplitude * span < terrain.sea_m - CLASS_MARGIN_M - CLASS_SOFTNESS_M
            } else if terrain.wet[index] == 0 {
                canon - amplitude * span > terrain.sea_m + CLASS_MARGIN_M + CLASS_SOFTNESS_M
            } else {
                false
            };
            if inactive {
                directions.push(direction);
                if directions.len() == 1_000 {
                    break;
                }
            }
        }
        assert_eq!(directions.len(), 1_000, "need 1000 clamp-inactive centres");
        for direction in directions {
            let lat = direction[2].clamp(-1.0, 1.0).asin();
            for z in 4..=11u32 {
                let g0 = ground_metres_per_pixel(z, lat, terrain.radius_m());
                let g1 = ground_metres_per_pixel(z + 1, lat, terrain.radius_m());
                let h0 = terrain.detailed_elevation_uncarved(direction, g0);
                let h1 = terrain.detailed_elevation_uncarved(direction, g1);
                let bound = terrain.fade_delta_bound(direction, g0, g1);
                let delta = (h1 - h0).abs();
                assert!(delta <= bound + 1e-6, "z {z} delta {delta} bound {bound}");
            }
        }
    }

    #[test]
    fn isolated_lake_tapers_inside_the_stencil() {
        let terrain = fixture();
        let surface = terrain.surface();
        let lake = (0..surface.cell_count() as u32)
            .find(|&c| {
                surface.wet_lake(c)
                    && surface
                        .neighbors(c)
                        .into_iter()
                        .all(|n| n == TOOL_SURFACE_NONE || !surface.wet_lake(n))
            })
            .unwrap();
        let dry = surface
            .neighbors(lake)
            .into_iter()
            .find(|&n| n != TOOL_SURFACE_NONE && !surface.ocean(n))
            .unwrap();
        let level = f64::from(terrain.lake_level_mm(lake as usize)) / 1000.;
        let sample = |w: f64, h| {
            terrain
                .lake_at(h, [lake, dry, dry, dry], [w, 1. - w, 0., 0.])
                .unwrap()
        };
        assert!(sample(0.01, level - 10.).shore() < 0.);
        assert_eq!(sample(0.25, level - 10.).shore(), 0.);
        assert!(sample(0.5, level - 10.).shore() > 0.);
        assert!(sample(1., level + 1.).shore() < 0.);

        // A trace of a neighbouring lake must not lift an entire dry quad.
        let mut dry_height = level - 100.;
        terrain.apply_class_pull(
            &mut dry_height,
            surface.direction_of(dry),
            [lake, dry, dry, dry],
            [0.0001, 0.9999, 0., 0.],
        );
        assert!((dry_height - (level - 100.)).abs() < 0.001);
    }

    #[test]
    fn cube_face_height_and_slope_join() {
        let terrain = fixture();
        let mut worst = 0.0f64;
        let mut jump = 0.0f64;
        let mut rendered_jump = 0.0f64;
        for axis in 0..3 {
            for sign in [-1., 1.] {
                for side in [-1., 1.] {
                    for j in -64..=64 {
                        let direction = |delta: f64| {
                            let mut p =
                                [sign * (1. + delta), side * (1. - delta), f64::from(j) / 64.];
                            p.rotate_left(axis);
                            unit(p)
                        };
                        let at = |d| terrain.canonical_elevation(direction(d));
                        let eps = 1e-7;
                        jump = jump.max((at(-eps) - at(eps)).abs());
                        for z in [2, 5, 12] {
                            let rendered = |delta: f64| {
                                let p = direction(delta);
                                terrain.detailed_elevation(
                                    p,
                                    ground_metres_per_pixel(z, p[2].asin(), terrain.radius_m()),
                                )
                            };
                            rendered_jump =
                                rendered_jump.max((rendered(-eps) - rendered(eps)).abs());
                        }
                        let a = at(-eps) - at(-2. * eps);
                        let b = at(2. * eps) - at(eps);
                        worst = worst.max((a - b).abs() / eps / 64.);
                    }
                }
            }
        }
        println!("cube-face jump {jump} m, slope mismatch {worst} m/cell");
        println!("detailed jump {rendered_jump}");
        assert!(jump < 0.2 && worst < 2.);
        assert!(rendered_jump < 1.5);
    }

    #[test]
    fn canonical_class_holds_at_cell_centres() {
        let terrain = fixture();
        let surface = terrain.surface();
        for z in [5u32, 6, 9, 12] {
            for cell in 0..surface.cell_count() as u32 {
                let direction = surface.direction_of(cell);
                let (lat, _) = surface.cell_lat_lon_degrees(cell);
                let ground = ground_metres_per_pixel(z, lat.to_radians(), terrain.radius_m());
                let height = terrain.detailed_elevation(direction, ground);
                let (cover, _ice) = terrain.classify(direction, height);
                let index = cell as usize;
                let expected = if terrain.ocean[index] != 0 {
                    TerrainCover::Ocean
                } else if terrain.wet[index] != 0 {
                    TerrainCover::Lake
                } else {
                    TerrainCover::Land
                };
                assert_eq!(cover, expected, "cell {cell} zoom {z} h {height}");
            }
        }
    }

    #[test]
    fn detail_is_zero_mean_on_high_land() {
        let terrain = fixture();
        let span = terrain.max_detail_abs();
        let mut cells = Vec::new();
        for cell in 0..terrain.elevation_m.len() as u32 {
            if terrain.ocean[cell as usize] != 0 || terrain.wet[cell as usize] != 0 {
                continue;
            }
            let elevation = f64::from(terrain.elevation_m[cell as usize]);
            let relief = f64::from(terrain.relief_m[cell as usize]);
            let amplitude = terrain.amplitude_at(terrain.surface().direction_of(cell));
            if elevation - amplitude * span - 2.0 * relief
                > terrain.sea_m + CLASS_MARGIN_M + CLASS_SOFTNESS_M
            {
                cells.push(cell);
                if cells.len() == 20 {
                    break;
                }
            }
        }
        assert_eq!(cells.len(), 20, "need 20 high land cells");
        let cell_angle = terrain.cell_size_m / terrain.radius_m;
        for cell in cells {
            let centre = terrain.surface().direction_of(cell);
            let (east, north) = tangent_axes(centre);
            let amplitude = terrain.amplitude_at(centre);
            let mut acc = 0.0;
            for y in 0..16 {
                for x in 0..16 {
                    let u = ((x as f64) + 0.5) / 16.0 - 0.5;
                    let v = ((y as f64) + 0.5) / 16.0 - 0.5;
                    let direction = unit([
                        centre[0] + (east[0] * u + north[0] * v) * cell_angle,
                        centre[1] + (east[1] * u + north[1] * v) * cell_angle,
                        centre[2] + (east[2] * u + north[2] * v) * cell_angle,
                    ]);
                    let height = terrain.detailed_elevation_uncarved(direction, 1.0);
                    let canon = terrain.canonical_elevation(direction);
                    acc += height - canon;
                }
            }
            let mean = acc / 256.0;
            assert!(
                mean.abs() <= 0.25 * amplitude,
                "cell {cell} mean {mean} amplitude {amplitude}"
            );
        }
    }

    #[test]
    fn auto_site_is_the_highest_coastal_land_cell() {
        let terrain = fixture();
        let site = terrain.auto_site_cell();
        assert_eq!(terrain.ocean[site as usize], 0);
        assert_eq!(terrain.wet[site as usize], 0);
        let mut distance = vec![u8::MAX; terrain.elevation_m.len()];
        let mut queue = std::collections::VecDeque::new();
        for cell in 0..terrain.elevation_m.len() {
            if terrain.ocean[cell] != 0 {
                distance[cell] = 0;
                queue.push_back(cell as u32);
            }
        }
        while let Some(cell) = queue.pop_front() {
            let next = distance[cell as usize];
            if next >= 2 {
                continue;
            }
            for neighbor in terrain.surface().neighbors(cell) {
                if neighbor != TOOL_SURFACE_NONE && distance[neighbor as usize] == u8::MAX {
                    distance[neighbor as usize] = next + 1;
                    queue.push_back(neighbor);
                }
            }
        }
        assert!((1..=2).contains(&distance[site as usize]));
        let site_relief = terrain.relief_m[site as usize];
        for cell in 0..terrain.elevation_m.len() as u32 {
            let dist = distance[cell as usize];
            if !(1..=2).contains(&dist)
                || terrain.ocean[cell as usize] != 0
                || terrain.wet[cell as usize] != 0
            {
                continue;
            }
            let relief = terrain.relief_m[cell as usize];
            assert!(
                relief < site_relief || (relief == site_relief && cell >= site),
                "cell {cell} relief {relief} beats site {site} {site_relief}"
            );
        }
    }

    #[test]
    fn render_imagery_pixels_do_not_depend_on_the_thread_count() {
        let terrain = fixture();
        let once = render_imagery_pixels(terrain, 4, 256, 512, 128, 128, 1);
        let twice = render_imagery_pixels(terrain, 4, 256, 512, 128, 128, 1);
        assert_rgba_eq(&once, &twice);
        let pool = ThreadPoolBuilder::new()
            .num_threads(1)
            .build()
            .expect("pool");
        let serial = pool.install(|| render_imagery_pixels(terrain, 4, 256, 512, 128, 128, 1));
        assert_rgba_eq(&once, &serial);
    }

    #[test]
    fn imagery_scale_two_downsample_stays_near_scale_one() {
        let terrain = fixture();
        let width = 128u32;
        let height = 96u32;
        let coarse = render_imagery_pixels(terrain, 6, 1_024, 768, width, height, 1);
        let fine = render_imagery_pixels(terrain, 6, 1_024, 768, width, height, 2);
        let mut acc = 0.0;
        let mut count = 0.0;
        let fine_w = (width * 2) as usize;
        for y in 0..height as usize {
            for x in 0..width as usize {
                let mut average = [0.0; 3];
                for dy in 0..2usize {
                    for dx in 0..2usize {
                        let pixel = ((y * 2 + dy) * fine_w + (x * 2 + dx)) * 4;
                        for channel in 0..3 {
                            average[channel] += f64::from(fine[pixel + channel]);
                        }
                    }
                }
                let coarse_pixel = (y * width as usize + x) * 4;
                for channel in 0..3 {
                    average[channel] /= 4.0;
                    acc += (average[channel] - f64::from(coarse[coarse_pixel + channel])).abs();
                    count += 1.0;
                }
            }
        }
        let mean = acc / count;
        assert!(mean <= 3.0, "mean absolute RGB difference {mean}");
    }

    #[test]
    fn imagery_rectangles_match_adjacent_tiles() {
        let terrain = fixture();
        for z in [5u32, 11] {
            assert_imagery_seam(terrain, z, 256, 256, 512, 256, false);
            assert_imagery_seam(terrain, z, 256, 512, 256, 512, true);
            let world = 256u32 << z;
            assert_imagery_seam(terrain, z, world - 256, 256, 512, 256, false);
        }
    }

    fn assert_imagery_seam(
        terrain: &AtlasTerrain,
        z: u32,
        gx0: u32,
        gy0: u32,
        width: u32,
        height: u32,
        vertical: bool,
    ) {
        let wide = render_imagery_pixels(terrain, z, gx0, gy0, width, height, 1);
        let (tile_w, tile_h, gx1, gy1) = if vertical {
            (width, height / 2, gx0, gy0 + height / 2)
        } else {
            (width / 2, height, gx0 + width / 2, gy0)
        };
        let first = render_imagery_pixels(terrain, z, gx0, gy0, tile_w, tile_h, 1);
        let second = render_imagery_pixels(terrain, z, gx1, gy1, tile_w, tile_h, 1);
        let mut stitched = vec![0u8; wide.len()];
        let tile_bytes_w = tile_w as usize * 4;
        if vertical {
            let row_bytes = width as usize * 4;
            let split = (height / 2) as usize * row_bytes;
            stitched[..split].copy_from_slice(&first);
            stitched[split..].copy_from_slice(&second);
        } else {
            for row in 0..height as usize {
                let wide_row = row * width as usize * 4;
                let tile_row = row * tile_bytes_w;
                stitched[wide_row..wide_row + tile_bytes_w]
                    .copy_from_slice(&first[tile_row..tile_row + tile_bytes_w]);
                stitched[wide_row + tile_bytes_w..wide_row + 2 * tile_bytes_w]
                    .copy_from_slice(&second[tile_row..tile_row + tile_bytes_w]);
            }
        }
        assert_rgba_eq(&wide, &stitched);
    }

    #[test]
    fn imagery_cell_centres_keep_canonical_class() {
        let terrain = fixture();
        let surface = terrain.surface();
        for z in [5u32, 6, 9, 12] {
            for cell in 0..surface.cell_count() as u32 {
                let direction = surface.direction_of(cell);
                let (lat, _) = surface.cell_lat_lon_degrees(cell);
                let ground = ground_metres_per_pixel(z, lat.to_radians(), terrain.radius_m());
                let (height, cover, ice) = terrain.sample_pixel(direction, ground);
                let expected_ice = if surface.ocean(cell) {
                    is_pack_ice(terrain, cell)
                } else {
                    surface.ice(cell) && !surface.wet_lake(cell)
                };
                assert_eq!(ice, expected_ice, "ice at cell {cell} zoom {z}");
                let index = cell as usize;
                let expected = if terrain.ocean[index] != 0 {
                    TerrainCover::Ocean
                } else if terrain.wet[index] != 0 {
                    TerrainCover::Lake
                } else {
                    TerrainCover::Land
                };
                assert_eq!(cover, expected, "cell {cell} zoom {z} h {height}");
            }
        }
    }

    #[test]
    fn imagery_vegetated_land_has_luminance_grain() {
        const SITES: usize = 9;
        const SIZE: u32 = 96;
        let terrain = fixture();
        let surface = terrain.surface();
        // Moisture saturates at four. Take several warm, vegetated sites
        // before inspecting any pixels so a single crop cannot decide the test.
        let mut sites = Vec::new();
        for cell in 0..surface.cell_count() as u32 {
            let i = cell as usize;
            let moisture = terrain.cell_moisture(i);
            if terrain.ocean[i] != 0
                || terrain.wet[i] != 0
                || terrain.ice[i] != 0
                || terrain.veg_smooth[i][0] < 192 // Less than 75% vegetation cover.
                || moisture < 1.1
            {
                continue;
            }
            let (lat, lon) = surface.cell_lat_lon_degrees(cell);
            if !(-150.0..150.0).contains(&lon) || !(-50.0..50.0).contains(&lat) {
                continue;
            }
            let summer = surface
                .monthly_air_c(
                    surface.direction_of(cell),
                    f64::from(terrain.elevation_m[i]) - terrain.sea_m,
                )
                .into_iter()
                .fold(f64::NEG_INFINITY, f64::max);
            if summer >= 14. {
                sites.push((moisture, cell));
            }
        }
        sites.sort_by(|a, b| b.0.total_cmp(&a.0));
        assert!(sites.len() >= SITES, "only {} vegetated sites", sites.len());
        let z = 12;
        let world = render::mercator_world_px(z);
        let contrast = |terrain: &AtlasTerrain, cell| {
            let (lat, lon) = surface.cell_lat_lon_degrees(cell);
            let gx = (lon / 360. + 0.5) * world;
            let gy = (0.5 - lat.to_radians().tan().asinh() / std::f64::consts::TAU) * world;
            let rgba = render_imagery_pixels(
                terrain,
                z,
                gx as u32 - SIZE / 2,
                gy as u32 - SIZE / 2,
                SIZE,
                SIZE,
                1,
            );
            let mut ratios = window_luminance_ratios(&rgba, SIZE as usize, 32, |_| true);
            ratios.sort_by(f64::total_cmp);
            ratios[ratios.len() / 2]
        };
        // Keep the original boreal forest crop as well as the live sample.
        let original = contrast(reference_terrain(), 9280);
        assert!(original >= 0.03, "reference crop contrast {original}");
        let mut medians: Vec<_> = sites[..SITES]
            .iter()
            .map(|&(_, cell)| contrast(terrain, cell))
            .collect();
        medians.sort_by(f64::total_cmp);
        assert!(
            medians[medians.len() / 2] >= 0.03,
            "luminance std/mean {medians:?}"
        );
    }

    #[test]
    fn interior_ice_detail_is_smoothed() {
        let terrain = generated_terrain(WorldPreset::Frozen);
        let surface = terrain.surface();
        let land_ice = |cell| {
            cell != TOOL_SURFACE_NONE
                && surface.ice(cell)
                && !surface.ocean(cell)
                && !surface.wet_lake(cell)
        };
        let mut checked = 0u32;
        for cell in 0..surface.cell_count() as u32 {
            if !land_ice(cell) || !surface.neighbors(cell).into_iter().all(land_ice) {
                continue;
            }
            assert_eq!(terrain.ice[cell as usize], 2, "interior cell {cell}");
            let q = terrain.slope_q[cell as usize];
            let slope = (f64::from(q[0]) * f64::from(q[0])
                + f64::from(q[1]) * f64::from(q[1])
                + f64::from(q[2]) * f64::from(q[2]))
            .sqrt()
                / SLOPE_Q;
            if slope > 0.45 {
                continue;
            }
            let direction = terrain.surface().direction_of(cell);
            let (smoothed, raw) = terrain.terrain_detail_pair(direction, 25.0);
            if raw.abs() < 1e-3 {
                continue;
            }
            assert!(
                (0.10..=0.20).contains(&(smoothed / raw)),
                "cell {cell} smoothed {smoothed} raw {raw}"
            );
            checked += 1;
            if checked == 8 {
                break;
            }
        }
        assert_eq!(checked, 8, "too few low-slope interior ice cells");
    }

    #[test]
    fn sea_ice_z2_has_no_pixel_scale_noise() {
        let terrain = fixture();
        let z = 2;
        let world = render::mercator_world_px(z);
        let size = 48;
        // At z2 a 48 px crop can span several cells. A one-cell ring around
        // its centre is insufficient to exclude shorelines and open water.
        // Choose the crop using the source mask, independent of its colours.
        let (cell, gx0, gy0) = (0..terrain.surface.cell_count() as u32)
            .filter(|&cell| is_pack_ice(terrain, cell))
            .find_map(|cell| {
                let (lat, lon) = terrain.surface.cell_lat_lon_degrees(cell);
                let gx = (lon / 360. + 0.5) * world;
                let gy = (0.5 - lat.to_radians().tan().asinh() / std::f64::consts::TAU) * world;
                let gx0 = (gx as u32).saturating_sub(size / 2);
                let gy0 = (gy as u32).checked_sub(size / 2)?;
                if gy0 + size > world as u32 {
                    return None;
                }
                for y in gy0..gy0 + size {
                    let lat = render::mercator_latitude(f64::from(y) + 0.5, world);
                    for x in gx0..gx0 + size {
                        let lon = render::mercator_longitude(f64::from(x) + 0.5, world);
                        let p = render::direction_from_lon_lat(lon, lat);
                        let (cells, _) = terrain.surface.bilinear_stencil(p);
                        if !cells.into_iter().all(|c| is_pack_ice(terrain, c)) {
                            return None;
                        }
                    }
                }
                Some((cell, gx0, gy0))
            })
            .expect("fixture has no interior perennial sea-ice window");
        let rgba = render_imagery_pixels(terrain, z, gx0, gy0, size, size, 1);
        let ratios = window_luminance_ratios(&rgba, size as usize, 8, |mean| mean > 0.45);
        assert_eq!(
            ratios.len(),
            36,
            "expected a full pack-ice crop at cell {cell}"
        );
        for ratio in &ratios {
            assert!(
                *ratio < 0.02,
                "cell {cell} pack window std/mean {ratio} (n {})",
                ratios.len()
            );
        }
    }

    fn is_pack_ice(terrain: &AtlasTerrain, cell: u32) -> bool {
        use daena_physical::products::Biome;
        let index = cell as usize;
        if terrain.ocean[index] == 0 {
            return false;
        }
        terrain.ice[index] != 0
            || Biome::from_u8(terrain.surface.biome_class[index]) == Some(Biome::SeaIcePerennial)
    }

    fn window_luminance_ratios(
        rgba: &[u8],
        width: usize,
        win: usize,
        keep: impl Fn(f64) -> bool,
    ) -> Vec<f64> {
        use super::palette::srgb_to_linear;
        let mut ratios = Vec::new();
        let mut y = 0;
        while y + win <= width {
            let mut x = 0;
            while x + win <= width {
                let mut sum = 0.0;
                let mut count = 0.0;
                for row in y..y + win {
                    for col in x..x + win {
                        let pixel = (row * width + col) * 4;
                        let lin = srgb_to_linear([rgba[pixel], rgba[pixel + 1], rgba[pixel + 2]]);
                        sum += 0.2126 * lin[0] + 0.7152 * lin[1] + 0.0722 * lin[2];
                        count += 1.0;
                    }
                }
                let mean = sum / count;
                if keep(mean) {
                    let mut var = 0.0;
                    for row in y..y + win {
                        for col in x..x + win {
                            let pixel = (row * width + col) * 4;
                            let lin =
                                srgb_to_linear([rgba[pixel], rgba[pixel + 1], rgba[pixel + 2]]);
                            let lum = 0.2126 * lin[0] + 0.7152 * lin[1] + 0.0722 * lin[2];
                            let delta = lum - mean;
                            var += delta * delta;
                        }
                    }
                    ratios.push(var.sqrt() / count.sqrt() / mean.max(1e-6));
                }
                x += win;
            }
            y += win;
        }
        ratios
    }

    #[test]
    #[ignore]
    fn terrain_tile_timing_n512_scale2() {
        let settings = Settings::from_parts(
            831_429,
            WorldPreset::Earthlike,
            512,
            DEFAULT_RADIUS_METRES,
            0,
            daena_physical::planetary::PlanetaryConfiguration::earth_like(),
        );
        let products = engine::generate(settings, &mut NoopProgress).expect("n=512");
        let decoded = engine::decode_source(products.source()).expect("decode");
        let surface = decoded
            .derive_tool_surface_present(&mut NoopProgress)
            .expect("surface");
        let identity = crate::spike_identity_from_source(products.source());
        let terrain = AtlasTerrain::new(Arc::new(surface), &identity);
        let style = relief();
        let (lat, lon) = terrain
            .surface()
            .cell_lat_lon_degrees(terrain.auto_site_cell());
        for z in [2u32, 5, 8, 10, 12] {
            let (x, y) = lon_lat_to_tile(lon, lat, z);
            let n = 1u32 << z;
            let mut times = Vec::with_capacity(9);
            for dy in -1i32..=1 {
                for dx in -1i32..=1 {
                    let tile_x = (x as i32 + dx).rem_euclid(n as i32) as u32;
                    let tile_y = (y as i32 + dy).clamp(0, n as i32 - 1) as u32;
                    let started = std::time::Instant::now();
                    let _pixels =
                        render_pixels(&terrain, &style, z, tile_x * 256, tile_y * 256, 256, 256, 2);
                    times.push(started.elapsed().as_secs_f64() * 1000.0);
                }
            }
            times.sort_by(f64::total_cmp);
            let median = times[4];
            let worst = times[8];
            println!("relief zoom {z} median {median:.3} ms worst {worst:.3} ms");
            let mut imagery_times = Vec::with_capacity(9);
            for dy in -1i32..=1 {
                for dx in -1i32..=1 {
                    let tile_x = (x as i32 + dx).rem_euclid(n as i32) as u32;
                    let tile_y = (y as i32 + dy).clamp(0, n as i32 - 1) as u32;
                    let started = std::time::Instant::now();
                    let _pixels =
                        render_imagery_pixels(&terrain, z, tile_x * 256, tile_y * 256, 256, 256, 2);
                    imagery_times.push(started.elapsed().as_secs_f64() * 1000.0);
                }
            }
            imagery_times.sort_by(f64::total_cmp);
            let imagery_median = imagery_times[4];
            let imagery_worst = imagery_times[8];
            println!(
                "imagery zoom {z} median {imagery_median:.3} ms worst {imagery_worst:.3} ms target 55"
            );
            if z == 12 {
                assert!(
                    imagery_median <= 55.0 && imagery_worst <= 85.0,
                    "imagery z12 median {imagery_median:.3} ms worst {imagery_worst:.3} ms"
                );
            }
        }
        println!(
            "river geometry {} bytes, {} rivers",
            terrain.river_geometry_bytes(),
            terrain.river_count()
        );
        if let Some((lon, lat)) = terrain.river_site(None) {
            let (x, y) = lon_lat_to_tile(lon, lat, 12);
            let n = 1u32 << 12;
            let mut river_times = Vec::with_capacity(9);
            for dy in -1i32..=1 {
                for dx in -1i32..=1 {
                    let tile_x = (x as i32 + dx).rem_euclid(n as i32) as u32;
                    let tile_y = (y as i32 + dy).clamp(0, n as i32 - 1) as u32;
                    let started = std::time::Instant::now();
                    let _pixels = render_imagery_pixels(
                        &terrain,
                        12,
                        tile_x * 256,
                        tile_y * 256,
                        256,
                        256,
                        2,
                    );
                    river_times.push(started.elapsed().as_secs_f64() * 1000.0);
                }
            }
            river_times.sort_by(f64::total_cmp);
            let median = river_times[4];
            let worst = river_times[8];
            println!("imagery river z12 median {median:.3} ms worst {worst:.3} ms");
            assert!(
                median <= 55.0 && worst <= 85.0,
                "imagery river z12 median {median:.3} ms worst {worst:.3} ms"
            );
        }
    }
}
