//! Netrunner-owned placement and input policy for the selected open table.
//! Geometry and camera movement come from the pinned shared renderer.
use super::*;
use crate::game::{CardId, Server};
use unfolded_tabletop::{
    camera::{
        DISTANCE, Framing, Orbit, Pose, Scene, TableCamera, TableCameraPlugin, TableCameraSystems,
        TableFacts,
    },
    card_pile::CardPile,
    label_anchor::LabelAnchor,
};

pub(super) fn is_ordinary(controller: &Controller) -> bool {
    controller.0.admission() == &Admission::Ready && controller.0.uses_turn_table()
}

// Preserve the default table's space for its controls at the minimum supported
// window height. The camera and its input boundary use this same dock size.
pub(super) fn dock_height(window_height: f32) -> f32 {
    (window_height * 0.24).max(240.)
}

pub(super) fn back(owner: Player) -> &'static str {
    match owner {
        Player::Corp => "backs/corp.png",
        Player::Runner => "backs/runner.png",
    }
}

pub(super) fn action_card(action: Action) -> Option<CardId> {
    match action {
        Action::PlayCard(id)
        | Action::InstallCard(id)
        | Action::TrashInstalled(id)
        | Action::Advance(id)
        | Action::Score(id)
        | Action::RezIceFree(id)
        | Action::Rez(id)
        | Action::SelectTarget(id)
        | Action::ToggleDiscard(id)
        | Action::InstallInward(id)
        | Action::Boost(id)
        | Action::TakePennyshaver(id)
        | Action::TakeTelework(id)
        | Action::TakeRegolith(id)
        | Action::LoadSmartware(id)
        | Action::ResolveIncome(id)
        | Action::RunRedTeam { card: id, .. }
        | Action::Break { breaker: id, .. } => Some(id),
        _ => None,
    }
}

fn color(player: Player) -> Color {
    match player {
        Player::Corp => Color::srgb_u8(175, 199, 255),
        Player::Runner => Color::srgb_u8(255, 192, 170),
    }
}

fn mat_color(player: Player) -> Color {
    match player {
        Player::Corp => Color::srgb_u8(36, 61, 120),
        Player::Runner => Color::srgb_u8(139, 48, 40),
    }
}

/// Selected VectorCraft option B: the existing table with setup in its dock.
/// This is presentation only; choosing a seat creates the authoritative game.
pub(super) fn draw_role_selection(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    captions: &mut Vec<MatLabel>,
    can_return: bool,
) {
    commands.spawn((
        BoardPiece,
        Mesh3d(meshes.add(Cuboid::new(35., 0.3, 18.))),
        MeshMaterial3d(materials.add(Color::srgb(0.08, 0.13, 0.16))),
        Transform::from_xyz(2.5, -0.2, 0.),
        Pickable::IGNORE,
    ));
    for (owner, z) in [(Player::Corp, -4.65), (Player::Runner, 4.65)] {
        commands.spawn((
            BoardPiece,
            Name::new(format!("{owner:?} playmat")),
            Mesh3d(meshes.add(Cuboid::new(34.2, 0.02, 7.9))),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: mat_color(owner),
                unlit: true,
                ..default()
            })),
            Transform::from_xyz(2.5, -0.035, z),
            Pickable::IGNORE,
        ));
        mat_label(
            captions,
            format!("{owner:?}"),
            Vec3::new(-12., 0., z - 3.3),
            color(owner),
        );
    }
    commands.spawn((
        InterfaceRoot,
        Node {
            position_type: PositionType::Absolute,
            left: px(0.), bottom: px(0.), width: percent(100.), height: percent(24.),
            min_height: px(240.), padding: UiRect::all(px(16.)),
            flex_direction: FlexDirection::Column, row_gap: px(16.), ..default()
        },
        BackgroundColor(Color::srgb(0.065, 0.09, 0.12)),
    )).with_children(|dock| {
        label(dock, "Choose your seat · introductory decks · first to 6 agenda points", 24., color(Player::Runner));
        label(dock, "The Syndicate: 34 cards · The Catalyst: 30 cards · 5 credits and 5 opening cards each", 18., Color::WHITE);
        dock.spawn(Node { flex_wrap: FlexWrap::Wrap, column_gap: px(16.), row_gap: px(10.), ..default() }).with_children(|row| {
            row.spawn(Node { width: px(430.), ..default() }).with_children(|slot| {
                themed_button(slot, "Play as Corp · The Syndicate", ButtonCommand::SelectSeat(Player::Corp), mat_color(Player::Corp));
            });
            row.spawn(Node { width: px(470.), ..default() }).with_children(|slot| {
                themed_button(slot, "Play as Runner · The Catalyst", ButtonCommand::SelectSeat(Player::Runner), mat_color(Player::Runner));
            });
            row.spawn(Node { width: px(120.), ..default() }).with_children(|slot| button(slot, "Quit", ButtonCommand::Quit));
            if can_return {
                row.spawn(Node { width: px(220.), ..default() }).with_children(|slot| button(slot, "Return to match", ButtonCommand::CancelNewMatch));
            }
        });
    });
}

