//! Performance benchmark: with `SAG_BENCH=<seconds>` set, the game launches, starts a big
//! battle near an asteroid belt (many fighters and capital ships, missiles, drones, guns,
//! explosions) with the player invulnerable and firing everything, and measures it.
//! At the end it prints frame-time percentiles, the main thread's CPU time per frame and
//! the simulation step's share, with object counts, then quits.

use crate::sim::*;
use crate::sound::Sounds;
use crate::ui::{Action, Pending};
use bevy::prelude::*;
use std::time::Instant;

#[derive(Resource, Default)]
pub struct Perf {
    pub frame_start: Option<Instant>,
    pub sim_ms: f32,
    pub frames: Vec<(f32, f32, f32)>, // (frame dt ms, main-thread update ms, sim ms)
    pub peak_counts: [usize; 6],
    /// Wall-clock time of the last frame (Bevy's own frame time is clamped to 250 ms).
    pub wall_ms: f32,
    last_start: Option<Instant>,
    /// Hyperspace scene: wall-clock frame times by stage (run to the window, transit,
    /// arrival).
    pub stages: [Vec<f32>; 4],
}

#[derive(Default)]
pub struct Bench {
    seconds: Option<f32>,
    checked: bool,
    clock: f32,
    stage: usize,
    respawn: f32,
}

pub fn frame_start(mut perf: ResMut<Perf>) {
    let now = Instant::now();
    if let Some(last) = perf.last_start {
        perf.wall_ms = (now - last).as_secs_f32() * 1000.0;
    }
    perf.last_start = Some(now);
    perf.frame_start = Some(now);
}

