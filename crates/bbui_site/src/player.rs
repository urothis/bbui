//! The shader and procedural surf sample share the same amplitude envelope.
use super::*;
use UiLength::{Fill, Px};
use bbui_render::{ClipRect, CustomMaterial, Primitive, UiPaint};
use bevy::{
    render::render_resource::AsBindGroup, shader::ShaderRef, ui_render::prelude::UiMaterial,
};
use playground::Settings;
use view::{N, Skin, rgb, text};

const PEAKS: [f32; 40] = [
    0.06, 0.1, 0.18, 0.31, 0.57, 0.8, 0.96, 0.67, 0.49, 0.36, 0.45, 0.56, 0.74, 0.48, 0.33, 0.29,
    0.41, 0.27, 0.24, 0.19, 0.14, 0.23, 0.31, 0.46, 0.55, 0.88, 0.72, 0.59, 0.48, 0.37, 0.31, 0.25,
    0.38, 0.57, 0.44, 0.26, 0.18, 0.09, 0.06, 0.04,
];

#[derive(Asset, AsBindGroup, Clone, Debug, TypePath, PartialEq)]
pub struct Wave {
    #[uniform(0)]
    data: Vec4,
    #[uniform(1)]
    peaks: [Vec4; 10],
}
impl UiMaterial for Wave {
    fn fragment_shader() -> ShaderRef {
        "embedded://bbui_site/wave.wesl".into()
    }
}
pub fn install(app: &mut App) {
    bevy::asset::embedded_asset!(app, "wave.wesl");
    bbui_render::register_ui_paint_material::<Wave>(app);
}
// Only the presentation eases. Audio and the playhead use the current values.
fn envelope(o: Settings, playing: bool) -> Vec4 {
    let amount = if o.yes("Effects") { o.f("Amount") } else { 0. };
    Vec4::new(
        o.f("Volume") / 72.,
        o.f("Smoothing") / 100.,
        amount,
        f32::from(playing),
    )
}

struct EnvelopeTween {
    from: Vec4,
    shown: Vec4,
    target: Vec4,
    age: f32,
}

impl EnvelopeTween {
    fn new(value: Vec4) -> Self {
        Self {
            from: value,
            shown: value,
            target: value,
            age: 0.,
        }
    }

    fn advance(&mut self, target: Vec4, dt: f32, snap: bool) -> Vec4 {
        if snap {
            *self = Self::new(target);
        }
        if self.target != target {
            self.from = self.shown;
            self.target = target;
            self.age = 0.;
        }
        if self.shown != target {
            self.age += dt;
            let t = self.age / 0.15;
            self.shown = if t >= 1. {
                target
            } else {
                self.from.lerp(target, MotionCurve::EaseOut.sample(t))
            };
        }
        self.shown
    }
}

