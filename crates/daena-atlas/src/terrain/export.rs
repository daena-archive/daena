//! Terrain prints share Studio's sampler and project vector geometry onto the output grid.
//! Composite each tile into its own output rectangle so its halo never paints
//! a neighbouring tile twice. Graticule and authored paths are drawn once.
use std::sync::{Arc, Mutex};

use daena_physical::history::HistoricalForcingParameters;
use tiny_skia::{FillRule, LineCap, LineJoin, Paint, PathBuilder, Pixmap, Stroke, Transform};

use super::vectors::{draw_tile, Props, WEB_MERCATOR_CIRCUMFERENCE};
use super::{imagery, AtlasTerrain, TerrainVectorLayer as Layer, TerrainVectors, TERRAIN_MAX_ZOOM};
use crate::overlay::AuthoredFeature;
use crate::print::Print;
use crate::projection::wrap_lon_micro;
use crate::request::AtlasRenderRequest;
use crate::{AtlasError, AtlasPhase, AtlasProgress};

const TILE: u32 = 256;

#[cfg(test)]
fn world_y(lat: f64) -> f64 {
    (0.5 - lat.clamp(-85.051129, 85.051129).to_radians().tan().asinh() / std::f64::consts::TAU)
        .clamp(0., 1.)
}

struct View {
    projection: crate::projection::AtlasProjection,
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
                "terrain print dimensions exceed 8192 × 4096 pixels",
            ));
        }
        let west = f64::from(wrap_lon_micro(i64::from(e.west_lon_micro))) / 360_000_000. + 0.5;
        let north = request
            .projection
            .y_fraction(f64::from(e.north_lat_micro) / 1e6);
        let dx = e.lon_span_micro() as f64 / 360_000_000.;
        let dy = request
            .projection
            .y_fraction(f64::from(e.south_lat_micro) / 1e6)
            - north;
        if dy <= 0. {
            return Err(AtlasError::invalid("empty projected window"));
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
            projection: request.projection,
            z,
            world,
            size,
            origin,
            scale,
        })
    }

    fn aligned(&self) -> bool {
        self.scale == [1., 1.] && self.origin.iter().all(|v| v.fract() == 0.)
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

    fn project_x(&self, lon: f64, near_x: f64) -> f64 {
        let x = (lon / 360. + 0.5) * self.world;
        // At zoom zero ±180° are both half a world from the tile
        // centre. Preserve the side selected by the dateline split.
        let wrapped = if (near_x - x).abs() <= 0.5 * self.world {
            x
        } else {
            x + ((near_x - x) / self.world).round() * self.world
        };
        (wrapped - self.origin[0]) * self.scale[0]
    }
    fn project(&self, [lon, lat]: [f64; 2], near_x: f64) -> [f64; 2] {
        [
            self.project_x(lon, near_x),
            (self.projection.y_fraction(lat) * self.world - self.origin[1]) * self.scale[1],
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

#[cfg(test)]
pub(crate) fn render(
    request: &AtlasRenderRequest,
    source: &[u8],
    identity: &[u8],
    forcing: Option<HistoricalForcingParameters>,
    cached: Option<(&AtlasTerrain, &TerrainVectors)>,
    overlays: &[AuthoredFeature],
    progress: &mut dyn AtlasProgress,
) -> Result<(Vec<u8>, u32), AtlasError> {
    let mut provenance =
        crate::provenance::AtlasRenderProvenanceV1::for_request(request, identity, "", "");
    let rgba = render_print(
        request,
        source,
        identity,
        forcing,
        cached,
        overlays,
        progress,
        &mut Print::default(),
        &mut provenance,
    )?;
    Ok((rgba, provenance.terrain_zoom.unwrap()))
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn render_print(
    request: &AtlasRenderRequest,
    source: &[u8],
    identity: &[u8],
    forcing: Option<HistoricalForcingParameters>,
    cached: Option<(&AtlasTerrain, &TerrainVectors)>,
    overlays: &[AuthoredFeature],
    progress: &mut dyn AtlasProgress,
    print: &mut Print,
    provenance: &mut crate::provenance::AtlasRenderProvenanceV1,
) -> Result<Vec<u8>, AtlasError> {
    let view = View::new(request)?;
    progress.report(AtlasPhase::Validating, 1, 1)?;
    let built;
    let (terrain, vectors) = if let Some(pair) = cached {
        pair
    } else {
        built = prepare(source, identity, forcing, request.offset_years, progress)?;
        (&built.0, &built.1)
    };
    let mut terrain = terrain
        .for_month(request.season_month)
        .with_layers(&request.active_layer_ids);
    terrain.projection = request.projection;
    let terrain = &terrain;
    let style = super::terrain_style_for(&request.style_id)
        .ok_or_else(|| AtlasError::invalid("unknown terrain style"))?;
    let palette = super::tile::relief_style(style)?;
    let mut output = Pixmap::new(request.width_px, request.height_px)
        .ok_or_else(|| AtlasError::limit("invalid terrain print dimensions"))?;
    provenance.terrain_zoom = Some(view.z);
    // Vector documents need a clean background and a flattened preview.
    // Encode between passes to avoid holding two full-size framebuffers.
    let passes = if print.vector() { 2 } else { 1 };
    let total = (view.tiles(0).len() * view.tiles(1).len()) as u32 * passes;
    let mut completed = 0;
    for pass in 0..passes {
        if pass == 1 {
            print.background = match request.format {
                crate::request::AtlasFormat::Svg => crate::encode::encode_png(
                    request,
                    output.data(),
                    provenance,
                    &mut crate::NoopProgress,
                )?,
                crate::request::AtlasFormat::Pdf => {
                    crate::encode::compress_rgb(output.data(), progress)?
                }
                _ => unreachable!(),
            };
        }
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
                    Pixmap::new(w, h).ok_or_else(|| AtlasError::limit("invalid print tile"))?;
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
                if pass == 0 {
                    region.paint_base(&mut tile, terrain, style, palette);
                } else {
                    for (row, pixels) in
                        tile.data_mut().chunks_exact_mut(w as usize * 4).enumerate()
                    {
                        let start =
                            ((top as usize + row) * request.width_px as usize + left as usize) * 4;
                        pixels.copy_from_slice(&output.data()[start..start + pixels.len()]);
                    }
                }
                if pass + 1 == passes {
                    region.paint_paths(&mut tile, terrain, vectors, request, progress, print)?;
                }
                for (row, pixels) in tile.data().chunks_exact(w as usize * 4).enumerate() {
                    let start =
                        ((top as usize + row) * request.width_px as usize + left as usize) * 4;
                    output.data_mut()[start..start + pixels.len()].copy_from_slice(pixels);
                }
                completed += 1;
                progress.report(AtlasPhase::Rendering, completed, total)?;
            }
        }
    }
    if request.layer_enabled("graticule") {
        graticule(&mut output, &view, print);
    }
    for feature in overlays {
        progress.check_cancelled()?;
        if feature.kind != "map-label" && request.layer_enabled(&feature.layer_id) {
            authored(&mut output, &view, feature, print);
        }
    }
    if request.layer_enabled("labels") {
        labels(&mut output, &view, overlays, request, print, terrain);
    }
    Ok(output.take())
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
    fn paint_base(
        &self,
        tile: &mut Pixmap,
        terrain: &AtlasTerrain,
        style: super::TerrainStyle,
        palette: &crate::style::AtlasStyle,
    ) {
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
        if let Some(theme) = style.theme() {
            // Sample the actual output pixel centres. Blending already
            // coloured neighbours would invent classes at every contact.
            let origin = [
                view.origin[0] + f64::from(left) / view.scale[0],
                view.origin[1] + f64::from(top) / view.scale[1],
            ];
            super::thematic::paint(
                terrain,
                theme,
                view.z,
                origin,
                view.scale,
                w as usize,
                tile.data_mut(),
            );
            return;
        }
        // Aligned output can copy the rendered window directly. The sampler
        // already evaluates a halo for slope, even at a crop boundary.
        if view.aligned() {
            let origin = [
                (view.origin[0] as u32 + left) % (TILE << view.z),
                view.origin[1] as u32 + top,
            ]
            .map(|v| v as i32);
            let base = if style == super::TerrainStyle::Imagery {
                imagery::render_window(terrain, view.z, origin, w, h, 1)
            } else {
                super::render::render_window(terrain, palette, view.z, origin, w, h, 1)
            };
            tile.data_mut().copy_from_slice(&base);
            return;
        }
        // The extra pixel on each side keeps bilinear interpolation
        // continuous across tile boundaries, including the antimeridian.
        let origin = [(tx * TILE) as i32 - 1, (ty * TILE) as i32 - 1];
        let base = if style == super::TerrainStyle::Imagery {
            imagery::render_window(terrain, view.z, origin, TILE + 2, TILE + 2, 1)
        } else {
            super::render::render_window(terrain, palette, view.z, origin, TILE + 2, TILE + 2, 1)
        };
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
            for (pixel, &(sx, fx)) in row.as_chunks_mut::<4>().0.iter_mut().zip(&xs) {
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
        print: &mut Print,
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
        // Stroke in full tile coordinates before cropping. Clipping a curve
        // to the sheet first changes antialiasing and can lose an edge pixel.
        let aligned = view.aligned() && (tile.width() < TILE || tile.height() < TILE);
        let (left, top) = if aligned {
            (
                (x * TILE) as i32 - view.origin[0] as i32,
                (self.y * TILE) as i32 - view.origin[1] as i32,
            )
        } else {
            (left as i32, top as i32)
        };
        let dx = self.left as i32 - left;
        let dy = self.top as i32 - top;
        let mut padded = if aligned {
            Some(Pixmap::new(TILE, TILE).ok_or_else(|| AtlasError::limit("invalid print tile"))?)
        } else {
            None
        };
        let sheet = tile;
        let tile = if let Some(buffer) = padded.as_mut() {
            buffer.draw_pixmap(
                dx,
                dy,
                sheet.as_ref(),
                &Default::default(),
                Transform::identity(),
                None,
            );
            buffer
        } else {
            &mut *sheet
        };
        print.begin_tile(left, top, tile.width(), tile.height());
        for (role, layer) in [
            ("contours", Layer::Contours),
            ("lakes", Layer::Lakes),
            ("coastlines", Layer::Coastline),
            ("streams", Layer::Streams),
            ("rivers", Layer::Rivers),
            ("ice-edge", Layer::IceEdge),
            ("ocean-currents", Layer::Currents),
            ("wind", Layer::Wind),
        ] {
            if !request.layer_enabled(role) || (layer == Layer::Streams && view.zoom() <= 7.99) {
                continue;
            }
            progress.check_cancelled()?;
            let lines = draw_tile(terrain, vectors, layer, view.z, tx, ty)?;
            // All shallow margins first. Painting each channel's interior
            // last keeps round caps from creating bars across junctions.
            let mut interiors = Vec::new();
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
                    let (color, width) = line_style(layer, &line.props, view);
                    if let Props::River { channel, .. } = line.props {
                        let bank = channel.map_or(1., |c| c.bank_fraction);
                        let margin =
                            (width - 3.).clamp(0., 1.) * (width * 0.12).clamp(0.75, 3.) * bank;
                        if margin > 0. {
                            stroke(print, tile, &path, [81, 135, 144, 255], width);
                        }
                        if width > 3. {
                            interiors.push((path, color, width - 2. * margin));
                            continue;
                        }
                    }
                    stroke(print, tile, &path, color, width);
                }
            }
            for (path, color, width) in interiors {
                stroke(print, tile, &path, color, width);
            }
        }
        print.end_tile();
        if let Some(buffer) = padded {
            sheet.draw_pixmap(
                -dx,
                -dy,
                buffer.as_ref(),
                &Default::default(),
                Transform::identity(),
                None,
            );
        }
        Ok(())
    }
}

// Studio's style functions in terrain-vectors.ts use CSS pixels at scale 1.
fn line_style(layer: Layer, props: &Props, view: &View) -> ([u8; 4], f32) {
    let zoom = view.zoom();
    let order_fraction = |order: u16| ((f64::from(order) - 1.) / 4.).clamp(0., 1.);
    match props {
        Props::River { order, channel, .. } => {
            let u = ((zoom - 5.) / 4.).clamp(0., 1.);
            let detail = ((zoom - 9.) / 2.).clamp(0., 1.);
            let width =
                (0.35 + order_fraction(*order) * (0.65 + u)) * (1. - detail) + 0.85 * detail;
            let resolution = WEB_MERCATOR_CIRCUMFERENCE / (view.world * view.scale[0]);
            let Some(channel) = channel else {
                return ([46, 88, 104, 255], width as f32);
            };
            let source = channel.source;
            let mean_depth_m = channel.mean_depth_m;
            let channel = channel.projected_width_m / resolution;
            let depth = mean_depth_m / (mean_depth_m + 3.);
            let color = if channel < 1. {
                [46, 88, 104, 255]
            } else {
                [
                    (60. - 34. * depth).round() as u8,
                    (120. - 54. * depth).round() as u8,
                    (138. - 51. * depth).round() as u8,
                    255,
                ]
            };
            let color = match source {
                Some(crate::overlay::ChannelSource::LakeOutlet) => [26, 132, 156, 255],
                Some(crate::overlay::ChannelSource::GlacierMelt) => [72, 190, 207, 255],
                None => color,
            };
            (color, width.max(channel) as f32)
        }
        Props::Stream {
            order,
            glacier_melt,
            ..
        } => {
            let width = (0.5 + order_fraction(*order) * 0.7) * (1. + 0.06 * (zoom - 8.).max(0.));
            (
                if *glacier_melt {
                    [72, 190, 207, 179]
                } else {
                    [46, 88, 104, 179]
                },
                width as f32,
            )
        }
        Props::Contour { index, .. } => ([110, 80, 50, 140], if *index { 1.25 } else { 0.7 }),
        Props::Empty if layer == Layer::IceEdge => ([26, 155, 189, 255], 1.5),
        Props::Flow { width_tenths } => {
            let color = if layer == Layer::Currents {
                [211, 246, 255, 255]
            } else {
                [237, 174, 76, 255]
            };
            (color, f32::from(*width_tenths) / 10.)
        }
        Props::Empty if layer == Layer::Lakes => ([58, 111, 150, 255], 1.),
        Props::Empty => ([28, 36, 42, 255], 1.),
    }
}

fn paint([r, g, b, a]: [u8; 4]) -> Paint<'static> {
    let mut paint = Paint::default();
    paint.set_color_rgba8(r, g, b, a);
    paint
}

