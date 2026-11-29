//! The Atlantis shipyard, after the web game's: the ship itself in 3D in the middle, with
//! its fitted modules (turrets sweeping) and clickable mounts; a popover beside a selected
//! module to upgrade or sell it, with what the next level changes; the hulls on the left;
//! the module list on the right (scroll with the mouse wheel, click one, then click an
//! empty mount); and a Market tab to sell ore.

use crate::data::{data, module_stats, rgb, sell_value, ship_stats, stat, upgrade_cost};
use crate::profile::Profile;
use crate::sim::{Ship, Side};
use crate::ui::{button, label, title, Act, Action, Fonts, Yard, YardRoot, YardTab};
use crate::visuals::{MainCamera, ShipSpawner, SHOWROOM_SHIP};
use bevy::input::mouse::AccumulatedMouseScroll;
use bevy::prelude::*;
use bevy::ui::RelativeCursorPosition;

/// The display ship in the middle of the shipyard.
#[derive(Component)]
pub struct Showroom;

/// A clickable mount marker over the display ship.
#[derive(Component)]
pub struct MountMarker(pub String);

/// The popover next to the selected module.
#[derive(Component)]
pub struct Popover;

/// A panel that scrolls with the mouse wheel while the cursor is over it.
#[derive(Component)]
pub struct Scrolls;

/// How far the display ship has turned, and the camera distance.
#[derive(Resource, Default)]
pub struct Turntable {
    pub angle: f32,
    /// Tilt towards or away from the camera, set by dragging up and down.
    pub tilt: f32,
    /// Seconds since the ship was last dragged (it turns by itself again after a while).
    pub idle: f32,
    pub zoom: f32,
    /// Where the mouse wheel wants the zoom; `zoom` glides toward it.
    pub zoom_target: f32,
}

const PANEL: Color = Color::srgba(0.03, 0.06, 0.11, 0.88);
const ACCENT: Color = Color::srgb(0.45, 0.75, 1.0);
const MUTED: Color = Color::srgb(0.6, 0.66, 0.76);

fn roman(level: u32) -> &'static str {
    ["I", "II", "III", "IV"][(level.max(1) as usize - 1).min(3)]
}

/// Human-readable stats of a module at a level, with what the next level brings.
pub fn describe(kind: &str, level: u32) -> Vec<(String, String, Option<String>)> {
    let now = module_stats(kind, level);
    let next = (level < data().max_level).then(|| module_stats(kind, level + 1));
    let rows: &[(&str, &str, f32, &str)] = match kind {
        "minigun" => &[("damage", "Damage per round", 1.0, ""), ("fireRate", "Rounds per second", 1.0, ""), ("heatShots", "Rounds before overheating", 1.0, "")],
        "staff" => &[("damage", "Damage per bolt", 1.0, ""), ("fireRate", "Bolts per second", 1.0, ""), ("splash", "Splash radius", 1.0, " m")],
        "beam" => &[("dps", "Damage per second", 1.0, ""), ("range", "Range", 1.0, " m"), ("burst", "Burst length", 1.0, " s"), ("cooldown", "Recharge", 1.0, " s")],
        "missile" => &[("damage", "Warhead damage", 1.0, ""), ("blast", "Blast radius", 1.0, " m"), ("cooldown", "Reload", 1.0, " s")],
        "drones" => &[("count", "Drones per salvo", 1.0, ""), ("damage", "Damage per drone", 1.0, ""), ("blast", "Blast radius", 1.0, " m"), ("cooldown", "Reload", 1.0, " s")],
        "engine" => &[("thrust", "Extra thrust", 1.0, ""), ("torque", "Extra turning", 1.0, "")],
        "shield" => &[("capacity", "Shield strength", 1.0, ""), ("regen", "Recharge per second", 1.0, "")],
        "armor" => &[("hull", "Extra hull", 1.0, ""), ("mass", "Added mass", 1.0, "")],
        "cargo" => &[("capacity", "Extra cargo", 1.0, "")],
        "guidance" => &[("range", "Lock range", 1.0, " m"), ("homing", "Homing strength", 1.0, "")],
        "hyperdrive" => &[("speed", "Hyperspace speed", 1.0, "x")],
        "scanner" => &[("range", "Radar range", 1.0, " m"), ("interval", "Sweep interval", 1.0, " s")],
        "magnet" => &[("range", "Tractor range", 1.0, " m")],
        _ => &[],
    };
    let fmt = |v: f32, unit: &str| if v.fract().abs() < 0.01 { format!("{:.0}{}", v, unit) } else { format!("{:.1}{}", v, unit) };
    rows.iter()
        .map(|(key, name, k, unit)| {
            let a = stat(&now, key) * k;
            let b = next.as_ref().map(|n| stat(n, key) * k);
            (name.to_string(), fmt(a, unit), b.filter(|b| (b - a).abs() > 1e-4).map(|b| fmt(b, unit)))
        })
        .collect()
}

