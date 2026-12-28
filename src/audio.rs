//! Desktop sound. Collect a completed tick at a time and submit only the
//! strongest occurrence of each cue. The output thread owns its voices.
use crate::{
    assets::{self, Clip, Cue, Cue::*},
    engine::Event,
    fluid::Kind,
    mine::Mine,
    monsters::Encounter,
    v,
    world::World,
    xy, V,
};
use cpal::{
    traits::{DeviceTrait, HostTrait, StreamTrait},
    FromSample, SizedSample,
};
use std::sync::{
    atomic::{AtomicBool, AtomicU8, Ordering::Relaxed},
    mpsc::{sync_channel, Receiver, SyncSender},
    Arc,
};

const VOICES: usize = 20;
const COUNT: usize = Cue::ALL.len();

fn enabled(cue: Cue, material_sounds: bool) -> bool {
    material_sounds || !matches!(cue, Splash | Ignition | Fire)
}

#[derive(Clone, Copy)]
struct Request {
    cue: Cue,
    gain: f32,
    pan: f32,
    pitch: f32,
}

#[derive(Default)]
struct Scene {
    material_sounds: bool,
    pending: [Option<Request>; COUNT],
    cooldown: [u16; COUNT],
    listener: V,
    lab: bool,
}
impl Scene {
    fn emit(&mut self, cue: Cue, point: V, strength: f32) {
        let slot = cue as usize;
        if self.cooldown[slot] != 0 || !enabled(cue, self.material_sounds) {
            return;
        }
        let delta = point - self.listener;
        let distance = if self.lab { 0. } else { delta.length() };
        let gain = strength * (1. - distance / 215.).clamp(0., 1.).powi(2);
        if gain < 0.025 || self.pending[slot].is_some_and(|r| r.gain >= gain) {
            return;
        }
        let pan = (delta.x / if self.lab { 190. } else { 120. }).clamp(-0.9, 0.9);
        self.pending[slot] = Some(Request {
            cue,
            gain,
            pan,
            pitch: 1.,
        });
    }
    fn collect(&mut self, w: &World, mine: Option<&Mine>) {
        self.lab = mine.is_none();
        self.listener = mine.map_or_else(|| xy(w.size) * 0.5, |g| g.pos - g.origin - v(0., 5.));
        for c in &mut self.cooldown {
            *c = if w.tick <= 1 { 0 } else { c.saturating_sub(1) };
        }
        for e in w.events() {
            match *e {
                Event::Collision { point, speed, .. } if speed >= 15. => {
                    self.emit(Impact, point, (speed / 78.).min(1.))
                }
                Event::Blast { point, radius } => {
                    self.emit(Blast, point, (radius / 10.).clamp(0.45, 1.35))
                }
                Event::Ignited { point, .. } => self.emit(Ignition, point, 1.),
                Event::Fractured { point, .. } => self.emit(Fracture, point, 1.),
                Event::AxleReleased { id } => {
                    if let Some(p) = w.pose(id) {
                        self.emit(Axle, p.pos, 1.)
                    }
                }
                _ => {}
            }
        }
        if let Some(g) = mine {
            if let Some((_, birth, hit)) = g.boot {
                if birth + 1 == w.tick {
                    self.emit(Kick, self.listener, if hit { 1. } else { 0.32 })
                }
            }
            if g.hurt_flash == 12 {
                self.emit(Hurt, self.listener, 1.)
            }
            for &e in &g.wildlife.events {
                match e {
                    Encounter::Attack(kind, p) => {
                        self.emit(assets::get().creatures[&kind].attack, p, 1.)
                    }
                    Encounter::Death(p) => self.emit(Defeat, p, 1.),
                    Encounter::Splash(p) => self.emit(Splash, p, 1.),
                }
            }
        }
        // Sample moving water and persistent fire five times a second.
        // Require a group so isolated dust-sized droplets stay quiet.
        if self.material_sounds && w.tick.is_multiple_of(12) {
            let mut groups = [(0usize, V::ZERO); 2];
            for p in &w.p {
                let i = match p.kind {
                    Kind::Fire | Kind::Burning => 0,
                    Kind::Water if p.vel.y > 48. => 1,
                    _ => continue,
                };
                if self.lab || p.p.distance_squared(self.listener) < 140. * 140. {
                    groups[i].0 += 1;
                    groups[i].1 += p.p;
                }
            }
            for ((n, sum), cue) in groups.into_iter().zip([Fire, Splash]) {
                if n >= 18 {
                    self.emit(cue, sum / n as f32, (n as f32 / 150.).clamp(0.24, 0.84));
                }
            }
        }
    }
    fn flush(&mut self, tick: usize, mut send: impl FnMut(Request)) {
        for (slot, wait) in self.pending.iter_mut().zip(&mut self.cooldown) {
            if let Some(mut r) = slot.take() {
                *wait = assets::get().sounds[&r.cue].cooldown;
                let hash = (tick as u32 ^ r.cue as u32).wrapping_mul(0x9e3779b9);
                r.pitch = 0.93 + 0.14 * (hash >> 24) as f32 / 255.;
                send(r);
            }
        }
    }
}

