//! Repeated sampling of a fixed monthly field on the climate grid.
//! Store the twelve values together and prepare the virtual points outside
//! each face once. The slope limit applies after interpolation, just as in
//! the climate downscaler's chart stencil.

use super::{border_count, border_slot, CubeSphere};

type Year = [f64; 12];

#[derive(Debug)]
pub struct MonthlyGrid {
    grid: CubeSphere,
    years: Box<[Year]>,
    bounds: Box<[(Year, Year)]>,
}

impl MonthlyGrid {
    /// The source contains twelve month-major planes on the same grid.
    pub fn new(grid: &CubeSphere, field: &[f32]) -> Self {
        let count = grid.cell_count();
        assert_eq!(field.len(), 12 * count);
        let width = grid.n + 2;
        let mut years = Vec::with_capacity((6 * width * width) as usize);
        let mut bounds = vec![
            ([f64::INFINITY; 12], [f64::NEG_INFINITY; 12]);
            (6 * border_count(width)) as usize
        ];
        for face in 0..6 {
            for y in 0..width {
                for x in 0..width {
                    let value = |cell: u32, m: usize| f64::from(field[m * count + cell as usize]);
                    let Some(slot) = border_slot(width, x, y) else {
                        let cell = grid.id(face, x - 1, y - 1);
                        years.push(std::array::from_fn(|m| value(cell, m)));
                        continue;
                    };
                    let (lo, hi) = &mut bounds[(face * border_count(width) + slot) as usize];
                    let mut months = [0.; 12];
                    for (cell, weight) in grid.corner_coeffs(face, x as i32 - 1, y as i32 - 1) {
                        if weight == 0. {
                            continue;
                        }
                        for m in 0..12 {
                            let t = value(cell, m);
                            months[m] += weight * t;
                            lo[m] = lo[m].min(t);
                            hi[m] = hi[m].max(t);
                        }
                    }
                    years.push(months);
                }
            }
        }
        Self {
            grid: grid.clone(),
            years: years.into(),
            bounds: bounds.into(),
        }
    }

    pub fn heap_bytes(&self) -> usize {
        std::mem::size_of_val(&*self.years) + std::mem::size_of_val(&*self.bounds)
    }

    /// Native monthly means before interpolation. Use these for fields
    /// that require different weights or a nonlinear transform per cell.
    #[inline]
    pub fn cell_year(&self, cell: u32) -> &[f64; 12] {
        let (face, x, y) = self.grid.decode(cell);
        let width = self.grid.n + 2;
        &self.years[((face * width + y + 1) * width + x + 1) as usize]
    }

    /// All monthly means at a direction, before correcting for local height.
    #[inline]
    pub fn sample(&self, direction: impl Into<super::CubePoint>) -> Year {
        let (face, fx, fy) = direction.into().coords(self.grid.n);
        let width = self.grid.n + 2;
        let x = (fx + 0.5) as u32;
        let y = (fy + 0.5) as u32;
        let u = fx + 0.5 - f64::from(x);
        let v = fy + 0.5 - f64::from(y);
        let weights = [(1. - u) * (1. - v), u * (1. - v), (1. - u) * v, u * v];
        let start = ((face * width + y) * width + x) as usize;
        let a = &self.years[start];
        let b = &self.years[start + 1];
        let c = &self.years[start + width as usize];
        let d = &self.years[start + width as usize + 1];
        let mut result = std::array::from_fn(|m| {
            a[m] * weights[0] + b[m] * weights[1] + c[m] * weights[2] + d[m] * weights[3]
        });
        if x == 0 || y == 0 || x == self.grid.n || y == self.grid.n {
            let mut low = [f64::INFINITY; 12];
            let mut high = [f64::NEG_INFINITY; 12];
            for (i, values) in [a, b, c, d].into_iter().enumerate() {
                if weights[i] == 0. {
                    continue;
                }
                let (lo, hi) = match border_slot(width, x + i as u32 % 2, y + i as u32 / 2) {
                    Some(slot) => {
                        let limits = &self.bounds[(face * border_count(width) + slot) as usize];
                        (&limits.0, &limits.1)
                    }
                    None => (values, values),
                };
                for m in 0..12 {
                    low[m] = low[m].min(lo[m]);
                    high[m] = high[m].max(hi[m]);
                }
            }
            for m in 0..12 {
                result[m] = result[m].clamp(low[m], high[m]);
            }
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neighbouring_peaks_in_opposite_seasons_do_not_add() {
        let grid = CubeSphere::new(8, 6_371_000.).unwrap();
        let n = grid.cell_count();
        let mut field = vec![0.; 12 * n];
        for m in 0..12 {
            for y in [3, 4] {
                let t = if m < 6 { 20. } else { -10. };
                field[m * n + grid.id(0, 3, y) as usize] = t;
                field[m * n + grid.id(0, 4, y) as usize] = 10. - t;
            }
        }
        let monthly = MonthlyGrid::new(&grid, &field);
        assert_eq!(monthly.sample([1., 0., 0.]), [5.; 12]);
    }

    #[test]
    fn monthly_samples_match_climate_downscaling_across_faces_and_corners() {
        let grid = CubeSphere::new(8, 6_371_000.).unwrap();
        let fine = CubeSphere::new(32, grid.radius_m).unwrap();
        let n = grid.cell_count();
        let field: Vec<_> = (0..12 * n).map(|i| ((i * 73) % 137) as f32 - 65.).collect();
        let monthly = MonthlyGrid::new(&grid, &field);
        for i in 0..fine.cell_count() {
            let p = fine.position(i as u32);
            let (face, x, y) = grid.face_coords(p);
            let stencil = grid.chart_stencil(face, x, y);
            for (m, t) in monthly.sample(p).into_iter().enumerate() {
                let expected = stencil.sample(&field[m * n..(m + 1) * n]);
                assert!(
                    (t - expected).abs() < 1e-10,
                    "cell {i}, month {m}, {t} vs {expected}"
                );
            }
        }
    }
}
