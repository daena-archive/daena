//! Vector output uses the same clipped paths as the PNG compositor.
//! Only numeric geometry, colour and opacity enter either document language.
use crate::request::AtlasFormat;
use std::{collections::BTreeSet, fmt::Write};
use tiny_skia::{Path, PathSegment};

#[derive(Default)]
pub(crate) struct Print {
    pub background: Vec<u8>,
    pub commands: String,
    pub alphas: BTreeSet<u8>,
    pub(crate) format: Option<AtlasFormat>,
    pub(crate) clip: u32,
}

impl Print {
    pub fn for_format(format: AtlasFormat) -> Self {
        Self {
            format: (format != AtlasFormat::Png).then_some(format),
            ..Default::default()
        }
    }

    pub fn vector(&self) -> bool {
        self.format.is_some()
    }

    pub fn begin_tile(&mut self, x: i32, y: i32, w: u32, h: u32) {
        if !self.vector() {
            return;
        }
        self.clip += 1;
        let id = self.clip;
        if self.format == Some(AtlasFormat::Svg) {
            writeln!(self.commands,r#"<defs><clipPath id="t{id}"><rect width="{w}" height="{h}"/></clipPath></defs><g transform="translate({x} {y})" clip-path="url(#t{id})">"#).unwrap();
        } else {
            writeln!(self.commands, "q 1 0 0 1 {x} {y} cm 0 0 {w} {h} re W n").unwrap();
        }
    }
    pub fn end_tile(&mut self) {
        if self.vector() {
            self.commands
                .push_str(if self.format == Some(AtlasFormat::Svg) {
                    "</g>\n"
                } else {
                    "Q\n"
                });
        }
    }

    // None denotes an even-odd fill (including polygon holes).
    pub fn path(&mut self, path: &Path, [r, g, b, a]: [u8; 4], stroke: Option<f32>) {
        if !self.vector() || a == 0 || stroke.is_some_and(|w| w <= 0.) {
            return;
        }
        let svg = self.format == Some(AtlasFormat::Svg);
        let buf = &mut self.commands;
        if svg {
            let color = format!("#{r:02x}{g:02x}{b:02x}");
            if let Some(width) = stroke {
                write!(
                    buf,
                    r#"<path fill="none" stroke="{color}" stroke-width="{width:.4}" "#
                )
                .unwrap();
            } else {
                write!(buf, r#"<path fill="{color}" fill-rule="evenodd" "#).unwrap();
            }
            write!(buf, "opacity=\"{:.5}\" d=\"", f32::from(a) / 255.).unwrap();
        } else {
            self.alphas.insert(a);
            let op = if stroke.is_some() { "RG" } else { "rg" };
            let [r, g, b] = [r, g, b].map(|v| f32::from(v) / 255.);
            write!(buf, "/A{a} gs {r:.5} {g:.5} {b:.5} {op} ").unwrap();
            if let Some(width) = stroke {
                write!(buf, "{width:.4} w ").unwrap();
            }
        }
        let mut prev = tiny_skia::Point::default();
        for seg in path.segments() {
            match seg {
                PathSegment::MoveTo(p) | PathSegment::LineTo(p) => {
                    let (pre, post) = match (svg, matches!(seg, PathSegment::MoveTo(_))) {
                        (true, true) => ("M", ""),
                        (true, false) => ("L", ""),
                        (false, true) => ("", " m "),
                        (false, false) => ("", " l "),
                    };
                    write!(buf, "{pre}{:.3} {:.3}{post}", p.x, p.y).unwrap();
                    prev = p;
                }
                PathSegment::Close => buf.push_str(if svg { "Z" } else { "h " }),
                PathSegment::QuadTo(_, _) | PathSegment::CubicTo(_, _, _) => {
                    let (u, v, p) = match seg {
                        PathSegment::QuadTo(q, p) => {
                            let control = |a: tiny_skia::Point| {
                                tiny_skia::Point::from_xy(
                                    (a.x + 2. * q.x) / 3.,
                                    (a.y + 2. * q.y) / 3.,
                                )
                            };
                            (control(prev), control(p), p)
                        }
                        PathSegment::CubicTo(u, v, p) => (u, v, p),
                        _ => unreachable!(),
                    };
                    if svg {
                        buf.push('C');
                    }
                    write!(
                        buf,
                        "{:.3} {:.3} {:.3} {:.3} {:.3} {:.3}",
                        u.x, u.y, v.x, v.y, p.x, p.y
                    )
                    .unwrap();
                    if !svg {
                        buf.push_str(" c ");
                    }
                    prev = p;
                }
            }
        }
        buf.push_str(if svg {
            "\"/>\n"
        } else if stroke.is_some() {
            "S\n"
        } else {
            "f*\n"
        });
    }
}