#[allow(clippy::too_many_arguments)]
pub fn run(
    mut commands: Commands,
    mut bench: Local<Bench>,
    time: Res<Time>,
    mut perf: ResMut<Perf>,
    mut sim: ResMut<Sim>,
    mut sounds: ResMut<Sounds>,
    mut pending: ResMut<Pending>,
    mut input: Option<ResMut<crate::testdrive::TestInput>>,
    mut exit: EventWriter<AppExit>,
    entities: Query<Entity>,
    window: Query<&Window>,
    mut profile: ResMut<crate::profile::Profile>,
    mut rig: ResMut<crate::visuals::CameraRig>,
) {
    if !bench.checked {
        bench.checked = true;
        bench.seconds = std::env::var("SAG_BENCH").ok().and_then(|s| s.parse().ok());
        return;
    }
    let Some(seconds) = bench.seconds else { return };
    // SAG_BENCH_SCENE=hyper: a hyperspace jump (out and in) instead of the battle.
    let hyper = std::env::var("SAG_BENCH_SCENE").is_ok_and(|s| s == "hyper");
    // SAG_BENCH_SCENE=missiles (with SAG_BENCH_SHOTS=<folder>): an SL-3 fires a missile salvo,
    // every frame saved, to check how fighters launch.
    let missiles = std::env::var("SAG_BENCH_SCENE").is_ok_and(|s| s == "missiles");
    let dt = time.delta_secs();
    bench.clock += dt;
    let center = window.iter().next().map(|w| Vec2::new(w.width() / 2.0, w.height() / 2.0)).unwrap_or(Vec2::new(800.0, 450.0));
    match bench.stage {
        0 if bench.clock > 1.0 => {
            if missiles {
                let mut fits = std::collections::HashMap::new();
                fits.insert("c".to_string(), crate::profile::Fit { kind: "minigun".into(), level: 1 });
                fits.insert("wl".to_string(), crate::profile::Fit { kind: "missile".into(), level: 1 });
                fits.insert("wr".to_string(), crate::profile::Fit { kind: "missile".into(), level: 1 });
                profile.loadouts.insert("x302".into(), fits);
                profile.hull = "x302".into();
            }
            if hyper {
                // A ship with a hyperdrive.
                if !profile.owned_hulls.iter().any(|h| h == "asgard") {
                    profile.owned_hulls.push("asgard".into());
                }
                profile.hull = "asgard".into();
            }
            pending.0.push(Action::Launch);
            bench.stage = 1;
            bench.clock = 0.0;
        }
        1 if missiles && bench.clock > 3.0 => {
            // Seen from the side, so "forward" and "up" can be told apart.
            rig.yaw = std::f32::consts::FRAC_PI_2;
            rig.pitch = 0.0;
            if let Some(i) = input.as_mut() {
                i.cursor = Some(center + Vec2::new(250.0, -60.0));
                i.missiles = true;
            }
            bench.stage = 20;
            bench.clock = 0.0;
        }
        20 => {
            if let Some(i) = input.as_mut() {
                i.missiles = bench.clock < 0.1;
            }
            if let Some(dir) = std::env::var("SAG_BENCH_SHOTS").ok().filter(|_| bench.clock <= 1.6) {
                let path = format!("{}/missile-{:03}.png", dir, (bench.clock * 100.0) as u32);
                commands.spawn(bevy::render::view::screenshot::Screenshot::primary_window()).observe(bevy::render::view::screenshot::save_to_disk(path));
            }
            // A moment for the last screenshots to be saved.
            if bench.clock > 3.0 {
                exit.write(AppExit::Success);
                bench.stage = 3;
            }
        }
        1 if hyper && bench.clock <= 3.0 => {
            if bench.clock > 1.5 {
                let ms = perf.wall_ms;
                perf.stages[3].push(ms);
            }
        }
        1 if hyper && bench.clock > 3.0 => {
            let target = if sim.system == "earth" { "abydos" } else { "earth" };
            sim.start_hyperjump(target, &mut sounds);
            bench.stage = 10;
            bench.clock = 0.0;
        }
        10 => {
            // Record each frame's wall time by stage until a few seconds after arrival.
            let ms = perf.wall_ms;
            let stage = match &sim.transition {
                Some(Transition::Hyper { phase: 0, .. }) => Some(0),
                Some(Transition::Hyper { .. }) => Some(1),
                None if sim.exit_window.is_some() => Some(2),
                _ => None,
            };
            match stage {
                Some(k) => perf.stages[k].push(ms),
                None if bench.clock > 2.0 => {
                    let pct = |mut v: Vec<f32>, q: f32| {
                        v.sort_by(|a, b| a.partial_cmp(b).unwrap());
                        v.get(((v.len() as f32 - 1.0) * q) as usize).copied().unwrap_or(0.0)
                    };
                    for (name, v) in ["to window", "transit", "arrival", "flight"].iter().zip(perf.stages.iter()) {
                        let mean = v.iter().sum::<f32>() / v.len().max(1) as f32;
                        println!("BENCH hyper {:10} frames {:4}  mean {:7.1} ms  p95 {:7.1}  max {:7.1}", name, v.len(), mean, pct(v.clone(), 0.95), pct(v.clone(), 1.0));
                    }
                    exit.write(AppExit::Success);
                    bench.stage = 3;
                }
                None => {}
            }
        }
        1 if bench.clock > 3.0 => {
            // Off to a belt, away from Atlantis, then a big fight.
            if let Some(b) = sim.belts.first().cloned() {
                let p = sim.player_mut();
                p.pos = b.a + (b.b - b.a) * 0.5 + Vec3::Y * 60.0;
                p.vel = Vec3::ZERO;
            }
            bench.stage = 2;
            bench.clock = 0.0;
            if let Some(i) = input.as_mut() {
                i.cursor = Some(center);
                i.fire = true;
                i.missiles = true;
            }
        }
        2 => {
            // Keep the battle topped up: 24 fighters and 4 capital ships.
            bench.respawn -= dt;
            if bench.respawn <= 0.0 {
                bench.respawn = 0.5;
                let enemies = sim.ships.iter().filter(|s| s.side == Side::Enemy && s.alive).count();
                for k in 0..(28usize.saturating_sub(enemies)).min(4) {
                    let hull = match (enemies + k) % 7 { 0 => "hatak", 1 => "alkesh", _ => "glider" };
                    sim.spawn_enemy(Some(hull), Some(2), true, &mut sounds);
                }
            }
            // The player can't die during the benchmark.
            let p = sim.player_mut();
            p.hp = p.stats.max_hull;
            p.alive = true;
            // Measure after a short warm-up.
            if bench.clock > 4.0 {
                let update_ms = perf.frame_start.map(|s| s.elapsed().as_secs_f32() * 1000.0).unwrap_or(0.0);
                let sim_ms = perf.sim_ms;
                perf.frames.push((dt * 1000.0, update_ms, sim_ms));
                let counts = [entities.iter().count(), sim.ships.len(), sim.rocks.len(), sim.bullets.len(), sim.missiles.len(), sim.particles.len()];
                for (p, c) in perf.peak_counts.iter_mut().zip(counts) {
                    *p = (*p).max(c);
                }
            }
            if bench.clock > 4.0 + seconds {
                report(&perf);
                exit.write(AppExit::Success);
                bench.stage = 3;
            }
        }
        _ => {}
    }
}