pub fn enter(mut yard: ResMut<Yard>, mut table: ResMut<Turntable>) {
    yard.dirty = true;
    yard.slot = None;
    yard.armed = None;
    yard.tab = YardTab::Ship;
    yard.message.clear();
    table.zoom = 1.0;
    table.zoom_target = 1.0;
}

pub fn exit(mut commands: Commands, q: Query<Entity, Or<(With<Showroom>, With<YardRoot>)>>) {
    for e in &q {
        commands.entity(e).despawn();
    }
}

/// Rebuilds the display ship and the panels after any change.
#[allow(clippy::too_many_arguments)]
pub fn rebuild(
    mut commands: Commands,
    mut yard: ResMut<Yard>,
    profile: Res<Profile>,
    fonts: Res<Fonts>,
    old: Query<Entity, Or<(With<Showroom>, With<YardRoot>)>>,
    mut sp: ShipSpawner,
    table: Res<Turntable>,
    icons: Res<crate::icons::ModuleIcons>,
) {
    if !yard.dirty {
        return;
    }
    yard.dirty = false;
    for e in &old {
        commands.entity(e).despawn();
    }
    let hull = data().hull(&profile.hull);
    let stats = ship_stats(&hull.id, &profile.current_loadout());

    // The display ship.
    let mut ship = Ship::new(SHOWROOM_SHIP, stats.clone(), Side::Player);
    ship.rot = Quat::from_rotation_y(table.angle);
    let e = crate::visuals::spawn_ship(&mut commands, &mut sp, &ship, false);
    commands.entity(e).insert(Showroom);

    let fits = profile.loadouts.get(&hull.id).cloned().unwrap_or_default();
    commands
        .spawn((
            Node { width: Val::Percent(100.0), height: Val::Percent(100.0), position_type: PositionType::Absolute, flex_direction: FlexDirection::Column, padding: UiRect::all(Val::Px(12.0)), ..default() },
            YardRoot,
        ))
        .with_children(|root| {
            // Header: title, tabs, credits, launch.
            root.spawn(Node { width: Val::Percent(100.0), justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, ..default() }).with_children(|top| {
                title(top, &fonts, "ATLANTIS SHIPYARD", 30.0);
                top.spawn(Node { column_gap: Val::Px(6.0), ..default() }).with_children(|tabs| {
                    button(tabs, if yard.tab == YardTab::Ship { "[ Ship ]" } else { "Ship" }, Action::Tab(YardTab::Ship), yard.tab != YardTab::Ship, Val::Px(130.0));
                    button(tabs, if yard.tab == YardTab::Market { "[ Market ]" } else { "Market" }, Action::Tab(YardTab::Market), yard.tab != YardTab::Market, Val::Px(130.0));
                });
                label(top, format!("Credits  {:.0}{}", profile.credits, if profile.debug { "  (free shopping)" } else { "" }), 20.0, Color::srgb(1.0, 0.85, 0.5));
                button(top, "Launch  (B)", Action::Undock, true, Val::Px(160.0));
            });
            if !yard.message.is_empty() {
                label(root, yard.message.clone(), 15.0, Color::srgb(1.0, 0.75, 0.5));
            }
            if yard.tab == YardTab::Market {
                market(root, &profile, &fonts, stats.cargo);
                return;
            }
            root.spawn(Node { width: Val::Percent(100.0), flex_grow: 1.0, min_height: Val::Px(0.0), justify_content: JustifyContent::SpaceBetween, margin: UiRect::top(Val::Px(8.0)), ..default() }).with_children(|body| {
                // Hulls.
                scroll_panel(body, 300.0, |p| {
                    title(p, &fonts, "HULLS", 18.0);
                    for h in &data().hulls {
                        let owned = profile.owns(&h.id);
                        let current = profile.hull == h.id;
                        p.spawn((
                            Node { flex_direction: FlexDirection::Column, padding: UiRect::all(Val::Px(8.0)), margin: UiRect::bottom(Val::Px(6.0)), border: UiRect::all(Val::Px(1.0)), ..default() },
                            BackgroundColor(if current { Color::srgba(0.1, 0.22, 0.38, 0.9) } else { Color::srgba(0.06, 0.1, 0.16, 0.9) }),
                            BorderColor(if current { ACCENT } else { Color::srgba(0.4, 0.55, 0.75, 0.3) }),
                            BorderRadius::all(Val::Px(5.0)),
                        ))
                        .with_children(|card| {
                            label(card, &h.name, 16.0, if current { ACCENT } else { Color::WHITE });
                            label(card, format!("{}  ·  {}", h.class_name, h.faction), 12.0, MUTED);
                            label(card, format!("{} mounts · {} cargo · {:.0} hull{}", h.slots.len(), h.cargo, h.hull, if h.base_shield > 0.0 { format!(" · {:.0} shield", h.base_shield) } else { String::new() }), 12.0, MUTED);
                            if current {
                                label(card, "Active", 13.0, Color::srgb(0.6, 1.0, 0.8));
                            } else if owned {
                                button(card, "Fly this", Action::FlyHull(h.id.clone()), true, Val::Percent(100.0));
                            } else {
                                let cost = profile.price(h.cost);
                                button(card, format!("Buy  {:.0} cr", cost), Action::BuyHull(h.id.clone()), profile.credits >= cost, Val::Percent(100.0));
                            }
                        });
                    }
                });
                // Centre: title over the ship, the hint and stats below it.
                body.spawn(Node { flex_grow: 1.0, flex_direction: FlexDirection::Column, justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, padding: UiRect::horizontal(Val::Px(12.0)), ..default() }).with_children(|c| {
                    c.spawn(Node { flex_direction: FlexDirection::Column, align_items: AlignItems::Center, ..default() }).with_children(|t| {
                        label(t, format!("{}  {}", hull.name, hull.class_name), 24.0, Color::WHITE);
                        label(t, &hull.description, 13.0, MUTED);
                    });
                    c.spawn(Node { flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: Val::Px(6.0), ..default() }).with_children(|b| {
                        let hint = match &yard.armed {
                            Some(k) => format!("Fitting a {}: click an empty mount on the ship (Esc to cancel)", data().module(k).name),
                            None => "Click a mount on the ship. Pick a module on the right, then click an empty mount to fit it.".to_string(),
                        };
                        label(b, hint, 14.0, Color::srgb(0.6, 1.0, 0.8));
                        b.spawn((Node { flex_wrap: FlexWrap::Wrap, justify_content: JustifyContent::Center, column_gap: Val::Px(18.0), row_gap: Val::Px(2.0), padding: UiRect::all(Val::Px(8.0)), max_width: Val::Px(760.0), ..default() }, BackgroundColor(PANEL), BorderRadius::all(Val::Px(5.0))))
                            .with_children(|s| {
                                let weapons = stats.modules.iter().filter(|m| crate::data::TURRETS.contains(&m.kind.as_str()) || crate::data::LAUNCHERS.contains(&m.kind.as_str())).count();
                                let rows = [
                                    ("Hull", format!("{:.0}", stats.max_hull)),
                                    ("Shield", if stats.max_shield > 0.0 { format!("{:.0} (+{:.0}/s)", stats.max_shield, stats.shield_regen) } else { "none".into() }),
                                    ("Acceleration", format!("{:.0}", stats.acceleration)),
                                    ("Turn rate", format!("{:.1}", stats.max_turn)),
                                    ("Weapons", weapons.to_string()),
                                    ("Cargo", stats.cargo.to_string()),
                                    ("Tractor", format!("{:.0}", stats.magnet_range)),
                                    ("Guidance", stats.guidance.map_or("none".into(), |g| format!("{:.0}", g.0))),
                                    ("Hyperdrive", stats.hyperdrive.map_or("none".into(), |h| format!("x{:.1}", h))),
                                    ("Mounts", format!("{} / {}", stats.modules.len(), hull.slots.len())),
                                ];
                                for (k, v) in rows {
                                    s.spawn(Node { column_gap: Val::Px(6.0), ..default() }).with_children(|r| {
                                        label(r, k, 13.0, MUTED);
                                        label(r, v, 13.0, Color::WHITE);
                                    });
                                }
                            });
                    });
                });
                // Modules, then the selected mount.
                scroll_panel(body, 330.0, |p| {
                    title(p, &fonts, "MODULES", 18.0);
                    for m in &data().modules {
                        let cost = profile.price(m.cost);
                        let fits_hull = m.min_hull_mass <= 0.0 || hull.mass >= m.min_hull_mass;
                        let armed = yard.armed.as_deref() == Some(m.id.as_str());
                        let c = rgb(&m.color);
                        p.spawn((
                            Button,
                            Node { flex_direction: FlexDirection::Column, padding: UiRect::all(Val::Px(7.0)), margin: UiRect::bottom(Val::Px(5.0)), border: UiRect::all(Val::Px(1.0)), ..default() },
                            BackgroundColor(if armed { Color::srgba(0.12, 0.3, 0.2, 0.95) } else { Color::srgba(0.06, 0.1, 0.16, 0.9) }),
                            BorderColor(if armed { Color::srgb(0.5, 1.0, 0.6) } else { Color::srgba(c[0], c[1], c[2], 0.5) }),
                            BorderRadius::all(Val::Px(5.0)),
                            Act(Action::Arm(m.id.clone())),
                        ))
                        .with_children(|item| {
                            item.spawn(Node { justify_content: JustifyContent::SpaceBetween, width: Val::Percent(100.0), ..default() }).with_children(|row| {
                                label(row, &m.name, 15.0, Color::srgb(c[0], c[1], c[2]));
                                let affordable = profile.credits >= cost;
                                label(row, format!("{:.0} cr", cost), 13.0, if affordable { Color::srgb(1.0, 0.85, 0.5) } else { Color::srgb(0.6, 0.4, 0.4) });
                            });
                            label(item, &m.description, 12.0, MUTED);
                            if !fits_hull {
                                label(item, "Too big for this hull", 12.0, Color::srgb(1.0, 0.5, 0.45));
                            }
                        });
                    }
                    p.spawn(Node { height: Val::Px(8.0), ..default() });
                    title(p, &fonts, "SELECTED MOUNT", 16.0);
                    match yard.slot.as_ref().map(|s| (s, fits.get(s))) {
                        None => label(p, "Click a mount on the ship.", 13.0, MUTED),
                        Some((s, None)) => label(p, format!("Mount [{}] is empty. Pick a module above, then click the mount.", s), 13.0, MUTED),
                        Some((_, Some(fit))) => {
                            label(p, format!("{} Mk {}", data().module(&fit.kind).name, roman(fit.level)), 15.0, Color::WHITE);
                            for (name, now, next) in describe(&fit.kind, fit.level) {
                                label(p, match next { Some(n) => format!("{name}: {now}  ->  {n}"), None => format!("{name}: {now}") }, 12.0, Color::srgb(0.8, 0.86, 0.95));
                            }
                            if fit.level >= data().max_level {
                                label(p, "Max level", 12.0, Color::srgb(0.6, 1.0, 0.8));
                            }
                        }
                    }
                });
            });
        });

    // Mount markers over the ship (positioned every frame) and the popover.
    commands
        .spawn((Node { width: Val::Percent(100.0), height: Val::Percent(100.0), position_type: PositionType::Absolute, ..default() }, YardRoot))
        .with_children(|layer| {
            if yard.tab != YardTab::Ship {
                return;
            }
            for slot in &hull.slots {
                let fit = fits.get(&slot.id);
                let selected = yard.slot.as_deref() == Some(slot.id.as_str());
                let color = fit.map(|f| rgb(&data().module(&f.kind).color)).unwrap_or([0.8, 0.88, 1.0]);
                let ring = if selected { Color::WHITE } else if fit.is_none() && yard.armed.is_some() { Color::srgb(0.5, 1.0, 0.6) } else { Color::srgba(color[0], color[1], color[2], 0.85) };
                layer
                    .spawn((
                        Button,
                        Node { position_type: PositionType::Absolute, width: Val::Px(34.0), height: Val::Px(34.0), border: UiRect::all(Val::Px(if selected { 3.0 } else { 2.0 })), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() },
                        BorderColor(ring),
                        BorderRadius::all(Val::Percent(50.0)),
                        BackgroundColor(if fit.is_some() { Color::srgba(color[0] * 0.3, color[1] * 0.3, color[2] * 0.3, 0.55) } else { Color::srgba(0.0, 0.0, 0.0, 0.35) }),
                        MountMarker(slot.id.clone()),
                        Act(Action::SelectSlot(slot.id.clone())),
                    ))
                    .with_children(|m| {
                        // The fitted module's icon, in its colour; "+" for an empty mount.
                        match fit.and_then(|f| icons.get(&f.kind)) {
                            Some(icon) => {
                                m.spawn((
                                    ImageNode { image: icon, color: Color::srgb(color[0], color[1], color[2]), ..default() },
                                    Node { width: Val::Px(22.0), height: Val::Px(22.0), ..default() },
                                ));
                            }
                            None => label(m, "+", 15.0, Color::WHITE),
                        }
                    });
            }
            if let Some(fit) = yard.slot.as_ref().and_then(|s| fits.get(s)) {
                let slot = yard.slot.clone().unwrap();
                let def = data().module(&fit.kind);
                layer
                    .spawn((
                        Node { position_type: PositionType::Absolute, flex_direction: FlexDirection::Column, padding: UiRect::all(Val::Px(10.0)), row_gap: Val::Px(4.0), border: UiRect::all(Val::Px(1.0)), width: Val::Px(250.0), ..default() },
                        BackgroundColor(Color::srgba(0.03, 0.07, 0.13, 0.96)),
                        BorderColor(ACCENT),
                        BorderRadius::all(Val::Px(6.0)),
                        Popover,
                    ))
                    .with_children(|pop| {
                        label(pop, format!("{} Mk {}", def.short, roman(fit.level)), 16.0, Color::WHITE);
                        for (name, now, next) in describe(&fit.kind, fit.level) {
                            label(pop, match next { Some(n) => format!("{name}  {now} -> {n}"), None => format!("{name}  {now}") }, 12.0, Color::srgb(0.8, 0.86, 0.95));
                        }
                        pop.spawn(Node { column_gap: Val::Px(4.0), margin: UiRect::top(Val::Px(4.0)), ..default() }).with_children(|row| {
                            match upgrade_cost(&fit.kind, fit.level) {
                                Some(cost) => {
                                    let cost = profile.price(cost);
                                    button(row, format!("Upgrade  {:.0}", cost), Action::Upgrade(slot.clone()), profile.credits >= cost, Val::Px(125.0));
                                }
                                // Shown but disabled at max level, as in the web shipyard.
                                None => button(row, "Max level", Action::Upgrade(slot.clone()), false, Val::Px(125.0)),
                            }
                            let value = if profile.debug { 0 } else { sell_value(&fit.kind, fit.level) };
                            button(row, format!("Sell  +{}", value), Action::Sell(slot.clone()), true, Val::Px(100.0));
                        });
                    });
            }
        });
}

