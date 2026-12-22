//! Natural-colour imagery. Albedo follows continuous climate; light only modulates it.

use rayon::prelude::*;

use super::climate::Climate;
use super::noise::sample_octave;
use super::palette::{
    biome_linear, is_ice_biome, linear_to_srgb, srgb_to_linear, ALPINE_SRGB, BARE_ICE_SRGB,
    BEACH_SRGB, BLUE_ICE_SRGB, FOREST_BOREAL_SRGB, FOREST_TEMPERATE_SRGB, FOREST_TROPICAL_SRGB,
    GRASS_DRY_SRGB, GRASS_LUSH_SRGB, HAZE_SRGB, ICE_DIRT_SRGB, LAKE_DEEP_SRGB, LAKE_SHALLOW_SRGB,
    MORAINE_SRGB, OCEAN_DEEP_SRGB, OCEAN_MID_SRGB, OCEAN_SHELF_SRGB, PACK_ICE_SRGB, REEF_SRGB,
    SALT_CRUST_SRGB, SALT_LAKE_SRGB, SNOW_SRGB, TREE_CLUMP_SRGB, TUNDRA_SRGB,
};
use super::render::{longitude_axes, mercator_world_px};
use super::{octave_fade, smoothstep, unit, AtlasTerrain, TerrainCover};
use daena_physical::{engine::CubePoint, products::Biome};

const AMBIENT: f64 = 0.30;
/// Sky light. Flat ground divides this back out, so mid-tones stay on albedo.
const AMBIENT_TINT: [f64; 3] = [0.92, 0.96, 1.06];
const SUN_ALTITUDE_DEG: f64 = 35.0;
const SUN_AZIMUTH_DEG: f64 = 315.0;
const HUE_WAVELENGTHS_M: [f64; 3] = [4_000.0, 600.0, 80.0];
const SNOW_WAVELENGTHS_M: [f64; 2] = [2_000.0, 400.0];
/// Warmest dithered snow line, plus the smoothstep shoulder.
const SNOW_SKIP_C: f64 = 1.5 + 1.3 + 0.45 + 0.35;
/// Domain-warp displacement per octave, as a share of that octave's wavelength.
const WARP_PER_WAVELENGTH: f64 = 0.12;

/// RGBA pixels for the imagery style. Geometry matches [`super::render_pixels`].
#[allow(clippy::too_many_arguments)]
#[must_use]
pub fn render_imagery_pixels(
    terrain: &AtlasTerrain,
    z: u32,
    gx0: u32,
    gy0: u32,
    width: u32,
    height: u32,
    device_scale: u32,
) -> Vec<u8> {
    render_window(
        terrain,
        z,
        [gx0 as i32, gy0 as i32],
        width,
        height,
        device_scale,
    )
}

// Signed origins allow an export to sample the one-pixel interpolation
// border across the first tile. Longitude wraps and latitude clamps.
pub(super) fn render_window(
    terrain: &AtlasTerrain,
    z: u32,
    [gx0, gy0]: [i32; 2],
    width: u32,
    height: u32,
    device_scale: u32,
) -> Vec<u8> {
    if width == 0 || height == 0 {
        return Vec::new();
    }
    let scale = device_scale.max(1) as usize;
    let out_w = width as usize * scale;
    let out_h = height as usize * scale;
    let halo = scale;
    let buf_w = out_w + 2 * halo;
    let buf_h = out_h + 2 * halo;
    let world = mercator_world_px(z);
    let exaggeration = imagery_exaggeration(z);
    let sun = sun_direction();
    let radius = terrain.radius_m();
    let sea_m = terrain.sea_level_m();
    let columns = longitude_axes(f64::from(gx0), buf_w, scale, world);
    let gy0_f = f64::from(gy0);
    let scale_f = scale as f64;

    // Only elevation needs a halo. Classify each centre with the stencil
    // already used for its colour instead of buffering full terrain samples.
    let mut samples = vec![0.; buf_w * buf_h];
    samples
        .par_chunks_mut(buf_w)
        .enumerate()
        .for_each(|(row, row_samples)| {
            let gy = gy0_f + (row as f64 - halo as f64 + 0.5) / scale_f;
            let lat = terrain.projection.latitude(gy, world);
            let (sin_lat, cos_lat) = lat.sin_cos();
            let ground = ground_or_zero(z, lat, radius);
            let mut detail = super::RowDetail::default();
            for (col, sample) in row_samples.iter_mut().enumerate() {
                let [x, y] = columns[col];
                *sample = terrain
                    .elevation_parts(
                        unit([cos_lat * x, cos_lat * y, sin_lat]),
                        ground,
                        true,
                        &mut detail,
                    )
                    .height;
            }
        });

    let mut rgba = vec![0u8; out_w * out_h * 4];
    rgba.par_chunks_mut(out_w * 4)
        .enumerate()
        .for_each(|(y, row)| {
            let buf_row = y + halo;
            let gy = gy0_f + (y as f64 + 0.5) / scale_f;
            let lat = terrain.projection.latitude(gy, world);
            let (sin_lat, cos_lat) = lat.sin_cos();
            let ground = ground_or_zero(z, lat, radius).max(1e-6);
            for x in 0..out_w {
                let col = x + halo;
                let height = samples[buf_row * buf_w + col];
                let east = samples[buf_row * buf_w + col + halo];
                let west = samples[buf_row * buf_w + col - halo];
                let north = samples[(buf_row - halo) * buf_w + col];
                let south = samples[(buf_row + halo) * buf_w + col];
                let [cx, cy] = columns[col];
                let direction = unit([cos_lat * cx, cos_lat * cy, sin_lat]);
                let point = CubePoint::from(direction);
                let (cells, weights) = terrain.surface().bilinear_stencil(point);
                let centre =
                    terrain.classify_weights(direction, point, height, cells, weights, ground);
                let rgb = shade_pixel(
                    terrain,
                    cells,
                    weights,
                    Shade {
                        point,
                        height,
                        cover: centre.cover,
                        ice: if terrain.ice_tint {
                            centre.ice
                        } else {
                            super::IceSample::default()
                        },
                        lake: centre.lake,
                        east,
                        west,
                        north,
                        south,
                        ground,
                        lat,
                        direction,
                        exaggeration,
                        sun,
                        z,
                        sea_m,
                    },
                    |h| terrain.local_climate(point, cells, weights, h),
                );
                let pixel = x * 4;
                row[pixel] = rgb[0];
                row[pixel + 1] = rgb[1];
                row[pixel + 2] = rgb[2];
                row[pixel + 3] = 255;
            }
        });
    rgba
}

struct Shade {
    point: CubePoint,
    ice: super::IceSample,
    lake: Option<super::LakeSample>,
    height: f64,
    cover: TerrainCover,
    east: f64,
    west: f64,
    north: f64,
    south: f64,
    ground: f64,
    lat: f64,
    direction: [f64; 3],
    exaggeration: f64,
    sun: [f64; 3],
    z: u32,
    sea_m: f64,
}

impl Shade {
    // Central differences can cancel at ridges and valley bottoms. Fade
    // bedding when either side of the pixel spans too much of a layer.
    fn vertical_span(&self, slope: f64) -> f64 {
        (slope * self.ground)
            .max((self.east - self.height).abs())
            .max((self.west - self.height).abs())
            .max((self.north - self.height).abs())
            .max((self.south - self.height).abs())
    }
}

