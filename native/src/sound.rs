//! Sounds: the Stargate Carter Addon Pack sounds (CC BY-NC-SA 4.0, see
//! assets/sounds/CREDITS.txt), embedded into the executable.

use bevy::audio::{PlaybackMode, Volume};
use bevy::prelude::*;
use std::collections::HashMap;
use std::sync::Arc;

macro_rules! sound {
    ($path:literal) => {
        include_bytes!(concat!("../assets/sounds/", $path)) as &'static [u8]
    };
}

/// Sound name -> variants.
fn library() -> Vec<(&'static str, Vec<&'static [u8]>)> {
    vec![
        ("dhd_press", vec![sound!("stargate/dhd/sg1/press.mp3"), sound!("stargate/dhd/sg1/press_2.mp3"), sound!("stargate/dhd/sg1/press_3.mp3"),
            sound!("stargate/dhd/sg1/press_4.mp3"), sound!("stargate/dhd/sg1/press_5.mp3"), sound!("stargate/dhd/sg1/press_6.mp3"), sound!("stargate/dhd/sg1/press_7.mp3")]),
        ("dhd_dome", vec![sound!("stargate/stargate/dhd/dhd_usual_dial.mp3")]),
        ("dial_fail", vec![sound!("stargate/dial_fail_sg1.mp3")]),
        ("gate_spin", vec![sound!("alexalx/stargate/gate_roll_long.mp3")]),
        ("chevron", vec![sound!("stargate/chevron_dhd.mp3")]),
        ("chevron_lock", vec![sound!("stargate/chevron_lock.mp3")]),
        ("kawoosh", vec![sound!("stargate/sg1/open.mp3")]),
        ("horizon", vec![sound!("stargate/wormhole_loop.wav")]),
        ("gate_enter", vec![sound!("stargate/teleport.mp3"), sound!("stargate/teleport_2.mp3"), sound!("stargate/teleport_3.mp3"), sound!("stargate/teleport_4.mp3")]),
        ("wormhole", vec![sound!("stargate/gate_travel.mp3")]),
        ("gate_close", vec![sound!("stargate/gate_close.mp3")]),
        ("hyper_window", vec![sound!("tech/hyperwindow.mp3")]),
        ("railgun", vec![sound!("weapons/railgun_shoot.wav")]),
        ("staff", vec![sound!("pulse_weapon/staff_weapon.mp3")]),
        ("missile", vec![sound!("f302/missilefire.mp3")]),
        ("drone", vec![sound!("weapons/drone_shot.mp3")]),
        ("asgard_beam", vec![sound!("weapons/asgard_beam.mp3")]),
        ("shield_hit", vec![sound!("shields/shield_hit.mp3")]),
        ("shield_hit_heavy", vec![sound!("stargate/shield/hit.mp3"), sound!("stargate/shield/hit_2.mp3")]),
        ("shield_up", vec![sound!("shields/shield_engage.mp3")]),
        ("shield_down", vec![sound!("shields/shield_disengage.mp3")]),
        ("door", vec![sound!("door/atlantis_door_open.mp3")]),
        ("button", vec![sound!("button/ancient_button1.wav"), sound!("button/ancient_button2.wav")]),
        ("scan", vec![sound!("glebqip/tracking.wav")]),
        ("ship_explosion", vec![sound!("jumper/jumperexplosion.mp3")]),
        ("explosion", vec![sound!("explosion2.mp3")]),
        ("engine", vec![sound!("engine.wav")]),
        ("thrust", vec![sound!("thrust.wav")]),
    ]
}

#[derive(Resource, Default)]
pub struct Sounds {
    clips: HashMap<&'static str, Vec<Handle<AudioSource>>>,
    last: HashMap<&'static str, f32>,
    pub requests: Vec<(&'static str, f32, f32)>,
}

impl Sounds {
    /// Queue a one-shot sound: name, volume (0..1), playback speed.
    pub fn play(&mut self, name: &'static str, volume: f32, speed: f32) {
        self.requests.push((name, volume, speed));
    }

    /// Like `play`, but at most once per `gap` seconds (rapid fire, impacts).
    pub fn play_limited(&mut self, name: &'static str, volume: f32, speed: f32, gap: f32, now: f32) {
        let last = self.last.get(name).copied().unwrap_or(-100.0);
        if now - last < gap {
            return;
        }
        self.last.insert(name, now);
        self.play(name, volume, speed);
    }

