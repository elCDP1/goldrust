//! Deterministic frame timing for the host loop.
//!
//! GoldSrc runs the server on a fixed frame rate. The Rust host keeps the
//! same idea: a fixed step (`1.0 / 20.0` seconds by default) and an
//! accumulator, so a frame that takes longer than one step runs several
//! simulation steps instead of changing `dt`. This keeps movement and timing
//! reproducible.

use core::fmt;

/// Fixed-step clock.
#[derive(Clone, Debug)]
pub struct FrameClock {
    fixed_dt: f64,
    accumulator: f64,
    frame: u64,
    time: f64,
}

impl FrameClock {
    /// Clock with the given fixed step in seconds.
    pub fn new(fixed_dt: f64) -> Self {
        Self {
            fixed_dt: if fixed_dt > 0.0 { fixed_dt } else { 1.0 / 20.0 },
            accumulator: 0.0,
            frame: 0,
            time: 0.0,
        }
    }

    /// Default GoldSrc server frame rate: 20 Hz.
    pub fn default_server() -> Self {
        Self::new(1.0 / 20.0)
    }

    /// Fixed step in seconds.
    pub fn fixed_dt(&self) -> f64 {
        self.fixed_dt
    }

    /// Current frame number, from 0.
    pub fn frame(&self) -> u64 {
        self.frame
    }

    /// Simulated time in seconds.
    pub fn time(&self) -> f64 {
        self.time
    }

    /// Remaining time that has not yet become a full step.
    pub fn accumulator(&self) -> f64 {
        self.accumulator
    }

    /// Advances the clock by `real_dt` seconds and returns how many fixed
    /// steps are now due.
    pub fn advance(&mut self, real_dt: f64) -> usize {
        if real_dt < 0.0 {
            return 0;
        }
        self.accumulator += real_dt;
        let mut steps = 0usize;
        while self.accumulator + 1e-12 >= self.fixed_dt {
            self.accumulator -= self.fixed_dt;
            steps += 1;
            if steps >= 10_000 {
                self.accumulator = 0.0;
                break;
            }
        }
        steps
    }

    /// Runs one fixed step and updates frame and time.
    pub fn step(&mut self) {
        self.frame += 1;
        self.time += self.fixed_dt;
    }
}

impl fmt::Display for FrameClock {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "frame {} at {:.3}s ({} Hz)",
            self.frame,
            self.time,
            (1.0 / self.fixed_dt).round()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_rate_is_twenty_hertz() {
        let clock = FrameClock::default_server();
        assert!((clock.fixed_dt() - 0.05).abs() < 1e-12);
    }

    #[test]
    fn advance_returns_whole_steps() {
        let mut clock = FrameClock::new(0.05);
        assert_eq!(clock.advance(0.12), 2);
        assert!((clock.accumulator() - 0.02).abs() < 1e-12);
        clock.step();
        clock.step();
        assert_eq!(clock.frame(), 2);
        assert!((clock.time() - 0.1).abs() < 1e-12);
    }

    #[test]
    fn non_positive_step_is_rejected() {
        let mut clock = FrameClock::new(0.0);
        assert!((clock.fixed_dt() - 0.05).abs() < 1e-12);
        assert_eq!(clock.advance(-1.0), 0);
    }
}