fn shade_pixel(
    terrain: &AtlasTerrain,
    cells: [u32; 4],
    weights: [f64; 4],
    shade: Shade,
    climate_at: impl FnOnce(f64) -> Climate,
) -> [u8; 3] {
    let dzdx = (shade.east - shade.west) / (2.0 * shade.ground);
    let dzdy = (shade.north - shade.south) / (2.0 * shade.ground)
        * terrain.projection.north_scale(shade.lat);
    let slope = (dzdx * dzdx + dzdy * dzdy).sqrt();
    let bowl = (shade.east + shade.west + shade.north + shade.south - 4.0 * shade.height)
        / (4.0 * shade.ground);
    let p = shade.direction;
    let ice_w = super::ice_weight_of(terrain, cells, weights);
    // Valley occlusion reads as a dark ring on the ice edge. Drop it there.
    let ao_scale = 1.0 - smoothstep(0.04, 0.40, ice_w);
    let lighting = |gain| {
        if !terrain.hillshade {
            return [1.; 3];
        }
        imagery_light(
            dzdx,
            dzdy,
            shade.exaggeration * gain,
            bowl,
            shade.sun,
            ao_scale,
        )
    };
    let depth = shade.sea_m - shade.height;
    if shade.cover == TerrainCover::Ocean && depth > slope * shade.ground + 0.5 {
        return encode(ocean_linear(terrain, &shade, cells, weights, lighting(1.)));
    }
    // A shoreline pixel can mix land and water. Use the same air height
    // as inspection for the visible fraction of the bank.
    let air_height = match shade.cover {
        TerrainCover::Land => shade.height,
        TerrainCover::Ocean => shade.sea_m,
        TerrainCover::Lake => shade.lake.map_or(shade.sea_m, |b| {
            f64::from(terrain.lake_level_mm(b.cell)) / 1000.
        }),
    };
    let climate = climate_at(air_height);
    let supply = climate.supply(terrain.surface.orbital_days);
    let extent = if shade.cover == TerrainCover::Land {
        shade.ice.extent
    } else {
        0.
    };
    let ice_cover = smoothstep(0.47, 0.53, extent);
    // Warmer than the dithered snow line, or already accumulation ice. Skip the samples.
    let snow = if climate.season.is_some() {
        climate.seasonal_snow(supply) * smoothstep(1.05, 0.8, slope)
    } else if climate.warm_c >= SNOW_SKIP_C || ice_cover >= 1. || supply == 0. {
        0.0
    } else {
        let snow_n = faded_noise(
            &terrain.snow_octaves,
            &SNOW_WAVELENGTHS_M,
            p,
            shade.ground,
            terrain.radius_m(),
        );
        let aspect = snow_aspect(shade.lat, terrain.surface.axial_tilt_deg, dzdy, slope);
        supply * snow_fraction(climate, slope, aspect, snow_n, bowl)
    };
    let (mut albedo, relief) = if snow >= 1. || ice_cover >= 1. {
        (srgb_to_linear(SNOW_SRGB), 1.)
    } else {
        land_albedo(terrain, &shade, climate, supply, slope, bowl, ice_w)
    };
    // Moraine only where the ground beside the ice is bare. Where the ice flag
    // ends inside a snowfield, a fringe would draw a grey line through snow.
    let bare = (1.0 - snow) * (1.0 - snow);
    let fringe = moraine_weight(terrain, extent, shade.ground, ice_w) * bare;
    if fringe > 0.0 {
        albedo = lerp3(albedo, srgb_to_linear(MORAINE_SRGB), fringe);
    }
    // Full snow here; the ice blend below covers it. Scaling snow by
    // `1 − ice_cover` as well let bare ground show through halfway across the
    // ice edge and drew a grey line round ice inside snowfields.
    albedo = lerp3(albedo, srgb_to_linear(SNOW_SRGB), snow);
    if ice_cover > 0.0 {
        let ice_alb = ice_surface(
            terrain,
            p,
            shade.ground,
            // Keep the annual accumulation zone underneath transient snow.
            climate.warm_c,
            supply,
            cells,
            weights,
        );
        let ice_alb = if climate.season.is_some() {
            lerp3(ice_alb, srgb_to_linear(SNOW_SRGB), snow)
        } else {
            ice_alb
        };
        albedo = lerp3(albedo, ice_alb, ice_cover);
    }
    let exposed = bare * (1. - ice_cover) * (1. - fringe);
    let light = lighting(1. + exposed * (relief - 1.));
    let land = haze_colour(mul_light(albedo, light), shade.z);
    encode(blend_water(
        terrain, land, &shade, cells, weights, slope, light,
    ))
}

struct Field {
    palette: [f64; 3],
    veg_target: f64,
    forest_target: f64,
    ice_w: f64,
    salt_w: f64,
    wet_w: f64,
    /// Savanna, grassland, and steppe. Tree clumps and broad patches use this.
    open_w: f64,
}

fn bilinear_field(terrain: &AtlasTerrain, cells: [u32; 4], weights: [f64; 4]) -> Field {
    let mut field = Field {
        palette: [0.0; 3],
        veg_target: 0.0,
        forest_target: 0.0,
        ice_w: 0.0,
        salt_w: 0.0,
        wet_w: 0.0,
        open_w: 0.0,
    };
    for (slot, cell) in cells.iter().enumerate() {
        let index = *cell as usize;
        let weight = weights[slot];
        let biome_id = terrain.surface.biome_class[index];
        let palette = biome_linear(biome_id);
        field.palette[0] += weight * palette[0];
        field.palette[1] += weight * palette[1];
        field.palette[2] += weight * palette[2];
        let smooth = terrain.veg_smooth[index];
        field.veg_target += weight * f64::from(smooth[0]) / 255.0;
        field.forest_target += weight * f64::from(smooth[1]) / 255.0;
        let Some(biome) = Biome::from_u8(biome_id) else {
            continue;
        };
        if is_ice_biome(biome) {
            field.ice_w += weight;
        }
        if matches!(biome, Biome::Savanna | Biome::Grassland | Biome::ColdSteppe) {
            field.open_w += weight;
        }
        if biome == Biome::SaltFlat {
            field.salt_w += weight;
        }
        if matches!(biome, Biome::Wetland | Biome::Mangrove) {
            field.wet_w += weight;
        }
    }
    // Keep the dry crust on the basin floor. A distant salt-flat tap
    // should not bleach the surrounding slopes or suppress their relief.
    if field.salt_w > 0. {
        field.salt_w = smoothstep(0.20, 0.75, field.salt_w);
    }
    field
}

