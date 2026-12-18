//! Priority-flood drainage, lakes, rivers and ice on the finished surface.
//!
//! Elevation is read and never written. The heap key is `(filled elevation,
//! push sequence)`, so equal levels pop in push order and the network does
//! not depend on thread count. Sums run in that fixed order.

use std::cmp::Ordering;
use std::collections::BinaryHeap;

use crate::grid::{CubeSphere, NONE};
use crate::{ClimateSummary, WorldError, WorldSettings};

const ICE_SHEET_M2: f64 = 2.0e11;

/// Fresh water that spills, a closed salt lake, or a salt flat.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum LakeKind {
    Fresh = 0,
    Saline = 1,
    SaltFlat = 2,
}

/// One settled lake. Flux totals cover one planetary orbit.
#[derive(Clone, Debug, PartialEq)]
pub struct Lake {
    pub id: u32,
    pub kind: LakeKind,
    /// Lowest cell of the settled lake.
    pub minimum_cell: u32,
    /// Outlet sill, including any inner saddle exposed at settlement.
    pub spill_cell: u32,
    /// Water surface, metres. The spill elevation when the lake is full.
    pub level_m: f64,
    /// Includes any fractional shoreline at zero depth. For a salt flat
    /// this reports the dry footprint of the lowest cell.
    pub area_m2: f64,
    /// `Σ (level − h) · area` over the flooded cells.
    pub volume_m3: f64,
    /// Additional evaporation relative to the land runoff budget, m³/orbit.
    pub evaporated_m3: f64,
    /// Total overflow in m³/orbit. A flat divide can supply more than
    /// one neighbour at the same level. `spill_cell` is the primary sill.
    pub outflow_m3: f64,
    /// Land runoff over the catchment plus upstream spills, m³/orbit.
    pub inflow_m3: f64,
}

/// Where a traced river stops.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum RiverEnd {
    Ocean = 0,
    Lake = 1,
    Confluence = 2,
}

/// One path from a river head to the ocean, a lake, or a cell already traced.
#[derive(Clone, Debug, PartialEq)]
pub struct RiverSegment {
    pub cells: Vec<u32>,
    pub end: RiverEnd,
    pub max_discharge_m3s: f64,
}

/// Drainage products. `receiver[k]` is the downstream cell, or `k` at a root.
#[derive(Clone, Debug, PartialEq)]
pub struct Hydrology {
    pub lakes: Vec<Lake>,
    pub rivers: Vec<RiverSegment>,
    /// `NONE` when the cell is not under a settled lake.
    pub lake_id: Vec<u32>,
    /// Discharge after lake settlement, m³/s. Ocean cells hold what flowed in.
    pub discharge_m3s: Vec<f64>,
    /// Melt of ice supplied by upstream glaciers, m³ per orbit, in
    /// addition to local runoff in the climate summary.
    pub glacier_melt_m3: f64,
    /// Local releases from delivered land ice, in mm per orbit. Only
    /// positive sources are retained, in the deterministic flood order.
    pub glacier_sources_mm: Vec<(u32, f32)>,
    /// `0` none, `1` glacier, `2` ice sheet.
    pub ice_cover: Vec<u8>,
    /// Water receiver after settlement. Closed lakes and ocean outlets have self roots.
    pub receiver: Vec<u32>,
    /// Priority-flood surface, metres.
    pub filled_m: Vec<f32>,
    /// Traversal retained only for checking receiver order.
    #[cfg(test)]
    pub(crate) pop_order: Vec<u32>,
    /// Exit cell of a settled lake for the flow monotonicity check.
    #[cfg(test)]
    pub(crate) lake_exit: Vec<u8>,
}

/// `(filled elevation, push sequence)` min-heap. `Ord` is reversed for [`BinaryHeap`].
#[derive(Clone, Copy)]
struct FloodKey {
    elev: f32,
    seq: u32,
    cell: u32,
}