    pub fn clip(&self, name: &str) -> Option<Handle<AudioSource>> {
        let list = self.clips.get(name)?;
        if list.is_empty() {
            return None;
        }
        Some(list[rand::random::<usize>() % list.len()].clone())
    }
}

/// Looping sounds (engine, thrusters, gate ring, event horizon) switched on and off by name.
/// Each keeps playing once started: its volume glides to what is wanted (fading in and
/// out instead of starting and stopping with a click), and it pauses while silent.
#[derive(Component)]
pub struct Loop {
    pub name: &'static str,
    pub volume: f32,
    pub silent_for: f32,
}

/// Headroom for everything the game plays, so overlapping sounds don't clip.
const MASTER: f32 = 0.7;

#[derive(Resource, Default)]
pub struct Loops {
    pub wanted: HashMap<&'static str, f32>,
}

impl Loops {
    pub fn set(&mut self, name: &'static str, volume: f32) {
        if volume > 0.0 {
            self.wanted.insert(name, volume);
        } else {
            self.wanted.remove(name);
        }
    }
    pub fn clear(&mut self) {
        self.wanted.clear();
    }
}

pub fn setup_sounds(mut sounds: ResMut<Sounds>, mut sources: ResMut<Assets<AudioSource>>) {
    for (name, variants) in library() {
        // Bevy's audio player crashes on a file it can't decode, so check each one up front
        // with the same decoder and leave out any that fail.
        let handles = variants
            .into_iter()
            .filter(|bytes| match rodio::Decoder::new(std::io::Cursor::new(*bytes)) {
                Ok(_) => true,
                Err(e) => {
                    warn!("sound '{name}' can't be decoded and is left out: {e}");
                    false
                }
            })
            .map(|bytes| sources.add(AudioSource { bytes: Arc::from(bytes) }))
            .collect();
        sounds.clips.insert(name, handles);
    }
}

pub fn play_sounds(mut commands: Commands, mut sounds: ResMut<Sounds>) {
    let requests: Vec<_> = sounds.requests.drain(..).collect();
    // At most two copies of a sound start in the same frame (a burst of hits would
    // otherwise stack into one loud, clipping blast), and never more than 16 in all.
    let mut started: HashMap<&'static str, u32> = HashMap::new();
    let mut total = 0;
    for (name, volume, speed) in requests {
        let n = started.entry(name).or_insert(0);
        if *n >= 2 || total >= 16 {
            continue;
        }
        *n += 1;
        total += 1;
        if let Some(handle) = sounds.clip(name) {
            commands.spawn((
                AudioPlayer::new(handle),
                PlaybackSettings { mode: PlaybackMode::Despawn, volume: Volume::Linear(volume.min(1.0) * MASTER), speed, ..default() },
            ));
        }
    }
}

pub fn update_loops(time: Res<Time>, mut commands: Commands, sounds: Res<Sounds>, loops: Res<Loops>, mut playing: Query<(&mut Loop, Option<&mut AudioSink>)>) {
    let dt = time.delta_secs().min(0.1);
    let mut have: HashMap<&'static str, bool> = HashMap::new();
    for (mut l, sink) in &mut playing {
        have.insert(l.name, true);
        let want = loops.wanted.get(l.name).copied().unwrap_or(0.0).min(1.0);
        // Quick to come in, a little slower to fade out.
        let rate = if want > l.volume { 8.0 } else { 4.0 };
        l.volume += (want - l.volume) * (1.0 - (-dt * rate).exp());
        if want == 0.0 && l.volume < 0.002 {
            l.volume = 0.0;
            l.silent_for += dt;
        } else {
            l.silent_for = 0.0;
        }
        if let Some(mut sink) = sink {
            sink.set_volume(Volume::Linear(l.volume * MASTER));
            if l.silent_for > 0.5 {
                sink.pause();
            } else if sink.is_paused() {
                sink.play();
            }
        }
    }
    for (name, volume) in &loops.wanted {
        if have.contains_key(name) || *volume <= 0.0 {
            continue;
        }
        if let Some(handle) = sounds.clip(name) {
            commands.spawn((
                AudioPlayer::new(handle),
                PlaybackSettings { mode: PlaybackMode::Loop, volume: Volume::Linear(0.0), ..default() },
                Loop { name, volume: 0.0, silent_for: 0.0 },
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_sound_decodes() {
        let mut broken = Vec::new();
        for (name, variants) in super::library() {
            for (i, bytes) in variants.iter().enumerate() {
                match rodio::Decoder::new(std::io::Cursor::new(*bytes)) {
                    Ok(d) => {
                        let all: Vec<f32> = d.map(|v| v as f32).collect();
                        let samples = all.len();
                        let peak = all.iter().fold(0.0f32, |m, v| m.max(v.abs()));
                        let clipped = all.iter().filter(|v| v.abs() >= 32700.0).count();
                        println!("{name}[{i}]: {samples} samples, peak {peak:.3}, clipped {clipped}");
                        if samples == 0 {
                            broken.push(format!("{name}[{i}]: no audio"));
                        }
                    }
                    Err(e) => broken.push(format!("{name}[{i}]: {e:?}")),
                }
            }
        }
        assert!(broken.is_empty(), "undecodable sounds: {broken:#?}");
    }
}