fn land_albedo(
    terrain: &AtlasTerrain,
    shade: &Shade,
    climate: Climate,
    supply: f64,
    slope: f64,
    bowl: f64,
    ice_w: f64,
) -> ([f64; 3], f64) {
    let p = shade.direction;
    let warped = warp_direction(terrain, p, shade.ground);
    let point = CubePoint::from(warped);
    let (cells, weights) = terrain.surface().bilinear_stencil(point);
    let field = bilinear_field(terrain, cells, weights);
    let moisture = climate.moisture();
    let breakup = breakup_noise(terrain, warped, shade.ground);
    // Apply the physical limits after the texture and biome blends so
    // neighbouring forests cannot seed trees above the local treeline.
    let climate_veg = smoothstep(0.12, 0.9, moisture);
    let target = 0.8 * field.veg_target + 0.2 * climate_veg + 0.25 * breakup;
    let growth = climate.growth(moisture, supply);
    let veg = target.clamp(0., 1.) * growth * (1. - smoothstep(0.35, 0.9, slope));
    let trees = climate.tree_suitability(moisture);
    let woody = (field.forest_target + 0.1 * breakup).clamp(0., 1.);
    let forest_share = woody * trees;
    let grass = lerp3(
        srgb_to_linear(GRASS_DRY_SRGB),
        srgb_to_linear(GRASS_LUSH_SRGB),
        smoothstep(0.12, 1.0, moisture),
    );
    let forest = forest_colour(climate.cold_c);
    let alpine = srgb_to_linear(ALPINE_SRGB);
    let treeline = smoothstep(12., 8., climate.warm_c);
    // Cold open ground is tundra: low, olive-brown, not lush grass.
    let grass = lerp3(
        grass,
        srgb_to_linear(TUNDRA_SRGB),
        smoothstep(13.0, 6.0, climate.warm_c),
    );
    let vegetation = lerp3(lerp3(grass, forest, forest_share), alpine, treeline * woody);
    let vegetation = if climate.season.is_some() {
        let dormant = lerp3(
            srgb_to_linear(GRASS_DRY_SRGB),
            srgb_to_linear(TUNDRA_SRGB),
            forest_share,
        );
        lerp3(dormant, vegetation, climate.greenness(forest_share))
    } else {
        vegetation
    };
    let bare_w = 1.0 - veg;
    let (broad, canopy, canopy_on) = grain_noise(terrain, warped, shade.ground);
    let (bare, relief) = if bare_w > 0.02 {
        let rock = super::geology::Rock::sample(terrain.surface(), point);
        let relief = if shade.cover == TerrainCover::Land {
            1. + (rock.relief - 1.) * bare_w * (1. - field.salt_w)
        } else {
            1.
        };
        (
            rock.bare(
                shade.height,
                slope,
                shade.vertical_span(slope),
                moisture,
                (broad + 0.6 * breakup).clamp(-1., 1.),
            ),
            relief,
        )
    } else {
        (vegetation, 1.)
    };
    let mut albedo = lerp3(bare, vegetation, veg);
    // Suppress residual forest tint where the canopy cannot survive.
    albedo = lerp3(
        albedo,
        field.palette,
        0.20 * (1. - field.forest_target * (1. - trees * growth)),
    );
    if field.wet_w > 0.0 {
        albedo = scale3(albedo, 1.0 - 0.25 * field.wet_w);
    }
    if field.salt_w > 0.0 {
        let crust = scale3(srgb_to_linear(SALT_CRUST_SRGB), 1.0 + 0.04 * broad);
        albedo = lerp3(albedo, crust, field.salt_w);
    }
    albedo = apply_beach(
        terrain,
        albedo,
        shade.height,
        shade.sea_m,
        slope,
        p,
        shade.cover,
    );
    // The ice edge sits in valleys. The old darkening painted a smudge around it.
    let ice_edge = smoothstep(0.04, 0.40, ice_w.max(field.ice_w));
    let concave =
        smoothstep(0.0, 0.15, bowl) * (1.0 - smoothstep(0.8, 1.6, moisture)) * (1.0 - ice_edge);
    let ridge = smoothstep(0.0, 0.15, -bowl);
    albedo = scale3(albedo, 1.0 - 0.08 * concave + 0.05 * ridge);
    let signal = if canopy_on {
        broad * (1.0 - forest_share) + canopy * forest_share
    } else {
        broad
    };
    // Bare grain is already in the material albedo.
    let sparse = 1.0 - smoothstep(0.25, 0.70, veg);
    let amp = (0.07 + 0.05 * sparse.max(forest_share)) * veg;
    let hue = if veg == 0. {
        0.
    } else {
        faded_noise(
            &terrain.green_hue_octaves,
            &HUE_WAVELENGTHS_M,
            warped,
            shade.ground,
            terrain.radius_m(),
        )
    };
    let hue_shift = 0.04 * hue * veg;
    let gain = 1.0 + amp * signal;
    albedo[0] = albedo[0] * gain - hue_shift * 0.45;
    albedo[1] = albedo[1] * gain + hue_shift;
    albedo[2] = albedo[2] * gain - hue_shift * 0.55;
    if field.open_w > 0.35 {
        albedo = apply_patches(
            terrain,
            albedo,
            warped,
            shade.ground,
            field.open_w,
            veg * trees,
        );
    }
    (albedo, relief)
}

fn forest_colour(cold_c: f64) -> [f64; 3] {
    let boreal = srgb_to_linear(FOREST_BOREAL_SRGB);
    let temperate = srgb_to_linear(FOREST_TEMPERATE_SRGB);
    let tropical = srgb_to_linear(FOREST_TROPICAL_SRGB);
    // Match the engine's boreal and tropical cold-month boundaries.
    let warm = smoothstep(-6., 0., cold_c);
    let hot = smoothstep(15., 21., cold_c);
    lerp3(lerp3(boreal, temperate, warm), tropical, hot)
}

fn apply_beach(
    terrain: &AtlasTerrain,
    albedo: [f64; 3],
    height: f64,
    sea_m: f64,
    slope: f64,
    p: [f64; 3],
    cover: TerrainCover,
) -> [f64; 3] {
    // Bounded noise never places sand above 3.1 m or on steep slopes.
    if cover != TerrainCover::Land || height <= sea_m || height - sea_m >= 3.1 || slope >= 0.22 {
        return albedo;
    }
    let noise = if terrain.beach_octaves.is_empty() {
        0.0
    } else {
        sample_octave(
            &terrain.beach_octaves[0],
            p,
            terrain.radius_m() / (0.5 * terrain.cell_size_m()),
        )
    };
    let width = 2.0 + 1.1 * noise;
    if width <= 0.0 {
        return albedo;
    }
    let near = 1.0 - smoothstep(width * 0.35, width, height - sea_m);
    let gentle = 1.0 - smoothstep(0.04, 0.22, slope);
    lerp3(albedo, srgb_to_linear(BEACH_SRGB), near * gentle)
}

fn blend_water(
    terrain: &AtlasTerrain,
    land: [f64; 3],
    shade: &Shade,
    cells: [u32; 4],
    weights: [f64; 4],
    slope: f64,
    light: [f64; 3],
) -> [f64; 3] {
    let ocean =
        (0..4).any(|i| weights[i] > super::WEIGHT_EPS && terrain.ocean[cells[i] as usize] != 0);
    let (alpha, water) = if shade.cover == TerrainCover::Ocean || (ocean && shade.lake.is_none()) {
        (
            land_coverage(shade.height, shade.sea_m, slope, shade.ground),
            ocean_linear(terrain, shade, cells, weights, light),
        )
    } else if let Some(lake) = shade.lake {
        let colour = if !terrain.surface.fresh_lake(lake.cell as u32) {
            salt_lake_colour(lake.depth, light)
        } else {
            lake_colour(lake.depth, light)
        };
        (
            lake_land_coverage(lake, slope, shade.ground, terrain.cell_size_m()),
            haze_colour(colour, shade.z),
        )
    } else {
        return land;
    };
    lerp3(water, land, alpha)
}

fn ocean_linear(
    terrain: &AtlasTerrain,
    shade: &Shade,
    cells: [u32; 4],
    weights: [f64; 4],
    light: [f64; 3],
) -> [f64; 3] {
    if terrain.marine_temperature {
        // The legend describes a physical quantity. Seabed shadows and
        // zoom-dependent atmospheric haze would create false gradients.
        let water = terrain
            .surface()
            .marine_temperature_c(shade.point, terrain.month)
            .map_or_else(|| srgb_to_linear([102, 112, 122]), temperature_colour);
        return apply_sea_ice(terrain, shade, water, light);
    }
    let depth = (shade.sea_m - shade.height).max(0.);
    let mut water = bathymetry(depth);
    if depth < 200. {
        let (shelf, reef) = shelf_reef_weight(terrain, cells, weights);
        let coast = smoothstep(200., 0., depth);
        water = lerp3(
            water,
            srgb_to_linear(OCEAN_SHELF_SRGB),
            0.38 * shelf * coast,
        );
        water = lerp3(
            water,
            srgb_to_linear(REEF_SRGB),
            reef * smoothstep(65., 0., depth),
        );
    }
    // Retain subdued relief on the seabed. Shelf width and the steepness
    // of island flanks follow the bed, without displacing the coastline.
    for (channel, illumination) in water.iter_mut().zip(light) {
        *channel *= 1. + (illumination - 1.).clamp(-0.4, 0.4) * 0.8;
    }
    haze_colour(apply_sea_ice(terrain, shade, water, light), shade.z)
}