pub(super) fn draw_new_match_confirmation(commands: &mut Commands, revision: u64, saved: bool) {
    commands.spawn((InterfaceRoot, ActionDock, Node {
        position_type: PositionType::Absolute, left: px(0.), bottom: px(0.),
        width: percent(100.), height: percent(24.), min_height: px(240.),
        padding: UiRect::all(px(16.)), flex_direction: FlexDirection::Column,
        row_gap: px(16.), ..default()
    }, BackgroundColor(Color::srgb(0.065, 0.09, 0.12)))).with_children(|dock| {
        label(dock, "Start a new match?", 24., Color::WHITE);
        label(dock, if saved {
            "Your current match stays saved until you choose a new seat. Then it is archived and a fresh match starts."
        } else {
            "This match is not saved. Choosing a new seat will discard it and start a fresh match. Cancel to keep playing."
        }, 18., Color::WHITE);
        dock.spawn(Node { column_gap: px(16.), ..default() }).with_children(|row| {
            for (caption, command) in [
                ("Choose new seat", ButtonCommand::ConfirmNewMatch(revision)),
                ("Cancel", ButtonCommand::CancelNewMatch),
                ("Quit", ButtonCommand::Quit),
            ] {
                row.spawn(Node { width: px(220.), ..default() }).with_children(|slot| button(slot, caption, command));
            }
        });
    });
}

fn table_point(seat: Player, x: f32, y: f32, z: f32) -> Vec3 {
    if seat == Player::Corp {
        Vec3::new(-x, y, -z)
    } else {
        Vec3::new(x, y, z)
    }
}

fn card_transform(seat: Player, owner: Player, x: f32, z: f32, ice: bool) -> Transform {
    let rotation = if seat == owner {
        0.
    } else {
        std::f32::consts::PI
    } + if ice { std::f32::consts::FRAC_PI_2 } else { 0. };
    Transform::from_translation(table_point(seat, x, 0.08, z))
        .with_rotation(Quat::from_rotation_y(rotation))
}

fn board_label(commands: &mut Commands, text: String, position: Vec3, tint: Color) -> Entity {
    commands
        .spawn((
            BoardPiece,
            // Its left edge starts at the point, and it is shown only inside the
            // table's viewport.
            LabelAnchor::point(position).left_edge().within_viewport(),
            GlobalZIndex(-1),
            Text::new(text),
            TextFont {
                font_size: 16.0.into(),
                ..default()
            },
            TextColor(tint),
            Node {
                position_type: PositionType::Absolute,
                ..default()
            },
            Pickable::IGNORE,
        ))
        .id()
}

pub(super) struct MatLabel {
    text: String,
    position: Vec3,
    tint: Color,
}

#[derive(Component)]
pub(super) struct PrintedLabel;

fn mat_label(captions: &mut Vec<MatLabel>, text: String, position: Vec3, tint: Color) {
    captions.push(MatLabel {
        text,
        position,
        tint,
    });
}

#[allow(clippy::too_many_arguments)]
pub(super) fn print_mat_labels(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    images: &mut Assets<Image>,
    atlas: &mut unfolded_tabletop::printed::Atlas,
    captions: Vec<MatLabel>,
    ui_scale: f32,
) {
    let rows = captions
        .iter()
        .map(|caption| {
            (
                Text::new(caption.text.clone()),
                TextFont::from_font_size(56. / ui_scale),
                TextColor(caption.tint),
                TextLayout::justify(Justify::Center),
            )
        })
        .collect();
    let rendered = atlas.render(
        commands,
        materials,
        images,
        unfolded_tabletop::printed::Settings {
            width: 768,
            row_height: 224,
            camera_order: -20,
            ui_scale,
        },
        rows,
    );
    commands.entity(rendered.camera).insert(BoardPiece);
    commands.entity(rendered.root).insert(BoardPiece);
    for (row, caption) in captions.into_iter().enumerate() {
        let mut position = caption.position;
        // The mat top is -0.025; card bodies start at 0.05. Ink belongs between them.
        position.y = -0.02;
        let plane = rendered.spawn(
            commands,
            meshes,
            row,
            3.2,
            Transform::from_translation(position),
        );
        commands.entity(plane).insert((
            BoardPiece,
            PrintedLabel,
            Name::new(format!("Printed mat label: {}", caption.text)),
        ));
    }
}

/// The shared table camera at the ordinary turn table: it gathers its own input after
/// [`camera_facts_and_framing`] states Netrunner's facts, and does not run elsewhere.
pub(super) fn table_camera(app: &mut App) {
    app.add_plugins(TableCameraPlugin::<()>::default())
        .configure_sets(
            Update,
            TableCameraSystems
                .after(camera_facts_and_framing)
                .run_if(|controller: Res<Controller>| is_ordinary(&controller)),
        );
}

