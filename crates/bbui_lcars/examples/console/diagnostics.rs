use super::*;
use bbui_lcars::{AlertMode, Contact, DiagnosticClock, LcarsPreset};
use std::f32::consts::TAU;

#[derive(Clone, Debug, PartialEq, Component)]
enum Command {
    Preset(LcarsPreset),
    Alert(AlertMode),
    Route(usize),
    Pause,
}
#[derive(Resource)]
pub(super) struct Diagnostics {
    pub(super) preset: LcarsPreset,
    pub(super) mode: AlertMode,
    clock: DiagnosticClock,
    route: usize,
    paused: bool,
}
impl Default for Diagnostics {
    fn default() -> Self {
        Self {
            preset: LcarsPreset::TngFilms,
            mode: AlertMode::Normal,
            clock: DiagnosticClock::default(),
            route: 1,
            paused: false,
        }
    }
}
impl Diagnostics {
    pub(super) fn theme(&self) -> LcarsTheme {
        LcarsTheme::preset(self.preset).with_alert(self.mode)
    }
    fn contacts(&self) -> [Contact; 3] {
        let mut contacts =
            [(51., 0.72), (223., 0.52), (311., 0.87)].map(|(bearing, range)| Contact {
                bearing,
                range,
                selected: false,
            });

        if self.route > 0 {
            contacts[self.route - 1].selected = true;
        }
        contacts
    }

    fn plots(&self, t: &LcarsTheme) -> Result<[WidgetNode; 3]> {
        let phase = self.clock.phase();
        let wave: Vec<_> = (0..160)
            .map(|i| {
                let x = i as f32 / 160.;
                let theta = TAU * (x * (5 + self.route) as f32 - phase);
                theta.sin() * (0.55 + 0.35 * (x * TAU * 2.).cos()) + 0.16 * (theta * 3.).cos()
            })
            .collect();
        let bins: Vec<_> = (0..72)
            .map(|i| {
                let x = i as f32;
                let a = x - 12. - self.route as f32 * 5.;
                let b = x - 49.;
                0.06 + 0.12 * (x * 2.1 + phase * TAU).sin().abs()
                    + (-a * a / 34.).exp()
                    + 0.58 * (-b * b / 68.).exp()
            })
            .collect();
        Ok([
            t.scanner("Forward array", &self.contacts(), self.clock, 220.),
            t.waveform("Carrier", &wave).map_err(|e| format!("{e:?}"))?,
            t.spectrum("Frequency bins", &bins)
                .map_err(|e| format!("{e:?}"))?,
        ])
    }

    fn sequence(&self, t: &LcarsTheme) -> [WidgetNode; 2] {
        let banks: [[_; 2]; 8] = std::array::from_fn(|frame| {
            std::array::from_fn(|bank| {
                std::array::from_fn(|row| {
                    std::array::from_fn(|col| {
                        ((bank * 217 + row * 89 + col * 137 + frame * 13 + 37) % 1000) as u32
                    })
                })
            })
        });
        let frames = banks.each_ref().map(|banks| NumericGrid::<3, 6> {
            banks,
            widths: [3; 6],
        });
        let stage = ["INITIALIZE", "ACQUIRE", "CORRELATE", "VERIFY"][self.clock.frame(4)];
        [
            t.label_in(
                TextRole::Readout,
                format!("04   /   DIAGNOSTICS     {stage}"),
                t.selected,
            ),
            t.diagnostic_matrix(self.clock, &frames)
                .with_height(Px(72.)),
        ]
    }

