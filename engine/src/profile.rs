//! Optional, additive wall times in milliseconds. Reset once per host frame.
//! Sampling surrounds whole parallel passes, never individual particles.
use std::time::Instant;

#[derive(Clone, Copy, Default, Debug)]
pub struct Timings {
    pub setup: f64,
    pub grid: f64,
    pub density: f64,
    pub forces: f64,
    pub integrate: f64,
    pub rigid: f64,
    pub reactions: f64,
}

impl Timings {
    pub fn total(&self) -> f64 {
        self.setup
            + self.grid
            + self.density
            + self.forces
            + self.integrate
            + self.rigid
            + self.reactions
    }
}

pub(crate) struct Timer<'a>(Option<(&'a mut Timings, Instant)>);

impl<'a> Timer<'a> {
    pub fn new(times: Option<&'a mut Timings>) -> Self {
        Self(times.map(|t| (t, Instant::now())))
    }

    #[inline]
    pub fn split(&mut self, field: impl FnOnce(&mut Timings) -> &mut f64) {
        if let Some((times, then)) = &mut self.0 {
            let now = Instant::now();
            *field(times) += (now - *then).as_secs_f64() * 1000.;
            *then = now;
        }
    }
}