/// Netrunner's facts for the shared camera, and its framing: the dock is outside the
/// scene, and an unready admission, an inspected card, the history or a new-match
/// confirmation blocks the camera. The rendered mats' fit is the camera's home.
pub(super) fn camera_facts_and_framing(
    window: Single<&Window, With<PrimaryWindow>>,
    controller: Res<Controller>,
    ui: Res<Interface>,
    mut orbit: ResMut<Orbit>,
    mut table: ResMut<TableFacts>,
    mats: Mats,
    mut framed: Local<Option<(Player, Vec2)>>,
) {
    if !is_ordinary(&controller) {
        return;
    }
    *table = TableFacts {
        blocks_camera: controller.0.admission() != &Admission::Ready
            || ui.inspected.is_some()
            || ui.history_open
            || ui.new_match_confirmation.is_some(),
        scene: Scene::Within(Rect {
            min: Vec2::ZERO,
            max: Vec2::new(
                window.width(),
                window.height() - dock_height(window.height()),
            ),
        }),
        ..default()
    };
    if controller.0.observation().is_none() {
        *framed = None;
        return;
    }
    // Fit the actual rendered mat bodies again when the seat or the window changes.
    // The camera goes there on admission or a new seat, and Home returns there;
    // ordinary decisions, resizes and manual navigation never recenter it.
    let seat = controller.0.human();
    if framed.is_some_and(|framed| framed == (seat, window.size())) {
        return;
    }
    let Some(fit) = mats.fit(&window) else {
        return;
    };
    orbit.set_home(fit);
    if framed.is_none_or(|(framed_seat, _)| framed_seat != seat) {
        orbit.focus(fit);
    }
    *framed = Some((seat, window.size()));
}

/// The rendered mat bodies, and the table camera's projection that frames them.
#[derive(bevy::ecs::system::SystemParam)]
pub(super) struct Mats<'w, 's> {
    cameras: Query<'w, 's, &'static Projection, With<TableCamera>>,
    meshes: Res<'w, Assets<Mesh>>,
    pieces: Query<'w, 's, (&'static Name, &'static Mesh3d, &'static Transform), Without<Camera3d>>,
}

impl Mats<'_, '_> {
    /// The framing at the camera's default pose that shows every rendered mat corner
    /// above the dock, with a tenth to spare, never nearer than the camera's manual limit.
    fn fit(&self, window: &Window) -> Option<Framing> {
        let mut corners = Vec::new();
        for (name, mesh, transform) in &self.pieces {
            if name.as_str().ends_with("playmat")
                && let Some(bevy::mesh::VertexAttributeValues::Float32x3(vertices)) = self
                    .meshes
                    .get(&mesh.0)
                    .and_then(|mesh| mesh.attribute(Mesh::ATTRIBUTE_POSITION))
            {
                corners.extend(
                    vertices
                        .iter()
                        .map(|p| transform.transform_point(Vec3::from_array(*p))),
                );
            }
        }
        if corners.is_empty() {
            return None;
        }
        let (min, max) = corners.iter().fold(
            (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY)),
            |(min, max), &point| (min.min(point), max.max(point)),
        );
        let target = (min + max) / 2.;
        let Some(Projection::Perspective(projection)) = self.cameras.iter().next() else {
            return None;
        };
        let vertical = (projection.fov / 2.).tan();
        let horizontal =
            vertical * window.width() / (window.height() - dock_height(window.height()));
        // At the default yaw the camera's up is its direction turned a quarter about X.
        let direction = Pose::at(Framing::new(target, 0.)).direction();
        let up = Vec3::new(0., direction.z, -direction.y);
        let distance = corners
            .iter()
            .map(|&point| {
                let offset = point - target;
                (offset.x.abs() / horizontal).max(offset.dot(up).abs() / vertical)
                    + offset.dot(direction)
            })
            .fold(*DISTANCE.start(), f32::max)
            * 1.10;
        Some(Framing::new(target, distance))
    }
}