fn scroll_panel(parent: &mut ChildSpawnerCommands, width: f32, children: impl FnOnce(&mut ChildSpawnerCommands)) {
    parent
        .spawn((
            Node {
                width: Val::Px(width),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                padding: UiRect::all(Val::Px(10.0)),
                overflow: Overflow::scroll_y(),
                border: UiRect::all(Val::Px(1.0)),
                ..default()
            },
            BackgroundColor(PANEL),
            BorderColor(Color::srgba(0.45, 0.75, 1.0, 0.3)),
            BorderRadius::all(Val::Px(6.0)),
            ScrollPosition::default(),
            RelativeCursorPosition::default(),
            Scrolls,
        ))
        .with_children(children);
}

fn market(root: &mut ChildSpawnerCommands, profile: &Profile, fonts: &Fonts, capacity: u32) {
    root.spawn((
        Node { width: Val::Px(760.0), align_self: AlignSelf::Center, flex_direction: FlexDirection::Column, padding: UiRect::all(Val::Px(16.0)), margin: UiRect::top(Val::Px(16.0)), row_gap: Val::Px(6.0), ..default() },
        BackgroundColor(PANEL),
        BorderRadius::all(Val::Px(6.0)),
    ))
    .with_children(|p| {
        title(p, fonts, "ORE EXCHANGE", 20.0);
        label(p, format!("Cargo hold: {} / {} units. Prices are per unit; metals found further from Atlantis are worth more.", profile.cargo_used(), capacity), 13.0, MUTED);
        for m in &data().materials {
            let n = profile.cargo.get(&m.id).copied().unwrap_or(0);
            let c = rgb(&m.color);
            p.spawn(Node { width: Val::Percent(100.0), justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, ..default() }).with_children(|row| {
                row.spawn(Node { width: Val::Px(220.0), column_gap: Val::Px(8.0), align_items: AlignItems::Center, ..default() }).with_children(|n2| {
                    n2.spawn((Node { width: Val::Px(12.0), height: Val::Px(12.0), ..default() }, BackgroundColor(Color::srgb(c[0], c[1], c[2])), BorderRadius::all(Val::Px(6.0))));
                    label(n2, &m.name, 15.0, Color::WHITE);
                });
                label(row, format!("{:.0} cr", m.price), 14.0, MUTED);
                label(row, format!("in hold {}", n), 14.0, if n > 0 { Color::WHITE } else { MUTED });
                label(row, format!("{:.0} cr", n as f32 * m.price), 14.0, Color::srgb(1.0, 0.85, 0.5));
                button(row, "Sell", Action::SellMaterial(m.id.clone()), n > 0, Val::Px(90.0));
            });
        }
        let total = profile.cargo_value();
        button(p, format!("Sell all cargo  +{:.0} cr", total), Action::SellCargo, total > 0.0, Val::Percent(100.0));
        label(p, "Hull and shields are repaired free of charge while docked.", 13.0, Color::srgb(0.55, 0.8, 0.7));
    });
}