// Continuous depth ramp in metres relative to this epoch's sea level.
// Keep gradient through the shelf break and below the engine's 6 km
// trench threshold. These colours describe bathymetry, not water clarity.
fn bathymetry(depth: f64) -> [f64; 3] {
    let shelf = srgb_to_linear([28, 81, 110]);
    let mid = srgb_to_linear(OCEAN_MID_SRGB);
    let deep = srgb_to_linear(OCEAN_DEEP_SRGB);
    if depth < 200. {
        lerp3(srgb_to_linear([49, 127, 142]), shelf, depth / 200.)
    } else if depth < 1800. {
        lerp3(shelf, mid, (depth - 200.) / 1600.)
    } else if depth < 6000. {
        lerp3(mid, deep, (depth - 1800.) / 4200.)
    } else {
        lerp3(
            deep,
            srgb_to_linear([4, 8, 28]),
            ((depth - 6000.) / 5000.).min(1.),
        )
    }
}

// Fixed physical scale so switching epochs or hemispheres preserves meaning.
fn temperature_colour(c: f64) -> [f64; 3] {
    let temperate = srgb_to_linear([42, 167, 166]);
    let warm = srgb_to_linear([230, 205, 112]);
    if c < 12. {
        lerp3(
            srgb_to_linear([47, 65, 151]),
            temperate,
            ((c + 3.) / 15.).clamp(0., 1.),
        )
    } else if c < 27. {
        lerp3(temperate, warm, (c - 12.) / 15.)
    } else {
        lerp3(
            warm,
            srgb_to_linear([188, 57, 45]),
            ((c - 27.) / 18.).min(1.),
        )
    }
}

fn shelf_reef_weight(terrain: &AtlasTerrain, cells: [u32; 4], weights: [f64; 4]) -> (f64, f64) {
    let mut shelf = 0.0;
    let mut reef = 0.0;
    for (slot, cell) in cells.iter().enumerate() {
        let index = *cell as usize;
        if terrain.ocean[index] == 0 {
            continue;
        }
        match Biome::from_u8(terrain.surface.biome_class[index]) {
            Some(Biome::Shelf) => shelf += weights[slot],
            Some(Biome::Reef) => reef += weights[slot],
            _ => {}
        }
    }
    (shelf, reef)
}

pub(super) fn pack_ice(
    terrain: &AtlasTerrain,
    p: [f64; 3],
    point: CubePoint,
    ground: f64,
    cells: [u32; 4],
    weights: [f64; 4],
) -> super::IceSample {
    if let Some(month) = terrain.month {
        let [extent, thickness] = terrain.surface().sea_ice(point, month);
        // Only Imagery needs floe texture. Keep the solver's cover and
        // thickness for Elevation, vectors and inspection at every zoom.
        return super::IceSample {
            extent,
            thickness_m: Some(thickness),
            ..Default::default()
        };
    }
    // The annual view shows perennial ice.
    let mut perennial = 0.0;
    for (slot, cell) in cells.iter().enumerate() {
        let index = *cell as usize;
        if terrain.ocean[index] == 0 {
            continue;
        }
        let biome = Biome::from_u8(terrain.surface.biome_class[index]);
        if terrain.ice[index] != 0 || biome == Some(Biome::SeaIcePerennial) {
            perennial += weights[slot];
        }
    }
    if perennial <= 0.0 {
        return Default::default();
    }
    let (extent, lead, floe) = pack_structure(terrain, p, ground, perennial);
    super::IceSample {
        extent,
        lead,
        floe,
        thickness_m: None,
    }
}

fn apply_sea_ice(
    terrain: &AtlasTerrain,
    shade: &Shade,
    water: [f64; 3],
    light: [f64; 3],
) -> [f64; 3] {
    if shade.cover != TerrainCover::Ocean {
        return water;
    }
    let super::IceSample {
        extent: cover,
        lead,
        floe: mut floe_n,
        thickness_m,
    } = shade.ice;
    if cover <= 0.0 {
        return water;
    }
    let mut pack = srgb_to_linear(PACK_ICE_SRGB);
    if let Some(h) = thickness_m {
        floe_n = faded_octave(
            &terrain.sea_ice_octaves,
            1,
            shade.direction,
            shade.ground,
            2500.,
            terrain.radius_m(),
        );
        pack = lerp3(srgb_to_linear(BLUE_ICE_SRGB), pack, smoothstep(0., 1.5, h));
    }
    pack = scale3(pack, 1.0 + 0.04 * floe_n);
    pack = scale3(pack, 1.0 - 0.62 * lead);
    let lum = 0.2126 * light[0] + 0.7152 * light[1] + 0.0722 * light[2];
    pack = scale3(pack, 1.0 + 0.04 * (lum - 1.0));
    lerp3(water, pack, cover)
}

fn lake_colour(depth: f64, light: [f64; 3]) -> [f64; 3] {
    let t = 1.0 - (-depth.max(0.0) / 18.0).exp();
    let colour = lerp3(
        srgb_to_linear(LAKE_SHALLOW_SRGB),
        srgb_to_linear(LAKE_DEEP_SRGB),
        t,
    );
    shade_water(colour, depth, light)
}

fn salt_lake_colour(depth: f64, light: [f64; 3]) -> [f64; 3] {
    let pale = srgb_to_linear(SALT_LAKE_SRGB);
    let deep = scale3(pale, 0.72);
    let colour = lerp3(pale, deep, 1.0 - (-depth.max(0.0) / 12.0).exp());
    let mild = [
        light[0] * 0.25 + 0.75,
        light[1] * 0.25 + 0.75,
        light[2] * 0.25 + 0.75,
    ];
    shade_water(colour, depth, mild)
}

/// Lake bed relief fades with depth. Deep water keeps at most ±5% shade.
fn shade_water(colour: [f64; 3], depth: f64, light: [f64; 3]) -> [f64; 3] {
    let relief = (-depth.max(0.0) / 25.0).exp();
    let mut out = [0.0; 3];
    for channel in 0..3 {
        let delta = light[channel] - 1.0;
        let deep_delta = delta.clamp(-0.05, 0.05);
        let factor = 1.0 + relief * delta + (1.0 - relief) * deep_delta;
        out[channel] = colour[channel] * factor;
    }
    out
}

// A steep hillside should soften the height contour only. Using its
// slope for both boundaries painted water across unsupported dry cells.
fn lake_land_coverage(lake: super::LakeSample, slope: f64, pixel_m: f64, cell_m: f64) -> f64 {
    let bank_width = pixel_m.min(2. * super::LAKE_SUPPORT * cell_m);
    let bank = land_coverage(-lake.bank, 0., super::LAKE_BANK_GRADE, bank_width);
    bank.max(land_coverage(-lake.depth, 0., slope, pixel_m))
}

/// Land coverage across one pixel. `1` is land, `0` is water.
fn land_coverage(height: f64, water: f64, slope: f64, pixel_m: f64) -> f64 {
    let denom = slope * pixel_m;
    if denom < 1e-6 {
        if height >= water {
            1.0
        } else {
            0.0
        }
    } else {
        (0.5 + (height - water) / denom).clamp(0.0, 1.0)
    }
}