#[allow(clippy::too_many_arguments)] // Netrunner dock presentation inputs.
pub(super) fn draw_dock(
    commands: &mut Commands,
    art: &Artwork,
    view: &Observation,
    ui: &Interface,
    seat: Player,
    undo: (u64, Option<&'static str>),
    can_new_match: bool,
    archived_match: Option<&Path>,
) {
    commands
        .spawn((
            InterfaceRoot,
            Node {
                position_type: PositionType::Absolute,
                left: px(16.),
                top: px(10.),
                right: px(16.),
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                flex_wrap: FlexWrap::Wrap,
                column_gap: px(24.),
                row_gap: px(6.),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|row| {
            let turn = view.active_player.map_or_else(
                || "Opening hand".into(),
                |active| format!("Turn {} · {active:?} active", view.turn_number),
            );
            label(row, &format!("You: {seat:?} · {turn}"), 21., color(seat));
            row.spawn(Node {
                flex_wrap: FlexWrap::Wrap,
                column_gap: px(24.),
                row_gap: px(6.),
                ..default()
            })
            .with_children(|status| {
                for (owner, credits, clicks_key) in [
                    (Player::Corp, view.corp_credits, "tokens/click-blue.png"),
                    (Player::Runner, view.runner_credits, "tokens/click-red.png"),
                ] {
                    status
                        .spawn(Node {
                            align_items: AlignItems::Center,
                            column_gap: px(7.),
                            ..default()
                        })
                        .with_children(|side| {
                            label(side, &format!("{owner:?}"), 18., Color::WHITE);
                            for (meaning, value, key) in [
                                ("credits", credits, "tokens/credit.png"),
                                ("clicks", u32::from(view.clicks[owner.index()]), clicks_key),
                            ] {
                                side.spawn((
                                    ImageNode::new(art.image(key)),
                                    AccessibleLabel::new(format!("{owner:?} {meaning}: {value}")),
                                    Node {
                                        width: px(24.),
                                        height: px(24.),
                                        flex_shrink: 0.,
                                        border_radius: BorderRadius::all(percent(50.)),
                                        ..default()
                                    },
                                    Pickable::IGNORE,
                                ));
                                label(side, &value.to_string(), 18., Color::WHITE);
                            }
                            label(
                                side,
                                &format!("· {} / 6 points", view.agenda_points[owner.index()]),
                                18.,
                                Color::WHITE,
                            );
                        });
                }
            });
        });
    commands
        .spawn((
            InterfaceRoot,
            ActionDock,
            ScrollArea,
            Node {
                position_type: PositionType::Absolute,
                left: px(0.),
                bottom: px(0.),
                width: percent(100.),
                height: percent(24.),
                min_height: px(240.),
                padding: UiRect::all(px(16.)),
                flex_direction: FlexDirection::Column,
                row_gap: px(10.),
                overflow: Overflow::scroll_y(),
                ..default()
            },
            BackgroundColor(Color::srgb(0.065, 0.09, 0.12)),
        ))
        .with_children(|dock| {
            label(dock, &phase_status(view.phase, ui.undo_feedback.then_some(undo.1).flatten()), 22., color(seat));
            if let Some(path) = archived_match {
                label(dock, &format!("Previous match archived: {}", path.display()), 16., Color::WHITE);
            }
            if view.turn_number == 0 {
                label(dock, "Opening hand · keep these five or shuffle all five back and redraw once. Corp chooses first. Click a card to inspect.", 18., Color::WHITE);
            }
            if view.rig.iter().any(|c| c.printing == Some("30018")) {
                label(dock, &format!("Central runs this turn: {}", if view.central_runs.is_empty() { "none".into() } else { view.central_runs.iter().map(|s| s.label()).collect::<Vec<_>>().join(", ") }), 16., Color::WHITE);
            }
            if view.match_winner.is_none() && view.run.is_none() && view.run_result == Some(crate::game::RunResult::EndedByIce) {
                label(dock, "ICE ended the run.", 18., color(Player::Runner));
            }
            if view.match_winner.is_none() && view.run.is_none() && view.run_result == Some(crate::game::RunResult::SuccessfulAccess) {
                label(dock, "Last run completed: successful access. Continue the turn below.", 18., color(Player::Runner));
            }
            if view.match_winner.is_none() && view.run_result == Some(crate::game::RunResult::EndedByManegarm) {
                label(dock, "Manegarm ended the run because payment was declined. No Manegarm credits or clicks were paid.", 18., color(Player::Runner));
            }
            if let Some(card) = &view.accessed
                && !matches!(card.printing, Some("30042" | "30067"))
            {
                label(dock, card.title.as_deref().unwrap_or("Accessed card"), 18., Color::WHITE);
            }
            if let Some(run) = &view.run {
                if run.tread_lightly {
                    label(dock, "Tread Lightly: ICE rez costs +3 during this run.", 17., color(Player::Runner));
                }
                if view.match_winner.is_none() && !run.trash_at_run_end.is_empty() {
                    let warning = if view.rig.iter().filter(|c| c.printing == Some("30032")).count() > 1 {
                        format!("Mayfly at {} will be trashed when this run ends.", view.rig.iter().enumerate()
                            .filter(|(_, card)| card.instance.is_some_and(|id| run.trash_at_run_end.contains(&id)))
                            .map(|(index, _)| format!("rig {}", index + 1)).collect::<Vec<_>>().join(", "))
                    } else {
                        format!("Mayfly: {} will be trashed when this run ends.", run.trash_at_run_end.len())
                    };
                    label(dock, &warning, 17., color(Player::Runner));
                }
                if !run.known_hq.is_empty() {
                    label(dock, &format!("Already accessed, still in HQ: {}", run.known_hq.iter().filter_map(|c| c.title.as_deref()).collect::<Vec<_>>().join(", ")), 16., Color::WHITE);
                }
                if let Some(remaining) = run.hq_access_remaining && view.match_winner.is_none() {
                    label(dock, &format!("{} cards still permitted: {remaining}. Root access does not use this limit.",run.server.label()), 16., Color::WHITE);
                }
                if let Some(purpose) = &run.payment_for {
                    label(dock, &format!("Pay for {purpose}"), 18., Color::WHITE);
                }
                let title = run.ice.as_ref().and_then(|c| c.title.as_deref()).unwrap_or(
                    if run.ice.is_some() {
                        "facedown ICE"
                    } else {
                        "vacant position"
                    },
                );
                let strength = run
                    .ice_strength
                    .map(|n| format!(" · strength {n}"))
                    .unwrap_or_default();
                label(
                    dock,
                    &format!(
                        "{} · {}{} · Pool {}{}",
                        run.server.label(),
                        if run.position.is_some() {
                            title
                        } else {
                            "server"
                        },
                        strength,
                        view.runner_credits,
                        if run.overclock.is_some() { format!(" · Overclock {} (spend only)",run.hosted_credits) } else { String::new() }
                    ),
                    18.,
                    Color::WHITE,
                );
                if !run.subroutines.is_empty() {
                    label(
                        dock,
                        &run.subroutines
                            .iter()
                            .map(|s| {
                                format!(
                                    "{} [{}]: {}",
                                    s.number,
                                    if s.broken { "broken" } else { "unbroken" },
                                    s.text
                                )
                            })
                            .collect::<Vec<_>>()
                            .join("   |   "),
                        17.,
                        Color::WHITE,
                    );
                    label(
                        dock,
                        &format!("{} · {}", run.breakers
                            .iter()
                            .map(|(_, name, strength)| format!("{name}: strength {strength}"))
                            .collect::<Vec<_>>()
                            .join(" · "), if view.match_winner.is_some() {
                                "Match complete; no further subroutines resolve."
                            } else if view.phase.starts_with("Karunā") {
                                "First subroutine resolved. No paid abilities during this choice."
                            } else if run.encounter_paid {
                                "Boosts do not break. Both players passing resolves unbroken subroutines."
                            } else {
                                "No encounter: boosts expire immediately; pass to advance without spending."
                            }),
                        16.,
                        color(Player::Runner),
                    );
                }
            }

            if let Some(reason) = view.terminal_reason {
                label(
                    dock,
                    &format!("{:?} wins · {reason}", view.match_winner.unwrap()),
                    24.,
                    Color::WHITE,
                );
            }
            if ui.inspected.is_none() && !ui.history_open {
                dock.spawn(Node {
                    flex_wrap: FlexWrap::Wrap,
                    column_gap: px(10.),
                    row_gap: px(8.),
                    ..default()
                })
                .with_children(|actions| {
                    if let Some(decision) = &view.decision {
                        for action in &decision.choices {
                            actions
                                .spawn(Node {
                                    min_width: px(210.),
                                    max_width: px(440.),
                                    ..default()
                                })
                                .with_children(|slot| {
                                    themed_button(
                                        slot,
                                        &action.description(view),
                                        ButtonCommand::Choose(decision.revision, *action),
                                        match action {
                                            Action::KeepHand => Color::srgb(0.12, 0.25, 0.30),
                                            Action::Mulligan => mat_color(Player::Runner),
                                            _ => mat_color(seat),
                                        },
                                    );
                                });
                        }
                    } else if view.match_winner.is_none()
                        && !view.run.as_ref().is_some_and(|r| r.server_approach)
                    {
                        label(actions, "Opponent is deciding…", 18., Color::WHITE);
                    }
                    if can_new_match {
                        actions.spawn(Node { width: px(180.), ..default() })
                            .with_children(|slot| button(slot, "New match", ButtonCommand::NewMatch(undo.0)));
                    }
                    actions
                        .spawn(Node { width: px(120.), ..default() })
                        .with_children(|slot| button(slot, "Undo", ButtonCommand::Undo(undo.0)));
                    actions
                        .spawn(Node {
                            width: px(160.),
                            ..default()
                        })
                        .with_children(|slot| button(slot, "History", ButtonCommand::History));
                    actions
                        .spawn(Node {
                            width: px(120.),
                            ..default()
                        })
                        .with_children(|slot| button(slot, "Quit", ButtonCommand::Quit));
                });
            }
            if !ui.error.is_empty() {
                label(dock, &ui.error, 18., Color::srgb(1., 0.5, 0.4));
            }
            if let Some(line) = view.history.last() {
                label(dock, line, 18., Color::WHITE);
            }
            if let Some(reason) = undo.1 {
                label(dock, reason, 16., Color::WHITE);
            }
            label(
                dock,
                "Click a card to inspect · WASD pan · right-drag orbit · wheel zoom · Home reset",
                15.,
                Color::srgb(0.65, 0.73, 0.79),
            );
        });
}

fn hidden() -> CardView {
    CardView {
        instance: None,
        title: None,
        rezzed: false,
        printing: None,
        rules_text: None,
        advancement: 0,
        hosted_credits: 0,
        selected: false,
        face_up: false,
        installed_this_turn: false,
    }
}

#[allow(clippy::too_many_arguments)]
fn piece(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    art: &Artwork,
    view: CardView,
    seat: Player,
    owner: Player,
    x: f32,
    z: f32,
    ice: bool,
    face: bool,
) {
    let transform = card_transform(seat, owner, x, z, ice);
    if view.selected {
        commands.spawn((
            BoardPiece,
            Mesh3d(meshes.add(Cuboid::new(2., 0.025, 2.7))),
            MeshMaterial3d(materials.add(color(owner))),
            transform.with_translation(transform.translation - Vec3::Y * 0.05),
        ));
    }
    let counters = view.advancement;
    let hosted = matches!(view.printing, Some("30037" | "30071"))
        .then_some(view.hosted_credits)
        .filter(|&n| n > 0);
    let title = view.title.clone();
    spawn_card_for(
        commands, meshes, materials, art, view, transform, face, owner,
    );
    if let Some(hosted) = hosted {
        counter(
            commands,
            meshes,
            materials,
            art,
            &format!("{} credits", title.as_deref().unwrap_or("Hosted")),
            "tokens/credit.png",
            table_point(seat, x + 0.5, 0.15, z + 0.5),
            owner,
            hosted,
        );
    }
    if counters > 0 {
        counter(
            commands,
            meshes,
            materials,
            art,
            "Advancement",
            "tokens/advancement.png",
            table_point(seat, x + 0.5, 0.15, z + 0.5),
            owner,
            counters,
        );
        board_label(
            commands,
            "Advancement".into(),
            table_point(seat, x + 0.5, 0.1, z + 0.5) + Vec3::new(-0.8, 0., 1.25),
            Color::WHITE,
        );
    }
}

/// One card's share of a pile's height. The pile's side shows a seam between each
/// two cards.
const PILE_CARD_THICKNESS: f32 = 0.0065;
/// A pile on the board, with its top card's face, or the owner's back, lying
/// 0.002 above it.
const PILE: CardPile = CardPile::new(1.8, 2.5, PILE_CARD_THICKNESS, 0.002);

#[allow(clippy::too_many_arguments)]
fn pile(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    art: &Artwork,
    name: &'static str,
    cards: &[CardView],
    count: usize,
    seat: Player,
    owner: Player,
    x: f32,
    z: f32,
) {
    if count == 0 {
        return;
    }
    // A card's thin paper edge is separate from the thicker single-card
    // interaction pieces. Count changes height, never the pile footprint.
    let mut base = card_transform(seat, owner, x, z, false);
    base.translation.y = 0.05;
    let top = cards.last();
    let key = top
        .filter(|card| card.face_up)
        .and_then(|card| card.printing)
        .map(|code| format!("cards/{code}.png"))
        .unwrap_or_else(|| back(owner).into());
    // Only the admitted player's observation enters inspection. Reversing
    // this local copy opens on the displayed top without reordering the zone.
    let cards: Vec<_> = cards.iter().rev().cloned().collect();
    commands
        .spawn((
            BoardPiece,
            Name::new(format!("{name} pile")),
            Mesh3d(meshes.add(PILE.body(count))),
            MeshMaterial3d(materials.add(Color::srgb(0.72, 0.75, 0.73))),
            PILE.body_pose(base, count),
        ))
        .with_child((
            Mesh3d(meshes.add(PILE.top())),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color_texture: Some(art.image(&key)),
                unlit: true,
                ..default()
            })),
            PILE.top_on_body(count),
        ))
        .observe(
            move |mut click: On<PointerClick>,
                  mut ui: ResMut<Interface>,
                  controller: Res<Controller>| {
                click.propagate(false);
                if click.button == bevy::picking::pointer::PointerButton::Primary
                    && controller.0.admission() == &Admission::Ready
                    && ui.inspected.is_none()
                    && !ui.history_open
                    && ui.new_match_confirmation.is_none()
                    && let Some(top) = cards.first()
                {
                    ui.inspected = Some(top.clone());
                    ui.inspected_owner = Some(owner);
                    ui.inspected_pile = Some(PileInspection {
                        name,
                        cards: cards.clone(),
                        index: 0,
                    });
                }
            },
        );
}

