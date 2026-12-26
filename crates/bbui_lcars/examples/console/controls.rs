//! An interactive engineering panel. Native controls own their current values.
use super::*;
use bbui_widgets::{Button, Label, OptionValues, RangeSlider, Slider};

#[derive(Component, Clone, Debug, PartialEq)]
struct Feedback;

pub(super) fn gallery() -> Result<WidgetTree> {
    let t = LcarsTheme::default();
    let p = t.palette;
    let header = WidgetNode::row([
        t.plate(t.label(TextRole::Plate, "08-471"))
            .with_padding(UiEdges::all(8.)),
        WidgetNode::column([]).with_width(Fill(1.)),
        t.label(TextRole::Status, "ENGINEERING   /   ARRAY CONTROL"),
    ])
    .with_height(Px(46.));
    let tabs = t.tabs(
        "Station",
        [
            ("sensors", "SENSORS"),
            ("relay", "RELAY"),
            ("power", "POWER"),
            ("archive", "ARCHIVE"),
        ],
        "sensors",
    )?;
    let modes = t.segmented_control(
        "Scan mode",
        [
            ("passive", "PASSIVE"),
            ("active", "ACTIVE"),
            ("auto", "AUTO"),
        ],
        "active",
    )?;
    let array = t.radio_group(
        "SENSOR ARRAY",
        [
            ("forward", "FORWARD"),
            ("aft", "AFT"),
            ("lateral", "LATERAL"),
        ],
        Some("forward"),
    )?;
    let bank = |labels: [&str; 3]| {
        t.button_bank(
            labels
                .into_iter()
                .zip([p.upper, p.lower, p.accent])
                .map(|(name, ink)| t.pill_button(name, ink).with_key(name)),
        )
    };
    let commands = WidgetNode::column([
        t.label(TextRole::Readout, "01   /   COMMAND SEQUENCE"),
        bank(["START", "HOLD", "RESET"]),
        bank(["SAMPLE", "RECORD", "TRANSFER"]),
    ])
    .with_gap(12.)
    .with_width(Fill(1.));
    let status = t
        .label_in(TextRole::Readout, "SYSTEM READY", t.highlight)
        .with_component(Feedback)
        .with_live_region(UiLiveRegion::polite().atomic());
    Ok(WidgetTree::new(
        WidgetNode::column([
            header,
            t.rail([(p.upper, Px(98.)), (p.accent, Px(54.)), (p.lower, Fill(1.))]),
            tabs,
            WidgetNode::row([commands, array.with_width(Px(244.))])
                .with_height(Px(144.))
                .with_gap(24.),
            t.rail([(p.lower, Fill(1.)), (p.accent, Px(98.))]),
            WidgetNode::row([
                t.label(TextRole::Readout, "02   /   SCAN MODE")
                    .with_width(Px(240.)),
                modes,
            ])
            .with_height(Px(36.)),
            t.slider("GAIN", Slider::new(68., 0., 100., 1.)?),
            t.range_slider("BAND", RangeSlider::new([25., 75.], 0., 100., 1.)?),
            WidgetNode::column([]).with_height(Fill(1.)),
            status,
        ])
        .with_padding(UiEdges::all(26.))
        .with_gap(14.)
        .with_width(Fill(1.))
        .with_height(Fill(1.))
        .with_rect_fill(p.background, 0.)
        .with_theme_scope(t.scope()),
    ))
}

pub(super) fn feedback(world: &mut World) -> Result {
    let events = world.resource_mut::<WidgetEventQueue>().take();
    let message = events.iter().rev().find_map(|event| match event {
        WidgetEvent::Activated { target } => Some(format!(
            "COMMAND   /   {}",
            world.get::<Button>(*target)?.label
        )),
        WidgetEvent::ValueChanged {
            target,
            after: WidgetValue::Option(index),
            ..
        } => Some(format!(
            "SELECTED   /   {}",
            world
                .get::<OptionValues>(*target)?
                .value_at(*index)?
                .to_uppercase()
        )),
        WidgetEvent::ValueChanged {
            after: WidgetValue::Number(value),
            ..
        } => Some(format!("GAIN   /   {value:.0}")),
        WidgetEvent::NumericCommitted { after, .. } => {
            Some(format!("GAIN   /   {:.0}", after.as_f64()))
        }
        WidgetEvent::RangeChanged { after: [a, b], .. }
        | WidgetEvent::RangeCancelled {
            restored: [a, b], ..
        } => Some(format!("BAND   /   {a:.0} - {b:.0}")),
        _ => None,
    });
    if let Some(text) = message {
        world
            .query_filtered::<&mut Label, With<Feedback>>()
            .single_mut(world)?
            .text = text;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use bbui_widgets::{
        ChoiceTabSemantics, ChoiceTabs, RadioGroup, WidgetAction, WidgetActionKind,
        WidgetActionQueue, actions::apply_widget_actions,
    };

    #[test]
    fn gallery_routes_native_actions_and_reports_stable_ids() -> Result {
        let mut world = World::new();
        world.init_resource::<Theme>();
        world.init_resource::<WidgetEventQueue>();
        world.init_resource::<WidgetActionQueue>();
        gallery()?
            .spawn(&mut world, None)
            .map_err(|e| format!("{e:?}"))?;
        let button = world
            .query::<(Entity, &Button)>()
            .iter(&world)
            .find(|(_, b)| b.label == "RECORD")
            .ok_or("missing command")?
            .0;
        let choice = |world: &mut World, kind| {
            world
                .query::<(Entity, &ChoiceTabs)>()
                .iter(world)
                .find(|(_, c)| c.semantics == kind)
                .map(|(e, _)| e)
                .ok_or("missing choice")
        };
        let tabs = choice(&mut world, ChoiceTabSemantics::Tabs)?;
        let modes = choice(&mut world, ChoiceTabSemantics::Selection)?;
        let array = world
            .query_filtered::<Entity, With<RadioGroup>>()
            .single(&world)?;
        let gain = world
            .query_filtered::<Entity, With<Slider>>()
            .single(&world)?;
        let band = world
            .query_filtered::<Entity, With<RangeSlider>>()
            .single(&world)?;
        for (target, action, expected) in [
            (button, WidgetActionKind::Activate, "COMMAND   /   RECORD"),
            (
                tabs,
                WidgetActionKind::ChooseOption(2),
                "SELECTED   /   POWER",
            ),
            (
                modes,
                WidgetActionKind::ChooseOption(0),
                "SELECTED   /   PASSIVE",
            ),
            (
                array,
                WidgetActionKind::ChooseOption(1),
                "SELECTED   /   AFT",
            ),
            (gain, WidgetActionKind::SetNumber(31.), "GAIN   /   31"),
            (band, WidgetActionKind::SetNumber(35.), "BAND   /   35 - 75"),
        ] {
            world
                .resource_mut::<WidgetActionQueue>()
                .push(WidgetAction::new(target, action));
            apply_widget_actions(&mut world);
            feedback(&mut world)?;
            assert_eq!(
                world
                    .query_filtered::<&Label, With<Feedback>>()
                    .single(&world)?
                    .text,
                expected
            );
        }
        Ok(())
    }
}