impl PartialEq for FloodKey {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for FloodKey {}

impl PartialOrd for FloodKey {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for FloodKey {
    fn cmp(&self, other: &Self) -> Ordering {
        other
            .elev
            .total_cmp(&self.elev)
            .then_with(|| other.seq.cmp(&self.seq))
            .then_with(|| other.cell.cmp(&self.cell))
    }
}

struct Depression {
    spill: u32,
    start: usize,
    end: usize,
}

pub(crate) struct Flood {
    receiver: Vec<u32>,
    // Every filled height is one of the input f32 heights. Keep that
    // exact value through the flood and move the buffer into Hydrology.
    filled: Vec<f32>,
    pop_order: Vec<u32>,
    depressions: Vec<Depression>,
}

/// Build lakes, rivers and ice for the same orbit as the climate summary.
pub(crate) fn build(
    grid: &CubeSphere,
    elevation: &[f32],
    ocean: &[u8],
    climate: &ClimateSummary,
    settings: &WorldSettings,
    early: Option<Flood>,
    cancelled: &dyn Fn() -> bool,
) -> Result<Hydrology, WorldError> {
    let n = grid.cell_count();
    if elevation.len() != n
        || ocean.len() != n
        || climate.runoff_mm.len() != n
        || climate.p_annual_mm.len() != n
        || climate.pet_annual_mm.len() != n
        || climate.ice_balance_mm.len() != n
    {
        return Err(WorldError::Internal(
            "hydrology inputs do not match the terrain grid".to_string(),
        ));
    }
    if cancelled() {
        return Err(WorldError::Cancelled);
    }
    let mut flood = match early {
        Some(flood) => flood,
        None => priority_flood(grid, elevation, ocean, Vec::new(), cancelled)?,
    };
    if cancelled() {
        return Err(WorldError::Cancelled);
    }
    // Ice and water both follow the same flood receivers, but only the
    // final water discharge survives. Route the land ice first so the
    // two full-resolution f64 volumes never overlap.
    let mut discharge = vec![0.0; n];
    let mut glacier_sources_mm = Vec::new();
    let (ice_cover, glacier_melt_m3) = cover_ice(
        grid,
        ocean,
        &climate.ice_balance_mm,
        &flood,
        &mut discharge,
        &mut glacier_sources_mm,
        cancelled,
    )?;
    if cancelled() {
        return Err(WorldError::Cancelled);
    }
    let water = settle_water(
        grid,
        elevation,
        ocean,
        climate,
        &mut flood,
        &mut discharge,
        cancelled,
    )?;
    if cancelled() {
        return Err(WorldError::Cancelled);
    }
    drop(flood.depressions);
    #[cfg(not(test))]
    drop(flood.pop_order);
    let rivers = trace_rivers(
        ocean,
        &water.lake_id,
        &flood.receiver,
        &mut discharge,
        settings,
    );
    if cancelled() {
        return Err(WorldError::Cancelled);
    }
    Ok(Hydrology {
        lakes: water.lakes,
        rivers,
        lake_id: water.lake_id,
        discharge_m3s: discharge,
        glacier_melt_m3,
        glacier_sources_mm,
        ice_cover,
        receiver: flood.receiver,
        filled_m: flood.filled,
        #[cfg(test)]
        pop_order: flood.pop_order,
        #[cfg(test)]
        lake_exit: water.lake_exit,
    })
}

pub(crate) fn priority_flood(
    grid: &CubeSphere,
    elevation: &[f32],
    ocean: &[u8],
    mut pop_order: Vec<u32>,
    cancelled: &dyn Fn() -> bool,
) -> Result<Flood, WorldError> {
    let n = grid.cell_count();
    // A cell acquires a receiver (itself for a root) on its first push.
    let mut receiver = vec![NONE; n];
    let mut filled = vec![0.0; n];
    let mut heap = BinaryHeap::new();
    let mut seq = 0u32;
    let mut seeded = false;
    // The final routing index already allocated one slot per land
    // cell and coastal seed. Preserve only the allocation, never its order.
    pop_order.clear();
    for cell in 0..n {
        if ocean[cell] != 1 || !touches_land(grid, ocean, cell as u32) {
            continue;
        }
        seeded = true;
        let elev = elevation[cell];
        filled[cell] = elevation[cell];
        receiver[cell] = cell as u32;
        seq += 1;
        heap.push(FloodKey {
            elev,
            seq,
            cell: cell as u32,
        });
    }
    if !seeded {
        if let Some(root) = lowest_land(elevation, ocean) {
            seeded = true;
            let elev = elevation[root];
            filled[root] = elevation[root];
            receiver[root] = root as u32;
            seq += 1;
            heap.push(FloodKey {
                elev,
                seq,
                cell: root as u32,
            });
        }
    }
    let mut depressions: Vec<Depression> = Vec::new();
    // Visit the connected bed below a sill as a single block. Two
    // disconnected bowls can share a spill cell without sharing water.
    // The order buffer doubles as a FIFO for each bed. Only the dry
    // frontier needs a heap entry.
    while let Some(item) = heap.pop() {
        let spill = item.cell;
        pop_order.push(spill);
        if pop_order.len().is_multiple_of(4096) && cancelled() {
            return Err(WorldError::Cancelled);
        }
        for nb in grid.neighbors(spill) {
            if nb == NONE || receiver[nb as usize] != NONE || ocean[nb as usize] == 1 {
                continue;
            }
            let start = pop_order.len();
            let mut head = start;
            let mut visit = |from: u32, to: u32, order: &mut Vec<u32>| {
                let k = to as usize;
                if receiver[k] != NONE || ocean[k] == 1 {
                    return;
                }
                receiver[k] = from;
                filled[k] = elevation[k].max(item.elev);
                if crate::water::below_spill(elevation[k], item.elev) {
                    order.push(to);
                } else {
                    seq += 1;
                    heap.push(FloodKey {
                        elev: filled[k],
                        seq,
                        cell: to,
                    });
                }
            };
            visit(spill, nb, &mut pop_order);
            while head < pop_order.len() {
                if head.is_multiple_of(4096) && cancelled() {
                    return Err(WorldError::Cancelled);
                }
                let c = pop_order[head];
                head += 1;
                for k in grid.neighbors(c) {
                    if k != NONE {
                        visit(c, k, &mut pop_order);
                    }
                }
            }
            if start < head {
                depressions.push(Depression {
                    spill,
                    start,
                    end: head,
                });
            }
        }
    }
    if seeded {
        for cell in 0..n {
            if ocean[cell] == 0 && receiver[cell] == NONE {
                return Err(WorldError::Internal(
                    "priority flood missed a land cell".to_string(),
                ));
            }
        }
    }
    Ok(Flood {
        receiver,
        filled,
        pop_order,
        depressions,
    })
}

fn touches_land(grid: &CubeSphere, ocean: &[u8], cell: u32) -> bool {
    grid.neighbors(cell)
        .into_iter()
        .any(|nb| nb != NONE && ocean[nb as usize] == 0)
}

fn lowest_land(elevation: &[f32], ocean: &[u8]) -> Option<usize> {
    let mut best: Option<(f64, usize)> = None;
    for (cell, &h) in elevation.iter().enumerate() {
        if ocean[cell] != 0 {
            continue;
        }
        let height = f64::from(h);
        match best {
            None => best = Some((height, cell)),
            Some((old, id)) => {
                let order = height.total_cmp(&old);
                if order == Ordering::Less || (order == Ordering::Equal && cell < id) {
                    best = Some((height, cell));
                }
            }
        }
    }
    best.map(|(_, cell)| cell)
}

struct SettledWater {
    lakes: Vec<Lake>,
    lake_id: Vec<u32>,
    #[cfg(test)]
    lake_exit: Vec<u8>,
}

fn settle_water(
    grid: &CubeSphere,
    elevation: &[f32],
    ocean: &[u8],
    climate: &ClimateSummary,
    flood: &mut Flood,
    q: &mut [f64],
    cancelled: &dyn Fn() -> bool,
) -> Result<SettledWater, WorldError> {
    let mut water = SettledWater {
        lakes: Vec::new(),
        lake_id: vec![NONE; grid.cell_count()],
        #[cfg(test)]
        lake_exit: vec![0; grid.cell_count()],
    };
    let basin = BasinClimate {
        grid,
        elevation,
        climate,
    };
    let mut end = flood.pop_order.len();
    let mut work = PoolWork::default();
    while end > 0 {
        if end.is_multiple_of(4096) && cancelled() {
            return Err(WorldError::Cancelled);
        }
        if flood.depressions.last().is_some_and(|dep| dep.end == end) {
            let dep = flood.depressions.pop().unwrap();
            let cells = &mut flood.pop_order[dep.start..end];
            end = dep.start;
            let mut inflow = 0.0;
            let mut demand = 0.0;
            for &c in cells.iter() {
                q[c as usize] += runoff_m3(grid, climate, c as usize);
                inflow += q[c as usize];
                demand += basin.loss(c);
            }
            let net = crate::water::spill_balance_m3(inflow, demand);
            if net < 0.0 && inflow > 0.0 {
                work.settle_closed(
                    &basin,
                    cells,
                    dep.spill,
                    &mut water,
                    &mut flood.receiver,
                    q,
                    cancelled,
                )?;
                continue;
            }
            // Keep the flood's downhill order for full or empty beds.
            for &c in cells.iter().skip(1).rev() {
                q[flood.receiver[c as usize] as usize] += q[c as usize];
            }
            if inflow > 0.0 {
                #[cfg(test)]
                {
                    water.lake_exit[cells[0] as usize] = 1;
                }
                if net == 0.0 {
                    flood.receiver[cells[0] as usize] = cells[0];
                }
                q[dep.spill as usize] += net;
                water.record(
                    &basin,
                    cells,
                    dep.spill,
                    f64::from(flood.filled[dep.spill as usize]),
                    0.0,
                    inflow,
                    net,
                );
            }
        } else {
            end -= 1;
            let cell = flood.pop_order[end];
            let c = cell as usize;
            if ocean[c] == 0 {
                q[c] += runoff_m3(grid, climate, c);
                let dest = flood.receiver[c];
                if dest != cell {
                    q[dest as usize] += q[c];
                }
            }
        }
    }
    Ok(water)
}

fn runoff_m3(grid: &CubeSphere, climate: &ClimateSummary, cell: usize) -> f64 {
    f64::from(climate.runoff_mm[cell]).max(0.0) / 1000.0 * grid.area_m2(cell as u32)
}

struct BasinClimate<'a> {
    grid: &'a CubeSphere,
    elevation: &'a [f32],
    climate: &'a ClimateSummary,
}

impl BasinClimate<'_> {
    fn loss(&self, cell: u32) -> f64 {
        let i = cell as usize;
        let depth = crate::water::lake_loss_mm(
            self.climate.runoff_mm[i],
            self.climate.p_annual_mm[i],
            self.climate.pet_annual_mm[i],
            self.climate.ice_balance_mm[i],
        );
        depth / 1000.0 * self.grid.area_m2(cell)
    }
}