pub(super) fn warp_direction(terrain: &AtlasTerrain, p: [f64; 3], ground: f64) -> [f64; 3] {
    let (east, north) = super::tangent_axes(p);
    let mut de = 0.0;
    let mut dn = 0.0;
    // Each octave displaces by at most 0.12 of its own wavelength, so the warp
    // never folds space. Larger warps fold and smear the texture into swirls.
    // Start at four cells: at low zoom a cell is only a few pixels, and the
    // biome map shows as blocks unless the warp moves boundaries by about a
    // cell. Each octave still moves at most 0.12 of its own wavelength.
    let octaves = super::COVER_WARP_OCTAVES;
    let mut lambda = 4.0 * terrain.cell_size_m();
    for index in 0..octaves {
        let fade = octave_fade(lambda, ground);
        if fade > 0.0 {
            let frequency = terrain.radius_m() / lambda;
            let metres = WARP_PER_WAVELENGTH * lambda * fade;
            let angle = metres / terrain.radius_m();
            de += sample_octave(&terrain.cover_warp[index], p, frequency) * angle;
            dn += sample_octave(&terrain.cover_warp[index + octaves], p, frequency) * angle;
        }
        lambda *= 0.5;
    }
    unit([
        p[0] + east[0] * de + north[0] * dn,
        p[1] + east[1] * de + north[1] * dn,
        p[2] + east[2] * de + north[2] * dn,
    ])
}

fn breakup_noise(terrain: &AtlasTerrain, p: [f64; 3], ground: f64) -> f64 {
    let cell = terrain.cell_size_m();
    let lambdas = [cell * 0.5, cell * 0.125, cell * 0.03125];
    faded_noise(
        &terrain.cover_octaves,
        &lambdas,
        p,
        ground,
        terrain.radius_m(),
    )
}

/// Broad grain and the 60–400 m canopy band. The flag is set when the canopy band resolves.
fn grain_noise(terrain: &AtlasTerrain, p: [f64; 3], ground: f64) -> (f64, f64, bool) {
    let mut lambda = terrain.cell_size_m() * 0.25;
    let mut broad = 0.0;
    let mut broad_w = 0.0;
    let mut canopy = 0.0;
    let mut canopy_w = 0.0;
    for octave in &terrain.grain_octaves {
        if lambda < 50.0 {
            break;
        }
        let fade = octave_fade(lambda, ground);
        if fade == 0.0 {
            break;
        }
        let noise = sample_octave(octave, p, terrain.radius_m() / lambda);
        broad += fade * noise;
        broad_w += fade;
        let band = smoothstep(50.0, 90.0, lambda) * (1.0 - smoothstep(400.0, 700.0, lambda));
        if band > 0.0 {
            canopy += fade * band * noise;
            canopy_w += fade * band;
        }
        lambda *= 0.5;
    }
    let broad_n = if broad_w > 0.0 {
        (broad / broad_w).clamp(-1.0, 1.0)
    } else {
        0.0
    };
    let canopy_n = if canopy_w > 0.0 {
        (canopy / canopy_w).clamp(-1.0, 1.0)
    } else {
        0.0
    };
    (broad_n, canopy_n, canopy_w > 0.0)
}

fn faded_noise(
    octaves: &[super::noise::Octave],
    wavelengths: &[f64],
    p: [f64; 3],
    ground: f64,
    radius: f64,
) -> f64 {
    let mut acc = 0.0;
    let mut weight_sum = 0.0;
    let mut amplitude = 1.;
    // Wavelengths descend. Once an octave no longer resolves, neither
    // do any of its shorter harmonics.
    for (octave, &lambda) in octaves.iter().zip(wavelengths) {
        let fade = octave_fade(lambda, ground);
        if fade == 0.0 {
            break;
        }
        let weight = fade * amplitude;
        acc += weight * sample_octave(octave, p, radius / lambda);
        weight_sum += weight;
        amplitude *= 0.5;
    }
    if weight_sum == 0.0 {
        0.0
    } else {
        (acc / weight_sum).clamp(-1.0, 1.0)
    }
}

fn moraine_weight(terrain: &AtlasTerrain, extent: f64, ground: f64, ice_w: f64) -> f64 {
    if ice_w <= 0.0 {
        return 0.0;
    }
    let outside = (0.5 - extent).max(0.0);
    if outside <= 0.0 {
        return 0.0;
    }
    let dist_m = outside * terrain.cell_size_m();
    let width = (3.0 * ground).clamp(450.0, 1_200.0);
    // A band only a few pixels wide reads as a pencil outline round the ice,
    // so the fringe appears only once it spans many pixels (about z 10 on).
    let resolved = 1.0 - smoothstep(60.0, 150.0, ground);
    resolved * (1.0 - smoothstep(0.0, width, dist_m))
}

/// Ice albedo by zone: snow above the dithered equilibrium line, bare and
/// blue ice with dirt below it, and a faint long undulation inside ice sheets.
fn ice_surface(
    terrain: &AtlasTerrain,
    p: [f64; 3],
    ground: f64,
    summer: f64,
    supply: f64,
    cells: [u32; 4],
    weights: [f64; 4],
) -> [f64; 3] {
    let zone = faded_octave(
        &terrain.ice_surface_octaves,
        0,
        p,
        ground,
        6_000.0,
        terrain.radius_m(),
    );
    let ela = -1.0 + 0.55 * zone;
    // One degree either side of the equilibrium line at local gravity.
    // Transported ice can remain exposed where snowfall is scarce.
    let accum = supply * (1.0 - smoothstep(ela - 1.0, ela + 1.0, summer));
    let snow = srgb_to_linear(SNOW_SRGB);
    let mut albedo = if accum > 0.98 {
        snow
    } else {
        let patch = faded_octave(
            &terrain.ice_surface_octaves,
            1,
            p,
            ground,
            900.0,
            terrain.radius_m(),
        );
        let blue = smoothstep(0.45, 0.72, patch);
        let dirt = smoothstep(0.50, 0.78, -patch);
        let mut ablation = lerp3(
            srgb_to_linear(BARE_ICE_SRGB),
            srgb_to_linear(BLUE_ICE_SRGB),
            blue * 0.80,
        );
        ablation = lerp3(ablation, srgb_to_linear(ICE_DIRT_SRGB), dirt * 0.65);
        lerp3(ablation, snow, accum)
    };
    // Thresholded noise lines (flow lines, crevasses) read as circuit-board
    // webs, not ice. Ice keeps only its zones, smooth surface and shading.
    let (sheet_w, interior) = ice_classes(terrain, cells, weights);
    if sheet_w > 0.60 && interior > 0.65 {
        albedo = sheet_undulation(terrain, albedo, p, ground);
    }
    albedo
}

/// Bilinear ice-sheet weight and interior (all-ice neighbourhood) weight.
fn ice_classes(terrain: &AtlasTerrain, cells: [u32; 4], weights: [f64; 4]) -> (f64, f64) {
    let mut sheet = 0.0;
    let mut interior = 0.0;
    for slot in 0..4 {
        let index = cells[slot] as usize;
        let weight = weights[slot];
        if Biome::from_u8(terrain.surface.biome_class[index]) == Some(Biome::IceSheet) {
            sheet += weight;
        }
        if terrain.ice[index] == 2 {
            interior += weight;
        }
    }
    (sheet, interior)
}

fn sheet_undulation(
    terrain: &AtlasTerrain,
    albedo: [f64; 3],
    p: [f64; 3],
    ground: f64,
) -> [f64; 3] {
    const LAMBDA: f64 = 12_000.0;
    let fade = octave_fade(LAMBDA, ground);
    if fade == 0.0 {
        return albedo;
    }
    let noise = sample_octave(
        &terrain.ice_sheet_octaves[0],
        p,
        terrain.radius_m() / LAMBDA,
    );
    scale3(albedo, 1.0 + 0.02 * fade * noise)
}