#[allow(clippy::too_many_arguments)]
fn counter(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    art: &Artwork,
    name: &str,
    key: &str,
    position: Vec3,
    owner: Player,
    amount: u32,
) {
    let root = token::spawn_body(
        commands,
        meshes,
        materials,
        token::Body {
            name: format!("{owner:?} {name}"),
            mesh: Cylinder::new(0.28, 0.13).into(),
            color: color(owner),
            transform: Transform::from_translation(position),
        },
    );
    commands.entity(root).insert((BoardPiece, Pickable::IGNORE));
    token::add_face(
        commands,
        meshes,
        materials,
        root,
        token::Face {
            mesh: Circle::new(0.28).into(),
            image: art.image(key),
            alpha: AlphaMode::Opaque,
            transform: Transform::from_xyz(0., 0.067, 0.)
                .with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)),
        },
    );
    commands.spawn((
        Text::new(amount.to_string()),
        TextLayout::justify(Justify::Center),
        LabelAnchor::entity(root, Vec3::new(0., 0.04, 0.55)),
        Pickable::IGNORE,
        BoardPiece,
        GlobalZIndex(-1),
        TextFont {
            font_size: 18.0.into(),
            ..default()
        },
        TextColor(Color::WHITE),
        Node {
            position_type: PositionType::Absolute,
            padding: UiRect::axes(px(3.), px(1.)),
            border_radius: BorderRadius::all(px(2.)),
            ..default()
        },
        BackgroundColor(Color::srgb(0.015, 0.02, 0.02)),
    ));
}