impl SettledWater {
    #[allow(clippy::too_many_arguments)]
    fn record(
        &mut self,
        basin: &BasinClimate<'_>,
        cells: &[u32],
        spill: u32,
        level: f64,
        shore: f64,
        inflow: f64,
        outflow: f64,
    ) {
        let id = self.lakes.len() as u32;
        let mut area = shore;
        let mut volume = 0.0;
        let mut minimum = cells[0];
        for &cell in cells {
            self.lake_id[cell as usize] = id;
            let a = basin.grid.area_m2(cell);
            area += a;
            let h = basin.elevation[cell as usize];
            volume += (level - f64::from(h)).max(0.0) * a;
            if (h, cell) < (basin.elevation[minimum as usize], minimum) {
                minimum = cell;
            }
        }
        self.lakes.push(Lake {
            id,
            kind: if outflow > 0.0 {
                LakeKind::Fresh
            } else if volume > 0.0 {
                LakeKind::Saline
            } else {
                LakeKind::SaltFlat
            },
            minimum_cell: minimum,
            spill_cell: spill,
            level_m: level,
            area_m2: area,
            volume_m3: volume,
            evaporated_m3: inflow - outflow,
            outflow_m3: outflow,
            inflow_m3: inflow,
        });
    }
}

// One leaf per local minimum and one branch per joining saddle. The
// demand of a child stops just below the saddle joining it to its sibling.
#[derive(Default)]
struct Pool {
    parent: usize,
    root: usize,
    join: Option<Join>,
    inflow: f64,
    demand: f64,
}