fn faded_octave(
    octaves: &[super::noise::Octave],
    index: usize,
    p: [f64; 3],
    ground: f64,
    lambda: f64,
    radius: f64,
) -> f64 {
    let Some(octave) = octaves.get(index) else {
        return 0.0;
    };
    let fade = octave_fade(lambda, ground);
    if fade == 0.0 {
        return 0.0;
    }
    fade * sample_octave(octave, p, radius / lambda)
}

fn stretch_sample(p: [f64; 3], along: [f64; 3], stretch: f64) -> [f64; 3] {
    let len = (along[0] * along[0] + along[1] * along[1] + along[2] * along[2]).sqrt();
    if len < 1e-8 || stretch <= 1.0 {
        return p;
    }
    let along = [along[0] / len, along[1] / len, along[2] / len];
    super::stretch_along(p, along, stretch)
}

/// Marginal ice zone plus leads. Fine octaves contribute nothing once they
/// fade, so a z2 interior is a smooth field of the bilinear perennial weight.
fn pack_structure(
    terrain: &AtlasTerrain,
    p: [f64; 3],
    ground: f64,
    perennial: f64,
) -> (f64, f64, f64) {
    // Ground resolution changes with latitude. Fade the whole perturbation,
    // including the baseline shift, so no row switches thresholds abruptly.
    let coarse = octave_fade(32_000., ground);
    let mid = octave_fade(10_000., ground);
    let noise = |lambda| sample_octave(&terrain.sea_ice_octaves[0], p, terrain.radius_m() / lambda);
    let mut thresh = 0.35;
    if coarse > 0. {
        thresh += coarse * (0.28 * noise(32_000.) - 0.05);
    }
    if mid > 0. {
        thresh += mid * 0.12 * noise(10_000.);
    }
    let thresh = thresh.clamp(0.15, 0.72);
    let solid = smoothstep(thresh, (thresh + 0.20).min(0.92), perennial);
    let floe_lambda = 2_500.0;
    let floe_fade = octave_fade(floe_lambda, ground);
    let floe = if floe_fade == 0.0 {
        0.0
    } else {
        sample_octave(
            &terrain.sea_ice_octaves[1],
            p,
            terrain.radius_m() / floe_lambda,
        )
    };
    let cover = if floe_fade == 0.0 {
        solid
    } else {
        let edge = 1.0 - smoothstep(thresh + 0.04, thresh + 0.42, perennial);
        let cut = 0.05 + 0.50 * edge;
        let pieces = smoothstep(cut, cut + 0.22, floe * 0.5 + 0.5);
        solid * (1.0 - floe_fade * edge * (1.0 - pieces))
    };
    let lead = if cover < 0.2 {
        0.0
    } else {
        sea_leads(terrain, p, ground) * cover
    };
    let floe_n = if floe_fade == 0.0 {
        0.0
    } else {
        floe * floe_fade
    };
    (
        cover.clamp(0.0, 1.0),
        lead.clamp(0.0, 1.0),
        floe_n.clamp(-1.0, 1.0),
    )
}

fn sea_leads(terrain: &AtlasTerrain, p: [f64; 3], ground: f64) -> f64 {
    const LAMBDA: f64 = 6_000.0;
    let fade = octave_fade(LAMBDA, ground);
    if fade == 0.0 {
        return 0.0;
    }
    const AXES: [[f64; 3]; 3] = [[0.80, 0.15, 0.58], [-0.30, 0.92, 0.25], [0.20, -0.35, 0.91]];
    let mut lead = 0.0f64;
    for axis in AXES {
        let stretched = stretch_sample(p, axis, 9.0);
        let noise = sample_octave(
            &terrain.sea_ice_octaves[2],
            stretched,
            terrain.radius_m() / LAMBDA,
        );
        let line = smoothstep(0.86, 0.96, 1.0 - noise.abs());
        lead = lead.max(line);
    }
    lead * fade
}

/// Broad moisture patches and soft tree-clump mottling on open ground.
fn apply_patches(
    terrain: &AtlasTerrain,
    mut albedo: [f64; 3],
    p: [f64; 3],
    ground: f64,
    open_w: f64,
    veg: f64,
) -> [f64; 3] {
    let broad = faded_octave(
        &terrain.patch_octaves,
        0,
        p,
        ground,
        6_000.0,
        terrain.radius_m(),
    );
    if broad != 0.0 {
        albedo = scale3(albedo, 1.0 + 0.10 * broad.clamp(-1.0, 1.0) * open_w);
    }
    let speckle_lambda = 420.0;
    if octave_fade(speckle_lambda, ground) == 0.0 || veg < 0.2 {
        return albedo;
    }
    let speckle = sample_octave(
        &terrain.patch_octaves[1],
        p,
        terrain.radius_m() / speckle_lambda,
    );
    // Soft mottling, not a hard threshold: a thresholded speckle reads as a
    // camouflage pattern across the whole lowland.
    let clump = (0.5 + 0.5 * speckle).clamp(0.0, 1.0).powi(3)
        * open_w
        * octave_fade(speckle_lambda, ground);
    lerp3(albedo, srgb_to_linear(TREE_CLUMP_SRGB), clump * 0.30 * veg)
}

// Outside the tropics the equator-facing slope receives more direct sun
// at summer noon. Fade the proxy where the sun can pass overhead. The
// decorative hillshade light has no bearing on the snow line.
fn snow_aspect(lat: f64, tilt_deg: f64, dzdy: f64, slope: f64) -> f64 {
    let oblique = smoothstep(0., 30., lat.abs().to_degrees() - tilt_deg);
    -lat.signum() * dzdy / slope.max(0.15) * oblique
}

/// Persistent snow in the annual view. Exposed slopes shed snow. A cold
/// month is needed for accumulation even in sheltered hollows.
fn snow_fraction(climate: Climate, slope: f64, aspect: f64, noise: f64, bowl: f64) -> f64 {
    let gully = smoothstep(0.0, 0.12, bowl);
    let line = 1.5 * aspect + 1.3 * gully + 0.45 * noise.clamp(-1., 1.);
    let retained = smoothstep(line + 0.35, line - 0.35, climate.warm_c);
    retained * smoothstep(2., -2., climate.cold_c) * smoothstep(1.05, 0.8, slope)
}

/// Flat, unoccluded ground returns exactly `(1, 1, 1)`.
///
/// The ambient term is tinted by [`AMBIENT_TINT`] and then divided by the same
/// mix at `lambert == lambert_flat`, so a level surface stays on its albedo.
/// Shadowed snow therefore goes blue-grey. `ao_scale` fades the valley
/// occlusion; pass `1` for the full term.
#[must_use]
pub(super) fn imagery_light(
    dzdx: f64,
    dzdy: f64,
    exaggeration: f64,
    bowl: f64,
    sun: [f64; 3],
    ao_scale: f64,
) -> [f64; 3] {
    let nx = -dzdx * exaggeration;
    let ny = -dzdy * exaggeration;
    let nz = 1.0;
    let len = (nx * nx + ny * ny + nz * nz).sqrt();
    let lambert = ((nx * sun[0] + ny * sun[1] + nz * sun[2]) / len).max(0.0);
    let lambert_flat = sun[2].max(1e-6);
    let occlusion = 1.0 - 0.12 * smoothstep(0.0, 0.2, bowl) * ao_scale.clamp(0.0, 1.0);
    let sun_w = (1.0 - AMBIENT) * (lambert / lambert_flat) * occlusion;
    let amb_w = AMBIENT * occlusion;
    let mut light = [0.0; 3];
    for channel in 0..3 {
        let raw = amb_w * AMBIENT_TINT[channel] + sun_w;
        let flat = AMBIENT * AMBIENT_TINT[channel] + (1.0 - AMBIENT);
        light[channel] = raw / flat;
    }
    light
}

