//! Water balance shared by erosion routing and final lake settlement.

/// Ignore millimetre-scale noise at the spill in both elevation grids.
pub(crate) fn below_spill(height: f32, spill: f32) -> bool {
    f64::from(height) < f64::from(spill) - 1.0e-3
}

/// Start with catchment runoff R = P − AET on every cell. Flooding a cell
/// replaces R with P − PET, so only PET − AET is an additional loss.
/// Fu's AET is bounded by PET. Clamp roundoff at that limit.
pub(crate) fn lake_loss_mm(runoff: f32, precipitation: f32, pet: f32) -> f64 {
    (f64::from(runoff.max(0.0)) + f64::from(pet) - f64::from(precipitation)).max(0.0)
}

/// Signed volume left at the sill over a common interval. Resolve ties
/// symmetrically at input depth precision so summation order cannot turn
/// an exactly balanced flat basin into either a playa or a spilling lake.
pub(crate) fn spill_balance_m3(inflow: f64, demand: f64) -> f64 {
    let net = inflow - demand;
    if net.abs() <= inflow * f64::from(f32::EPSILON) {
        0.0
    } else {
        net
    }
}