#[derive(Clone, Copy)]
struct Join {
    sides: [usize; 2],
    edge: [u32; 2],
    band: Band,
}

/// All cells of a connected shoreline at one height. Flood the same
/// fraction of each cell, including where several saddles meet.
#[derive(Clone, Copy, Default)]
struct Band {
    area_m2: f64,
    loss_m3: f64,
}

impl Band {
    fn area_for(self, available: f64) -> f64 {
        if self.loss_m3 > 0.0 {
            self.area_m2 * (available / self.loss_m3).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }
}

#[derive(Default)]
struct PoolWork {
    pools: Vec<Pool>,
    sinks: Vec<usize>,
    pending: Vec<BasinTask>,
    groups: Vec<Group>,
    walk: Vec<usize>,
}

#[derive(Clone, Copy)]
struct Outlet {
    exit: u32,
    dest: u32,
    flow: f64,
    lateral: f64,
}

impl Outlet {
    fn total(self) -> f64 {
        self.flow + self.lateral
    }
}

#[derive(Clone, Copy)]
struct BasinTask {
    node: usize,
    spill: u32,
    outlet: Option<Outlet>,
    band: Band,
}

#[derive(Default)]
struct Group {
    cells: Vec<u32>,
    spill: u32,
    outlet: Option<Outlet>,
    band: Band,
    inflow: f64,
}

impl PoolWork {
    fn root(&mut self, mut i: usize) -> usize {
        while self.pools[i].root != i {
            let parent = self.pools[i].root;
            self.pools[i].root = self.pools[parent].root;
            i = parent;
        }
        i
    }

    // Order each plateau from its downhill edges inward. An arbitrary
    // cell ID must not create an extra pit on a flat that already drains.
    // Each enclosed flat starts from one deterministic seed.
    fn order_flats(basin: &BasinClimate<'_>, cells: &mut [u32], index: &mut [u32]) {
        for (i, &c) in cells.iter().enumerate() {
            index[c as usize] = i as u32;
        }
        let mut start = 0;
        while start < cells.len() {
            let height = basin.elevation[cells[start] as usize];
            let mut end = start + 1;
            while end < cells.len() && basin.elevation[cells[end] as usize] == height {
                end += 1;
            }
            if end > start + 1 {
                let mut tail = start;
                let enqueue = |i: usize, tail: &mut usize, cells: &mut [u32], index: &mut [u32]| {
                    cells.swap(*tail, i);
                    index[cells[*tail] as usize] = *tail as u32;
                    index[cells[i] as usize] = i as u32;
                    *tail += 1;
                };
                for i in start..end {
                    if basin.grid.neighbors(cells[i]).into_iter().any(|n| {
                        if n == NONE {
                            return false;
                        }
                        let pos = index[n as usize] as usize;
                        pos < start && cells[pos] == n
                    }) {
                        enqueue(i, &mut tail, cells, index);
                    }
                }
                for head in start..end {
                    if head == tail {
                        tail += 1;
                    }
                    for n in basin.grid.neighbors(cells[head]) {
                        if n == NONE {
                            continue;
                        }
                        let pos = index[n as usize] as usize;
                        if (tail..end).contains(&pos) && cells[pos] == n {
                            enqueue(pos, &mut tail, cells, index);
                        }
                    }
                }
            }
            start = end;
        }
    }

