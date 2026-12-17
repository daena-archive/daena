//! Regional Imagery PNGs use Studio's world pixel grid and vector tile geometry.
//! Composite each tile into its own output rectangle so its halo never paints
//! a neighbouring tile twice. Graticule and authored paths are drawn once.
use std::sync::{Arc, Mutex};

use daena_physical::history::HistoricalForcingParameters;
use tiny_skia::{FillRule, LineCap, LineJoin, Paint, PathBuilder, Pixmap, Stroke, Transform};

use super::vectors::{draw_tile, Props};
use super::{imagery, AtlasTerrain, TerrainVectorLayer as Layer, TerrainVectors, TERRAIN_MAX_ZOOM};
use crate::overlay::AuthoredFeature;
use crate::projection::wrap_lon_micro;
use crate::request::AtlasRenderRequest;
use crate::{AtlasError, AtlasPhase, AtlasProgress};

const TILE: u32 = 256;

fn world_y(lat: f64) -> f64 {
    (0.5 - lat.clamp(-85.051129, 85.051129).to_radians().tan().asinh() / std::f64::consts::TAU)
        .clamp(0., 1.)
}

struct View {
    z: u32,
    world: f64,
    origin: [f64; 2],
    scale: [f64; 2],
    size: [u32; 2],
}

impl View {
    fn new(request: &AtlasRenderRequest) -> Result<Self, AtlasError> {
        let e = request.extent;
        let size = [request.width_px, request.height_px];
        if size[0] > crate::request::PREVIEW_MAX_WIDTH * 4
            || size[1] > crate::request::PREVIEW_MAX_HEIGHT * 4
        {
            return Err(AtlasError::limit(
                "regional PNG dimensions exceed 8192 × 4096 pixels",
            ));
        }
        let west = f64::from(wrap_lon_micro(i64::from(e.west_lon_micro))) / 360_000_000. + 0.5;
        let north = world_y(f64::from(e.north_lat_micro) / 1e6);
        let dx = e.lon_span_micro() as f64 / 360_000_000.;
        let dy = world_y(f64::from(e.south_lat_micro) / 1e6) - north;
        if dy <= 0. {
            return Err(AtlasError::invalid("empty Mercator window"));
        }
        let pixels = [f64::from(size[0]) / dx, f64::from(size[1]) / dy];
        // Use the coarser axis for explicitly unlocked, stretched output.
        let z = ((pixels[0].min(pixels[1]) / f64::from(TILE)).log2().round() as u32)
            .min(TERRAIN_MAX_ZOOM);
        let world = f64::from(TILE << z);
        let mut origin = [west * world, north * world];
        let mut scale = pixels.map(|p| p / world);
        // A microdegree-rounded XYZ boundary can be off by 0.017 px at
        // zoom 12 near the poles. Recover exact one-to-one tile sampling.
        for axis in 0..2 {
            let end = origin[axis] + f64::from(size[axis]) / scale[axis];
            let start = origin[axis].round();
            if (start - origin[axis]).abs() < 0.02
                && (end - start - f64::from(size[axis])).abs() < 0.02
            {
                origin[axis] = start;
                scale[axis] = 1.;
            }
        }
        Ok(Self {
            z,
            world,
            size,
            origin,
            scale,
        })
    }

    fn zoom(&self) -> f64 {
        (self.world * self.scale[0] / f64::from(TILE))
            .log2()
            .clamp(0., f64::from(TERRAIN_MAX_ZOOM))
    }

    fn tiles(&self, axis: usize) -> std::ops::Range<u32> {
        let start = self.origin[axis];
        let end = start + f64::from(self.size[axis]) / self.scale[axis];
        (start / f64::from(TILE)).floor() as u32..(end / f64::from(TILE)).ceil() as u32
    }

    // Partition the destination by pixel centre, even at fractional zoom.
    fn edge(&self, axis: usize, tile: u32) -> u32 {
        let x = (f64::from(tile * TILE) - self.origin[axis]) * self.scale[axis];
        ((x - 0.5).ceil() as u32).min(self.size[axis])
    }

    fn project(&self, [lon, lat]: [f64; 2], near_x: f64) -> [f64; 2] {
        let x = (lon / 360. + 0.5) * self.world;
        let wrapped = x + ((near_x - x) / self.world).round() * self.world;
        [
            (wrapped - self.origin[0]) * self.scale[0],
            (world_y(lat) * self.world - self.origin[1]) * self.scale[1],
        ]
    }
}