    pub(super) fn gallery(&self) -> Result<WidgetTree> {
        self.view(false)
    }
    pub(super) fn view(&self, compact: bool) -> Result<WidgetTree> {
        let t = self.theme();
        let p = t.palette;
        let key = |name: &str, cmd: Command, on: bool| {
            t.pill_button(name, if on { t.selected } else { p.lower })
                .with_accessible_name(match cmd {
                    Command::Preset(LcarsPreset::Ds9Federation) => {
                        "Deep Space Nine Federation palette"
                    }
                    Command::Preset(LcarsPreset::TngFilms) => "TNG films palette",
                    Command::Preset(_) => "Voyager palette",
                    Command::Alert(AlertMode::Red) => "Red alert",
                    Command::Alert(AlertMode::Yellow) => "Yellow alert",
                    Command::Alert(_) => "Normal condition",
                    _ => name,
                })
                .with_toggle_pressed(on)
                .with_component(cmd)
                .with_key(name)
        };
        let bank = t.button_bank([
            key(
                "VOYAGER",
                Command::Preset(LcarsPreset::Voyager),
                self.preset == LcarsPreset::Voyager,
            ),
            key(
                "DS9",
                Command::Preset(LcarsPreset::Ds9Federation),
                self.preset == LcarsPreset::Ds9Federation,
            ),
            key(
                "FILMS",
                Command::Preset(LcarsPreset::TngFilms),
                self.preset == LcarsPreset::TngFilms,
            ),
            key(
                "NORMAL",
                Command::Alert(AlertMode::Normal),
                self.mode == AlertMode::Normal,
            ),
            key(
                "YELLOW",
                Command::Alert(AlertMode::Yellow),
                self.mode == AlertMode::Yellow,
            ),
            key(
                "RED",
                Command::Alert(AlertMode::Red),
                self.mode == AlertMode::Red,
            ),
            key(
                if self.paused { "RESUME" } else { "PAUSE" },
                Command::Pause,
                self.paused,
            )
            .with_key("motion"),
        ]);
        let contacts = self.contacts();
        let [scanner, trace, spectrum] = self.plots(&t)?;
        let [stage, matrix] = self.sequence(&t);
        let target = if self.route == 0 {
            "ALL CONTACTS".into()
        } else {
            format!("LOCK   /   {:03.0} DEG", contacts[self.route - 1].bearing)
        };
        let left = WidgetNode::column([
            t.label(TextRole::Readout, "01   /   TARGET ACQUISITION"),
            scanner.with_component(Instrument::Scanner),
            t.label_in(TextRole::Readout, target, t.selected)
                .with_live_region(UiLiveRegion::polite().atomic()),
            t.schematic(
                key("ARRAY", Command::Route(0), self.route == 0),
                ["A   051", "B   223", "C   311"]
                    .into_iter()
                    .enumerate()
                    .map(|(i, name)| key(name, Command::Route(i + 1), self.route == i + 1))
                    .collect(),
            ),
        ])
        .with_gap(9.)
        .with_width(Px(264.))
        .with_height(Fill(1.));
        let right = WidgetNode::column([
            t.label(TextRole::Readout, "02   /   CARRIER WAVE"),
            trace.with_component(Instrument::Trace),
            t.label(TextRole::Readout, "03   /   FREQUENCY SPECTRUM"),
            spectrum.with_component(Instrument::Spectrum),
            t.rail([(p.upper, Fill(1.)), (p.accent, Px(60.))]),
            stage.with_component(Instrument::Stage),
            matrix.with_component(Instrument::Matrix),
        ])
        .with_gap(8.)
        .with_width(Fill(1.))
        .with_height(Fill(1.));
        Ok(WidgetTree::new(
            WidgetNode::column([
                t.label(
                    TextRole::Status,
                    match self.mode {
                        AlertMode::Normal => "SCIENCE   /   LONG RANGE SENSORS",
                        AlertMode::Yellow => "YELLOW ALERT   /   SENSOR WATCH",
                        AlertMode::Red => "RED ALERT   /   TARGET TRACKING",
                    },
                ),
                t.rail([
                    (p.upper, Px(120.)),
                    (p.accent, Px(50.)),
                    (p.lower, Fill(1.)),
                ]),
                super::deck::columns(left, right, compact)
                    .with_gap(22.)
                    .with_height(Fill(1.)),
                bank,
                t.rail([(p.lower, Fill(1.)), (p.accent, Px(80.))]),
            ])
            .with_width(Fill(1.))
            .with_height(Fill(1.))
            .with_gap(10.)
            .with_padding(UiEdges::all(24.))
            .with_rect_fill(p.background, 0.)
            .with_theme_scope(t.scope()),
        ))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Component)]
