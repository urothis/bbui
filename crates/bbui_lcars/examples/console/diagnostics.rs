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
    preset: LcarsPreset,
    mode: AlertMode,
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
    pub(super) fn gallery(&self) -> Result<WidgetTree> {
        let t = LcarsTheme::preset(self.preset).with_alert(self.mode);
        let p = t.palette;
        let key = |name: &str, cmd: Command, on: bool| {
            t.pill_button(name, if on { t.selected } else { p.lower })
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
        let phase = self.clock.phase();
        let mut contacts =
            [(51., 0.72), (223., 0.52), (311., 0.87)].map(|(bearing, range)| Contact {
                bearing,
                range,
                selected: false,
            });

        if self.route > 0 {
            contacts[self.route - 1].selected = true;
        }
        let target = if self.route == 0 {
            "ALL CONTACTS".into()
        } else {
            format!("LOCK   /   {:03.0} DEG", contacts[self.route - 1].bearing)
        };
        let left = WidgetNode::column([
            t.label(TextRole::Readout, "01   /   TARGET ACQUISITION"),
            t.scanner("Forward array", &contacts, self.clock, 220.),
            t.label_in(TextRole::Readout, target, t.selected),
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
        let right = WidgetNode::column([
            t.label(TextRole::Readout, "02   /   CARRIER WAVE"),
            t.waveform("Carrier", &wave).map_err(|e| format!("{e:?}"))?,
            t.label(TextRole::Readout, "03   /   FREQUENCY SPECTRUM"),
            t.spectrum("Frequency bins", &bins)
                .map_err(|e| format!("{e:?}"))?,
            t.rail([(p.upper, Fill(1.)), (p.accent, Px(60.))]),
            t.label_in(
                TextRole::Readout,
                format!("04   /   DIAGNOSTICS     {stage}"),
                t.selected,
            ),
            t.diagnostic_matrix(self.clock, &frames)
                .with_height(Px(72.)),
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
                WidgetNode::row([left, right])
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

pub(super) fn update(world: &mut World) -> Result {
    let seconds = world.resource::<Time>().delta_secs();
    let reduced = world.get_resource::<UiReducedMotion>().is_some_and(|r| r.0);
    let mut dirty = false;
    for event in world.resource_mut::<WidgetEventQueue>().take() {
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
    let before = state.clock.frame(64);
    if !state.paused {
        state.clock.advance(seconds, reduced);
    }
    if dirty || before != state.clock.frame(64) {
        let tree = state.gallery()?;
        let root = world.resource::<PanelRoot>().0;
        tree.reconcile(world, root).map_err(|e| format!("{e:?}"))?;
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
            .advance_by(std::time::Duration::from_millis(250));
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