fn prepare(
    source: &[u8],
    identity: &[u8],
    forcing: Option<HistoricalForcingParameters>,
    offset: i64,
    progress: &mut dyn AtlasProgress,
) -> Result<(AtlasTerrain, TerrainVectors), AtlasError> {
    let decoded = crate::decode_atlas_source(source, progress)?;
    let epoch = daena_physical::history::normalize_epoch_offset(offset)
        .map_err(crate::atlas_physical_error)?;
    let mut sink = crate::PhysicalSink {
        inner: Arc::new(Mutex::new(progress)),
        phase: AtlasPhase::DerivingEpoch,
    };
    let surface = if epoch == 0 {
        decoded.derive_tool_surface_present(&mut sink)
    } else {
        let forcing = forcing
            .unwrap_or_else(|| HistoricalForcingParameters::default_for_seed(decoded.seed()));
        let solved = daena_physical::history::solve_epoch(&decoded, forcing, epoch, &sink)
            .map_err(crate::atlas_physical_error)?;
        decoded.derive_tool_surface_epoch(
            solved.sea_level_mm,
            f64::from(solved.temperature_offset_centi_c) / 100.,
            &mut sink,
        )
    }
    .map_err(crate::atlas_physical_error)?;
    drop(sink);
    drop(decoded);
    progress.check_cancelled()?;
    let terrain = AtlasTerrain::new(Arc::new(surface), identity);
    let vectors = TerrainVectors::new(&terrain);
    Ok((terrain, vectors))
}

pub(crate) fn render(
    request: &AtlasRenderRequest,
    source: &[u8],
    identity: &[u8],
    forcing: Option<HistoricalForcingParameters>,
    cached: Option<(&AtlasTerrain, &TerrainVectors)>,
    overlays: &[AuthoredFeature],
    progress: &mut dyn AtlasProgress,
) -> Result<(Vec<u8>, u32), AtlasError> {
    let view = View::new(request)?;
    progress.report(AtlasPhase::Validating, 1, 1)?;
    let built;
    let (terrain, vectors) = if let Some(pair) = cached {
        pair
    } else {
        built = prepare(source, identity, forcing, request.offset_years, progress)?;
        (&built.0, &built.1)
    };
    let mut output = Pixmap::new(request.width_px, request.height_px)
        .ok_or_else(|| AtlasError::limit("invalid regional PNG dimensions"))?;
    let total = (view.tiles(0).len() * view.tiles(1).len()) as u32;
    let mut completed = 0;
    for y in view.tiles(1) {
        for x in view.tiles(0) {
            progress.check_cancelled()?;
            let left = view.edge(0, x);
            let top = view.edge(1, y);
            let w = view.edge(0, x + 1) - left;
            let h = view.edge(1, y + 1) - top;
            if w == 0 || h == 0 {
                completed += 1;
                continue;
            }
            let mut tile =
                Pixmap::new(w, h).ok_or_else(|| AtlasError::limit("invalid regional tile"))?;
            let tx = x % (1 << view.z);
            let ty = y.min((1 << view.z) - 1);
            let region = TileRegion {
                view: &view,
                x,
                y,
                tx,
                ty,
                left,
                top,
            };
            region.paint_base(&mut tile, terrain);
            region.paint_paths(&mut tile, terrain, vectors, request, progress)?;
            for (row, pixels) in tile.data().chunks_exact(w as usize * 4).enumerate() {
                let start = ((top as usize + row) * request.width_px as usize + left as usize) * 4;
                output.data_mut()[start..start + pixels.len()].copy_from_slice(pixels);
            }
            completed += 1;
            progress.report(AtlasPhase::Rendering, completed, total)?;
        }
    }
    if request.layer_enabled("graticule") {
        graticule(&mut output, &view);
    }
    for feature in overlays {
        progress.check_cancelled()?;
        if request.layer_enabled(&feature.layer_id) {
            authored(&mut output, &view, feature);
        }
    }
    Ok((output.take(), view.z))
}