struct Voice {
    clip: &'static Clip,
    pos: f32,
    step: f32,
    gains: [f32; 2],
}
struct Mixer {
    voices: Vec<Voice>,
    rate: f32,
    master: f32,
}
impl Mixer {
    fn new(rate: u32) -> Self {
        Self {
            voices: Vec::with_capacity(VOICES),
            rate: rate as f32,
            master: 0.,
        }
    }
    fn play(&mut self, r: Request) {
        let clip = &assets::get().sounds[&r.cue];
        let gain = clip.gain * r.gain;
        let voice = Voice {
            clip,
            pos: 0.,
            step: clip.sample.rate as f32 / self.rate * clip.pitch * r.pitch,
            gains: [gain * (1. - r.pan).sqrt(), gain * (1. + r.pan).sqrt()],
        };
        if self.voices.len() == VOICES {
            let loudness = |v: &Voice| v.gains[0] + v.gains[1];
            let quiet = self
                .voices
                .iter_mut()
                .min_by(|a, b| loudness(a).total_cmp(&loudness(b)))
                .unwrap();
            if loudness(quiet) < loudness(&voice) {
                *quiet = voice;
            }
        } else {
            self.voices.push(voice)
        }
    }
    fn fill<T: SizedSample + FromSample<f32>>(
        &mut self,
        out: &mut [T],
        channels: usize,
        volume: u8,
    ) {
        let target = volume as f32 * 0.21;
        for frame in out.chunks_exact_mut(channels) {
            self.master += (target - self.master).clamp(-0.004, 0.004);
            let mut l = 0.;
            let mut r = 0.;
            self.voices.retain_mut(|v| {
                let pcm = &v.clip.sample.pcm;
                let i = v.pos as usize;
                if i + 1 >= pcm.len() {
                    return false;
                }
                let s = pcm[i] + (pcm[i + 1] - pcm[i]) * (v.pos - i as f32);
                v.pos += v.step;
                l += s * v.gains[0];
                r += s * v.gains[1];
                true
            });
            let limit = |x: f32| T::from_sample((x * self.master).clamp(-0.98, 0.98));
            if channels == 1 {
                frame[0] = limit((l + r) * 0.5)
            } else {
                frame[0] = limit(l);
                frame[1] = limit(r);
                frame[2..].fill(T::EQUILIBRIUM);
            }
        }
    }
}

#[derive(Default)]
struct Controls {
    volume: AtomicU8,
    failed: AtomicBool,
}
fn output<T: SizedSample + FromSample<f32>>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    rx: Receiver<Request>,
    controls: Arc<Controls>,
) -> Result<cpal::Stream, cpal::BuildStreamError> {
    let mut mixer = Mixer::new(config.sample_rate.0);
    let channels = config.channels as usize;
    let errors = controls.clone();
    device.build_output_stream(
        config,
        move |buf: &mut [T], _| {
            let volume = controls.volume.load(Relaxed);
            for r in rx.try_iter().take(64) {
                if volume > 0 {
                    mixer.play(r)
                }
            }
            mixer.fill(buf, channels, volume);
            if volume == 0 {
                mixer.voices.clear()
            }
        },
        move |e| {
            errors.failed.store(true, Relaxed);
            eprintln!("Sound output stopped: {e}");
        },
        None,
    )
}