/// The camera looks at the display ship from the front quarter, a little above; the ship
/// turns slowly unless a mount is selected or a module is being fitted.
pub fn turntable(
    time: Res<Time>,
    yard: Res<Yard>,
    profile: Res<Profile>,
    scroll: Res<AccumulatedMouseScroll>,
    motion: Res<bevy::input::mouse::AccumulatedMouseMotion>,
    buttons: Res<ButtonInput<MouseButton>>,
    hovered: Query<&Interaction>,
    panels: Query<&RelativeCursorPosition, With<Scrolls>>,
    mut table: ResMut<Turntable>,
    mut ship: Query<&mut Transform, (With<Showroom>, Without<MainCamera>)>,
    mut cam: Query<&mut Transform, (With<MainCamera>, Without<Showroom>)>,
) {
    let over_panel = panels.iter().any(|p| p.mouse_over());
    if scroll.delta.y != 0.0 && !over_panel {
        table.zoom_target = (table.zoom_target * (1.0 - scroll.delta.y.clamp(-2.0, 2.0) * 0.035)).clamp(0.45, 2.5);
    }
    let k = 1.0 - (-time.delta_secs().min(0.05) * 4.0).exp();
    table.zoom += (table.zoom_target - table.zoom) * k;
    // Drag with the left mouse button (away from the panels and buttons) to turn the ship
    // round and tilt it.
    let on_button = hovered.iter().any(|i| *i != Interaction::None);
    table.idle += time.delta_secs();
    if buttons.pressed(MouseButton::Left) && !over_panel && !on_button && motion.delta != Vec2::ZERO {
        table.angle += motion.delta.x * 0.008;
        table.tilt = (table.tilt + motion.delta.y * 0.006).clamp(-0.9, 0.9);
        table.idle = 0.0;
    }
    if yard.slot.is_none() && yard.armed.is_none() && table.idle > 4.0 {
        table.angle += time.delta_secs() * 0.12;
    }
    if let Ok(mut t) = ship.single_mut() {
        t.rotation = Quat::from_rotation_x(table.tilt) * Quat::from_rotation_y(table.angle);
    }
    let hull = data().hull(&profile.hull);
    let r = hull.radius.max(20.0);
    let d = (r * 2.6 + 40.0) * table.zoom.max(0.01);
    if let Ok(mut c) = cam.single_mut() {
        *c = Transform::from_xyz(d * 0.55, d * 0.55, d * 0.75).looking_at(Vec3::new(0.0, -r * 0.05, 0.0), Vec3::Y);
    }
}