// x is unwrapped in output space. tx wraps into the source tile grid.
struct TileRegion<'a> {
    view: &'a View,
    x: u32,
    y: u32,
    tx: u32,
    ty: u32,
    left: u32,
    top: u32,
}

impl TileRegion<'_> {
    fn paint_base(&self, tile: &mut Pixmap, terrain: &AtlasTerrain) {
        let Self {
            view,
            x,
            y,
            tx,
            ty,
            left,
            top,
        } = *self;
        let (w, h) = (tile.width(), tile.height());
        // The extra pixel on each side keeps bilinear interpolation
        // continuous across tile boundaries, including the antimeridian.
        let base = imagery::render_window(
            terrain,
            view.z,
            [(tx * TILE) as i32 - 1, (ty * TILE) as i32 - 1],
            TILE + 2,
            TILE + 2,
            1,
        );
        let samples = |axis: usize, start: u32, count: u32, index: u32| {
            (start..start + count)
                .map(|pixel| {
                    let coord = view.origin[axis] + (f64::from(pixel) + 0.5) / view.scale[axis]
                        - f64::from(index * TILE)
                        + 0.5;
                    (coord.floor() as usize, coord.fract())
                })
                .collect::<Vec<_>>()
        };
        let xs = samples(0, left, w, x);
        let ys = samples(1, top, h, y);
        let stride = (TILE + 2) as usize * 4;
        for (row, &(sy, fy)) in tile.data_mut().chunks_exact_mut(w as usize * 4).zip(&ys) {
            for (pixel, &(sx, fx)) in row.chunks_exact_mut(4).zip(&xs) {
                for (c, channel) in pixel[..3].iter_mut().enumerate() {
                    let i = sy * stride + sx * 4 + c;
                    let mix =
                        |i: usize| f64::from(base[i]) * (1. - fx) + f64::from(base[i + 4]) * fx;
                    *channel = (mix(i) * (1. - fy) + mix(i + stride) * fy).round() as u8;
                }
                pixel[3] = 255;
            }
        }
    }

    fn paint_paths(
        &self,
        tile: &mut Pixmap,
        terrain: &AtlasTerrain,
        vectors: &TerrainVectors,
        request: &AtlasRenderRequest,
        progress: &dyn AtlasProgress,
    ) -> Result<(), AtlasError> {
        let Self {
            view,
            x,
            tx,
            ty,
            left,
            top,
            ..
        } = *self;
        for (role, layer) in [
            ("contours", Layer::Contours),
            ("lakes", Layer::Lakes),
            ("coastlines", Layer::Coastline),
            ("streams", Layer::Streams),
            ("rivers", Layer::Rivers),
        ] {
            if !request.layer_enabled(role) || (layer == Layer::Streams && view.zoom() <= 7.99) {
                continue;
            }
            progress.check_cancelled()?;
            let lines = draw_tile(terrain, vectors, layer, view.z, tx, ty)?;
            for line in lines {
                let mut path = PathBuilder::new();
                for (i, &point) in line.ring.iter().enumerate() {
                    let [px, py] = view.project(point, f64::from(x * TILE) + 128.);
                    let (px, py) = ((px - f64::from(left)) as f32, (py - f64::from(top)) as f32);
                    if i == 0 {
                        path.move_to(px, py);
                    } else {
                        path.line_to(px, py);
                    }
                }
                if let Some(path) = path.finish() {
                    let (color, width) = line_style(layer, &line.props, line.ring[0][1], view);
                    stroke(tile, &path, color, width);
                }
            }
        }

        Ok(())
    }
}

// Studio's style functions in terrain-vectors.ts use CSS pixels at scale 1.
fn line_style(layer: Layer, props: &Props, latitude: f64, view: &View) -> ([u8; 4], f32) {
    let zoom = view.zoom();
    let order_fraction = |order: u16| ((f64::from(order) - 1.) / 4.).clamp(0., 1.);
    match props {
        Props::River {
            order,
            channel_width_m,
            ..
        } => {
            let major = 1. + 2. * ((zoom - 5.) / 7.).clamp(0., 1.);
            let width = 0.35 + order_fraction(*order) * (major - 0.35);
            let resolution = 40_075_016.685_578_49 / (view.world * view.scale[0]);
            let channel = channel_width_m / (resolution * latitude.to_radians().cos().max(1e-6));
            ([46, 88, 104, 255], width.max(channel) as f32)
        }
        Props::Stream { order, .. } => {
            let width = (0.5 + order_fraction(*order) * 0.7) * (1. + 0.06 * (zoom - 8.).max(0.));
            ([46, 88, 104, 179], width as f32)
        }
        Props::Contour { index, .. } => ([110, 80, 50, 140], if *index { 1.25 } else { 0.7 }),
        Props::Empty if layer == Layer::Lakes => ([58, 111, 150, 255], 1.),
        Props::Empty => ([28, 36, 42, 255], 1.),
    }
}