impl Wave {
    fn new(shape: Vec4, time: f32, light: bool) -> Self {
        // Illustrate the low-pass filter by softening adjacent peaks and
        // reducing the fine ripple. This is an envelope, not an FFT.
        let blend = shape.y + (1. - shape.y) * 0.32 * shape.z;
        let heights: [f32; 40] = std::array::from_fn(|i| {
            let nearby = (PEAKS[i.saturating_sub(1)] + PEAKS[(i + 1).min(39)]) * 0.5;
            let level = PEAKS[i] * (1. - blend) + nearby * blend;
            let ripple = 0.24 * (i as f32 * 4.).sin() * (1. - shape.z * 0.25);
            level * (1. + ripple) * (1. - 0.12 * shape.z)
        });
        Self {
            data: Vec4::new(time / 6., shape.x, shape.w, f32::from(light)),
            peaks: std::array::from_fn(|i| Vec4::from_slice(&heights[i * 4..])),
        }
    }
}
pub struct Player {
    wave: Handle<Wave>,
    envelope: EnvelopeTween,
    border: Option<Entity>,
    code: bbui::widgets::code_block::CodeFade,
    values: Option<[i32; 5]>,
    elapsed: f32,
    playing: bool,
    failed: bool,
}
impl Player {
    pub fn new(world: &mut World, demos: &playground::Playgrounds, light: bool) -> Self {
        let shape = envelope(demos.settings("", "signal"), false);
        Self {
            envelope: EnvelopeTween::new(shape),
            wave: world
                .resource_mut::<Assets<Wave>>()
                .add(Wave::new(shape, 0., light)),
            border: None,
            code: default(),
            values: None,
            playing: false,
            elapsed: 0.,
            failed: false,
        }
    }
    pub fn reset(&mut self) {
        self.stop();
        self.elapsed = 0.;
        self.failed = false;
    }
    pub fn toggle(&mut self) {
        if self.playing {
            self.stop();
            return;
        }
        if self.elapsed >= 6. {
            self.elapsed = 0.;
        }
        #[cfg(target_arch = "wasm32")]
        {
            self.failed = !audio::start(self.elapsed);
        }
        self.playing = !self.failed;
    }
    pub fn stop(&mut self) {
        #[cfg(target_arch = "wasm32")]
        audio::stop();
        self.playing = false;
    }
}
pub fn update(world: &mut World, s: &mut Site, dt: f32) -> bool {
    if !s.current().is_empty() || !s.query.is_empty() || s.drawer {
        s.player.values = None;
        if let Some(e) = s.player.border.take() {
            world
                .resource_mut::<MotionPlayer>()
                .cancel_binding(e, border_phase_binding().id());
        }
        if s.player.playing {
            s.player.stop();
        }
        return false;
    }
    let o = s.demos.settings("", "signal");
    let p = &mut s.player;
    let values = ["Volume", "Smoothing", "Amount", "Effects", "Theme"].map(|k| o.n(k));
    let snap = s.reduced || p.values.is_none();
    if p.values != Some(values) {
        p.code.set(o.snippet(), snap);
        p.values = Some(values);
    }
    let fading = p.code.advance(dt.min(0.04));
    let before = p.elapsed.floor();
    if p.playing {
        #[cfg(target_arch = "wasm32")]
        {
            p.elapsed = audio::update(o).unwrap_or(p.elapsed + dt);
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            p.elapsed += dt;
        }
        if p.elapsed >= 6. {
            p.elapsed = 6.;
            p.stop();
        }
    }
    let shape = p
        .envelope
        .advance(envelope(o, p.playing && !s.reduced), dt, snap);
    let wave = Wave::new(shape, p.elapsed, s.light);
    let mut assets = world.resource_mut::<Assets<Wave>>();
    if assets.get(&p.wave) != Some(&wave)
        && let Some(mut asset) = assets.get_mut(&p.wave)
    {
        *asset = wave;
    }
    fading || before != p.elapsed.floor()
}

#[cfg(target_arch = "wasm32")]
mod audio {
    use super::*;
    use std::cell::RefCell;
    use web_sys::{AudioBufferSourceNode, AudioContext, BiquadFilterNode, GainNode};
    struct Playback {
        source: AudioBufferSourceNode,
        gain: GainNode,
        filter: BiquadFilterNode,
        start: f64,
    }
    thread_local! {
        static CONTEXT:Option<AudioContext>=AudioContext::new().ok();
        static SOUND:RefCell<Option<Playback>>=const{RefCell::new(None)};
    }
    pub(super) fn start(offset: f32) -> bool {
        CONTEXT
            .with(|context| -> Option<()> {
                let ctx = context.as_ref()?;
                let _ = ctx.resume().ok()?;
                let buffer = ctx.create_buffer(1, 144000, 24000.).ok()?;
                let mut seed = 12345_u32;
                let samples: Vec<_> = (0..144000)
                    .map(|i| {
                        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                        let x = i as f32 / 3600.;
                        let j = i / 3600;
                        let env = PEAKS[j]
                            + x.fract() * (PEAKS.get(j + 1).copied().unwrap_or(0.) - PEAKS[j]);
                        (seed as i32 as f32 / i32::MAX as f32) * env * 0.38
                    })
                    .collect();
                buffer.copy_to_channel(&samples, 0).ok()?;
                let source = ctx.create_buffer_source().ok()?;
                source.set_buffer(Some(&buffer));
                let filter = ctx.create_biquad_filter().ok()?;
                let gain = ctx.create_gain().ok()?;
                gain.gain().set_value(0.);
                source.connect_with_audio_node(&filter).ok()?;
                filter.connect_with_audio_node(&gain).ok()?;
                gain.connect_with_audio_node(&ctx.destination()).ok()?;
                source
                    .start_with_when_and_grain_offset(0., offset.into())
                    .ok()?;
                SOUND.set(Some(Playback {
                    source,
                    gain,
                    filter,
                    start: ctx.current_time() - f64::from(offset),
                }));
                Some(())
            })
            .is_some()
    }
    pub(super) fn update(o: Settings) -> Option<f32> {
        CONTEXT.with(|context| {
            SOUND.with_borrow(|sound| {
                let s = sound.as_ref()?;
                let now = context.as_ref()?.current_time();
                let cutoff = match (o.yes("Effects"), o.n("Amount")) {
                    (true, 2) => 900.,
                    (true, 1) => 3200.,
                    _ => 11000.,
                };
                s.filter
                    .frequency()
                    .set_value(cutoff * (1. - o.f("Smoothing") * 0.009));
                s.gain.gain().set_value(o.f("Volume") / 100.);
                Some((now - s.start) as f32)
            })
        })
    }
    pub(super) fn stop() {
        if let Some(s) = SOUND.take() {
            let _ = web_sys::AudioScheduledSourceNode::stop(&s.source);
            let _ = s.gain.disconnect();
        }
    }
}