fn report(perf: &Perf) {
    let pct = |mut v: Vec<f32>, q: f32| {
        v.sort_by(|a, b| a.partial_cmp(b).unwrap());
        v.get(((v.len() as f32 - 1.0) * q) as usize).copied().unwrap_or(0.0)
    };
    let col = |i: usize| perf.frames.iter().map(|f| [f.0, f.1, f.2][i]).collect::<Vec<f32>>();
    let n = perf.frames.len().max(1) as f32;
    println!("BENCH frames {}", perf.frames.len());
    for (name, i) in [("frame", 0), ("main-thread", 1), ("sim", 2)] {
        let v = col(i);
        let mean = v.iter().sum::<f32>() / n;
        println!("BENCH {:12} mean {:7.2} ms  p50 {:7.2}  p95 {:7.2}  max {:7.2}", name, mean, pct(v.clone(), 0.5), pct(v.clone(), 0.95), pct(v, 1.0));
    }
    let c = perf.peak_counts;
    println!("BENCH peak entities {}  ships {}  rocks {}  bullets {}  missiles {}  particles {}", c[0], c[1], c[2], c[3], c[4], c[5]);
}

/// F3: a frame-rate readout in the top right corner (frames per second, and the average
/// and worst frame time over the last half second).
#[derive(Component)]
pub struct FpsText;

#[derive(Default)]
pub struct FpsState {
    shown: bool,
    spawned: Option<Entity>,
    acc: f32,
    frames: u32,
    worst: f32,
}

pub fn fps_overlay(mut commands: Commands, keys: Res<ButtonInput<KeyCode>>, time: Res<Time>, mut st: Local<FpsState>, mut q: Query<(&mut Text, &mut Node), With<FpsText>>) {
    if keys.just_pressed(KeyCode::F3) {
        st.shown = !st.shown;
    }
    if st.spawned.is_none() {
        let e = commands
            .spawn((
                Text::new(""),
                TextFont { font_size: 15.0, ..default() },
                TextColor(Color::srgb(0.6, 1.0, 0.7)),
                Node { position_type: PositionType::Absolute, top: Val::Px(8.0), right: Val::Px(12.0), display: Display::None, ..default() },
                GlobalZIndex(100),
                FpsText,
            ))
            .id();
        st.spawned = Some(e);
        return;
    }
    let dt = time.delta_secs();
    st.acc += dt;
    st.frames += 1;
    st.worst = st.worst.max(dt);
    let Ok((mut text, mut node)) = q.single_mut() else { return };
    let display = if st.shown { Display::Flex } else { Display::None };
    if node.display != display {
        node.display = display;
    }
    if st.acc >= 0.5 {
        if st.shown {
            let avg = st.acc / st.frames as f32;
            text.0 = format!("{:.0} FPS  {:.1} ms  (worst {:.1} ms)", 1.0 / avg, avg * 1000.0, st.worst * 1000.0);
        }
        st.acc = 0.0;
        st.frames = 0;
        st.worst = 0.0;
    }
}
