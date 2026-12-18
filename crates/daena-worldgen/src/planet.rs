//! Star, orbit and the knobs that shift the energy-balance climate.
//!
//! Derived quantities use a 365.25-day year scaled by Kepler's law. The solar
//! constant is the Earth value `1361 W/m²` at 1 AU and one solar luminosity.

use crate::WorldError;

/// Fixed time unit for geological rates, independent of the planet's orbit.
pub(crate) const JULIAN_YEAR_SECONDS: f64 = 31_557_600.0;

pub const DEFAULT_DENSITY_KG_M3: u32 = 5514;
pub const DEFAULT_PRESSURE_PA: u32 = 101_325;
pub const PRESSURE_RANGE_PA: std::ops::RangeInclusive<u32> = 20_000..=300_000;
pub const DENSITY_RANGE_KG_M3: std::ops::RangeInclusive<u32> = 1000..=12_000;

/// Gravitational acceleration at the surface of a sphere, without rotation.
pub const fn surface_gravity_m_s2(radius_m: f64, mean_density_kg_m3: u32) -> f64 {
    (4.0 / 3.0) * std::f64::consts::PI * 6.67430e-11 * mean_density_kg_m3 as f64 * radius_m
}

const REFERENCE_G: f64 = surface_gravity_m_s2(6_371_000., DEFAULT_DENSITY_KG_M3);
const DRY_CP: f64 = 1004.;
const DRY_R: f64 = 287.05;
const REFERENCE_T_K: f64 = 288.15;
const TROPOPAUSE_DROP_K: f64 = 71.5;

/// Hydrostatic reference profile for a fixed dry mixture. Scale the
/// environmental lapse as a constant fraction of the dry adiabat g/cp.
#[derive(Clone, Copy, Debug)]
pub struct Atmosphere {
    gravity: f64,
    pressure: f64,
}

impl Atmosphere {
    pub fn gravity_m_s2(self) -> f64 {
        self.gravity
    }

    pub(crate) fn gravity_ratio(self) -> f64 {
        self.gravity / REFERENCE_G
    }

    /// Also the air density ratio at fixed temperature and composition.
    pub(crate) fn pressure_ratio(self) -> f64 {
        self.pressure / f64::from(DEFAULT_PRESSURE_PA)
    }

    /// Temperature difference from sea level in the reference column.
    pub fn cooling_k(self, height_m: f64) -> f64 {
        (0.0065 * self.gravity_ratio() * height_m).min(TROPOPAUSE_DROP_K)
    }

    /// Integrate dp/dz = -p g/(R T) through a linear troposphere
    /// and an isothermal layer above it. Heights are relative to sea level.
    pub fn pressure_pa(self, height_m: f64) -> f64 {
        if height_m == 0. {
            return self.pressure;
        }
        let drop = 0.0065 * self.gravity_ratio() * height_m;
        let exponent = REFERENCE_G / (DRY_R * 0.0065);
        let t = REFERENCE_T_K - drop.min(TROPOPAUSE_DROP_K);
        let p = self.pressure * (t / REFERENCE_T_K).powf(exponent);
        if drop > TROPOPAUSE_DROP_K {
            p * (-exponent * (drop - TROPOPAUSE_DROP_K) / t).exp()
        } else {
            p
        }
    }

    pub fn column_mass_kg_m2(self, height_m: f64) -> f64 {
        self.pressure_pa(height_m) / self.gravity
    }

    pub fn heat_capacity_j_m2_k(self, height_m: f64) -> f64 {
        DRY_CP * self.column_mass_kg_m2(height_m)
    }
}

/// Orbit and radiative settings. Validated with [`crate::WorldSettings`].
#[derive(Clone, Copy, Debug)]
pub struct PlanetSettings {
    /// Planet bulk density, kg/m³.
    pub mean_density_kg_m3: u32,
    /// Reference air pressure at sea level, Pa.
    pub surface_pressure_pa: u32,
    /// Absolute salinity of the ocean in milligrams of salt per kg of solution.
    pub ocean_salinity_mg_kg: u32,
    /// Star luminosity in solar units.
    pub star_luminosity: f64,
    /// Star mass in solar units.
    pub star_mass: f64,
    /// Semi-major axis in astronomical units.
    pub orbit_au: f64,
    /// Orbital eccentricity.
    pub eccentricity: f64,
    /// Longitude of perihelion, degrees from the northern-hemisphere spring equinox.
    pub perihelion_deg: f64,
    /// Obliquity in degrees.
    pub axial_tilt_deg: f64,
    /// Sidereal day length in hours.
    pub rotation_hours: f64,
    /// Extra trapped longwave, W/m². Positive warms.
    pub greenhouse_wm2: f64,
    /// Artistic temperature offset, °C. Positive warms.
    pub temperature_offset_c: f64,
    /// Multiplier on evaporative supply.
    pub precipitation_scale: f64,
}