fn open(
    rx: Receiver<Request>,
    controls: Arc<Controls>,
) -> Result<cpal::Stream, Box<dyn std::error::Error>> {
    use cpal::SampleFormat::*;
    let device = cpal::default_host()
        .default_output_device()
        .ok_or("no output device")?;
    let cfg = device.default_output_config()?;
    let config = cfg.config();
    let stream = match cfg.sample_format() {
        F32 => output::<f32>(&device, &config, rx, controls),
        I16 => output::<i16>(&device, &config, rx, controls),
        I32 => output::<i32>(&device, &config, rx, controls),
        U16 => output::<u16>(&device, &config, rx, controls),
        other => return Err(format!("unsupported output format {other}").into()),
    }?;
    stream.play()?;
    eprintln!(
        "Sound active at {} Hz, {} channels",
        config.sample_rate.0, config.channels
    );
    Ok(stream)
}

pub struct Audio {
    _stream: Option<cpal::Stream>,
    tx: SyncSender<Request>,
    controls: Arc<Controls>,
    scene: Scene,
}
impl Audio {
    pub fn new(muted: bool) -> Self {
        let material_sounds = assets::get().material_sounds;
        let (tx, rx) = sync_channel(64);
        let controls = Arc::new(Controls::default());
        controls.volume.store(if muted { 0 } else { 2 }, Relaxed);
        let stream = open(rx, controls.clone())
            .map_err(|e| eprintln!("Sound disabled: {e}"))
            .ok();
        Self {
            _stream: stream,
            tx,
            controls,
            scene: Scene {
                material_sounds,
                ..Scene::default()
            },
        }
    }
    pub fn volume(&self) -> Option<u8> {
        (self._stream.is_some() && !self.controls.failed.load(Relaxed))
            .then(|| self.controls.volume.load(Relaxed))
    }
    pub fn cycle(&self) {
        if let Some(level) = self.volume() {
            self.controls.volume.store((level + 1) % 4, Relaxed);
        }
    }
    pub fn tick(&mut self, w: &World, mine: Option<&Mine>) {
        if self.volume().unwrap_or_default() == 0 {
            return;
        }
        self.scene.collect(w, mine);
        self.scene.flush(w.tick, |req| {
            let _ = self.tx.try_send(req);
        });
    }
}