fn paint([r, g, b, a]: [u8; 4]) -> Paint<'static> {
    let mut paint = Paint::default();
    paint.set_color_rgba8(r, g, b, a);
    paint
}

fn stroke(output: &mut Pixmap, path: &tiny_skia::Path, color: [u8; 4], width: f32) {
    if width <= 0. || color[3] == 0 {
        return;
    }
    let stroke = Stroke {
        width,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..Stroke::default()
    };
    output.stroke_path(path, &paint(color), &stroke, Transform::identity(), None);
}

fn graticule(output: &mut Pixmap, view: &View) {
    // OpenLayers' default target spacing is 100 pixels.
    let target = 100. / (view.world * view.scale[0]);
    let Some(step) = [
        90.,
        45.,
        30.,
        20.,
        10.,
        5.,
        2.,
        1.,
        30. / 60.,
        20. / 60.,
        10. / 60.,
        5. / 60.,
        2. / 60.,
        1. / 60.,
        30. / 3600.,
        20. / 3600.,
        10. / 3600.,
        5. / 3600.,
        2. / 3600.,
        1. / 3600.,
    ]
    .into_iter()
    .take_while(|interval: &f64| {
        let dy = world_y(-interval / 2.) - world_y(interval / 2.);
        (interval / 360.).hypot(dy) > target
    })
    .last() else {
        return;
    };
    let mut path = PathBuilder::new();
    let west = view.origin[0] / view.world * 360. - 180.;
    let east = west + f64::from(view.size[0]) * 360. / (view.world * view.scale[0]);
    for i in (west / step).ceil() as i32..=(east / step).floor() as i32 {
        let x = (((f64::from(i) * step + 180.) / 360. * view.world - view.origin[0])
            * view.scale[0]) as f32;
        path.move_to(x, 0.);
        path.line_to(x, output.height() as f32);
    }
    let limit = (85.051129 / step).floor() as i32;
    for i in -limit..=limit {
        let y =
            ((world_y(f64::from(i) * step) * view.world - view.origin[1]) * view.scale[1]) as f32;
        if (0.0..=output.height() as f32).contains(&y) {
            path.move_to(0., y);
            path.line_to(output.width() as f32, y);
        }
    }
    if let Some(path) = path.finish() {
        stroke(output, &path, [80, 88, 96, 140], 1.);
    }
}

