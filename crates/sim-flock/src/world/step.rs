//! Parallel and single-threaded SoA step execution for [`super::FlockWorld`].

use crate::dynamics::{StepContext, evaluate_agent};
use crate::grid::SpatialGrid;
use crate::preset::FlockParams;
use crate::soa::AgentBuffers;

#[cfg(not(target_arch = "wasm32"))]
const PARALLEL_THRESHOLD: usize = 1_024;

pub(super) fn step_buffers(
    cur: &AgentBuffers,
    grid: &SpatialGrid,
    params: &FlockParams,
    ctx: &StepContext<'_>,
    dst: &mut AgentBuffers,
    worker_cap: usize,
) {
    #[cfg(target_arch = "wasm32")]
    {
        let _ = worker_cap;
        write_range(0, cur, grid, params, ctx, dst);
    }

    #[cfg(not(target_arch = "wasm32"))]
    {
        let n = cur.len();
        if n < PARALLEL_THRESHOLD || worker_cap <= 1 {
            write_range(0, cur, grid, params, ctx, dst);
            return;
        }
        let chunk_len = n.div_ceil(worker_cap);
        std::thread::scope(|scope| {
            let mut rem = ChunkOut::from_buffers(dst);
            let mut start = 0usize;
            while start < n {
                let take = chunk_len.min(n.saturating_sub(start));
                let (mut out, next_rem) = rem.split_at_mut(take);
                rem = next_rem;
                let base = start;
                scope.spawn(move || {
                    fill_chunk(base, cur, grid, params, ctx, &mut out);
                });
                start = start.saturating_add(take);
            }
        });
    }
}

struct ChunkOut<'a> {
    px: &'a mut [f32],
    py: &'a mut [f32],
    pz: &'a mut [f32],
    vx: &'a mut [f32],
    vy: &'a mut [f32],
    vz: &'a mut [f32],
    ux: &'a mut [f32],
    uy: &'a mut [f32],
    uz: &'a mut [f32],
    bk: &'a mut [f32],
    sx: &'a mut [f32],
    sy: &'a mut [f32],
    sz: &'a mut [f32],
    ph: &'a mut [f32],
    ag: &'a mut [f32],
    bt: &'a mut [f32],
    cid: &'a mut [u8],
    bat: &'a mut [f32],
}