/// Render enabled cues through the gameplay mixer without opening a device.
pub fn preview(path: &std::path::Path) -> Result<(), hound::Error> {
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: 48000,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(path, spec)?;
    let mut mixer = Mixer::new(spec.sample_rate);
    let mut frames = 0;
    for &cue in Cue::ALL {
        if !enabled(cue, assets::get().material_sounds) {
            continue;
        }
        println!("{:5.2}s   {cue:?}", frames as f32 / spec.sample_rate as f32);
        mixer.play(Request {
            cue,
            gain: 1.,
            pan: 0.,
            pitch: 1.,
        });
        let mut buffer = [0i16; 960];
        while !mixer.voices.is_empty() {
            mixer.fill(&mut buffer, 2, 2);
            for sample in buffer {
                writer.write_sample(sample)?
            }
            frames += 480;
        }
        for _ in 0..9600 {
            writer.write_sample(0i16)?
        }
        frames += 4800;
    }
    writer.finalize()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{gameplay, scenes, world::Tool};

    #[test]
    fn material_audio_requires_opt_in_in_both_apps() {
        let mut mine = Mine::new(37);
        let p = mine.pos - mine.origin - v(0., 5.);
        mine.wildlife.events.push(Encounter::Splash(p));
        let mut w = World::new((80, 70), 7);
        w.add(v(20., 20.), Kind::Oil);
        w.p[0].exposure = 0.45;
        w.advance(None);
        for material_sounds in [false, true] {
            let mut scene = Scene {
                material_sounds,
                ..Scene::default()
            };
            scene.collect(&w, None);
            assert_eq!(scene.pending[Ignition as usize].is_some(), material_sounds);
            scene.collect(&mine.world, Some(&mine));
            assert_eq!(scene.pending[Splash as usize].is_some(), material_sounds);
        }
        w.tick = 12;
        w.fill(30, 30, 8, 8, Kind::Water);
        w.fill(40, 30, 8, 8, Kind::Fire);
        for q in &mut w.p {
            q.vel.y = 60.;
        }
        for material_sounds in [false, true] {
            let mut scene = Scene {
                material_sounds,
                ..Scene::default()
            };
            scene.collect(&w, None);
            for cue in [Fire, Splash] {
                assert_eq!(scene.pending[cue as usize].is_some(), material_sounds);
            }
        }
    }

    #[test]
    fn blast_is_heard_once_per_batch_and_again_after_cooldown() {
        let mut w = World::new((128, 64), 37);
        let mut scene = Scene::default();
        let mut played = Vec::new();
        for i in 0..10 {
            if [0, 1, 8].contains(&i) {
                w.cut(v(20., 30.), 4., Tool::Blast);
                w.cut(v(96., 30.), 9., Tool::Blast);
            }
            gameplay::advance(&mut w, None);
            scene.collect(&w, None);
            scene.flush(w.tick, |r| played.push(r));
        }
        assert_eq!(played.len(), 2);
        assert!(played.iter().all(|r| r.cue == Blast && r.pan > 0.));
    }
    #[test]
    fn impact_sluice_sounds_follow_actual_contacts_and_axle_release() {
        let mut w = scenes::scene(19);
        let mut scene = Scene::default();
        let mut cues = Vec::new();
        for _ in 0..125 {
            gameplay::advance(&mut w, None);
            scene.collect(&w, None);
            scene.flush(w.tick, |r| cues.push(r.cue));
        }
        assert!(cues.contains(&Impact));
        assert!(!cues.contains(&Splash));
        assert_eq!(cues.iter().filter(|&&c| c == Axle).count(), 1);
    }
    #[test]
    fn mine_filters_distant_events_and_uses_attack_mapping() {
        let mut mine = Mine::new(37);
        let mut s = Scene::default();
        let p = mine.pos - mine.origin;
        mine.wildlife.events.push(Encounter::Attack(
            crate::monsters::Species::Wisp,
            p - v(30., 0.),
        ));
        mine.wildlife.events.push(Encounter::Death(p + v(250., 0.)));
        s.collect(&mine.world, Some(&mine));
        let mut cues = Vec::new();
        s.flush(1, |r| cues.push(r));
        assert_eq!(cues.len(), 1);
        assert_eq!(cues[0].cue, Wisp);
        assert!(cues[0].pan < 0.);
    }

    #[test]
    fn mixer_pans_limits_polyphony_and_finishes_voices() {
        let mut mixer = Mixer::new(44100);
        let r = Request {
            cue: Blast,
            gain: 1.,
            pan: 0.8,
            pitch: 1.,
        };
        mixer.play(r);
        let mut buf = [0f32; 8192];
        mixer.fill(&mut buf, 2, 3);
        let power = |i: usize| buf.iter().skip(i).step_by(2).map(|v| v * v).sum::<f32>();
        assert!(power(1) > 0.01 && power(1) > power(0) * 4.);
        for _ in 0..100 {
            mixer.play(r)
        }
        assert_eq!(mixer.voices.len(), VOICES);
        mixer.fill(&mut buf, 2, 3);
        assert!(buf.iter().all(|x| x.abs() <= 0.98));
        mixer.fill(&mut buf, 1, 0);
        assert!(buf[512..].iter().all(|&x| x == 0.));
        for _ in 0..20 {
            mixer.fill(&mut buf, 1, 1);
        }
        assert!(mixer.voices.is_empty());
    }
}