    // Sweep the bed from low to high. Each cell drains to a lower
    // neighbour. When distinct catchments meet, retain the pass between
    // them, including which side receives runoff from the pass itself.
    fn build(
        &mut self,
        basin: &BasinClimate<'_>,
        order: &[u32],
        index: &[u32],
        receiver: &mut [u32],
        q: &[f64],
        cancelled: &dyn Fn() -> bool,
    ) -> Result<(), WorldError> {
        self.pools.clear();
        self.sinks.clear();
        let mut band_start = 0;
        let mut first_node = 0;
        for i in 0..order.len() {
            if i.is_multiple_of(4096) && cancelled() {
                return Err(WorldError::Cancelled);
            }
            let c = order[i];
            let mut lower = [(0usize, 0u32); 8];
            let mut count = 0;
            let mut best = 0;
            let mut slope = -1.0;
            for (k, n) in basin.grid.neighbors(c).into_iter().enumerate() {
                if n == NONE {
                    continue;
                }
                let j = index[n as usize] as usize;
                if j >= i || order[j] != n {
                    continue;
                }
                let s = (basin.elevation[c as usize] - basin.elevation[n as usize])
                    / basin.grid.neighbor_distance(c, k);
                if s > slope {
                    slope = s;
                    best = count;
                }
                lower[count] = (self.sinks[j], n);
                count += 1;
            }
            if count == 0 {
                let id = self.pools.len();
                self.pools.push(Pool {
                    parent: id,
                    root: id,
                    ..Pool::default()
                });
                self.sinks.push(id);
                receiver[c as usize] = c;
            } else {
                lower.swap(0, best);
                self.sinks.push(lower[0].0);
                receiver[c as usize] = lower[0].1;
            }
            let mut root = self.root(self.sinks[i]);
            for &(sink, n) in lower.iter().take(count).skip(1) {
                let other = self.root(sink);
                if root == other {
                    continue;
                }
                let id = self.pools.len();
                let demand = self.pools[root].demand + self.pools[other].demand;
                for child in [root, other] {
                    self.pools[child].root = id;
                    self.pools[child].parent = id;
                }
                self.pools.push(Pool {
                    parent: id,
                    root: id,
                    join: Some(Join {
                        sides: [root, other],
                        edge: [c, n],
                        band: Band::default(),
                    }),
                    demand,
                    inflow: 0.0,
                });
                root = id;
            }
            if i + 1 == order.len()
                || basin.elevation[order[i + 1] as usize] != basin.elevation[c as usize]
            {
                // Charge a tied band as one unit. All passes at this
                // elevation have to be submerged before pooling the beds.
                for j in band_start..=i {
                    let pool = self.root(self.sinks[j]);
                    let loss = basin.loss(order[j]);
                    self.pools[pool].demand += loss;
                    if pool >= first_node {
                        if let Some(join) = &mut self.pools[pool].join {
                            join.band.area_m2 += basin.grid.area_m2(order[j]);
                            join.band.loss_m3 += loss;
                        }
                    }
                }
                for node in first_node..self.pools.len() {
                    let pool = self.root(node);
                    if let Some(top) = self.pools[pool].join {
                        if let Some(join) = &mut self.pools[node].join {
                            join.band = top.band;
                        }
                    }
                }
                band_start = i + 1;
                first_node = self.pools.len();
            }
        }
        // Deliver all dry catchment runoff to its own minimum first.
        for (i, &c) in order.iter().enumerate() {
            self.pools[self.sinks[i]].inflow += q[c as usize];
        }
        for i in 0..self.pools.len() {
            let parent = self.pools[i].parent;
            if parent != i {
                self.pools[parent].inflow += self.pools[i].inflow;
            }
        }
        Ok(())
    }

    fn group(&mut self, task: BasinTask) {
        let node = task.node;
        let id = self.groups.len();
        self.groups.push(Group {
            spill: task.spill,
            outlet: task.outlet,
            band: task.band,
            inflow: self.pools[node].inflow,
            ..Group::default()
        });
        self.walk.push(node);
        while let Some(i) = self.walk.pop() {
            self.pools[i].root = id;
            if let Some(join) = self.pools[i].join {
                self.walk.extend(join.sides);
            }
        }
    }

    // Locate a pass endpoint in the join tree. A transfer contributes to
    // every enclosing budget up to (but not including) the common saddle.
    fn branch(&mut self, sink: usize, node: usize, add: f64) -> usize {
        let mut i = sink;
        loop {
            self.pools[i].inflow += add;
            if self.pools[i].parent == node {
                return i;
            }
            i = self.pools[i].parent;
        }
    }

