//! Structure-of-Arrays (SoA) agent state storage with zero-allocation double buffering.

/// Pure Structure-of-Arrays storage for all agents in a [`crate::FlockWorld`].
#[derive(Debug, Clone)]
pub struct AgentBuffers {
    /// Local X positions (m).
    pub pos_x: Vec<f32>,
    /// Local Y positions (m, vertical up).
    pub pos_y: Vec<f32>,
    /// Local Z positions (m).
    pub pos_z: Vec<f32>,
    /// Local X velocities (m/s).
    pub vel_x: Vec<f32>,
    /// Local Y velocities (m/s).
    pub vel_y: Vec<f32>,
    /// Local Z velocities (m/s).
    pub vel_z: Vec<f32>,
    /// Local unit up-vector X components (includes banking roll).
    pub up_x: Vec<f32>,
    /// Local unit up-vector Y components (includes banking roll).
    pub up_y: Vec<f32>,
    /// Local unit up-vector Z components (includes banking roll).
    pub up_z: Vec<f32>,
    /// Roll bank angle in radians (positive = right wing down).
    pub bank_rad: Vec<f32>,
    /// Inertial Spin Model generalized angular momentum X component.
    pub spin_x: Vec<f32>,
    /// Inertial Spin Model generalized angular momentum Y component.
    pub spin_y: Vec<f32>,
    /// Inertial Spin Model generalized angular momentum Z component.
    pub spin_z: Vec<f32>,
    /// Wingbeat or tail-undulation phase (radians).
    pub phase: Vec<f32>,
    /// Predator-induced agitation wave intensity in `[0, 1]`.
    pub agitation: Vec<f32>,
    /// Burst-and-coast timer phase in `[0, 1)`.
    pub burst_timer: Vec<f32>,
    /// Compact collective cohort identifier (`0..16`).
    pub cohort_id: Vec<u8>,
    /// Remaining agent battery energy in `[0.0, 100.0]`.
    pub battery_pct: Vec<f32>,
}

impl AgentBuffers {
    /// Allocates zeroed SoA buffers for `count` agents.
    #[must_use]
    pub fn with_len(count: usize) -> Self {
        Self {
            pos_x: vec![0.0; count],
            pos_y: vec![0.0; count],
            pos_z: vec![0.0; count],
            vel_x: vec![0.0; count],
            vel_y: vec![0.0; count],
            vel_z: vec![0.0; count],
            up_x: vec![0.0; count],
            up_y: vec![1.0; count],
            up_z: vec![0.0; count],
            bank_rad: vec![0.0; count],
            spin_x: vec![0.0; count],
            spin_y: vec![0.0; count],
            spin_z: vec![0.0; count],
            phase: vec![0.0; count],
            agitation: vec![0.0; count],
            burst_timer: vec![0.0; count],
            cohort_id: vec![0; count],
            battery_pct: vec![100.0; count],
        }
    }

    /// Number of agents stored in these buffers.
    #[must_use]
    pub fn len(&self) -> usize {
        self.pos_x.len()
    }

    /// Returns `true` when no agents are present.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.pos_x.is_empty()
    }

    /// Computes a deterministic 64-bit FNV-1a hash of the complete kinematic state.
    #[must_use]
    pub fn state_hash_u64(&self) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        let mix = |hash: &mut u64, v: f32| {
            let bits = if v == 0.0 { 0u32 } else { v.to_bits() };
            for byte in bits.to_le_bytes() {
                *hash ^= u64::from(byte);
                *hash = hash.wrapping_mul(0x0100_0000_01b3);
            }
        };
        for &v in &self.pos_x {
            mix(&mut h, v);
        }
        for &v in &self.pos_y {
            mix(&mut h, v);
        }
        for &v in &self.pos_z {
            mix(&mut h, v);
        }
        for &v in &self.vel_x {
            mix(&mut h, v);
        }
        for &v in &self.vel_y {
            mix(&mut h, v);
        }
        for &v in &self.vel_z {
            mix(&mut h, v);
        }
        for &v in &self.bank_rad {
            mix(&mut h, v);
        }
        for &v in &self.agitation {
            mix(&mut h, v);
        }
        for &cid in &self.cohort_id {
            h ^= u64::from(cid);
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
        for &v in &self.battery_pct {
            mix(&mut h, v);
        }
        h
    }
}