fn stroke(
    print: &mut Print,
    output: &mut Pixmap,
    path: &tiny_skia::Path,
    color: [u8; 4],
    width: f32,
) {
    if width <= 0. || color[3] == 0 {
        return;
    }
    print.path(path, color, Some(width));
    let stroke = Stroke {
        width,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..Stroke::default()
    };
    output.stroke_path(path, &paint(color), &stroke, Transform::identity(), None);
}

fn graticule(output: &mut Pixmap, view: &View, print: &mut Print) {
    // OpenLayers' default target spacing is 100 pixels.
    let target = 100. / (view.world * view.scale[0]);
    let step = [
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
        let dy =
            view.projection.y_fraction(-interval / 2.) - view.projection.y_fraction(interval / 2.);
        (interval / 360.).hypot(dy) > target
    })
    .last()
    .unwrap_or(90.);
    let mut path = PathBuilder::new();
    let west = view.origin[0] / view.world * 360. - 180.;
    let east = west + f64::from(view.size[0]) * 360. / (view.world * view.scale[0]);
    for i in (west / step).ceil() as i32..=(east / step).floor() as i32 {
        let x = (((f64::from(i) * step + 180.) / 360. * view.world - view.origin[0])
            * view.scale[0]) as f32;
        path.move_to(x, 0.);
        path.line_to(x, output.height() as f32);
    }
    let limit = (view.projection.latitude(0., 1.).to_degrees() / step).floor() as i32;
    for i in -limit..=limit {
        let y = ((view.projection.y_fraction(f64::from(i) * step) * view.world - view.origin[1])
            * view.scale[1]) as f32;
        if (0.0..=output.height() as f32).contains(&y) {
            path.move_to(0., y);
            path.line_to(output.width() as f32, y);
        }
    }
    if let Some(path) = path.finish() {
        stroke(print, output, &path, [80, 88, 96, 140], 1.);
    }
}

fn authored(output: &mut Pixmap, view: &View, feature: &AuthoredFeature, print: &mut Print) {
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
    let project = |p: [i32; 2], near| {
        let [lon, lat] = p.map(|v| f64::from(v) / 1e6);
        let x = view.project_x(lon, near);
        [
            x,
            (view.projection.unclipped_y_fraction(lat) * view.world - view.origin[1])
                * view.scale[1],
        ]
    };
    let [x, y] = project(*first, centre);
    let mut path = PathBuilder::new();
    let point = feature.path.len() == 1;
    if point
        && view.projection == crate::projection::AtlasProjection::WebMercator
        && first[1].unsigned_abs() > crate::projection::WEB_MERCATOR_MAX_LAT_MICRO as u32
    {
        return;
    }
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
        if feature.closed {
            if let Some(style) = style {
                for hole in &style.holes {
                    add_ring(hole);
                }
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
            print.path(path, fill, None);
            output.fill_path(
                path,
                &paint(fill),
                FillRule::EvenOdd,
                Transform::identity(),
                None,
            );
        }
        stroke(print, output, path, outline, width);
    }
}