fn panel(content: N, fill: bbui_style::Rgba, stroke: bbui_style::Rgba, r: f32) -> N {
    N::column([content
        .with_width(Fill(1.))
        .with_paint(Primitive::RoundedBorder {
            rect: ClipRect {
                x: 0.,
                y: 0.,
                width: 1.,
                height: 1.,
            },
            width: 1.,
            radius: r,
            color: stroke,
        })])
    .with_width(Fill(1.))
    .with_rect_fill(fill, r)
}
pub fn view(o: Settings, s: &Site, c: &Skin, width: f32, _: &str) -> Vec<N> {
    let p = &s.player;
    let caption = if p.failed {
        "Unavailable".into()
    } else {
        format!("0:0{} / 0:06", p.elapsed as i32)
    };
    let button = c
        .button(if p.playing { "Ⅱ" } else { "▶" }, "audio", false)
        .with_accessible_name(if p.playing { "Pause surf" } else { "Play surf" })
        .with_style(view::style(c.fg, c.line, 18., 6.))
        .with_width(Px(40.))
        .with_height(Px(40.));
    let wave = N::column([])
        .with_width(Fill(1.))
        .with_height(Px(56.))
        .with_component(UiPaint(Primitive::CustomMaterial {
            rect: ClipRect {
                x: 0.,
                y: 0.,
                width: 1.,
                height: 1.,
            },
            material: CustomMaterial::new(p.wave.clone()),
        }));
    let slider = |name: &str, value: String| {
        view::row([
            text(name, 12., c.fg).with_width(Px(72.)),
            N::integer_slider_range("", o.n(name) as f64, 0., 100., 1.)
                .track_only()
                .with_component(bbui::widgets::sliders::SliderTween(
                    std::time::Duration::from_millis(115),
                ))
                .with_key(format!("demo:field:/signal/{name}"))
                .with_accessible_name(name)
                .with_width(Fill(1.))
                .with_height(Px(32.)),
            text(value, 12., c.muted).with_width(Px(30.)),
        ])
        .with_gap(4.)
        .with_width(Fill(1.))
        .with_height(Px(32.))
    };
    let levels = ["Off", "Low", "High"];
    let tabs = ChoiceTabs::new(levels, o.n("Amount") as usize)
        .with_selected_colors([Some(c.accent); 3])
        .with_selected_foregrounds([Some(c.bg); 3]);
    let effects = view::row([
        text("Effects", 12., c.fg).with_width(Px(54.)),
        N::switch("Effects", o.yes("Effects"))
            .with_component(bbui::widgets::SwitchMotion::new(
                std::time::Duration::from_millis(170),
                MotionCurve::EaseInOut,
            ))
            .with_switch_visuals(SwitchVisuals::default().with_track_gradient(
                SwitchGradient::both(
                    [c.line, c.line.mix(c.muted, 0.32)],
                    [c.accent.mix(c.line, 0.25), c.accent],
                ),
            ))
            .with_key("demo:field:/signal/Effects"),
        N::choice_tabs(tabs)
            .with_width(Fill(1.))
            .with_height(Px(32.))
            .with_key("demo:field:/signal/Amount")
            .with_accessible_name("Filter strength")
            .text_size(12.),
    ])
    .with_gap(if width > 305. { 10. } else { 6. })
    .with_width(Fill(1.))
    .with_height(Px(36.));
    let theme = view::row([
        text("Theme", 12., c.fg).with_width(Px(54.)),
        N::framed_dropdown(
            "",
            ["Midnight", "Daylight"],
            Some(usize::from(s.light)),
            false,
        )
        .property(
            bbui_style::UiStyleProperty::BorderWidth,
            bbui_style::UiStyleValue::Scalar(1.),
        )
        .with_accessible_name("Website theme")
        .with_key("demo:field:/signal/Theme")
        .with_height(Px(36.))
        .with_width(Fill(1.))
        .text_size(13.),
    ])
    .with_width(Fill(1.))
    .with_height(Px(38.));
    let mut items = vec![
        view::row([
            N::column([])
                .with_rect_fill(c.accent, 5.)
                .with_width(Px(10.))
                .with_height(Px(10.)),
            text("Live demo", 15., c.fg).bold().with_width(Fill(1.)),
            c.button("BBUI playground", "demo:share:/signal", false)
                .with_style(view::style(c.muted, bbui_style::Rgba::TRANSPARENT, 11., 4.))
                .with_height(Px(22.))
                .with_accessible_name("Share or reset playground"),
        ])
        .with_width(Fill(1.))
        .with_height(Px(22.)),
        N::column([])
            .with_width(Fill(1.))
            .with_height(Px(1.))
            .with_rect_fill(c.line, 0.),
        view::row([button, wave, text(caption, 11., c.muted)])
            .with_width(Fill(1.))
            .with_height(Px(56.)),
        slider("Volume", format!("{}%", o.n("Volume"))),
        slider("Smoothing", format!("{:.2}", o.f("Smoothing") / 100.)),
        effects,
        theme,
    ];
    if s.demos.share_open("", "signal") {
        items.push(
            c.button("Restore defaults", "demo:reset:/signal", false)
                .with_height(Px(32.)),
        );
        items.push(
            c.code(
                "url",
                format!("{}#/{}", browser::base(), s.demos.shared_path("", "signal")),
            )
            .responsive(),
        );
    }
    items
}

