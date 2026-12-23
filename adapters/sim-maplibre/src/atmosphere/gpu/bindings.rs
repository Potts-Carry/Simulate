//! Stable slot bindings live and die with the uniform buffer and attachments.
//! Each history direction binds its own previous texture.

use super::SlotAtmosphereTargets;
use std::cell::OnceCell;

type Group = OnceCell<wgpu::BindGroup>;

#[derive(Default)]
pub(crate) struct SlotBindings {
    pub(crate) landscape: Group,
    pub(in crate::atmosphere) skyview: Group,
    pub(in crate::atmosphere) blit: Group,
    pub(in crate::atmosphere) bloom: OnceCell<[wgpu::BindGroup; 6]>,
    pub(in crate::atmosphere) tonemap: Group,
    pub(in crate::atmosphere) meter: Group,
    pub(in crate::atmosphere) meter_hold: Group,
    pub(in crate::atmosphere) march: Group,
    temporal: [Group; 2],
    lights: [Group; 2],
}

fn history_pair<T>(pair: &[T; 2], write: usize) -> [&T; 2] {
    let [a, b] = pair;
    if write == 0 { [b, a] } else { [a, b] }
}

impl SlotAtmosphereTargets {
    /// Water samples the previous frame. Clouds write the current one for post.
    pub(crate) fn cloud_history(&self) -> [&wgpu::TextureView; 2] {
        history_pair(&self.clouds_history_views, self.history_write_idx)
    }

    /// Late ground lights use the current ray transmittance, including the
    /// first frame after a cut. A skipped cloud pass leaves stale history.
    pub(crate) fn light_visibility(
        &self,
        bind: impl FnOnce(&wgpu::TextureView) -> wgpu::BindGroup,
    ) -> Option<&wgpu::BindGroup> {
        if !self.has_clouds() {
            return None;
        }
        let [_, current] = history_pair(&self.bindings.lights, self.history_write_idx);
        let [_, view] = self.cloud_history();
        Some(current.get_or_init(|| bind(view)))
    }

    pub(in crate::atmosphere) fn temporal_binding(&self) -> &Group {
        let [previous, _] = history_pair(&self.bindings.temporal, self.history_write_idx);
        previous
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_direction_always_selects_a_different_destination() {
        let history = [10, 11];
        assert_eq!(history_pair(&history, 0), [&11, &10]);
        assert_eq!(history_pair(&history, 1), [&10, &11]);
    }
}