fn imagery_exaggeration(z: u32) -> f64 {
    2f64.powf((11.0 - f64::from(z)) / 2.5).max(1.0)
}

fn sun_direction() -> [f64; 3] {
    let altitude = SUN_ALTITUDE_DEG.to_radians();
    let azimuth = SUN_AZIMUTH_DEG.to_radians();
    let cos_alt = altitude.cos();
    [
        azimuth.sin() * cos_alt,
        azimuth.cos() * cos_alt,
        altitude.sin(),
    ]
}

fn haze_amount(z: u32) -> f64 {
    0.06 * (1.0 - smoothstep(4.0, 6.0, f64::from(z)))
}

fn haze_colour(colour: [f64; 3], z: u32) -> [f64; 3] {
    let haze = haze_amount(z);
    if haze > 0.0 {
        lerp3(colour, srgb_to_linear(HAZE_SRGB), haze)
    } else {
        colour
    }
}

fn encode(colour: [f64; 3]) -> [u8; 3] {
    linear_to_srgb([
        tone_curve(colour[0]),
        tone_curve(colour[1]),
        tone_curve(colour[2]),
    ])
}

/// Filmic shoulder. Identity through 0.8 linear, then a C1 curve that
/// approaches 1 and never reaches it for a finite input.
#[must_use]
pub(super) fn tone_curve(x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    const KNEE: f64 = 0.8;
    if x <= KNEE {
        return x;
    }
    let room = 1.0 - KNEE;
    let mapped = 1.0 - (room * room) / (room + (x - KNEE));
    if mapped >= 1.0 {
        1.0
    } else {
        mapped
    }
}

fn mul_light(albedo: [f64; 3], light: [f64; 3]) -> [f64; 3] {
    [
        albedo[0] * light[0],
        albedo[1] * light[1],
        albedo[2] * light[2],
    ]
}

fn ground_or_zero(z: u32, lat: f64, radius: f64) -> f64 {
    super::ground_metres_per_pixel(z, lat, radius)
}

fn lerp3(a: [f64; 3], b: [f64; 3], t: f64) -> [f64; 3] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