pub(super) fn draw_board(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    art: &Artwork,
    captions: &mut Vec<MatLabel>,
    view: &Observation,
    seat: Player,
) {
    let max_ice = view
        .servers
        .iter()
        .map(|s| s.ice.len())
        .max()
        .unwrap_or(0)
        .max(4) as f32;
    // Reserve the full row spacing on the Corp side. Splitting this growth
    // between players lets the outer ICE spill into the gap and Runner mat.
    // Every installed root has its own row. Centrals also retain a separate
    // pile row. Only public zone membership/counts affect this spacing.
    let root_row = view
        .servers
        .iter()
        .map(|server| {
            server
                .root
                .len()
                .saturating_sub(usize::from(matches!(server.server, Server::Remote(_))))
        })
        .max()
        .unwrap_or(0) as f32
        * 3.2;
    let corp_z = -3. - 2.4 * max_ice - root_row;
    let runner_z = 3.8;
    let min_x =
        (-12.0_f32).min(-13. - view.corp_score.len().max(view.runner_score.len()) as f32 * 2.1);
    let max_x = (view.servers.len() as f32 * 5.4)
        .max(view.rig.len() as f32 * 2.4 + 18.)
        .max(view.hand.len().max(view.grip_count) as f32 * 2.1);
    let width = max_x - min_x + 4.;
    let center_x = (max_x + min_x) / 2.;
    // Leave room behind each identity for counters and the owner's hand.
    // The Corp mat grows away from the central gap as ICE columns deepen.
    // Three-line Archives and two-line central headers have their own strip
    // between the Corp hand and server cards. The Runner strip fits its MU row.
    // The outer hand-caption strip stays clear as either hand grows sideways.
    let corp_edge = corp_z - 9.5;
    let runner_edge = runner_z + 8.7;
    let depth = runner_edge - corp_edge + 0.8;
    let center_z = (runner_edge + corp_edge) / 2.;
    commands.spawn((
        BoardPiece,
        Mesh3d(meshes.add(Cuboid::new(width, 0.3, depth))),
        MeshMaterial3d(materials.add(Color::srgb(0.08, 0.13, 0.16))),
        Transform::from_translation(table_point(seat, center_x, -0.2, center_z)),
        Pickable::IGNORE,
    ));
    for (owner, z) in [(Player::Corp, corp_z), (Player::Runner, runner_z)] {
        let (near, far) = if owner == Player::Corp {
            (corp_edge, -0.7)
        } else {
            (0.7, runner_edge)
        };
        commands.spawn((
            BoardPiece,
            Name::new(format!("{owner:?} playmat")),
            Mesh3d(meshes.add(Cuboid::new(width - 0.8, 0.02, far - near))),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: mat_color(owner),
                // Preserve the authored fabric colour under the table light.
                unlit: true,
                ..default()
            })),
            Transform::from_translation(table_point(seat, center_x, -0.035, (near + far) / 2.)),
            Pickable::IGNORE,
        ));
        let identity = if owner == Player::Corp {
            view.corp_identity.clone()
        } else {
            view.runner_identity.clone()
        };
        piece(
            commands, meshes, materials, art, identity, seat, owner, -8., z, false, true,
        );
        let credits = if owner == Player::Corp {
            view.corp_credits
        } else {
            view.runner_credits
        };
        let toward_owner = if owner == Player::Corp { -1. } else { 1. };
        mat_label(
            captions,
            format!("{owner:?}"),
            table_point(seat, center_x, 0., (near + far) / 2.)
                + Vec3::new(-(width - 0.8) / 2. + 2., 0., -(far - near) / 2. + 0.65),
            color(owner),
        );
        for (name, key, amount, x) in [
            ("Credit pool", "tokens/credit.png", credits, -11.),
            (
                "Click pool",
                if owner == Player::Corp {
                    "tokens/click-blue.png"
                } else {
                    "tokens/click-red.png"
                },
                u32::from(view.clicks[owner.index()]),
                -6.5,
            ),
        ] {
            let position = table_point(seat, x, 0.1, z + toward_owner * 2.7);
            counter(
                commands, meshes, materials, art, name, key, position, owner, amount,
            );
        }
        let scores = if owner == Player::Corp {
            &view.corp_score
        } else {
            &view.runner_score
        };
        for (i, card) in scores.iter().enumerate() {
            piece(
                commands,
                meshes,
                materials,
                art,
                card.clone(),
                seat,
                owner,
                -11. - i as f32 * 2.1,
                z,
                false,
                true,
            );
        }
    }
    for (column, server) in view.servers.iter().enumerate() {
        let x = -3.5 + column as f32 * 5.4;
        let caption = match server.server {
            Server::Hq => format!("HQ\n{}", view.hq_count),
            Server::Rd => format!("R&D\n{}", view.rd_count),
            Server::Archives => {
                let faceup = view.archives.iter().filter(|card| card.face_up).count();
                format!(
                    "Archives\n{faceup} faceup\n{} facedown",
                    view.archives.len() - faceup
                )
            }
            _ => server.server.label(),
        };
        mat_label(
            captions,
            caption,
            table_point(seat, x, 0., corp_z - 3.),
            color(Player::Corp),
        );
        let central = match server.server {
            Server::Hq => Some(view.hq_count),
            Server::Rd => Some(view.rd_count),
            _ => None,
        };
        if let Some(count) = central {
            if server.server == Server::Rd {
                pile(
                    commands,
                    meshes,
                    materials,
                    art,
                    "R&D",
                    &[],
                    count,
                    seat,
                    Player::Corp,
                    x,
                    corp_z,
                );
            } else if count > 0 {
                piece(
                    commands,
                    meshes,
                    materials,
                    art,
                    hidden(),
                    seat,
                    Player::Corp,
                    x,
                    corp_z,
                    false,
                    false,
                );
            }
        }
        if server.server == Server::Archives {
            pile(
                commands,
                meshes,
                materials,
                art,
                "Archives",
                &view.archives,
                view.archives.len(),
                seat,
                Player::Corp,
                x,
                corp_z,
            );
        }
        for (i, card) in server.root.iter().enumerate() {
            piece(
                commands,
                meshes,
                materials,
                art,
                card.clone(),
                seat,
                Player::Corp,
                x,
                corp_z
                    + (i + usize::from(!matches!(server.server, Server::Remote(_)))) as f32 * 3.2,
                false,
                card.rezzed,
            );
        }
        for (i, card) in server.ice.iter().enumerate() {
            piece(
                commands,
                meshes,
                materials,
                art,
                card.clone(),
                seat,
                Player::Corp,
                x,
                corp_z + root_row + 2.6 + i as f32 * 2.4,
                true,
                card.rezzed,
            );
        }
    }
    let mut next_x = -3.5;
    for title in ["Programs", "Hardware", "Resources"] {
        let cards: Vec<_> = view
            .rig
            .iter()
            .filter(|c| match title {
                "Hardware" => matches!(c.printing, Some("30013" | "30014")),
                "Resources" => matches!(c.printing, Some("30018" | "30027" | "30033" | "30034")),
                _ => !matches!(
                    c.printing,
                    Some("30013" | "30014" | "30018" | "30027" | "30033" | "30034")
                ),
            })
            .collect();
        if title == "Resources" && cards.is_empty() {
            continue;
        }
        mat_label(
            captions,
            if title != "Programs" {
                title.into()
            } else {
                format!(
                    "Programs\n{} / {} MU",
                    view.memory_used, view.memory_capacity
                )
            },
            table_point(seat, next_x, 0., 1.6),
            color(Player::Runner),
        );
        for (i, card) in cards.iter().enumerate() {
            piece(
                commands,
                meshes,
                materials,
                art,
                (*card).clone(),
                seat,
                Player::Runner,
                next_x + i as f32 * 2.2,
                runner_z,
                false,
                true,
            );
            if matches!(card.printing, Some("30014" | "30018" | "30027" | "30033")) {
                let title = card.title.as_deref().unwrap_or("Hosted");
                counter(
                    commands,
                    meshes,
                    materials,
                    art,
                    &format!("{title} credits"),
                    "tokens/credit.png",
                    table_point(seat, next_x + i as f32 * 2.2 + 0.5, 0.15, runner_z + 0.5),
                    Player::Runner,
                    card.hosted_credits,
                );
            }
        }
        next_x += 2.2 * cards.len().max(2) as f32 + 1.8;
    }
    for (i, card) in view
        .play_area
        .iter()
        .filter(|c| matches!(c.printing, Some("30029" | "30012" | "30028")))
        .enumerate()
    {
        let x = next_x + i as f32 * 2.4;
        piece(
            commands,
            meshes,
            materials,
            art,
            card.clone(),
            seat,
            Player::Runner,
            x,
            runner_z,
            false,
            true,
        );
        if card.printing == Some("30029") {
            counter(
                commands,
                meshes,
                materials,
                art,
                "Overclock credits",
                "tokens/credit.png",
                table_point(seat, x + 0.5, 0.15, runner_z + 0.5),
                Player::Runner,
                card.hosted_credits,
            );
            mat_label(
                captions,
                "Overclock · hosted".into(),
                table_point(seat, x, 0., 1.6),
                color(Player::Runner),
            );
        }
    }
    if !view.play_area.iter().any(|c| c.printing == Some("30029")) {
        mat_label(
            captions,
            "Run event".into(),
            table_point(seat, next_x, 0., 1.6),
            color(Player::Runner),
        );
    }

    let hand_z = if seat == Player::Corp {
        corp_z - 6.
    } else {
        runner_z + 5.2
    };
    for (i, card) in view.hand.iter().enumerate() {
        piece(
            commands,
            meshes,
            materials,
            art,
            card.clone(),
            seat,
            seat,
            -3.5 + i as f32 * 2.1,
            hand_z,
            false,
            true,
        );
    }
    mat_label(
        captions,
        format!(
            "{}\n{}",
            if seat == Player::Corp {
                "HQ hand"
            } else {
                "Grip"
            },
            view.hand.len()
        ),
        table_point(
            seat,
            -3.5,
            0.,
            hand_z + if seat == Player::Corp { -2.4 } else { 2.4 },
        ),
        color(seat),
    );
    if seat == Player::Corp {
        for i in 0..view.grip_count {
            piece(
                commands,
                meshes,
                materials,
                art,
                hidden(),
                seat,
                Player::Runner,
                -3.5 + i as f32 * 2.1,
                runner_z + 5.2,
                false,
                false,
            );
        }
        mat_label(
            captions,
            format!("Grip\n{}", view.grip_count),
            table_point(seat, -3.5, 0., runner_z + 7.6),
            color(Player::Runner),
        );
    }
    pile(
        commands,
        meshes,
        materials,
        art,
        "Stack",
        &[],
        view.stack_count,
        seat,
        Player::Runner,
        next_x + 3.,
        runner_z,
    );
    mat_label(
        captions,
        format!("Stack\n{}", view.stack_count),
        table_point(seat, next_x + 3., 0.1, runner_z + 2.5),
        color(Player::Runner),
    );
    pile(
        commands,
        meshes,
        materials,
        art,
        "Heap",
        &view.heap,
        view.heap.len(),
        seat,
        Player::Runner,
        next_x + 6.6,
        runner_z,
    );
    mat_label(
        captions,
        format!("Heap\n{}", view.heap.len()),
        table_point(seat, next_x + 6.6, 0.1, runner_z + 2.5),
        color(Player::Runner),
    );
    if let Some(card) = &view.installing {
        piece(
            commands,
            meshes,
            materials,
            art,
            card.clone(),
            seat,
            view.active_player.unwrap(),
            -7.,
            0.,
            false,
            true,
        );
    }
    if view.match_winner.is_none()
        && let Some(card) = &view.accessed
    {
        piece(
            commands,
            meshes,
            materials,
            art,
            card.clone(),
            seat,
            Player::Corp,
            0.,
            0.,
            false,
            true,
        );
        board_label(
            commands,
            "Accessed card".into(),
            // Screen-facing text beside the preview stays clear of the
            // central pile counts in either seat orientation.
            table_point(seat, 0., 0.1, 0.) + Vec3::new(1.5, 0., 0.),
            Color::WHITE,
        );
    }
}
