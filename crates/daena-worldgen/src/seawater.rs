//! Bulk properties of a uniform surface ocean. Absolute salinity is the
//! mass of salt per mass of solution, independent of water inventory.
use crate::PlanetSettings;

pub const DEFAULT_OCEAN_SALINITY_MG_KG: u32 = 35_000;
pub const MAX_OCEAN_SALINITY_MG_KG: u32 = 42_000;

#[derive(Clone, Copy, Debug)]
pub struct OceanProperties {
    pub freezing_c: f64,
    pub density_kg_m3: f64,
    pub specific_heat_j_kg_k: f64,
    /// Liquid mass excluding the dissolved solids, available to freeze.
    pub water_kg_m3: f64,
    /// Saturation vapour pressure relative to pure liquid water.
    pub water_activity: f64,
}

impl OceanProperties {
    pub fn volumetric_heat_j_m3_k(self) -> f64 {
        self.density_kg_m3 * self.specific_heat_j_kg_k
    }
}

impl PlanetSettings {
    /// The climate model uses a single set of properties per solve.
    /// Reference pressure is 0 dbar sea pressure. Evaluate density and
    /// heat capacity at 10 °C, freezing at air saturation.
    pub fn ocean_properties(&self) -> OceanProperties {
        let s = f64::from(self.ocean_salinity_mg_kg) / 1000.;
        let root = s.sqrt();
        // Least-squares fits to GSW 3.6.23 t_freezing, rho_t_exact and
        // cp_t_exact on 0..=42 g/kg at 0.01 intervals. Fix the freshwater
        // intercepts, including the engine's 0 °C freshwater convention.
        let freezing_c = s
            * (-0.05821993056
                + 0.00266263964 * root
                + s * (-0.00043521929 + s * (3.36727530e-6 - s * 2.42962781e-8)));
        let density_kg_m3 = 999.70248169
            + s * (0.788579721 - 0.00638447925 * root
                + s * (0.00079294227 + s * (-3.30960721e-6 + s * 1.04008771e-8)));
        let specific_heat_j_kg_k =
            4195.14438588 + s * (-6.53565811 + 0.0698156415 * root + 0.00823294237 * s);
        OceanProperties {
            freezing_c,
            density_kg_m3,
            specific_heat_j_kg_k,
            water_kg_m3: density_kg_m3 * (1. - s / 1000.),
            // Nayar et al. (2016), doi:10.1016/j.desal.2016.02.024.
            water_activity: (-s * (4.58180e-4 + 2.04430e-6 * s)).exp(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn surface_properties_match_teos_10() {
        for (salt, freezing, density, cp) in [
            (0, 0.000119267, 999.702482, 4195.144386),
            (250, -0.014260184, 999.898915, 4193.519713),
            (7500, -0.405036409, 1005.528910, 4148.024038),
            (15000, -0.806447013, 1011.328060, 4103.017848),
            (35000, -1.911627536, 1026.825860, 3990.937928),
            (42000, -2.314234956, 1032.270899, 3954.172852),
        ] {
            let planet = PlanetSettings {
                ocean_salinity_mg_kg: salt,
                ..Default::default()
            };
            planet.validate().unwrap();
            let water = planet.ocean_properties();
            assert!((water.freezing_c - freezing).abs() < 0.00013);
            assert!((water.density_kg_m3 - density).abs() < 0.0001);
            assert!((water.specific_heat_j_kg_k - cp).abs() < 0.0001);
            assert!((0.975..=1.).contains(&water.water_activity));
        }
        let mut planet = PlanetSettings::default();
        assert_eq!(planet.ocean_salinity_mg_kg, 35000);
        planet.ocean_salinity_mg_kg = 42001;
        assert!(planet.validate().is_err());
    }
}