fn scale3(rgb: [f64; 3], factor: f64) -> [f64; 3] {
    [rgb[0] * factor, rgb[1] * factor, rgb[2] * factor]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn outcrop_terrain() -> AtlasTerrain {
        // Share the generated surface. Only the visual cover needs to change.
        AtlasTerrain::new(super::super::terrain_fixture().surface.clone(), b"outcrops")
    }

    fn outcrop(direction: [f64; 3]) -> Shade {
        Shade {
            point: direction.into(),
            direction,
            cover: TerrainCover::Land,
            lake: None,
            ice: Default::default(),
            height: 960.,
            east: 962.,
            west: 958.,
            north: 960.,
            south: 960.,
            ground: 10.,
            lat: direction[2].asin(),
            exaggeration: 1.,
            sun: sun_direction(),
            z: 12,
            sea_m: 0.,
        }
    }

    #[test]
    fn bedding_fades_at_unresolved_ridges_and_valleys() {
        let mut face = outcrop([1., 0., 0.]);
        assert_eq!(face.vertical_span(0.2), 2.);
        // The east-west gradient stays the same even on a narrow crest.
        for height in [870., 1050.] {
            face.height = height;
            assert!(face.vertical_span(0.2) >= 90.);
        }
    }

    #[test]
    fn exposed_rocks_remain_distinct_in_imagery_and_disappear_under_snow() {
        use daena_physical::engine::{Material::*, TectonicSetting::*};
        let mut terrain = outcrop_terrain();
        // Keep real material contacts. Give every outcrop the same warm,
        // dry climate, exposure, slope, height and illumination.
        std::sync::Arc::get_mut(&mut terrain.data)
            .unwrap()
            .veg_smooth
            .fill([0, 0]);
        let mut samples: [Vec<[u8; 3]>; 5] = Default::default();
        let mut snow = None;
        for temperature in [30., -80.] {
            for cell in 0..terrain.surface.cell_count() as u32 {
                let surface = terrain.surface();
                if surface.ocean(cell) || surface.ice(cell) || surface.wet_lake(cell) {
                    continue;
                }
                let p = surface.direction_of(cell);
                let rock = surface.geology_at(p);
                let group = match (rock.material, rock.setting) {
                    (Crystalline, ContinentalInterior) => 0,
                    (Volcanic, VolcanicArc) => 1,
                    (Sandstone, _) => 2,
                    (Shale, _) => 3,
                    (Sediment, _) => 4,
                    _ => continue,
                };
                let (cells, weights) = surface.bilinear_stencil(p);
                let pixel = shade_pixel(&terrain, cells, weights, outcrop(p), |_| Climate {
                    warm_c: temperature,
                    cold_c: temperature,
                    annual_c: temperature,
                    season: None,
                    precipitation_mm: 100.,
                    pet_mm: 1000.,
                });
                if temperature > 0. {
                    samples[group].push(pixel);
                } else {
                    assert_eq!(pixel, *snow.get_or_insert(pixel));
                }
            }
        }
        let brightness = |pixel: &[u8; 3]| pixel.iter().copied().map(u16::from).sum::<u16>();
        let medians = samples.map(|mut values| {
            assert!(!values.is_empty(), "missing exposed rock group");
            values.sort_by_key(brightness);
            values[values.len() / 2]
        });
        println!(
            "Matched shield, arc, sandstone, shale and sediment pixels {medians:?}, snow {snow:?}"
        );
        let [shield, arc, sandstone, shale, sediment] = medians.each_ref().map(brightness);
        assert!(
            arc < shale && shale < shield && shield < sandstone && sandstone < sediment,
            "shield {shield}, arc {arc}, sandstone {sandstone}, shale {shale}, sediment {sediment}"
        );
    }

    #[test]
    fn canopy_grain_changes_fully_vegetated_land() {
        let mut terrain = outcrop_terrain();
        std::sync::Arc::get_mut(&mut terrain.data)
            .unwrap()
            .veg_smooth
            .fill([255, 255]);
        let climate = Climate {
            warm_c: 25.,
            cold_c: 15.,
            annual_c: 20.,
            season: None,
            precipitation_mm: 1800.,
            pet_mm: 900.,
        };
        // Positive breakup keeps cover at 100%, so bare rock grain cannot
        // supply the contrast. Compare the same points with only grain off.
        let points: Vec<_> = (0..terrain.surface.cell_count() as u32)
            .filter(|&i| {
                !terrain.surface.ocean(i) && !terrain.surface.wet_lake(i) && !terrain.surface.ice(i)
            })
            .map(|i| terrain.surface.direction_of(i))
            .filter(|&p| breakup_noise(&terrain, warp_direction(&terrain, p, 10.), 10.) >= 0.)
            .take(128)
            .collect();
        assert_eq!(points.len(), 128);
        let sample = |terrain: &AtlasTerrain, p| {
            let (rgb, _) = land_albedo(terrain, &outcrop(p), climate, 1., 0., 0., 0.);
            0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2]
        };
        let textured: Vec<_> = points.iter().map(|&p| sample(&terrain, p)).collect();
        std::sync::Arc::get_mut(&mut terrain.data)
            .unwrap()
            .grain_octaves
            .clear();
        let mut gains: Vec<_> = points
            .iter()
            .zip(textured)
            .map(|(&p, y)| y / sample(&terrain, p) - 1.)
            .collect();
        gains.sort_by(f64::total_cmp);
        assert!(
            gains[32] < -0.005 && gains[95] > 0.005,
            "grain quartiles {}, {}",
            gains[32],
            gains[95]
        );
    }

    #[test]
    fn identical_annual_means_can_have_different_treelines_and_snow() {
        let mut terrain = outcrop_terrain();
        let cell = (0..terrain.surface.cell_count() as u32)
            .find(|&i| {
                !terrain.surface.ocean(i) && !terrain.surface.ice(i) && !terrain.surface.wet_lake(i)
            })
            .unwrap();
        let p = terrain.surface.direction_of(cell);
        let (cells, weights) = terrain.surface.bilinear_stencil(p);
        std::sync::Arc::get_mut(&mut terrain.data)
            .unwrap()
            .veg_smooth
            .fill([255, 255]);
        let render = |mean, range, rain| {
            shade_pixel(&terrain, cells, weights, outcrop(p), |_| Climate {
                warm_c: mean + range,
                cold_c: mean - range,
                annual_c: mean,
                season: None,
                precipitation_mm: rain,
                pet_mm: 600.,
            })
        };
        // Stronger maritime moderation lowers the summer peak. Hold
        // latitude, elevation, mean, biome, texture and demand fixed.
        let tundra = render(5., 2., 900.);
        let forest = render(5., 12., 900.);
        let bare = render(5., 12., 0.);
        let snow = render(-6., 2., 900.);
        let thaw = render(-6., 12., 900.);
        let polar_desert = render(-6., 2., 0.);
        let green = |rgb: [u8; 3]| i32::from(rgb[1]) - i32::from(rgb[0]);
        assert!(
            green(forest) > green(tundra) && green(forest) > green(bare),
            "forest {forest:?}, tundra {tundra:?}, bare {bare:?}"
        );
        assert!(
            snow[2] > thaw[2] && snow[2] > polar_desert[2],
            "snow {snow:?}, thaw {thaw:?}, polar desert {polar_desert:?}"
        );
    }

    #[test]
    fn steep_slopes_do_not_extend_lakes_beyond_the_bank() {
        let coverage = |bank| {
            lake_land_coverage(
                super::super::LakeSample {
                    cell: 0,
                    depth: 200.,
                    bank,
                },
                0.5,
                500.,
                10_000.,
            )
        };
        assert_eq!(coverage(-10.), 1.);
        assert_eq!(coverage(0.), 0.5);
        assert_eq!(coverage(10.), 0.);
    }

    #[test]
    fn marine_temperature_matches_the_legend_at_different_depths_and_zooms() {
        let terrain = super::super::terrain_fixture()
            .clone()
            .with_marine_temperature(true);
        let s = terrain.surface();
        let cell = (0..s.cell_count() as u32)
            .find(|&i| {
                s.ocean(i) && !s.ice(i) && s.marine_temperature_c(s.direction_of(i), None).is_some()
            })
            .unwrap();
        let p = s.direction_of(cell);
        let (cells, weights) = s.bilinear_stencil(p);
        for month in [
            None,
            Some(4.try_into().unwrap()),
            Some(10.try_into().unwrap()),
        ] {
            let terrain = terrain.for_month(month);
            let t = s.marine_temperature_c(p, month).unwrap();
            for (z, depth) in [(2, 100.), (6, 3000.), (12, 9000.)] {
                let mut shade = outcrop(p);
                shade.cover = TerrainCover::Ocean;
                shade.z = z;
                shade.height = -depth;
                shade.east = -depth + 30.;
                shade.west = -depth - 30.;
                shade.north = -depth;
                shade.south = -depth;
                let pixel = shade_pixel(&terrain, cells, weights, shade, |_| panic!("open water"));
                assert_eq!(pixel, encode(temperature_colour(t)));
            }
        }
    }

    #[test]
    fn marine_ramps_distinguish_shelves_basins_and_trenches() {
        let shades =
            [0., 100., 200., 1000., 3000., 6000., 9000., 11000.].map(|d| encode(bathymetry(d)));
        for pair in shades.windows(2) {
            assert!(pair[0][1] > pair[1][1] && pair[0][2] > pair[1][2]);
        }
        for d in [200., 1800., 6000.] {
            assert_eq!(encode(bathymetry(d - 0.001)), encode(bathymetry(d + 0.001)));
        }
        assert_eq!(encode(temperature_colour(-20.)), [47, 65, 151]);
        assert_eq!(encode(temperature_colour(12.)), [42, 167, 166]);
        assert_eq!(encode(temperature_colour(27.)), [230, 205, 112]);
        assert_eq!(encode(temperature_colour(60.)), [188, 57, 45]);
    }

    #[test]
    fn sea_ice_cover_is_continuous_at_detail_cutoffs() {
        let terrain = super::super::terrain_fixture();
        for lambda in [32_000., 10_000., 2_500.] {
            let cutoff = lambda / 1.5;
            for support in [0.35, 0.45, 0.55, 0.65] {
                let cover = |ground| pack_structure(terrain, [0., 0.6, 0.8], ground, support).0;
                assert!((cover(cutoff - 0.01) - cover(cutoff + 0.01)).abs() < 1e-5);
            }
        }
    }

    #[test]
    fn flat_ground_with_no_detail_lights_to_its_albedo() {
        let sun = sun_direction();
        let light = imagery_light(0.0, 0.0, 4.0, 0.0, sun, 1.0);
        for channel in light {
            assert!(
                (channel - 1.0).abs() < 1e-12,
                "flat light {light:?} sun {sun:?}"
            );
        }
        let curved = imagery_light(0.0, 0.0, 1.0, 0.0, sun, 1.0);
        for channel in curved {
            assert!((channel - 1.0).abs() < 1e-12);
        }
        let albedo = [0.18, 0.22, 0.11];
        let encoded = encode(mul_light(albedo, light));
        assert_eq!(encoded, linear_to_srgb(albedo));
    }

    #[test]
    fn tone_curve_is_monotonic_and_identity_below_the_shoulder() {
        let mut previous = 0.0;
        for step in 0..=500 {
            let x = f64::from(step) * 0.01;
            let y = tone_curve(x);
            assert!(y <= 1.0, "x {x} mapped to {y}");
            assert!(y + 1e-12 >= previous, "x {x} fell from {previous} to {y}");
            if x <= 0.75 {
                assert!(
                    (y - x).abs() <= 1.0 / 255.0,
                    "x {x} moved by {}",
                    (y - x).abs()
                );
            }
            previous = y;
        }
        assert_eq!(tone_curve(-0.4), 0.0);
        let bright = tone_curve(1.4);
        assert!(bright < 1.0 && bright > 0.8, "shoulder {bright}");
        assert!(tone_curve(1.4) > tone_curve(0.9));
    }

    #[test]
    fn persistent_snow_needs_cold_conditions_and_resolved_shelter() {
        let cold = Climate {
            warm_c: -5.,
            cold_c: -20.,
            ..Default::default()
        };
        let mild = Climate { warm_c: 6., ..cold };
        assert_eq!(snow_fraction(cold, 0.05, 0., 0., 0.), 1.);
        assert_eq!(snow_fraction(cold, 1.2, 0., 0., 0.), 0.);
        assert_eq!(snow_fraction(mild, 0.1, 1., 1., 1.), 0.);
        let marginal = Climate { warm_c: 1., ..cold };
        let north = snow_aspect(60f64.to_radians(), 23., -0.3, 0.3);
        let south = snow_aspect(-60f64.to_radians(), 23., 0.3, 0.3);
        assert_eq!(north, south);
        assert_eq!(snow_aspect(60f64.to_radians(), 80., -0.3, 0.3), 0.);
        assert_eq!(snow_fraction(marginal, 0.3, north, 0., 0.), 1.);
        assert_eq!(snow_fraction(marginal, 0.3, -north, 0., 0.), 0.);
        assert_eq!(
            snow_fraction(
                Climate {
                    cold_c: 2.,
                    warm_c: 2.,
                    ..cold
                },
                0.3,
                1.,
                1.,
                1.
            ),
            0.
        );
    }
}
