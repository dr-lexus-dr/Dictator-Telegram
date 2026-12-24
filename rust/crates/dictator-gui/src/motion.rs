use eframe::egui;
use std::f32::consts::TAU;

/// Interruptible 1D spring solver parameterized by Apple's `response` (seconds)
/// and `damping_ratio` (`1.0` = critically damped, `< 1.0` = bouncy).
///
/// Preserves live velocity across mid-flight target changes so UI transitions
/// never snap or hit a "brick wall" when interrupted.
#[derive(Debug, Clone, Copy, Default)]
pub struct Spring1D {
    pub value: f32,
    pub velocity: f32,
    initialized: bool,
}

impl Spring1D {
    pub fn new(initial: f32) -> Self {
        Self {
            value: initial,
            velocity: 0.0,
            initialized: true,
        }
    }

    /// Advances the spring toward `target` over `dt` seconds.
    /// Returns `true` if still in motion (caller should request repaint).
    pub fn step(&mut self, target: f32, response: f32, damping_ratio: f32, dt: f32) -> bool {
        if !self.initialized {
            self.value = target;
            self.velocity = 0.0;
            self.initialized = true;
            return false;
        }
        let dt = dt.clamp(0.001, 0.05);
        let response = response.max(0.05);
        let damping_ratio = damping_ratio.clamp(0.2, 2.0);
        let omega = TAU / response;
        let stiffness = omega * omega;
        let damping = 2.0 * damping_ratio * omega;

        // 2 substeps for crisp numerical stability even under frame hiccups
        let sub_dt = dt * 0.5;
        for _ in 0..2 {
            let displacement = self.value - target;
            let accel = -stiffness * displacement - damping * self.velocity;
            self.velocity += accel * sub_dt;
            self.value += self.velocity * sub_dt;
        }

        let pos_eps = (target.abs() * 0.0005).max(0.002);
        let vel_eps = 0.02;
        if (self.value - target).abs() < pos_eps && self.velocity.abs() < vel_eps {
            self.value = target;
            self.velocity = 0.0;
            false
        } else {
            true
        }
    }
}

/// Steps a persistent Apple-style spring stored in egui's context memory.
/// Automatically respects `reduce_motion` (snaps cleanly without motion sickness).
pub fn spring_step(
    ctx: &egui::Context,
    id: egui::Id,
    target: f32,
    response: f32,
    damping_ratio: f32,
    reduce_motion: bool,
) -> f32 {
    if reduce_motion {
        ctx.data_mut(|d| {
            d.insert_temp(id, Spring1D::new(target));
        });
        return target;
    }

    let dt = ctx.input(|i| i.stable_dt).clamp(0.004, 0.05);
    let mut state = ctx
        .data(|d| d.get_temp::<Spring1D>(id))
        .unwrap_or_else(|| Spring1D::new(target));

    let moving = state.step(target, response, damping_ratio, dt);
    ctx.data_mut(|d| {
        d.insert_temp(id, state);
    });
    if moving {
        ctx.request_repaint();
    }
    state.value
}

/// Steps a spring that starts from `initial_if_new` the very first time it appears
/// (useful for sheet/palette/toast entrance animations).
pub fn spring_enter(
    ctx: &egui::Context,
    id: egui::Id,
    initial_if_new: f32,
    target: f32,
    response: f32,
    damping_ratio: f32,
    reduce_motion: bool,
) -> f32 {
    if reduce_motion {
        ctx.data_mut(|d| {
            d.insert_temp(id, Spring1D::new(target));
        });
        return target;
    }

    let dt = ctx.input(|i| i.stable_dt).clamp(0.004, 0.05);
    let mut state = ctx
        .data(|d| d.get_temp::<Spring1D>(id))
        .unwrap_or_else(|| Spring1D::new(initial_if_new));

    let moving = state.step(target, response, damping_ratio, dt);
    ctx.data_mut(|d| {
        d.insert_temp(id, state);
    });
    if moving {
        ctx.request_repaint();
    }
    state.value
}

/// Resets a spring stored under `id` (e.g. when closing a modal so it enters cleanly next time).
pub fn spring_reset(ctx: &egui::Context, id: egui::Id) {
    ctx.data_mut(|d| {
        d.remove_temp::<Spring1D>(id);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn critically_damped_spring_converges_smoothly() {
        let mut s = Spring1D::new(0.0);
        let mut moving = true;
        for _ in 0..120 {
            moving = s.step(1.0, 0.30, 1.0, 1.0 / 60.0);
        }
        assert!(!moving);
        assert!((s.value - 1.0).abs() < 0.005);
    }

    #[test]
    fn spring_preserves_velocity_on_mid_flight_retarget() {
        let mut s = Spring1D::new(0.0);
        for _ in 0..6 {
            s.step(100.0, 0.30, 1.0, 1.0 / 60.0);
        }
        assert!(s.velocity > 0.0);
        // Reverse target mid-flight — must decelerate smoothly, not teleport
        let prev = s.value;
        s.step(0.0, 0.30, 1.0, 1.0 / 60.0);
        assert!(s.value > prev * 0.5);
    }
}