impl<'a> ChunkOut<'a> {
    fn from_buffers(dst: &'a mut AgentBuffers) -> Self {
        Self {
            px: dst.pos_x.as_mut_slice(),
            py: dst.pos_y.as_mut_slice(),
            pz: dst.pos_z.as_mut_slice(),
            vx: dst.vel_x.as_mut_slice(),
            vy: dst.vel_y.as_mut_slice(),
            vz: dst.vel_z.as_mut_slice(),
            ux: dst.up_x.as_mut_slice(),
            uy: dst.up_y.as_mut_slice(),
            uz: dst.up_z.as_mut_slice(),
            bk: dst.bank_rad.as_mut_slice(),
            sx: dst.spin_x.as_mut_slice(),
            sy: dst.spin_y.as_mut_slice(),
            sz: dst.spin_z.as_mut_slice(),
            ph: dst.phase.as_mut_slice(),
            ag: dst.agitation.as_mut_slice(),
            bt: dst.burst_timer.as_mut_slice(),
            cid: dst.cohort_id.as_mut_slice(),
            bat: dst.battery_pct.as_mut_slice(),
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn split_at_mut(self, mid: usize) -> (Self, Self) {
        let (px0, px1) = self.px.split_at_mut(mid);
        let (py0, py1) = self.py.split_at_mut(mid);
        let (pz0, pz1) = self.pz.split_at_mut(mid);
        let (vx0, vx1) = self.vx.split_at_mut(mid);
        let (vy0, vy1) = self.vy.split_at_mut(mid);
        let (vz0, vz1) = self.vz.split_at_mut(mid);
        let (ux0, ux1) = self.ux.split_at_mut(mid);
        let (uy0, uy1) = self.uy.split_at_mut(mid);
        let (uz0, uz1) = self.uz.split_at_mut(mid);
        let (bk0, bk1) = self.bk.split_at_mut(mid);
        let (sx0, sx1) = self.sx.split_at_mut(mid);
        let (sy0, sy1) = self.sy.split_at_mut(mid);
        let (sz0, sz1) = self.sz.split_at_mut(mid);
        let (ph0, ph1) = self.ph.split_at_mut(mid);
        let (ag0, ag1) = self.ag.split_at_mut(mid);
        let (bt0, bt1) = self.bt.split_at_mut(mid);
        let (cid0, cid1) = self.cid.split_at_mut(mid);
        let (bat0, bat1) = self.bat.split_at_mut(mid);
        (
            Self {
                px: px0,
                py: py0,
                pz: pz0,
                vx: vx0,
                vy: vy0,
                vz: vz0,
                ux: ux0,
                uy: uy0,
                uz: uz0,
                bk: bk0,
                sx: sx0,
                sy: sy0,
                sz: sz0,
                ph: ph0,
                ag: ag0,
                bt: bt0,
                cid: cid0,
                bat: bat0,
            },
            Self {
                px: px1,
                py: py1,
                pz: pz1,
                vx: vx1,
                vy: vy1,
                vz: vz1,
                ux: ux1,
                uy: uy1,
                uz: uz1,
                bk: bk1,
                sx: sx1,
                sy: sy1,
                sz: sz1,
                ph: ph1,
                ag: ag1,
                bt: bt1,
                cid: cid1,
                bat: bat1,
            },
        )
    }
}

fn fill_chunk(
    base: usize,
    cur: &AgentBuffers,
    grid: &SpatialGrid,
    params: &FlockParams,
    ctx: &StepContext<'_>,
    out: &mut ChunkOut<'_>,
) {
    let pos_it = out
        .px
        .iter_mut()
        .zip(out.py.iter_mut())
        .zip(out.pz.iter_mut());
    let vel_it = out
        .vx
        .iter_mut()
        .zip(out.vy.iter_mut())
        .zip(out.vz.iter_mut());
    let up_it = out
        .ux
        .iter_mut()
        .zip(out.uy.iter_mut())
        .zip(out.uz.iter_mut());
    let sp_it = out
        .sx
        .iter_mut()
        .zip(out.sy.iter_mut())
        .zip(out.sz.iter_mut());
    let aux_it = out
        .ph
        .iter_mut()
        .zip(out.ag.iter_mut())
        .zip(out.bt.iter_mut());
    let c2_it = out.cid.iter_mut().zip(out.bat.iter_mut());

    for (
        offset,
        (
            ((((px, py), pz), ((vx, vy), vz)), (((ux, uy), uz), bk)),
            ((((sx, sy), sz), ((ph, ag), bt)), (cid, bat)),
        ),
    ) in pos_it
        .zip(vel_it)
        .zip(up_it.zip(out.bk.iter_mut()))
        .zip(sp_it.zip(aux_it).zip(c2_it))
        .enumerate()
    {
        let next = evaluate_agent(base.saturating_add(offset), cur, grid, params, ctx);
        *px = next.pos.x;
        *py = next.pos.y;
        *pz = next.pos.z;
        *vx = next.vel.x;
        *vy = next.vel.y;
        *vz = next.vel.z;
        *ux = next.up.x;
        *uy = next.up.y;
        *uz = next.up.z;
        *bk = next.bank_rad;
        *sx = next.spin.x;
        *sy = next.spin.y;
        *sz = next.spin.z;
        *ph = next.phase;
        *ag = next.agitation;
        *bt = next.burst_timer;
        *cid = next.cohort_id;
        *bat = next.battery_pct;
    }
}

fn write_range(
    base: usize,
    cur: &AgentBuffers,
    grid: &SpatialGrid,
    params: &FlockParams,
    ctx: &StepContext<'_>,
    dst: &mut AgentBuffers,
) {
    let mut out = ChunkOut::from_buffers(dst);
    fill_chunk(base, cur, grid, params, ctx, &mut out);
}