    // Resolve high divides before lower ones. At a multiway pass, each
    // separate bed has to reach the pass before it can share any surplus.
    fn divide(
        &mut self,
        basin: &BasinClimate<'_>,
        order: &[u32],
        spill: u32,
        index: &[u32],
        q: &mut [f64],
    ) {
        self.groups.clear();
        self.pending.push(BasinTask {
            node: self.pools.len() - 1,
            spill,
            outlet: None,
            band: Band::default(),
        });
        while let Some(task) = self.pending.pop() {
            let node = task.node;
            let Some(join) = self.pools[node].join else {
                self.group(task);
                continue;
            };
            let sill = join.edge[0];
            let [left, right] = join.sides;
            let submerged_cost =
                self.pools[left].demand + self.pools[right].demand + join.band.loss_m3;
            let same_pass = basin.elevation[sill as usize] == basin.elevation[task.spill as usize];
            if !same_pass
                && (task.outlet.is_some()
                    || crate::water::spill_balance_m3(self.pools[node].inflow, submerged_cost)
                        > 0.0)
            {
                self.group(task);
                continue;
            }
            let mut sides = join.sides.map(|id| BasinTask {
                node: id,
                spill: sill,
                outlet: None,
                band: join.band,
            });
            if let Some(outlet) = task.outlet {
                // The outer flow is already promised downstream. Reserve
                // it on the branch that actually touches that outlet.
                let sink = self.sinks[index[outlet.exit as usize] as usize];
                let branch = self.branch(sink, node, 0.0);
                let side = usize::from(branch == join.sides[1]);
                sides[side].outlet = Some(outlet);
                sides[side].spill = task.spill;
            }
            let balances = sides.map(|t| {
                let pool = &self.pools[t.node];
                crate::water::spill_balance_m3(
                    pool.inflow,
                    pool.demand + t.outlet.map_or(0.0, Outlet::total),
                )
            });
            let from = usize::from(balances[1] > balances[0]);
            let to = 1 - from;
            let net = balances[from].min(-balances[to]);
            if net > 0.0 {
                let exit = join.edge[from];
                let dest = join.edge[to];
                self.branch(self.sinks[index[dest as usize] as usize], node, net);
                if let Some(primary) = &mut sides[from].outlet {
                    // A tied divide can feed a second basin at the same
                    // height. The receiver graph has one primary edge.
                    // Book the lateral share directly at its intake.
                    primary.lateral += net;
                    q[dest as usize] += net;
                } else {
                    sides[from].outlet = Some(Outlet {
                        exit,
                        dest,
                        flow: net,
                        lateral: 0.0,
                    });
                }
            }
            // A donor must be settled before the receiving slope.
            if net > 0.0 {
                self.pending.push(sides[to]);
                self.pending.push(sides[from]);
            } else {
                self.pending.extend(sides);
            }
        }
        for (&c, &sink) in order.iter().zip(&self.sinks) {
            self.groups[self.pools[sink].root].cells.push(c);
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn settle_closed(
        &mut self,
        basin: &BasinClimate<'_>,
        cells: &mut [u32],
        spill: u32,
        water: &mut SettledWater,
        receiver: &mut [u32],
        q: &mut [f64],
        cancelled: &dyn Fn() -> bool,
    ) -> Result<(), WorldError> {
        cells.sort_unstable_by(|&a, &b| {
            basin.elevation[a as usize]
                .total_cmp(&basin.elevation[b as usize])
                .then(a.cmp(&b))
        });
        Self::order_flats(basin, cells, &mut water.lake_id);
        self.build(basin, cells, &water.lake_id, receiver, q, cancelled)?;
        self.divide(basin, cells, spill, &water.lake_id, q);
        for &c in cells.iter() {
            water.lake_id[c as usize] = NONE;
        }
        // Keep each receiver before its donors in the traversal.
        let mut end = cells.len();
        for group in &self.groups {
            if cancelled() {
                return Err(WorldError::Cancelled);
            }
            let start = end - group.cells.len();
            let order = &mut cells[start..end];
            end = start;
            let root = group.cells[0];
            let (exit, dest, flow) = group
                .outlet
                .map_or((root, root, 0.0), |o| (o.exit, o.dest, o.flow));
            let outflow = group.outlet.map_or(0.0, Outlet::total);
            if group.inflow == 0.0 {
                order.copy_from_slice(&group.cells);
                continue;
            }
            let (wet, level, shore) = group.shoreline(basin);
            // A flat patch exactly at the pass has no storage. Runoff
            // crossing it bypasses the playa. Only its retained fraction
            // belongs to the dry bottom, never to a zero-depth fresh lake.
            let flat = level <= f64::from(basin.elevation[root as usize]);
            let retained = if flat {
                group.inflow - outflow
            } else {
                group.inflow
            };
            let id = if retained > 0.0 {
                water.record(
                    basin,
                    &group.cells[..wet],
                    group.spill,
                    level,
                    shore,
                    retained,
                    if flat { 0.0 } else { outflow },
                );
                (water.lakes.len() - 1) as u32
            } else {
                NONE
            };
            // The outlet may run across a flat pass at exactly the
            // waterline. Route across the flat without adding storage.
            let mut routed = wet;
            if group.outlet.is_some() {
                while routed < group.cells.len()
                    && f64::from(basin.elevation[group.cells[routed] as usize]) == level
                {
                    routed += 1;
                }
            }
            for (i, &c) in group.cells[..routed].iter().enumerate() {
                receiver[c as usize] = NONE;
                water.lake_id[c as usize] = i as u32;
            }
            receiver[exit as usize] = dest;
            order[0] = exit;
            let mut head = 0;
            let mut tail = 1;
            while head < tail {
                let c = order[head];
                head += 1;
                for n in basin.grid.neighbors(c) {
                    if n != NONE
                        && receiver[n as usize] == NONE
                        && group.cells.get(water.lake_id[n as usize] as usize) == Some(&n)
                    {
                        receiver[n as usize] = c;
                        order[tail] = n;
                        tail += 1;
                    }
                }
            }
            for (i, &c) in group.cells[..routed].iter().enumerate() {
                water.lake_id[c as usize] = if i < wet { id } else { NONE };
            }
            if tail != routed {
                return Err(WorldError::Internal(
                    "lake bed is disconnected at its settled level".into(),
                ));
            }
            order[tail..].copy_from_slice(&group.cells[routed..]);
            for &c in order[1..].iter().rev() {
                q[receiver[c as usize] as usize] += q[c as usize];
            }
            if exit != dest {
                #[cfg(test)]
                {
                    water.lake_exit[exit as usize] = 1;
                }
                if water.lake_id[exit as usize] == NONE {
                    q[exit as usize] = flow;
                }
                q[dest as usize] += flow;
            }
        }
        Ok(())
    }
}

impl Group {
    // All cells at the shoreline have zero depth. Use the same fractional
    // coverage across the whole tied band, weighted by local losses.
    fn shoreline(&self, basin: &BasinClimate<'_>) -> (usize, f64, f64) {
        let sill = basin.elevation[self.spill as usize];
        let mut used = 0.0;
        let mut start = 0;
        while start < self.cells.len() {
            let height = basin.elevation[self.cells[start] as usize];
            if height >= sill {
                break;
            }
            let mut end = start;
            let mut band = Band::default();
            while end < self.cells.len() && basin.elevation[self.cells[end] as usize] == height {
                let c = self.cells[end];
                band.loss_m3 += basin.loss(c);
                band.area_m2 += basin.grid.area_m2(c);
                end += 1;
            }
            if crate::water::spill_balance_m3(self.inflow, used + band.loss_m3) < 0.0 {
                if start == 0 {
                    return (1, f64::from(height), 0.0);
                }
                return (start, f64::from(height), band.area_for(self.inflow - used));
            }
            used += band.loss_m3;
            start = end;
        }
        let remaining = self.inflow - used - self.outlet.map_or(0.0, Outlet::total);
        let shore = self.band.area_for(remaining);
        (start.max(1), f64::from(sill), shore)
    }
}

/// `q_ice` follows the flood receivers. A positive-balance region of at least
/// `2·10^11 m²` is an ice sheet; other cells with `q_ice > 0` are glaciers.
fn cover_ice(
    grid: &CubeSphere,
    ocean: &[u8],
    ice_balance_mm: &[f32],
    flood: &Flood,
    q: &mut [f64],
    sources: &mut Vec<(u32, f32)>,
    cancelled: &dyn Fn() -> bool,
) -> Result<(Vec<u8>, f64), WorldError> {
    let n = grid.cell_count();
    let mut cover = vec![0u8; n];
    let mut total_melt = 0.0;
    for (index, &cell) in flood.pop_order.iter().rev().enumerate() {
        if index.is_multiple_of(4096) && cancelled() {
            return Err(WorldError::Cancelled);
        }
        let c = cell as usize;
        if ocean[c] == 1 {
            continue;
        }
        let balance = f64::from(ice_balance_mm[c]) / 1000.0 * grid.area_m2(cell);
        let (ice, melt) = crate::water::route_ice(q[c], balance);
        if ice > 0.0 {
            cover[c] = 1;
            let dest = flood.receiver[c];
            if dest != cell && ocean[dest as usize] == 0 {
                q[dest as usize] += ice;
            }
        }
        // All donors precede this cell. Reuse its slot for the liquid
        // source that settlement will route alongside local runoff.
        if melt > 0. {
            sources.push((cell, (1000. * melt / grid.area_m2(cell)) as f32));
        }
        q[c] = melt;
        total_melt += melt;
    }
    // A positive-balance cell is already glaciated. Mark visited
    // regions in the cover buffer until the final classification.
    const VISITED: u8 = 3;
    let mut region = Vec::new();
    for start in 0..n {
        if cover[start] != 1 || ice_balance_mm[start] <= 0.0 {
            continue;
        }
        region.clear();
        region.push(start as u32);
        cover[start] = VISITED;
        let mut area = 0.0;
        let mut head = 0usize;
        while head < region.len() {
            let c = region[head];
            head += 1;
            area += grid.area_m2(c);
            for nb in grid.neighbors(c) {
                if nb == NONE {
                    continue;
                }
                let j = nb as usize;
                if cover[j] != 1 || ice_balance_mm[j] <= 0.0 {
                    continue;
                }
                cover[j] = VISITED;
                region.push(nb);
            }
        }
        if area >= ICE_SHEET_M2 {
            for &c in &region {
                cover[c as usize] = 2;
            }
        }
    }
    for v in &mut cover {
        if *v == VISITED {
            *v = 1;
        }
    }
    Ok((cover, total_melt))
}

/// Convert settled volumes to mean flow and trace the river network.
fn trace_rivers(
    ocean: &[u8],
    lake_id: &[u32],
    receiver: &[u32],
    discharge: &mut [f64],
    settings: &WorldSettings,
) -> Vec<RiverSegment> {
    #[derive(Clone, Copy, PartialEq)]
    enum Reach {
        None,
        Head,
        Downstream,
        Traced,
    }

    let n = ocean.len();
    let mut reach = vec![Reach::None; n];
    // Convert once after lake losses, including discharges at ocean mouths.
    let orbit_seconds = settings.planet.year_seconds();
    for (cell, q) in discharge.iter_mut().enumerate() {
        // Leave untouched ocean pages zeroed. River mouths with inflow
        // still need the same orbital conversion as their tributaries.
        if *q == 0.0 && ocean[cell] == 1 {
            continue;
        }
        *q /= orbit_seconds;
        if ocean[cell] == 0 && lake_id[cell] == NONE && settings.is_river_flow(*q) {
            reach[cell] = Reach::Head;
        }
    }
    for cell in 0..n {
        if reach[cell] == Reach::None {
            continue;
        }
        let dest = receiver[cell] as usize;
        if dest < n && reach[dest] == Reach::Head {
            reach[dest] = Reach::Downstream;
        }
    }
    // Each head contributes a single segment, already in ascending cell order.
    let mut rivers = Vec::new();
    for cell in 0..n {
        if reach[cell] != Reach::Head {
            continue;
        }
        let mut cells = vec![cell as u32];
        reach[cell] = Reach::Traced;
        let mut max_q = discharge[cell];
        let mut cursor = cell;
        let mut end = RiverEnd::Confluence;
        for _ in 0..n {
            let next = receiver[cursor] as usize;
            if next >= n || next == cursor {
                break;
            }
            if ocean[next] == 1 {
                cells.push(next as u32);
                end = RiverEnd::Ocean;
                break;
            }
            if lake_id[next] != NONE {
                cells.push(next as u32);
                end = RiverEnd::Lake;
                break;
            }
            if reach[next] == Reach::None {
                end = RiverEnd::Confluence;
                break;
            }
            max_q = max_q.max(discharge[next]);
            if reach[next] == Reach::Traced {
                cells.push(next as u32);
                end = RiverEnd::Confluence;
                break;
            }
            cells.push(next as u32);
            reach[next] = Reach::Traced;
            cursor = next;
        }
        rivers.push(RiverSegment {
            cells,
            end,
            max_discharge_m3s: max_q,
        });
    }
    rivers
}

impl Hydrology {
    /// The source hydrology hash; one implementation lives in
    /// `crate::hash_hydrology_with_cancel`.
    pub(crate) fn hash_bits(&self) -> u64 {
        crate::hash_hydrology_with_cancel(self, &|| false)
            .expect("a never-cancelled hash cannot be cancelled")
    }

    /// Great-circle length of every segment, metres.
    pub fn river_length_m(&self, grid: &CubeSphere) -> f64 {
        let mut total = 0.0;
        for river in &self.rivers {
            for pair in river.cells.windows(2) {
                total += cell_distance(grid, pair[0], pair[1]);
            }
        }
        total
    }
}

fn cell_distance(grid: &CubeSphere, a: u32, b: u32) -> f64 {
    let nbs = grid.neighbors(a);
    for (k, nb) in nbs.iter().enumerate() {
        if *nb == b {
            return f64::from(grid.neighbor_distance(a, k));
        }
    }
    let pa = grid.position(a);
    let pb = grid.position(b);
    let dot = (pa[0] * pb[0] + pa[1] * pb[1] + pa[2] * pb[2]).clamp(-1.0, 1.0);
    dot.acos() * grid.radius_m
}