fn authored(output: &mut Pixmap, view: &View, feature: &AuthoredFeature) {
    let Some(first) = feature.path.first() else {
        return;
    };
    let style = feature.paint.as_ref();
    let [r, g, b] = feature.fill.unwrap_or([143, 111, 209]);
    let fill = [r, g, b, style.map_or(89, |p| p.fill_alpha)];
    let [r, g, b] = style.map_or([94, 72, 147], |p| p.stroke);
    let outline = [r, g, b, style.map_or(255, |p| p.stroke_alpha)];
    let width = style.map_or(1.5, |p| p.stroke_width_milli as f32 / 1000.);
    let centre = view.origin[0] + f64::from(view.size[0]) / (2. * view.scale[0]);
    let project = |p: [i32; 2], near| view.project(p.map(|v| f64::from(v) / 1e6), near);
    let [x, y] = project(*first, centre);
    let mut path = PathBuilder::new();
    let point = feature.path.len() == 1;
    if point {
        path.push_circle(x as f32, y as f32, 3.);
    } else {
        let mut add_ring = |ring: &[[i32; 2]]| {
            let mut near = view.origin[0] + x / view.scale[0];
            for (i, &p) in ring.iter().enumerate() {
                let [x, y] = project(p, near);
                near = view.origin[0] + x / view.scale[0];
                if i == 0 {
                    path.move_to(x as f32, y as f32);
                } else {
                    path.line_to(x as f32, y as f32);
                }
            }
            if feature.closed {
                path.close();
            }
        };
        add_ring(&feature.path);
        if let Some(style) = style {
            for hole in &style.holes {
                add_ring(hole);
            }
        }
    }
    let Some(path) = path.finish() else { return };
    // A wide crop can intersect the same unwrapped ring at opposite edges.
    // Translate the entire path, including its holes, as a single unit.
    let world = (view.world * view.scale[0]) as f32;
    let bounds = path.bounds();
    let margin = width * 0.5 + 1.;
    for shift in [0., -world, world] {
        if bounds.right() + shift < -margin
            || bounds.left() + shift > output.width() as f32 + margin
        {
            continue;
        }
        let shifted;
        let path = if shift == 0. {
            &path
        } else {
            let Some(copy) = path.clone().transform(Transform::from_translate(shift, 0.)) else {
                continue;
            };
            shifted = copy;
            &shifted
        };
        if feature.closed || point {
            output.fill_path(
                path,
                &paint(fill),
                FillRule::EvenOdd,
                Transform::identity(),
                None,
            );
        }
        stroke(output, path, outline, width);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::request::TERRAIN_SELECTION_VERSION;
    use crate::studio::{current_view_export_height, xyz_extent};
    use crate::terrain::{
        render_terrain_tile_png, render_terrain_vector_tile, terrain_fixture, TerrainStyle,
    };
    use crate::{encode, projection::AtlasProjection, style::IMAGERY_STYLE_ID, NoopProgress};

    fn tile_request(z: u32, x: u32, y: u32) -> AtlasRenderRequest {
        let mut request = AtlasRenderRequest::spike_png(256, 128).unwrap();
        request.schema_version = TERRAIN_SELECTION_VERSION;
        request.style_id = IMAGERY_STYLE_ID.into();
        request.projection = AtlasProjection::WebMercator;
        request.extent = xyz_extent(z, x, y).unwrap();
        request.height_px = current_view_export_height(request.extent, 256);
        request.active_layer_ids.clear();
        request.normalize().unwrap()
    }

    #[test]
    fn regional_pixels_match_studio_imagery_and_visible_vector_paths() {
        let terrain = terrain_fixture();
        let vectors = TerrainVectors::new(terrain);
        // Seed 831429, n=64. The river ends at water cell 4105; the wet
        // depression has minimum cell 6475. The stream crosses cell 4098.
        for (z, x, y, role, layer) in [
            (2, 0, 2, "coastlines", Layer::Coastline),
            (8, 31, 145, "rivers", Layer::Rivers),
            (7, 125, 74, "lakes", Layer::Lakes),
            (9, 265, 294, "contours", Layer::Contours),
            (10, 126, 609, "streams", Layer::Streams),
        ] {
            let mut r = tile_request(z, x, y);
            let export = |request: &AtlasRenderRequest| {
                let (rgba, zoom) = render(
                    request,
                    &[],
                    b"",
                    None,
                    Some((terrain, &vectors)),
                    &[],
                    &mut NoopProgress,
                )
                .unwrap();
                assert_eq!(zoom, z);
                rgba
            };
            let tile = render_terrain_tile_png(terrain, TerrainStyle::Imagery, z, x, y, 1).unwrap();
            let base = encode::decode_png(&tile).unwrap().rgba;
            assert_eq!(r.height_px, 256);
            let hidden = export(&r);
            assert!(hidden == base, "base at {role} must be identical to Studio");
            r.active_layer_ids.push(role.into());
            let visible = export(&r);
            assert!(visible != base, "missing {role}");

            // Independently project the public Studio GeoJSON and verify
            // that its line actually lands on the changed output pixels.
            let bytes = render_terrain_vector_tile(terrain, &vectors, layer, z, x, y).unwrap();
            let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
            let features = json["features"].as_array().unwrap();
            assert!(!features.is_empty());
            let mut checked = 0;
            for feature in features {
                for p in feature["geometry"]["coordinates"].as_array().unwrap() {
                    let world = f64::from(256u32 << z);
                    let px =
                        ((p[0].as_f64().unwrap() + 180.) / 360. * world) as i32 - (x * 256) as i32;
                    let py = (world_y(p[1].as_f64().unwrap()) * world) as i32 - (y * 256) as i32;
                    if !(1..255).contains(&px) || !(1..255).contains(&py) {
                        continue;
                    }
                    let on_path = (py - 1..=py + 1).any(|row| {
                        (px - 1..=px + 1).any(|col| {
                            let i = (row * 256 + col) as usize * 4;
                            visible[i..i + 3] != base[i..i + 3]
                        })
                    });
                    assert!(on_path, "{role} missed Studio vertex at ({px}, {py})");
                    checked += 1;
                }
            }
            assert!(checked > 0, "{role} fixture has no interior vertices");
            if layer == Layer::Streams {
                r.active_layer_ids.clear();
                assert!(export(&r) == base, "hidden stream left ink");
            }
        }
    }

    #[test]
    fn graticule_and_authored_holes_cross_the_dateline_without_a_join() {
        let mut r = tile_request(8, 255, 127);
        r.extent.east_lon_micro = xyz_extent(8, 0, 127).unwrap().east_lon_micro;
        r.width_px = 512;
        let v = View::new(&r).unwrap();
        let mut output = Pixmap::new(512, 256).unwrap();
        graticule(&mut output, &v);
        let background = output.clone();
        assert!(background.data().iter().any(|&c| c != 0));
        let rect = |w, e, s, n| vec![[w, s], [e, s], [e, n], [w, n], [w, s]];
        let feature = AuthoredFeature {
            id: "island".into(),
            layer_id: "borders".into(),
            kind: "vector".into(),
            label: None,
            path: rect(179_000_000, -179_000_000, 100_000, 1_200_000),
            fill: Some([250, 50, 120]),
            closed: true,
            paint: Some(crate::overlay::AuthoredPaint {
                stroke: [50, 50, 50],
                stroke_width_milli: 1500,
                stroke_alpha: 255,
                fill_alpha: 255,
                holes: vec![rect(179_800_000, -179_800_000, 500_000, 900_000)],
            }),
        };
        authored(&mut output, &v, &feature);
        for x in [255, 256] {
            assert_eq!(output.pixel(x, 128), background.pixel(x, 128));
            assert_eq!(output.pixel(x, 60).unwrap().red(), 250);
        }
        let mut wide = r;
        wide.extent.west_lon_micro = -179_500_000;
        wide.extent.east_lon_micro = 179_500_000;
        wide.extent.south_lat_micro = -45_000_000;
        wide.extent.north_lat_micro = 45_000_000;
        wide.width_px = 1024;
        let mut edges = Pixmap::new(1024, 256).unwrap();
        let mut island = feature;
        island.path = rect(175_000_000, -175_000_000, -10_000_000, 10_000_000);
        authored(&mut edges, &View::new(&wide).unwrap(), &island);
        for x in [0, 1023] {
            assert_eq!(edges.pixel(x, 128).unwrap().red(), 250);
        }
        assert_eq!(edges.pixel(512, 128).unwrap().alpha(), 0);
        let mut polar = tile_request(12, 0, 0);
        polar.width_px = 512;
        polar.height_px = 512;
        assert_eq!(View::new(&polar).unwrap().z, 12);
    }

    #[test]
    fn regional_wrap_matches_both_sides_of_the_dateline() {
        let terrain = terrain_fixture();
        let vectors = TerrainVectors::new(terrain);
        let mut r = tile_request(8, 255, 113);
        r.extent.east_lon_micro = xyz_extent(8, 0, 113).unwrap().east_lon_micro;
        r.width_px = 512;
        let (image, z) = render(
            &r,
            &[],
            b"",
            None,
            Some((terrain, &vectors)),
            &[],
            &mut NoopProgress,
        )
        .unwrap();
        assert_eq!(z, 8);
        let expected =
            imagery::render_imagery_pixels(terrain, 8, 255 * 256, 113 * 256, 512, 256, 1);
        assert!(image == expected);
        let flag = crate::CancelFlag::default();
        flag.cancel();
        let error = render(
            &r,
            &[],
            b"",
            None,
            Some((terrain, &vectors)),
            &[],
            &mut crate::FlagProgress { flag: &flag },
        )
        .unwrap_err();
        assert_eq!(error.code, crate::CODE_RENDER_CANCELLED);
    }
}