// Lay out once for the full sheet. A multipart feature retains one
// anchor, and its stable id decides ties independently of tile order.
fn labels(
    output: &mut Pixmap,
    view: &View,
    overlays: &[AuthoredFeature],
    request: &AtlasRenderRequest,
    print: &mut Print,
    terrain: &AtlasTerrain,
) {
    let mut ordered: Vec<_> = overlays
        .iter()
        .filter(|f| {
            f.kind != "map-label"
                && request.layer_enabled(&f.layer_id)
                && f.label.is_some()
                && !f.path.is_empty()
        })
        .collect();
    ordered.sort_by_key(|f| (&f.layer_id, &f.id));
    let mut placed = std::collections::BTreeSet::new();
    let mut occupied: Vec<tiny_skia::Rect> = Vec::new();
    let mid = view.origin[0] + f64::from(view.size[0]) / (2. * view.scale[0]);
    let natural = terrain.map_labels(overlays);
    let anchors = ordered
        .into_iter()
        .map(|f| {
            (
                (f.layer_id.as_str(), f.id.as_str()),
                f.label.as_deref().unwrap(),
                f.path[0],
            )
        })
        .chain(
            natural
                .iter()
                .map(|l| (("labels", l.id.as_str()), l.text.as_str(), l.point)),
        );
    for (id, text, anchor) in anchors {
        if occupied.len() == 256 {
            break;
        }
        if !placed.insert(id) {
            continue;
        }
        let text = text.trim();
        if text.is_empty() {
            continue;
        }
        if view.projection == crate::projection::AtlasProjection::WebMercator
            && anchor[1].unsigned_abs() > crate::projection::WEB_MERCATOR_MAX_LAT_MICRO as u32
        {
            continue;
        }
        let [x, y] = view.project(anchor.map(|v| f64::from(v) / 1e6), mid);
        let (x, y) = (x.round() as f32 + 5., y.round() as f32 - 10.);
        let w = (text.chars().take(80).count() * 6) as f32;
        let Some(bounds) = tiny_skia::Rect::from_xywh(x - 2., y - 2., w + 4., 11.) else {
            continue;
        };
        if x < 0.
            || y < 0.
            || x + w > output.width() as f32
            || y + 7. > output.height() as f32
            || occupied.iter().any(|b| b.intersect(&bounds).is_some())
        {
            continue;
        }
        let mut glyphs = PathBuilder::new();
        for (i, ch) in text.chars().take(80).enumerate() {
            for (row, bits) in crate::labels::glyph_for(ch).into_iter().enumerate() {
                for col in 0..5 {
                    if bits & (16 >> col) != 0 {
                        if let Some(rect) = tiny_skia::Rect::from_xywh(
                            x + (i * 6 + col) as f32,
                            y + row as f32,
                            1.,
                            1.,
                        ) {
                            glyphs.push_rect(rect);
                        }
                    }
                }
            }
        }
        if let Some(path) = glyphs.finish() {
            stroke(print, output, &path, [250, 248, 231, 235], 2.);
            let ink = [24, 34, 44, 255];
            print.path(&path, ink, None);
            output.fill_path(
                &path,
                &paint(ink),
                FillRule::EvenOdd,
                Transform::identity(),
                None,
            );
            occupied.push(bounds);
        }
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

    /// Matched before/after captures. Use a separate process per profile
    /// to measure peak RSS without an earlier world's allocations.
    #[test]
    #[ignore = "release Studio and print measurements"]
    fn cartography_profile() {
        use daena_physical::{
            engine::{generate, Settings, WorldPreset},
            planetary::PlanetaryConfiguration,
        };
        use std::time::Instant;
        let n = std::env::var("ATLAS_N").map_or(512, |v| v.parse().unwrap());
        let preset = std::env::var("ATLAS_PRESET").unwrap_or_else(|_| "earthlike".into());
        let offset = std::env::var("ATLAS_EPOCH").map_or(0, |v| v.parse().unwrap());
        let planet = PlanetaryConfiguration::earth_like();
        let source = generate(
            Settings::from_parts(
                831429,
                WorldPreset::parse(&preset).unwrap(),
                n,
                planet.radius_metres,
                0,
                planet,
            ),
            &mut daena_physical::NoopProgress,
        )
        .unwrap()
        .source()
        .to_vec();
        let identity = crate::spike_identity_from_source(&source);
        let start = Instant::now();
        let (t, v) = prepare(&source, &identity, None, offset, &mut NoopProgress).unwrap();
        let other = t.for_month(Some(4.try_into().unwrap()));
        assert!(Arc::ptr_eq(&t.data, &other.data));
        println!(
            "prepare={:.2} surface={} rivers={} vectors={}",
            start.elapsed().as_secs_f64() * 1e3,
            t.surface().heap_bytes(),
            t.river_geometry_bytes(),
            v.storage_bytes()
        );
        let (lon, lat) = t.river_site(None).unwrap_or((0., 0.));
        if std::env::var_os("ATLAS_FLOW").is_some() {
            // A river site alone can return an empty current tile at
            // every close zoom. Include open ocean and both seasons.
            let s = t.surface();
            let site = (0..s.cell_count() as u32).find(|&i| {
                s.ocean(i)
                    && !s.ice(i)
                    && s.direction_of(i)[2].abs() < 0.5
                    && s.ocean_current_ms(s.direction_of(i), None)
                        .is_some_and(|[u, v]| u.hypot(v) > 0.04)
            });
            if let Some(cell) = site {
                let (lat, lon) = s.cell_lat_lon_degrees(cell);
                for z in [0, 1, 2, 5, 8, 10, 12] {
                    let (x, y) = crate::terrain::lon_lat_to_tile(lon, lat, z);
                    for pane in [&t, &other] {
                        let start = Instant::now();
                        let bytes =
                            render_terrain_vector_tile(pane, &v, Layer::Currents, z, x, y).unwrap();
                        println!(
                            "marine {z} {:.3} {}",
                            start.elapsed().as_secs_f64() * 1e3,
                            bytes.len()
                        );
                    }
                }
                // Keep each pane's tiles alive until both have completed.
                // Studio shares terrain and vector geometry across seasons.
                let render_pane = |pane: &AtlasTerrain, scale, z, column, row| {
                    let raster =
                        render_terrain_tile_png(pane, TerrainStyle::Imagery, z, column, row, scale)
                            .unwrap();
                    let layers = [Layer::Wind, Layer::Currents].map(|layer| {
                        let start = Instant::now();
                        let bytes =
                            render_terrain_vector_tile(pane, &v, layer, z, column, row).unwrap();
                        println!(
                            "pane {z} {scale} {} {:.3} {}",
                            layer.id(),
                            start.elapsed().as_secs_f64() * 1e3,
                            bytes.len()
                        );
                        bytes
                    });
                    (raster, layers)
                };
                for z in [2, 5, 8, 10, 12] {
                    let (x, y) = crate::terrain::lon_lat_to_tile(lon, lat, z);
                    let pair = std::thread::scope(|scope| {
                        let first = scope.spawn(|| render_pane(&t, 1, z, x, y));
                        let second = render_pane(&other, 2, z, x, y);
                        (first.join().unwrap(), second)
                    });
                    for (pane, (_, layers)) in [(&t, pair.0), (&other, pair.1)] {
                        for (layer, bytes) in [Layer::Wind, Layer::Currents].into_iter().zip(layers)
                        {
                            assert!(
                                bytes
                                    == render_terrain_vector_tile(pane, &v, layer, z, x, y)
                                        .unwrap()
                            );
                        }
                    }
                }
            }
        }
        for z in [2, 5, 8, 10, 12] {
            let (x, y) = crate::terrain::lon_lat_to_tile(lon, lat, z);
            for col in [x, (x + 1) % (1 << z), 0, (1 << z) - 1] {
                for (pane, scale) in [(&t, 1), (&other, 2)] {
                    let start = Instant::now();
                    let png =
                        render_terrain_tile_png(pane, TerrainStyle::Imagery, z, col, y, scale)
                            .unwrap();
                    println!(
                        "raster {z} {scale} {:.3} {}",
                        start.elapsed().as_secs_f64() * 1e3,
                        png.len()
                    );
                }
                for layer in [
                    Layer::Coastline,
                    Layer::Rivers,
                    Layer::Streams,
                    Layer::Wind,
                    Layer::Currents,
                ] {
                    let start = Instant::now();
                    let bytes = render_terrain_vector_tile(&t, &v, layer, z, col, y).unwrap();
                    println!(
                        "vector {z} {} {:.3} {}",
                        layer.id(),
                        start.elapsed().as_secs_f64() * 1e3,
                        bytes.len()
                    );
                }
            }
        }
        let mut region = tile_request(5, 31, 14);
        region.extent.east_lon_micro = xyz_extent(5, 0, 14).unwrap().east_lon_micro;
        region.width_px = 512;
        let width = std::env::var("ATLAS_PRINT_WIDTH").map_or(512, |s| s.parse().unwrap());
        let mut world = AtlasRenderRequest::spike_png(width, width / 2).unwrap();
        world.style_id = IMAGERY_STYLE_ID.into();
        world.schema_version = TERRAIN_SELECTION_VERSION;
        for (name, mut req) in [("region", region), ("world", world)] {
            req.offset_years = offset;
            req.active_layer_ids = vec!["coastlines".into(), "rivers".into(), "graticule".into()];
            if std::env::var_os("ATLAS_FLOW").is_some() {
                req.active_layer_ids
                    .extend(["wind".into(), "ocean-currents".into()]);
            }
            if width > 512 {
                req.active_layer_ids.push("labels".into());
            }
            for format in [
                crate::request::AtlasFormat::Png,
                crate::request::AtlasFormat::Svg,
                crate::request::AtlasFormat::Pdf,
            ] {
                req.format = format;
                let root = std::env::temp_dir().join(format!(
                    "atlas-profile-{}-{name}-{format:?}",
                    std::process::id()
                ));
                let cache = crate::cache::AtlasDiskCache::open(&root).unwrap();
                for pass in ["cold", "hit"] {
                    let start = Instant::now();
                    let out = crate::render_captured(
                        &source,
                        &identity,
                        &req,
                        None,
                        None,
                        &[],
                        Some(&cache),
                        Some(crate::RenderCapture {
                            content_generation: 1,
                            terrain: Some((&t, &v)),
                        }),
                        &mut NoopProgress,
                    )
                    .unwrap();
                    println!(
                        "print {name} {format:?} {pass} {:.3} {}",
                        start.elapsed().as_secs_f64() * 1e3,
                        out.artifact.len()
                    );
                    if let Ok(dir) = std::env::var("ATLAS_REVIEW_DIR") {
                        std::fs::write(format!("{dir}/{name}.{}", format.as_str()), &out.artifact)
                            .unwrap();
                    }
                }
                drop(cache);
                std::fs::remove_dir_all(root).unwrap();
            }
        }
    }

    fn save_review_tile(path: String, pixels: &[u8]) {
        let file = std::fs::File::create(path).unwrap();
        let mut enc = png::Encoder::new(file, 256, 256);
        enc.set_color(png::ColorType::Rgba);
        enc.write_header()
            .unwrap()
            .write_image_data(pixels)
            .unwrap();
    }

    // ATLAS_DRAINAGE profiles matched native sites even as stream density changes.
    fn drainage_profile(t: &AtlasTerrain, v: &TerrainVectors) {
        use std::time::Instant;
        let s = t.surface();
        let mut sites = Vec::new();
        for (name, wet, overflow) in [
            ("outlet", true, true),
            ("closed", true, false),
            ("flat", false, false),
        ] {
            if let Some(lake) = s
                .lakes
                .iter()
                .filter(|l| l.has_water == wet && l.overflowing == overflow)
                .max_by_key(|l| l.cell_count)
            {
                sites.push((
                    name,
                    if overflow {
                        lake.spill_cell
                    } else {
                        lake.minimum_cell
                    },
                ));
            }
        }
        let mut found = [0; 4];
        for i in (0..s.cell_count()).step_by(97) {
            let c = i as u32;
            if s.ocean(c) || s.is_lake(c) || s.ice(c) {
                continue;
            }
            let k = if s.neighbors(c).iter().any(|&j| s.ice(j) && !s.ocean(j)) {
                0
            } else if s.precipitation_mm[i] < s.pet_mm[i] / 3 {
                1
            } else if s.slope_ppm[i] < 500 {
                2
            } else {
                3
            };
            if found[k] < 3 && s.cell_lat_lon_degrees(c).0.abs() < 80. {
                sites.push((["ice", "dry", "plain", "upland"][k], c));
                found[k] += 1;
                if found == [3; 4] {
                    break;
                }
            }
        }
        for z in [8, 10, 12] {
            for &(name, c) in &sites {
                let (lat, lon) = s.cell_lat_lon_degrees(c);
                let (x, y) = super::super::lon_lat_to_tile(lon, lat, z);
                let mut r = tile_request(z, x, y);
                r.active_layer_ids = vec!["streams".into(), "rivers".into(), "lakes".into()];
                super::super::streams::clear_cache(t);
                let start = Instant::now();
                let bytes = render_terrain_vector_tile(t, v, Layer::Streams, z, x, y).unwrap();
                let cold = start.elapsed().as_secs_f64() * 1000.;
                let start = Instant::now();
                let (pixels, _) =
                    render(&r, &[], b"", None, Some((t, v)), &[], &mut NoopProgress).unwrap();
                let regional = start.elapsed().as_secs_f64() * 1000.;
                let features = serde_json::from_slice::<serde_json::Value>(&bytes).unwrap()
                    ["features"]
                    .as_array()
                    .unwrap()
                    .len();
                println!("site={name} cell={c} z={z} cold={cold:.3} regional={regional:.3} features={features} bytes={}",bytes.len());
                if let Ok(dir) = std::env::var("ATLAS_REVIEW_DIR") {
                    save_review_tile(format!("{dir}/{name}-{c}-{z}.png"), &pixels);
                }
            }
        }
    }

    /// Select nine sites independently of the renderer. ATLAS_CLIMATE
    /// samples cold and temperate land at coastlines and in the interior.
    /// Use "thin" or "dense" to vary radius, pressure and tilt together.
    /// ATLAS_MARINE selects ocean sites. ATLAS_MARINE_LAYERS enables
    /// sea temperature and adds the currents to regional exports.
    #[test]
    #[ignore = "release material rendering measurements"]
    fn material_render_profile() {
        use daena_physical::{
            engine::{generate, Settings, WorldPreset},
            planetary::PlanetaryConfiguration,
        };
        use std::time::Instant;
        let n = std::env::var("ATLAS_N").map_or(512, |s| s.parse().unwrap());
        let preset = std::env::var("ATLAS_PRESET").unwrap_or_else(|_| "earthlike".into());
        let epoch = std::env::var("ATLAS_EPOCH").map_or(0, |s| s.parse().unwrap());
        let climate = std::env::var("ATLAS_CLIMATE").ok();
        let mut planet = PlanetaryConfiguration::earth_like();
        if let Some((radius, pressure, tilt)) = match climate.as_deref() {
            Some("thin") => Some((4_000_000, 60_000, 40_000)),
            Some("dense") => Some((9_000_000, 160_000, 5_000)),
            _ => None,
        } {
            planet.preset = daena_physical::planetary::PlanetaryPreset::Custom;
            planet.radius_metres = radius;
            planet.surface_pressure_pa = pressure;
            planet.axial_tilt_milli_deg = tilt;
        }
        let settings = Settings::from_parts(
            831429,
            WorldPreset::parse(&preset).unwrap(),
            n,
            planet.radius_metres,
            0,
            planet,
        );
        let source = generate(settings, &mut daena_physical::NoopProgress)
            .unwrap()
            .source()
            .to_vec();
        let start = Instant::now();
        let month = std::env::var("ATLAS_MONTH").ok().map(|m| {
            daena_physical::engine::OrbitalMonth::try_from(m.parse::<u8>().unwrap()).unwrap()
        });
        let terrain = AtlasTerrain::from_source(&source, Some(epoch))
            .unwrap()
            .for_month(month);
        let overlays = std::env::var_os("ATLAS_MARINE_LAYERS").is_some();
        let terrain = terrain.with_marine_temperature(overlays);
        let vectors = TerrainVectors::new(&terrain);
        let surface = terrain.surface();
        println!(
            "prepare={:.2} surface={}",
            start.elapsed().as_secs_f64() * 1000.,
            surface.heap_bytes()
        );
        if std::env::var_os("ATLAS_DRAINAGE").is_some() {
            drainage_profile(&terrain, &vectors);
            return;
        }
        // Exercise island margins, shelves, continental slopes and deep basins.
        let marine = std::env::var_os("ATLAS_MARINE").is_some();
        let sites: Vec<_> = (0..9)
            .filter_map(|k| {
                let count = surface.cell_count();
                let i = (k * count / 9..(k + 1) * count / 9)
                    .filter(|&i| {
                        if marine {
                            return surface.ocean(i as u32) && !surface.ice(i as u32);
                        }
                        !surface.ocean(i as u32)
                            && !surface.wet_lake(i as u32)
                            && !surface.ice(i as u32)
                            && (climate.is_some() || surface.temperature_centi_c[i] > 300)
                    })
                    .max_by_key(|&i| {
                        if marine {
                            let depth = surface.sea_level_mm - surface.elevation_mm[i];
                            let target = [20, 100, 200, 500, 1200, 2300, 3700, 5000, 10000][k] * 1000;
                            return u64::from(u32::MAX - depth.abs_diff(target));
                        }
                        if climate.is_some() {
                            let delta =
                                surface.temperature_centi_c[i].abs_diff([-800, 200, 1200][k % 3]);
                            let coastal = surface
                                .neighbors(i as u32)
                                .into_iter()
                                .any(|n| surface.ocean(n));
                            let preferred = match k / 3 {
                                0 => coastal,
                                1 => {
                                    !coastal
                                        && surface.elevation_mm[i]
                                            > surface.sea_level_mm + 1_000_000
                                }
                                _ => !coastal && surface.precipitation_mm[i] >= 500,
                            };
                            return (u64::from(preferred) << 32) + u64::from(u32::MAX - delta);
                        }
                        u64::from(surface.slope_ppm[i]) * 1000
                            / (100 + u64::from(surface.precipitation_mm[i]))
                    })?;
                let point = surface.cell_lat_lon_degrees(i as u32);
                let direction = surface.direction_of(i as u32);
                let rock = surface.geology_at(direction);
                let height = if marine { terrain.sea_m } else { f64::from(terrain.elevation_m[i]) };
                let climate = terrain.local_climate(direction, [i as u32; 4], [0.25; 4], height);
                if marine {
                    let water = surface.marine_temperature_c(direction, month);
                    let flow = surface.ocean_current_ms(direction, month);
                    println!("marine={k} temperature={water:?} current={flow:?}");
                }
                println!(
                    "site={k} {point:?} {rock:?} biome={} annual={} p={} pet={} warm={:.2} cold={:.2} coastal={} height={:.0}",
                    surface.biome_class[i],
                    surface.temperature_centi_c[i],
                    surface.precipitation_mm[i],
                    surface.pet_mm[i],
                    climate.warm_c,
                    climate.cold_c,
                    surface.neighbors(i as u32).into_iter().any(|n| surface.ocean(n) != marine),
                    (surface.elevation_mm[i] - surface.sea_level_mm) as f64 / 1000.
                );
                if let Some(s)=climate.season {
                    let [east,north]=surface.wind_ms(direction, month);
                    println!("season={k} air={:.2} snow={:.3} rain={:.2} days={:.3} east={east:.2} north={north:.2}", s.temperature_c,s.snow,s.precipitation_mm,s.days);
                }
                Some((k, point))
            })
            .collect();
        assert!(
            !sites.is_empty(),
            "no suitable exposed terrain on this planet"
        );
        for z in if marine { [3, 6, 9] } else { [5, 9, 12] } {
            let mut times = [Vec::new(), Vec::new(), Vec::new()];
            for &(i, (lat, lon)) in &sites {
                let (x, y) = super::super::lon_lat_to_tile(lon, lat, z);
                for (k, style) in [TerrainStyle::Imagery, TerrainStyle::Relief]
                    .into_iter()
                    .enumerate()
                {
                    let start = Instant::now();
                    let bytes = render_terrain_tile_png(&terrain, style, z, x, y, 1).unwrap();
                    times[k].push(start.elapsed().as_secs_f64() * 1000.);
                    if let Ok(dir) = std::env::var("ATLAS_REVIEW_DIR") {
                        std::fs::write(format!("{dir}/{n}-{preset}-{z}-{i}-{style:?}.png"), bytes)
                            .unwrap();
                    }
                }
                let mut request = tile_request(z, x, y);
                request.season_month = month;
                if overlays {
                    request.active_layer_ids =
                        vec!["ocean-currents".into(), "sea-temperature".into()];
                }
                let start = Instant::now();
                let _ = render(
                    &request,
                    &[],
                    b"",
                    None,
                    Some((&terrain, &vectors)),
                    &[],
                    &mut NoopProgress,
                )
                .unwrap();
                times[2].push(start.elapsed().as_secs_f64() * 1000.);
            }
            let [imagery, relief, regional] = times.map(|mut v| {
                v.sort_by(f64::total_cmp);
                v[v.len() / 2]
            });
            println!("z={z} imagery={imagery:.2} relief={relief:.2} regional={regional:.2}");
        }
    }

    #[test]
    #[ignore = "release river rendering and inspection measurements"]
    fn river_render_profile() {
        use daena_physical::{
            engine::{generate, Settings, WorldPreset},
            planetary::PlanetaryConfiguration,
        };
        use std::time::Instant;
        let n = std::env::var("ATLAS_N").map_or(512, |v| v.parse().unwrap());
        let offset = std::env::var("ATLAS_EPOCH").map_or(0, |v| v.parse().unwrap());
        let preset = std::env::var("ATLAS_PRESET").unwrap_or_else(|_| "earthlike".into());
        let planet = PlanetaryConfiguration::earth_like();
        let settings = Settings::from_parts(
            831429,
            WorldPreset::parse(&preset).unwrap(),
            n,
            planet.radius_metres,
            0,
            planet,
        );
        let source = generate(settings, &mut daena_physical::NoopProgress)
            .unwrap()
            .source()
            .to_vec();
        let start = Instant::now();
        let t = AtlasTerrain::from_source(&source, Some(offset)).unwrap();
        let v = TerrainVectors::new(&t);
        let prepare = start.elapsed().as_secs_f64() * 1000.;
        let (river, i, section) = t
            .surface()
            .rivers
            .iter()
            .flat_map(|r| r.sections.iter().enumerate().map(move |(i, s)| (r, i, s)))
            .filter(|(r, i, _)| i + 2 < r.cells.len())
            .max_by(|a, b| a.2.width_m().total_cmp(&b.2.width_m()))
            .unwrap();
        let surface = t.surface();
        let (lat, lon) = match std::env::var("ATLAS_RIVER_SITE").as_deref() {
            Ok("transition") => {
                // Find the largest change from a dominant inflow to the
                // outgoing section at a pinned junction.
                let mut junctions = std::collections::BTreeMap::new();
                for r in &surface.rivers {
                    junctions.insert(r.mouth_cell, (0., 0., 0.));
                }
                for r in &surface.rivers {
                    for (j, s) in r.sections.iter().enumerate() {
                        if let Some(entry) = junctions.get_mut(&r.cells[j + 1]) {
                            if s.discharge_m3s() > entry.0 {
                                entry.0 = s.discharge_m3s();
                                entry.1 = s.width_m();
                            }
                        }
                        if let Some(entry) = junctions.get_mut(&r.cells[j]) {
                            entry.2 = s.width_m();
                        }
                    }
                }
                let (cell, (_, up, down)) = junctions
                    .into_iter()
                    .filter(|&(cell, (_, up, down))| {
                        up > 0. && down > 0. && surface.cell_lat_lon_degrees(cell).0.abs() < 65.
                    })
                    .max_by(|(_, (_, a, b)), (_, (_, c, d))| {
                        (a - b).abs().total_cmp(&(c - d).abs())
                    })
                    .unwrap();
                println!("inflow={up:.1}m outgoing={down:.1}m");
                surface.cell_lat_lon_degrees(cell)
            }
            Ok("shore") => {
                let path = surface
                    .rivers
                    .iter()
                    .filter(|r| {
                        surface.wet_lake(r.mouth_cell)
                            && !r.sections.is_empty()
                            && surface.cell_lat_lon_degrees(r.mouth_cell).0.abs() < 70.
                    })
                    .max_by(|a, b| {
                        a.sections
                            .last()
                            .unwrap()
                            .width_m()
                            .total_cmp(&b.sections.last().unwrap().width_m())
                    })
                    .unwrap();
                let mut wet = surface.direction_of(path.mouth_cell);
                let mut dry = surface.direction_of(path.cells[path.cells.len() - 2]);
                for _ in 0..16 {
                    let p = super::super::unit(std::array::from_fn(|k| wet[k] + dry[k]));
                    let ground =
                        super::super::ground_metres_per_pixel(12, p[2].asin(), t.radius_m());
                    if t.sample_pixel(p, ground).1 == super::super::TerrainCover::Land {
                        dry = p;
                    } else {
                        wet = p;
                    }
                }
                (
                    wet[2].asin().to_degrees(),
                    wet[1].atan2(wet[0]).to_degrees(),
                )
            }
            _ => surface.cell_lat_lon_degrees(river.cells[i]),
        };
        println!("site={lat} {lon}");
        println!(
            "n={n} {preset} epoch={offset} prepare={prepare:.2}ms geometry={} vectors={} widest_inland={:.2}m",
            t.river_geometry_bytes(), v.storage_bytes(), section.width_m()
        );
        assert!(t.river_geometry_bytes() < 64 * 1024 * 1024);
        for z in [5, 8, 12] {
            let (x, y) = super::super::lon_lat_to_tile(lon, lat, z);
            let mut times = Vec::new();
            let mut sizes = 0;
            let mut raster = Vec::new();
            let mut composite = Vec::new();
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let tx = (x as i32 + dx).rem_euclid(1 << z) as u32;
                    let ty = (y as i32 + dy).clamp(0, (1 << z) - 1) as u32;
                    let start = Instant::now();
                    let bytes =
                        render_terrain_vector_tile(&t, &v, Layer::Rivers, z, tx, ty).unwrap();
                    times.push(start.elapsed().as_secs_f64() * 1000.);
                    sizes += bytes.len();
                    let start = Instant::now();
                    let _tile =
                        render_terrain_tile_png(&t, TerrainStyle::Imagery, z, tx, ty, 1).unwrap();
                    raster.push(start.elapsed().as_secs_f64() * 1000.);
                    let mut request = tile_request(z, tx, ty);
                    request.active_layer_ids.push("rivers".into());
                    let start = Instant::now();
                    let (pixels, _) = render(
                        &request,
                        &[],
                        b"",
                        None,
                        Some((&t, &v)),
                        &[],
                        &mut NoopProgress,
                    )
                    .unwrap();
                    composite.push(start.elapsed().as_secs_f64() * 1000.);
                    if let Ok(dir) = std::env::var("ATLAS_REVIEW_DIR") {
                        let file =
                            std::fs::File::create(format!("{dir}/{n}-{z}-{dx}-{dy}.png")).unwrap();
                        let mut enc = png::Encoder::new(file, 256, 256);
                        enc.set_color(png::ColorType::Rgba);
                        enc.write_header()
                            .unwrap()
                            .write_image_data(&pixels)
                            .unwrap();
                    }
                }
            }
            times.sort_by(f64::total_cmp);
            raster.sort_by(f64::total_cmp);
            composite.sort_by(f64::total_cmp);
            let start = Instant::now();
            for _ in 0..1000 {
                std::hint::black_box(t.inspect_sample((lon * 1e6) as i32, (lat * 1e6) as i32, z));
            }
            let inspect_us = start.elapsed().as_secs_f64() * 1000.;
            println!(
                "z={z} {x}/{y} vector={:.3}ms max={:.3}ms bytes={sizes} imagery={:.2}ms composite={:.2}ms inspect={inspect_us:.2}us",
                times[4], times[8], raster[4], composite[4]
            );
        }
    }

    #[test]
    fn regional_river_banks_and_depth_match_the_studio_channel() {
        let terrain = terrain_fixture();
        let vectors = TerrainVectors::new(terrain);
        let surface = terrain.surface();
        let (river, section) = surface
            .rivers
            .iter()
            .filter(|r| surface.cell_lat_lon_degrees(r.source_cell).0.abs() < 70.)
            .filter_map(|r| Some((r, r.sections.first()?)))
            .max_by(|a, b| a.1.width_m().total_cmp(&b.1.width_m()))
            .unwrap();
        let (lat, lon) = surface.cell_lat_lon_degrees(river.source_cell);
        let (x, y) = super::super::lon_lat_to_tile(lon, lat, 12);
        let mut request = tile_request(12, x, y);
        request.active_layer_ids.push("rivers".into());
        let bytes = render_terrain_vector_tile(terrain, &vectors, Layer::Rivers, 12, x, y).unwrap();
        let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        let id = daena_physical::hydro_claim::canonical_river_id(river.source_cell);
        let props = &json["features"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["properties"]["id"] == id)
            .expect("river at its source")["properties"];
        assert!((props["channel_width_m"].as_f64().unwrap() - section.width_m()).abs() < 0.001);
        assert!((props["mean_depth_m"].as_f64().unwrap() - section.mean_depth_m()).abs() < 0.001);
        let width = props["projected_width_m"].as_f64().unwrap() * f64::from(256u32 << 12)
            / WEB_MERCATOR_CIRCUMFERENCE;
        assert!(
            width > 8.,
            "fixture must resolve both margins, width {width}"
        );
        let (rgba, _) = render(
            &request,
            &[],
            b"",
            None,
            Some((terrain, &vectors)),
            &[],
            &mut NoopProgress,
        )
        .unwrap();
        let depth = section.mean_depth_m() / (section.mean_depth_m() + 3.);
        let center = [
            (60. - 34. * depth).round() as u8,
            (120. - 54. * depth).round() as u8,
            (138. - 51. * depth).round() as u8,
            255,
        ];
        let pixels = rgba.as_chunks::<4>().0;
        assert!(pixels.contains(&center));
        assert!(pixels.contains(&[81, 135, 144, 255]));
    }

    #[test]
    fn regional_seasons_share_the_cached_epoch_and_match_studio() {
        let terrain = terrain_fixture();
        let vectors = TerrainVectors::new(terrain);
        let a = Some(4.try_into().unwrap());
        let b = Some(10.try_into().unwrap());
        let z = 3;
        let site = super::super::seasonal_pack_site(terrain);
        let (lat, lon) = terrain.surface().cell_lat_lon_degrees(site);
        let (x, y) = super::super::lon_lat_to_tile(lon, lat, z);

        // Deliberately supply a different view of the cached terrain.
        let cached = terrain.for_month(a);
        let export = |r: &AtlasRenderRequest| {
            crate::render_captured(
                &[],
                b"season-fixture",
                r,
                None,
                None,
                &[],
                None,
                Some(crate::RenderCapture {
                    content_generation: 1,
                    terrain: Some((&cached, &vectors)),
                }),
                &mut NoopProgress,
            )
            .unwrap()
        };
        let mut bases = Vec::new();
        let mut edges = Vec::new();
        for month in [None, a, b] {
            let mut r = tile_request(z, x, y);
            r.season_month = month;
            let view = terrain.for_month(month);
            let tile = render_terrain_tile_png(&view, TerrainStyle::Imagery, z, x, y, 1).unwrap();
            let base = export(&r).rgba;
            assert!(base == encode::decode_png(&tile).unwrap().rgba);
            r.active_layer_ids.push("ice-edge".into());
            let edge = export(&r).rgba;
            edges.push(base != edge);
            r.active_layer_ids.push("wind".into());
            let wind = export(&r);
            assert!(wind.rgba != edge);
            r.active_layer_ids.push("ocean-currents".into());
            let lines = export(&r);
            let currents = draw_tile(&view, &vectors, Layer::Currents, z, x, y).unwrap();
            assert_eq!(lines.rgba != wind.rgba, !currents.is_empty());
            let decoded = encode::decode_png(&lines.png).unwrap();
            let provenance: serde_json::Value =
                serde_json::from_str(&decoded.comment.unwrap()).unwrap();
            assert_eq!(
                provenance.get("season_month").and_then(|v| v.as_u64()),
                month.map(|m| u64::from(u8::from(m)))
            );
            if let Ok(dir) = std::env::var("ATLAS_REVIEW_DIR") {
                let m = month.map_or(0, u8::from);
                std::fs::write(format!("{dir}/polar-{m}.png"), lines.png).unwrap();
            }
            bases.push(base);
        }
        assert!(bases[1] != bases[2]);
        assert!(edges[1] || edges[2]);
    }

    #[test]
    fn regional_marine_selection_isolated_in_cache_and_supported_in_world_exports() {
        let root = std::env::temp_dir().join(format!(
            "atlas-marine-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let cache = crate::cache::AtlasDiskCache::open(&root).unwrap();
        let terrain = terrain_fixture();
        let vectors = TerrainVectors::new(terrain);
        let export = |request: &AtlasRenderRequest| {
            crate::render_captured(
                &[],
                b"marine",
                request,
                None,
                None,
                &[],
                Some(&cache),
                Some(crate::RenderCapture {
                    content_generation: 1,
                    terrain: Some((terrain, &vectors)),
                }),
                &mut NoopProgress,
            )
        };
        let mut request = tile_request(3, 7, 3);
        let base = export(&request).unwrap();
        for layer in ["sea-temperature", "ocean-currents"] {
            request.active_layer_ids = vec![layer.into()];
            let cold = export(&request).unwrap();
            assert_eq!(cold.artifact_cache, crate::cache::CacheLookup::Miss);
            assert!(cold.rgba != base.rgba);
            let hit = export(&request).unwrap();
            assert_eq!(hit.artifact_cache, crate::cache::CacheLookup::Hit);
            assert!(hit.png == cold.png);
            let mut world = AtlasRenderRequest::spike_png(256, 128).unwrap();
            world.schema_version = TERRAIN_SELECTION_VERSION;
            world.style_id = IMAGERY_STYLE_ID.into();
            world.active_layer_ids = request.active_layer_ids.clone();
            assert_eq!(export(&world).unwrap().provenance.terrain_zoom, Some(0));
        }
        drop(cache);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn regional_themes_preserve_categories_at_fractional_scale_across_the_dateline() {
        use super::super::{
            render::{mercator_latitude, mercator_longitude},
            Theme,
        };
        let t = terrain_fixture();
        let vectors = TerrainVectors::new(t);
        let mut r = tile_request(2, 3, 1);
        r.extent.east_lon_micro = xyz_extent(2, 0, 1).unwrap().east_lon_micro;
        r.extent.west_lon_micro += 375_000;
        r.width_px = 661;
        r.height_px = current_view_export_height(r.extent, r.width_px);
        r.style_id = crate::style::GEOLOGY_STYLE_ID.into();
        let r = r.normalize().unwrap();
        let v = View::new(&r).unwrap();
        let (image, z) = render(
            &r,
            &[],
            b"",
            None,
            Some((t, &vectors)),
            &[],
            &mut NoopProgress,
        )
        .unwrap();
        let legend = Theme::Geology.legend(false);
        let mut seen = std::collections::HashSet::new();
        for (index, pixel) in image.as_chunks::<4>().0.iter().enumerate() {
            let color = &pixel[..3];
            assert!(
                legend.classes.iter().any(|(_, c)| c == color),
                "{index} {color:?}"
            );
            seen.insert(color);
            if index % 977 != 0 {
                continue;
            }
            let [x, y] = [index % r.width_px as usize, index / r.width_px as usize];
            let lon = mercator_longitude(v.origin[0] + (x as f64 + 0.5) / v.scale[0], v.world);
            let lat = mercator_latitude(v.origin[1] + (y as f64 + 0.5) / v.scale[1], v.world);
            let point = t.inspect_theme(
                (lon.to_degrees() * 1e6).round() as i32,
                (lat.to_degrees() * 1e6).round() as i32,
                z,
                Some(Theme::Geology),
            );
            assert_eq!(
                point.terrain_climate.unwrap().thematic.unwrap().color,
                color
            );
        }
        assert!(seen.len() >= 3);
    }

    #[test]
    fn regional_themes_match_studio_and_point_keys() {
        use crate::terrain::terrain_style_for;
        let t = terrain_fixture();
        let v = TerrainVectors::new(t);
        let mut checked = 0;
        for id in crate::style::bundled_style_ids() {
            let Some(style @ TerrainStyle::Thematic(theme)) = terrain_style_for(id) else {
                continue;
            };
            let (z, x, y) = (2, 1, 1);
            let mut r = tile_request(z, x, y);
            r.style_id = id.into();
            r.season_month = Some(7.try_into().unwrap());
            let r = r.normalize().unwrap();
            assert!(r.uses_terrain());
            assert_eq!(
                r.season_month,
                theme.fixed_month().or(Some(7.try_into().unwrap()))
            );
            let view = t.for_month(r.season_month);
            let png = render_terrain_tile_png(&view, style, z, x, y, 1).unwrap();
            let pixels = encode::decode_png(&png).unwrap().rgba;
            let export = crate::render_captured(
                &[],
                b"theme-test",
                &r,
                None,
                None,
                &[],
                None,
                Some(crate::RenderCapture {
                    content_generation: 1,
                    terrain: Some((t, &v)),
                }),
                &mut NoopProgress,
            )
            .unwrap();
            assert!(pixels == export.rgba, "{id}");
            let world = super::super::render::mercator_world_px(z);
            let legend = theme.legend(true);
            for (i, j) in [(17, 31), (141, 184), (241, 213)] {
                let lon =
                    super::super::render::mercator_longitude(f64::from(x * 256 + i) + 0.5, world);
                let lat =
                    super::super::render::mercator_latitude(f64::from(y * 256 + j) + 0.5, world);
                let sample = view.inspect_theme(
                    (lon.to_degrees() * 1e6).round() as i32,
                    (lat.to_degrees() * 1e6).round() as i32,
                    z,
                    Some(theme),
                );
                let read = sample.terrain_climate.unwrap().thematic.unwrap();
                assert_eq!(read.title, legend.title);
                assert!(
                    legend.classes.iter().any(|(name, _)| name == &read.value)
                        || (!legend.unit.is_empty() && read.value.ends_with(&legend.unit)),
                    "{id} {read:?}"
                );
                let start = ((j * 256 + i) * 4) as usize;
                for (a, b) in read.color.into_iter().zip(&pixels[start..start + 3]) {
                    assert!(
                        a.abs_diff(*b) <= 1,
                        "{id} {i} {j} {read:?} {:?}",
                        &pixels[start..start + 3]
                    );
                }
            }
            checked += 1;
        }
        assert_eq!(checked, 16);
    }

    #[test]
    fn regional_marine_layers_match_studio_for_each_season() {
        let terrain = terrain_fixture();
        let vectors = TerrainVectors::new(terrain);
        let (z, x, y) = (3, 7, 3);
        let mut temperatures = Vec::new();
        for month in [
            None,
            Some(4.try_into().unwrap()),
            Some(10.try_into().unwrap()),
        ] {
            let view = terrain.for_month(month);
            let studio = view.clone().with_marine_temperature(true);
            let mut request = tile_request(z, x, y);
            request.season_month = month;
            request.active_layer_ids.push("sea-temperature".into());
            let export = |r: &AtlasRenderRequest| {
                crate::render_captured(
                    &[],
                    b"marine-fixture",
                    r,
                    None,
                    None,
                    &[],
                    None,
                    Some(crate::RenderCapture {
                        content_generation: 1,
                        terrain: Some((terrain, &vectors)),
                    }),
                    &mut NoopProgress,
                )
                .unwrap()
            };
            let tinted = export(&request);
            let png = render_terrain_tile_png(&studio, TerrainStyle::Imagery, z, x, y, 1).unwrap();
            assert!(encode::decode_png(&png).unwrap().rgba == tinted.rgba);
            assert_ne!(
                png,
                render_terrain_tile_png(&view, TerrainStyle::Imagery, z, x, y, 1).unwrap()
            );
            temperatures.push(tinted.rgba);
            request.active_layer_ids.push("ocean-currents".into());
            let combined = export(&request);
            assert!(combined.rgba != *temperatures.last().unwrap());
            let meta: serde_json::Value =
                serde_json::from_str(&encode::decode_png(&combined.png).unwrap().comment.unwrap())
                    .unwrap();
            assert_eq!(
                meta["active_layer_ids"],
                serde_json::json!(["ocean-currents", "sea-temperature"])
            );
            if let Ok(dir) = std::env::var("ATLAS_REVIEW_DIR") {
                let m = month.map_or(0, u8::from);
                std::fs::write(format!("{dir}/ocean-{m}.png"), combined.png).unwrap();
            }
        }
        assert!(temperatures[1] != temperatures[2]);
    }

    #[test]
    fn regional_channels_match_studio_outlets_and_glacier_inputs() {
        let t = terrain_fixture();
        let v = TerrainVectors::new(t);
        let surface = t.surface();
        // Include first-order channels at their native head cells.
        for (source, colour) in [
            ("lake-outlet", [26, 132, 156, 255]),
            ("glacier-melt", [72, 190, 207, 255]),
        ] {
            let mut found = false;
            for river in &surface.rivers {
                let cell = if source == "lake-outlet" {
                    if !surface.neighbors(river.source_cell).into_iter().any(|c| {
                        surface.overflowing_lake(c) && surface.receiver(c) == river.source_cell
                    }) {
                        continue;
                    }
                    river.source_cell
                } else {
                    let Some(&cell) = river.cells[..river.sections.len()]
                        .iter()
                        .find(|&&c| surface.glacier_melt(c))
                    else {
                        continue;
                    };
                    cell
                };
                let (lat, lon) = surface.cell_lat_lon_degrees(cell);
                if lat.abs() > 80. {
                    continue;
                }
                let (x, y) = super::super::lon_lat_to_tile(lon, lat, 12);
                let bytes = render_terrain_vector_tile(t, &v, Layer::Rivers, 12, x, y).unwrap();
                let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
                if !json["features"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|f| f["properties"]["source"] == source)
                {
                    continue;
                }
                let mut request = tile_request(12, x, y);
                request.active_layer_ids = vec!["rivers".into()];
                let (pixels, _) = render(
                    &request,
                    &[],
                    b"",
                    None,
                    Some((t, &v)),
                    &[],
                    &mut NoopProgress,
                )
                .unwrap();
                if !pixels.as_chunks::<4>().0.contains(&colour) {
                    continue;
                }
                if let Ok(dir) = std::env::var("ATLAS_REVIEW_DIR") {
                    save_review_tile(format!("{dir}/{source}.png"), &pixels);
                }
                found = true;
                break;
            }
            assert!(found, "missing {source}");
        }
    }

    #[test]
    fn regional_pixels_match_studio_imagery_and_visible_vector_paths() {
        let terrain = terrain_fixture();
        let vectors = TerrainVectors::new(terrain);
        // Find the widest visible ocean mouth on this epoch.
        let surface = terrain.surface();
        let river = surface
            .rivers
            .iter()
            .filter(|r| surface.ocean(r.mouth_cell) && r.strahler_order >= 2)
            .max_by(|a, b| {
                a.sections
                    .last()
                    .unwrap()
                    .width_m()
                    .total_cmp(&b.sections.last().unwrap().width_m())
            })
            .unwrap();
        // The routing endpoint can be a full tile offshore. Test the
        // visible approach at the final land cell instead.
        let (lat, lon) = surface.cell_lat_lon_degrees(river.cells[river.cells.len() - 2]);
        let (rx, ry) = super::super::lon_lat_to_tile(lon, lat, 8);
        // Select a supplied stream from the routed grid. A fixed dry
        // tile can legitimately have no branches after a climate change.
        let (sx, sy) = (0..surface.cell_count() as u32)
            .filter(|&c| surface.runoff_um_day(c) >= 256)
            .find_map(|c| {
                let tree = super::super::streams::tree(terrain, c)?;
                let lines = tree.lines(c, 10);
                let path = &lines.first()?.lonlat;
                let [lon, lat] = path[path.len() / 2];
                (lat.abs() < 80.).then(|| super::super::lon_lat_to_tile(lon, lat, 10))
            })
            .expect("a visible stream on the wet terrain");
        for (z, x, y, role, layer) in [
            (2, 0, 2, "coastlines", Layer::Coastline),
            (3, 7, 3, "ocean-currents", Layer::Currents),
            (8, rx, ry, "rivers", Layer::Rivers),
            (7, 125, 74, "lakes", Layer::Lakes),
            (9, 265, 294, "contours", Layer::Contours),
            (10, sx, sy, "streams", Layer::Streams),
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
        graticule(&mut output, &v, &mut Print::default());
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
        authored(&mut output, &v, &feature, &mut Print::default());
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
        authored(
            &mut edges,
            &View::new(&wide).unwrap(),
            &island,
            &mut Print::default(),
        );
        for x in [0, 1023] {
            assert_eq!(edges.pixel(x, 128).unwrap().red(), 250);
        }
        assert_eq!(edges.pixel(512, 128).unwrap().alpha(), 0);
        let mut cap = Pixmap::new(256, 256).unwrap();
        let mercator = View::new(&tile_request(0, 0, 0)).unwrap();
        island.closed = false;
        island.paint = None;
        island.path = vec![[0, 86_000_000]];
        authored(&mut cap, &mercator, &island, &mut Print::default());
        island.path.push([75_000_000, 87_000_000]);
        authored(&mut cap, &mercator, &island, &mut Print::default());
        assert!(cap.data().iter().all(|&byte| byte == 0));
        let mut polar = tile_request(12, 0, 0);
        polar.width_px = 512;
        polar.height_px = 512;
        assert_eq!(View::new(&polar).unwrap().z, 12);
    }

    #[test]
    fn cartography_world_and_dateline_documents_share_geometry_and_provenance() {
        use crate::request::AtlasFormat;
        let t = terrain_fixture();
        let v = TerrainVectors::new(t);
        let mut region = tile_request(5, 31, 15);
        region.extent.east_lon_micro = xyz_extent(5, 0, 15).unwrap().east_lon_micro;
        region.width_px = 512;
        let layer = "cee69606-c5e2-4bc2-bb11-8b27032425ef";
        for mut r in [AtlasRenderRequest::spike_png(512, 256).unwrap(), region] {
            r.schema_version = TERRAIN_SELECTION_VERSION;
            r.active_layer_ids = vec!["labels".into(), "graticule".into(), layer.into()];
            r.season_month = Some(4.try_into().unwrap());
            let point = if r.projection == AtlasProjection::Equirectangular {
                [0, 0]
            } else {
                [180_000_000, 5_000_000]
            };
            let feature = AuthoredFeature {
                id: "city".into(),
                layer_id: layer.into(),
                kind: "vector".into(),
                label: Some("West".into()),
                path: vec![point],
                fill: Some([5, 6, 7]),
                closed: false,
                paint: None,
            };
            let mut line = feature.clone();
            line.path = vec![
                [point[0] - 3_000_000, point[1]],
                [point[0] - 2_000_000, point[1] + 1_000_000],
            ];
            let render = |format| {
                let mut req = r.clone();
                req.format = format;
                crate::render_captured(
                    &[],
                    b"print",
                    &req,
                    None,
                    None,
                    &[feature.clone(), line.clone()],
                    None,
                    Some(crate::RenderCapture {
                        content_generation: 7,
                        terrain: Some((t, &v)),
                    }),
                    &mut NoopProgress,
                )
                .unwrap()
            };
            let png = render(AtlasFormat::Png);
            let svg = render(AtlasFormat::Svg);
            let pdf = render(AtlasFormat::Pdf);
            assert!(png.rgba == svg.rgba && png.rgba == pdf.rgba);
            assert_eq!(pdf.provenance.content_generation, Some(7));
            assert_eq!(svg.provenance.overlay_sha256, png.provenance.overlay_sha256);
            let xml = std::str::from_utf8(&svg.artifact).unwrap();
            assert!(xml.contains("<clipPath") && xml.contains("data:image/png;base64,"));
            assert_eq!(xml.matches("#050607").count(), 1);
            assert!(xml.contains("#18222c") && xml.contains("svg-terrain-paths"));
            let pdf = String::from_utf8_lossy(&pdf.artifact);
            assert!(
                pdf.contains("/ExtGState")
                    && pdf.contains(" re W n")
                    && pdf.contains(" c ")
                    && pdf.contains("pdf-terrain-paths")
            );
        }
    }

    #[test]
    fn cartography_cancel_and_cache_rebuild_for_vector_documents() {
        use crate::cache::{AtlasDiskCache, CacheLookup, KIND_ARTIFACT};
        use crate::request::AtlasFormat;
        struct Cancel(u32);
        impl AtlasProgress for Cancel {
            fn report(&mut self, phase: AtlasPhase, done: u32, _: u32) -> Result<(), AtlasError> {
                if matches!(phase, AtlasPhase::Rendering) && done == self.0 {
                    return Err(AtlasError::cancelled());
                }
                Ok(())
            }
        }
        let root = std::env::temp_dir().join(format!(
            "atlas-print-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let cache = AtlasDiskCache::open(&root).unwrap();
        let t = terrain_fixture();
        let v = TerrainVectors::new(t);
        let mut request = AtlasRenderRequest::spike_png(256, 128).unwrap();
        request.schema_version = TERRAIN_SELECTION_VERSION;
        request.style_id = crate::style::GEOLOGY_STYLE_ID.into();
        request.active_layer_ids = vec![
            "labels".into(),
            "graticule".into(),
            "wind".into(),
            "ocean-currents".into(),
        ];
        for format in [AtlasFormat::Svg, AtlasFormat::Pdf] {
            request.format = format;
            let render = |progress: &mut dyn AtlasProgress| {
                crate::render_captured(
                    &[],
                    b"cartography",
                    &request,
                    None,
                    None,
                    &[],
                    Some(&cache),
                    Some(crate::RenderCapture {
                        content_generation: 3,
                        terrain: Some((t, &v)),
                    }),
                    progress,
                )
            };
            // This single-tile print reports once after painting the
            // background and again after tracing the two flow layers.
            for pass in [1, 2] {
                assert_eq!(
                    render(&mut Cancel(pass)).err().unwrap().code,
                    crate::CODE_RENDER_CANCELLED
                );
            }
            let cold = render(&mut NoopProgress).unwrap();
            assert_eq!(cold.artifact_cache, CacheLookup::Miss);
            let warm = render(&mut NoopProgress).unwrap();
            assert_eq!(warm.artifact_cache, CacheLookup::Hit);
            assert!(cold.artifact == warm.artifact);
            cache.delete_kinds(&[KIND_ARTIFACT]).unwrap();
            let rebuilt = render(&mut NoopProgress).unwrap();
            assert_eq!(rebuilt.artifact_cache, CacheLookup::Miss);
            assert!(cold.artifact == rebuilt.artifact);
        }
        drop(cache);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn cartography_palettes_and_switches_match_studio_without_changing_the_shared_view() {
        use crate::style::*;
        let t = terrain_fixture();
        let v = TerrainVectors::new(t);
        let mut r = tile_request(2, 1, 1);
        for (style_id, style) in [
            (RELIEF_STYLE_ID, TerrainStyle::Relief),
            (IMAGERY_STYLE_ID, TerrainStyle::Imagery),
            (POLITICAL_STYLE_ID, TerrainStyle::Political),
            (ANTIQUE_STYLE_ID, TerrainStyle::Antique),
        ] {
            r.style_id = style_id.into();
            r.active_layer_ids = vec!["no-hillshade".into(), "no-ice".into()];
            let pane = t.clone().with_layers(&r.active_layer_ids);
            assert!(!pane.hillshade && !pane.ice_tint && t.hillshade && t.ice_tint);
            let pixels = render(&r, &[], b"", None, Some((t, &v)), &[], &mut NoopProgress)
                .unwrap()
                .0;
            let tile = render_terrain_tile_png(&pane, style, 2, 1, 1, 1).unwrap();
            assert!(
                pixels == encode::decode_png(&tile).unwrap().rgba,
                "{style_id}"
            );
        }
    }

    #[test]
    fn cartography_planetary_extremes_use_identical_studio_and_print_samples() {
        use daena_physical::{
            engine::{generate, Settings, WorldPreset},
            planetary::{PlanetaryConfiguration, PlanetaryPreset},
        };
        for (preset, planet, offset) in [
            (
                WorldPreset::Frozen,
                PlanetaryConfiguration {
                    preset: PlanetaryPreset::Custom,
                    radius_metres: 2_800_000,
                    axial_tilt_milli_deg: 65_000,
                    ocean_salinity_mg_kg: 0,
                    surface_pressure_pa: 45_000,
                    ..PlanetaryConfiguration::earth_like()
                },
                -8000,
            ),
            (
                WorldPreset::Hothouse,
                PlanetaryConfiguration {
                    preset: PlanetaryPreset::Custom,
                    radius_metres: 11_800_000,
                    axial_tilt_milli_deg: 3_000,
                    rotation_period_seconds: 259_200,
                    surface_pressure_pa: 210_000,
                    ocean_salinity_mg_kg: 42_000,
                    ..PlanetaryConfiguration::earth_like()
                },
                0,
            ),
        ] {
            let generated = generate(
                Settings::from_parts(831429, preset, 32, planet.radius_metres, 0, planet),
                &mut daena_physical::NoopProgress,
            )
            .unwrap();
            let source = generated.source();
            let identity = crate::spike_identity_from_source(source);
            let (t, v) = prepare(source, &identity, None, offset, &mut NoopProgress).unwrap();
            assert_eq!(t.radius_m(), planet.radius_metres as f64);
            let render_request = |request: &AtlasRenderRequest| {
                render(
                    request,
                    source,
                    &identity,
                    None,
                    Some((&t, &v)),
                    &[],
                    &mut NoopProgress,
                )
                .unwrap()
                .0
            };
            for id in crate::style::bundled_style_ids() {
                let mut r = tile_request(0, 0, 0);
                r.style_id = id.into();
                r.offset_years = offset;
                r.season_month = Some(7.try_into().unwrap());
                r = r.normalize().unwrap();
                let pane = t.for_month(r.season_month);
                let style = crate::terrain::terrain_style_for(id).unwrap();
                let tile = render_terrain_tile_png(&pane, style, 0, 0, 0, 1).unwrap();
                let rgba = render_request(&r);
                assert!(
                    rgba == encode::decode_png(&tile).unwrap().rgba,
                    "{preset:?} {id}"
                );
                assert!(rgba.as_chunks::<4>().0.iter().all(|p| p[3] == 255));
            }
            let mut r = AtlasRenderRequest::spike_png(512, 256).unwrap();
            r.schema_version = TERRAIN_SELECTION_VERSION;
            r.style_id = IMAGERY_STYLE_ID.into();
            r.offset_years = offset;
            r.season_month = Some(10.try_into().unwrap());
            r.active_layer_ids = [
                "rivers",
                "wind",
                "coastlines",
                "ice-edge",
                "ocean-currents",
                "sea-temperature",
            ]
            .map(String::from)
            .to_vec();
            let world = render_request(&r);
            // A full-height dateline strip includes both poles and portions
            // of two adjacent tiles. Every pixel should match the full sheet.
            r.extent.west_lon_micro = 135_000_000;
            r.extent.east_lon_micro = -135_000_000;
            r.width_px = 128;
            let crop = render_request(&r);
            for (row, full) in crop
                .as_chunks::<{ 128 * 4 }>()
                .0
                .iter()
                .zip(world.as_chunks::<{ 512 * 4 }>().0)
            {
                assert!(
                    row[..64 * 4] == full[448 * 4..] && row[64 * 4..] == full[..64 * 4],
                    "{preset:?}"
                );
            }
        }
    }

    #[test]
    fn cartography_anchors_are_stable_and_named_pins_win() {
        let t = terrain_fixture();
        let original = t.map_labels(&[]);
        let named = AuthoredFeature {
            id: original[0].id.clone(),
            layer_id: "labels".into(),
            kind: "map-label".into(),
            label: Some("Named".into()),
            path: vec![[45, 90]],
            fill: None,
            closed: false,
            paint: None,
        };
        let updated = t
            .for_month(Some(1.try_into().unwrap()))
            .map_labels(&[named.clone(), named]);
        assert_eq!(updated.len(), original.len());
        assert_eq!(updated[0].text, "Named");
        assert_eq!(updated[0].point, [45, 90]);
        for (a, b) in original.iter().zip(updated.iter()).skip(1) {
            assert_eq!((&a.id, a.point), (&b.id, b.point));
        }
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