/// Keeps the mount markers over their mounts and the popover beside the selected one.
#[allow(clippy::type_complexity)]
pub fn place_markers(
    profile: Res<Profile>,
    yard: Res<Yard>,
    camera: Query<(&Camera, &GlobalTransform), With<MainCamera>>,
    ship: Query<&GlobalTransform, With<Showroom>>,
    mut markers: Query<(&MountMarker, &mut Node), Without<Popover>>,
    mut popover: Query<&mut Node, (With<Popover>, Without<MountMarker>)>,
    windows: Query<&Window>,
) {
    let (Ok((cam, cam_t)), Ok(ship_t)) = (camera.single(), ship.single()) else { return };
    let hull = data().hull(&profile.hull);
    let width = windows.iter().next().map(|w| w.width()).unwrap_or(1600.0);
    let mut selected_at = None;
    for (m, mut node) in &mut markers {
        let Some(slot) = hull.slots.iter().find(|s| s.id == m.0) else { continue };
        let world = ship_t.transform_point(crate::models::mount_position(hull, slot) + Vec3::Y * hull.module_scale * 1.5);
        if let Ok(p) = cam.world_to_viewport(cam_t, world) {
            node.left = Val::Px(p.x - 17.0);
            node.top = Val::Px(p.y - 17.0);
            if yard.slot.as_deref() == Some(m.0.as_str()) {
                selected_at = Some(p);
            }
        }
    }
    if let (Some(p), Ok(mut node)) = (selected_at, popover.single_mut()) {
        let x = if p.x + 280.0 > width - 340.0 { p.x - 280.0 } else { p.x + 24.0 };
        node.left = Val::Px(x);
        node.top = Val::Px((p.y - 60.0).max(60.0));
    }
}

/// Mouse-wheel scrolling for the hull and module lists.
pub fn scroll_panels(scroll: Res<AccumulatedMouseScroll>, mut q: Query<(&RelativeCursorPosition, &mut ScrollPosition), With<Scrolls>>) {
    if scroll.delta.y == 0.0 {
        return;
    }
    let step = match scroll.unit {
        bevy::input::mouse::MouseScrollUnit::Line => 36.0,
        bevy::input::mouse::MouseScrollUnit::Pixel => 1.0,
    };
    for (cursor, mut pos) in &mut q {
        if cursor.mouse_over() {
            pos.offset_y = (pos.offset_y - scroll.delta.y * step).max(0.0);
        }
    }
}