enum Instrument {
    Scanner,
    Trace,
    Spectrum,
    Stage,
    Matrix,
}

fn refresh(world: &mut World, sequence_changed: bool) -> Result {
    let state = world.resource::<Diagnostics>();
    let theme = state.theme();
    let [scanner, trace, spectrum] = state.plots(&theme)?;
    let mut parts = vec![
        (Instrument::Scanner, scanner),
        (Instrument::Trace, trace),
        (Instrument::Spectrum, spectrum),
    ];
    if sequence_changed {
        let [stage, matrix] = state.sequence(&theme);
        parts.extend([(Instrument::Stage, stage), (Instrument::Matrix, matrix)]);
    }
    let mut instruments = world.query::<(Entity, &Instrument)>();
    for (part, node) in parts {
        let entity = instruments
            .iter(world)
            .find(|(_, tag)| **tag == part)
            .ok_or("missing instrument")?
            .0;
        WidgetTree::new(node.with_component(part))
            .reconcile(world, entity)
            .map_err(|e| format!("{e:?}"))?;
    }
    Ok(())
}

pub(super) fn update(world: &mut World) -> Result {
    let world_is_integrated = world.contains_resource::<super::deck::Deck>();
    let seconds = world.resource::<Time>().delta_secs();
    let reduced = world.get_resource::<UiReducedMotion>().is_some_and(|r| r.0);
    let mut dirty = false;
    for event in ViewMount(world.resource::<PanelRoot>().0).read_for(world, update) {
        if let WidgetEvent::Activated { target } = event
            && let Some(cmd) = world.get::<Command>(target).cloned()
        {
            let mut state = world.resource_mut::<Diagnostics>();
            match cmd {
                Command::Route(i) => state.route = i,
                Command::Alert(mode) => state.mode = mode,
                Command::Preset(p) => state.preset = p,
                Command::Pause => state.paused = !state.paused,
            }
            dirty = true;
        }
    }
    let state = world.resource_mut::<Diagnostics>().into_inner();
    let previous = state.clock.frame(8);
    let advanced = !state.paused && state.clock.advance(seconds, reduced);
    let changed = state.clock.frame(8) != previous;
    if dirty && world_is_integrated {
        return super::deck::refresh_active(world, true);
    }
    if dirty {
        let tree = state.gallery()?;
        let root = world.resource::<PanelRoot>().0;
        tree.reconcile(world, root).map_err(|e| format!("{e:?}"))?;
    } else if advanced {
        refresh(world, changed)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use bbui_widgets::telemetry::LinePlot;
    #[test]
    fn live_sweep_updates_and_keeps_route_keys_when_motion_stops() -> Result {
        let mut world = World::new();
        world.init_resource::<Theme>();
        world.init_resource::<WidgetEventQueue>();
        world.init_resource::<Time>();
        let state = Diagnostics::default();
        let panel = state
            .gallery()?
            .spawn(&mut world, None)
            .map_err(|e| format!("{e:?}"))?;
        world.insert_resource(PanelRoot(panel));
        world.insert_resource(state);
        let route = world
            .query::<(Entity, &Command)>()
            .iter(&world)
            .find(|(_, cmd)| **cmd == Command::Route(2))
            .ok_or("route")?
            .0;
        let plots = |world: &mut World| {
            world
                .query::<&LinePlot>()
                .iter(world)
                .cloned()
                .collect::<Vec<_>>()
        };
        let before = plots(&mut world);
        assert_eq!(before.len(), 4);
        world
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_secs_f64(1. / 60.));
        update(&mut world)?;
        assert_ne!(before, plots(&mut world));
        world.insert_resource(UiReducedMotion(true));
        let phase = world.resource::<Diagnostics>().clock;
        world
            .resource_mut::<WidgetEventQueue>()
            .0
            .push(WidgetEvent::Activated { target: route });
        update(&mut world)?;
        let state = world.resource::<Diagnostics>();
        assert_eq!(state.route, 2);
        assert_eq!(phase, state.clock);
        Ok(())
    }
}