impl Default for PlanetSettings {
    fn default() -> Self {
        Self {
            mean_density_kg_m3: DEFAULT_DENSITY_KG_M3,
            surface_pressure_pa: DEFAULT_PRESSURE_PA,
            ocean_salinity_mg_kg: crate::DEFAULT_OCEAN_SALINITY_MG_KG,
            star_luminosity: 1.0,
            star_mass: 1.0,
            orbit_au: 1.0,
            eccentricity: 0.0167,
            perihelion_deg: 283.0,
            axial_tilt_deg: 23.44,
            rotation_hours: 24.0,
            greenhouse_wm2: 0.0,
            temperature_offset_c: 0.0,
            precipitation_scale: 1.0,
        }
    }
}

impl PlanetSettings {
    pub fn atmosphere(&self, radius_m: f64) -> Atmosphere {
        Atmosphere {
            gravity: surface_gravity_m_s2(radius_m, self.mean_density_kg_m3),
            pressure: f64::from(self.surface_pressure_pa),
        }
    }

    /// Add an epoch or retained-heat offset to the authored offset.
    #[must_use]
    pub fn with_temperature_offset(mut self, offset_c: f64) -> Self {
        self.temperature_offset_c += offset_c;
        self
    }

    /// Reject values outside the supported planetary ranges.
    pub fn validate(&self) -> Result<(), WorldError> {
        if self.ocean_salinity_mg_kg > crate::MAX_OCEAN_SALINITY_MG_KG {
            return Err(WorldError::InvalidSettings(
                "ocean_salinity_mg_kg must be in [0, 42000]".into(),
            ));
        }
        if !DENSITY_RANGE_KG_M3.contains(&self.mean_density_kg_m3) {
            return Err(WorldError::InvalidSettings(
                "mean_density_kg_m3 must be in [1000, 12000]".into(),
            ));
        }
        if !PRESSURE_RANGE_PA.contains(&self.surface_pressure_pa) {
            return Err(WorldError::InvalidSettings(
                "surface_pressure_pa must be in [20000, 300000]".into(),
            ));
        }
        check_range("star_luminosity", self.star_luminosity, 0.05, 20.0, true)?;
        check_range("star_mass", self.star_mass, 0.1, 5.0, true)?;
        check_range("orbit_au", self.orbit_au, 0.1, 20.0, true)?;
        check_range("eccentricity", self.eccentricity, 0.0, 0.6, true)?;
        if !self.perihelion_deg.is_finite()
            || self.perihelion_deg < 0.0
            || self.perihelion_deg >= 360.0
        {
            return Err(WorldError::InvalidSettings(format!(
                "perihelion_deg must be in [0, 360), got {}",
                self.perihelion_deg
            )));
        }
        check_range("axial_tilt_deg", self.axial_tilt_deg, 0.0, 90.0, true)?;
        check_range("rotation_hours", self.rotation_hours, 2.0, 2400.0, true)?;
        check_range("greenhouse_wm2", self.greenhouse_wm2, -60.0, 120.0, true)?;
        check_range(
            "temperature_offset_c",
            self.temperature_offset_c,
            -40.0,
            40.0,
            true,
        )?;
        check_range(
            "precipitation_scale",
            self.precipitation_scale,
            0.05,
            4.0,
            true,
        )?;
        Ok(())
    }

    /// Top-of-atmosphere flux at the mean orbital distance, W/m².
    pub fn solar_constant(&self) -> f64 {
        1361.0 * self.star_luminosity / (self.orbit_au * self.orbit_au)
    }

    /// Sidereal year in seconds, `3.15576e7 · a^1.5 / sqrt(M)`.
    pub fn year_seconds(&self) -> f64 {
        JULIAN_YEAR_SECONDS * self.orbit_au.powf(1.5) / self.star_mass.sqrt()
    }

    /// Mean month in seconds. Twelve months make one year.
    pub fn month_seconds(&self) -> f64 {
        self.year_seconds() / 12.0
    }

    /// Duration of each 30° solar-longitude sector in mean months.
    /// Sector 0 is centred on the northern spring equinox. Equal angles
    /// span unequal times on eccentric orbits (Kepler's second law).
    pub fn orbital_month_weights(&self) -> [f64; 12] {
        let e = self.eccentricity;
        if e == 0.0 {
            return [1.0; 12];
        }
        let width = std::f64::consts::TAU / 12.0;
        let minor = (1.0 - e * e).sqrt();
        let mean_anomaly = |boundary: usize| {
            let nu = (boundary as f64 - 0.5) * width - self.perihelion_deg.to_radians();
            let eccentric = (minor * nu.sin()).atan2(nu.cos() + e);
            eccentric - e * eccentric.sin()
        };
        let mut start = mean_anomaly(0);
        std::array::from_fn(|month| {
            let end = mean_anomaly(month + 1);
            let weight = (end - start).rem_euclid(std::f64::consts::TAU) / width;
            start = end;
            weight
        })
    }
}

fn check_range(
    name: &str,
    value: f64,
    lo: f64,
    hi: f64,
    inclusive: bool,
) -> Result<(), WorldError> {
    let ok = value.is_finite()
        && if inclusive {
            (lo..=hi).contains(&value)
        } else {
            value >= lo && value < hi
        };
    if ok {
        Ok(())
    } else {
        Err(WorldError::InvalidSettings(format!(
            "{name} must be in [{lo}, {hi}], got {value}"
        )))
    }
}