pub fn frame(p: &Player, items: Vec<N>, o: Settings, c: &Skin, width: f32) -> N {
    let light = c.kind == bbui_style::ThemeKind::Light;
    let wide = width >= 626.;
    let mut theme = c.theme();
    theme.spacing.editor.handle_radius = 7.;
    theme.spacing.control.slider_track_height = 4.;
    theme.spacing.control.padding_x = 0.;
    let live = N::column(items)
        .with_width(Fill(1.))
        .with_gap(12.5)
        .with_padding(bbui_layout::UiEdges::horizontal_vertical(18., 16.))
        .with_theme_scope(bbui_style::UiThemeScope::new(theme));
    let code_width = if wide { (width - 1.) * 0.5 } else { width } - 24.;
    let source = c
        .code("rust", o.snippet())
        .file_transition("main.rs", code_width, 10.5, Some(&p.code))
        .with_padding(bbui_layout::UiEdges::all(9.));
    let code = panel(
        source,
        if light { c.panel } else { rgb(0x0b141c) },
        c.line,
        7.,
    );
    let right = N::column([code])
        .with_width(Fill(1.))
        .with_padding(bbui_layout::UiEdges::horizontal_vertical(12., 9.));
    let content = if wide {
        SplitPane::new(SplitAxis::Horizontal, c.line).view(live, right)
    } else {
        N::column([live, right])
    };
    panel(
        content,
        if light { c.panel } else { rgb(0x0e171f) },
        c.accent.mix(c.bg, 0.53),
        13.,
    )
    .with_width(Px(width))
    .with_visual_effects(
        UiVisualEffects::default()
            .with_border(UiBorderEffect::gradient(
                [
                    c.accent,
                    c.accent.mix(c.line, 0.55),
                    c.line,
                    c.accent.mix(c.bg, 0.60),
                    c.line,
                    c.accent.mix(c.line, 0.55),
                ],
                1.5,
                13.,
            ))
            .with_edge_glow(
                UiEdgeGlow::solid(c.accent, 18., 1.).with_strength(if light {
                    0.0
                } else {
                    0.0015
                }),
            ),
    )
}

pub fn bind_border(world: &mut World, s: &mut Site) {
    use std::time::Duration;
    if s.reduced || !s.current().is_empty() {
        return;
    }
    let Some(entity) = keyed(world, "preview:/signal") else {
        return;
    };
    if s.player.border == Some(entity) {
        return;
    }
    let Ok(track) = KeyframeTrack::new([
        Keyframe::at(Duration::ZERO, 0.),
        Keyframe::at(Duration::from_secs(9), 1.),
    ]) else {
        return;
    };
    let clip = MotionClip::new().track(border_phase_binding(), track);
    let mut player = world.resource_mut::<MotionPlayer>();
    if let Some(handle) = player.play(entity, clip, MotionPriority::Explicit) {
        player.set_repeats(handle, None);
        s.player.border = Some(entity);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn retarget_wave_from_visible_shape_and_snap_when_reduced() {
        let mut shape = EnvelopeTween::new(Vec4::ZERO);
        let mid = shape.advance(Vec4::ONE, 0.06, false);
        assert!(mid.x > 0. && mid.x < 1.);
        assert_eq!(shape.advance(Vec4::ZERO, 0., false), mid);
        assert_eq!(shape.advance(Vec4::ZERO, 0.15, false), Vec4::ZERO);
        assert_eq!(shape.advance(Vec4::ONE, 0., true), Vec4::ONE);
    }
}
