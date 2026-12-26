use crate::{ConsolePalette, LcarsTheme};
use bbui_layout::{
    UiLayoutNode,
    UiLength::{Fill, Px},
};
use bbui_style::Rgba;
use bbui_widgets::WidgetNode;

/// Default rail width in logical pixels.
pub const RAIL_WIDTH: f32 = 98.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Corner {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

/// Direction of the rounded end of a cap, or the branch of a tee.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Left,
    Right,
    Up,
    Down,
}

/// Dimensions in logical pixels. Construct with [Self::new] to preserve
/// clearance for both curved edges and the recessed divider marks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LcarsGeometry {
    rail: f32,
    turn: f32,
    bar: f32,
    gap: f32,
}

impl Default for LcarsGeometry {
    fn default() -> Self {
        Self {
            rail: RAIL_WIDTH,
            turn: 104.,
            bar: 12.,
            gap: 3.,
        }
    }
}

impl LcarsGeometry {
    /// Returns None for non-finite dimensions, insufficient turn clearance,
    /// or a gap that would consume the center of the recessed marks.
    pub fn new(rail: f32, turn: f32, bar: f32, gap: f32) -> Option<Self> {
        let g = Self {
            rail,
            turn,
            bar,
            gap,
        };
        ([rail, turn, bar, gap, g.extent(), g.divider_height()]
            .into_iter()
            .all(f32::is_finite)
            && bar >= 1.
            && rail >= 2. * bar
            && turn >= 4. * bar
            && gap >= 0.
            && gap < bar)
            .then_some(g)
    }
    pub fn rail_width(self) -> f32 {
        self.rail
    }
    pub fn turn_height(self) -> f32 {
        self.turn
    }
    pub fn rule_thickness(self) -> f32 {
        self.bar
    }
    pub fn gap(self) -> f32 {
        self.gap
    }
    pub fn key_height(self) -> f32 {
        3. * self.bar
    }
    pub fn extent(self) -> f32 {
        self.rail + 3.5 * self.bar
    }
    pub fn divider_height(self) -> f32 {
        self.turn * 2. + self.gap
    }
    pub fn minimum_divider_width(self) -> f32 {
        self.extent() + 9. * self.bar + 3. * self.gap
    }
}

fn decoration(node: WidgetNode) -> WidgetNode {
    node.with_role("presentation").with_hit_test_excluded()
}
fn block(color: Rgba, radius: f32) -> WidgetNode {
    decoration(WidgetNode::column([]).with_rect_fill(color, radius))
}

fn layer(color: Rgba, rect: [f32; 4], radius: f32, z_index: i32) -> WidgetNode {
    let [x, y, w, h] = rect;
    let mut layout = UiLayoutNode::leaf(Px(w), Px(h));
    layout.translation = [x, y];
    layout.z_index = z_index;
    block(color, radius).with_layout(layout)
}

impl LcarsTheme {
    /// The named outside corner joins a vertical rail to a horizontal rule.
    pub fn elbow(&self, corner: Corner, color: Rgba) -> WidgetNode {
        let g = self.geometry;
        let w = g.extent();
        let h = g.turn;
        let outer = g.bar * 2.;
        let inner = g.bar * 4. / 3.;
        let mask = g.bar * 5. / 3.;
        let piece = |x: f32, y: f32, width: f32, height: f32, radius: f32, inset: bool| {
            let x = if matches!(corner, Corner::TopRight | Corner::BottomRight) {
                w - x - width
            } else {
                x
            };
            let y = if matches!(corner, Corner::TopLeft | Corner::TopRight) {
                h - y - height
            } else {
                y
            };
            // Cutouts must paint above the rail regardless of batch order.
            layer(
                if inset {
                    self.palette.background
                } else {
                    color
                },
                [x, y, width, height],
                radius,
                i32::from(inset),
            )
        };
        decoration(
            WidgetNode::overlay([
                piece(0., 0., w, h, outer, false),
                piece(0., 0., g.rail, outer, 0., false),
                piece(w - outer, h - g.bar, outer, g.bar, 0., false),
                piece(g.rail, 0., w - g.rail, h - g.bar, inner, true),
                piece(g.rail, 0., w - g.rail, mask, 0., true),
                piece(w - mask, 0., mask, h - g.bar, 0., true),
            ])
            .with_width(Px(w))
            .with_height(Px(h)),
        )
    }

    /// A square-ended rail section with a single rounded end.
    pub fn endcap(&self, end: Direction, color: Rgba) -> WidgetNode {
        let d = self.geometry.bar;
        let (w, h, square) = match end {
            Direction::Left => (2. * d, d, [d, 0., d, d]),
            Direction::Right => (2. * d, d, [0., 0., d, d]),
            Direction::Up => (d, 2. * d, [0., d, d, d]),
            Direction::Down => (d, 2. * d, [0., 0., d, d]),
        };
        decoration(
            WidgetNode::overlay([
                layer(color, [0., 0., w, h], d * 0.5, 0),
                layer(color, square, 0., 0),
            ])
            .with_width(Px(w))
            .with_height(Px(h)),
        )
    }

    /// Three-way junction fitting a 3 × 3 grid of rule-width cells.
    pub fn tee(&self, branch: Direction, color: Rgba) -> WidgetNode {
        let d = self.geometry.bar;
        let (line, stem) = match branch {
            Direction::Up => ([0., d, 3. * d, d], [d, 0., d, d]),
            Direction::Down => ([0., d, 3. * d, d], [d, 2. * d, d, d]),
            Direction::Left => ([d, 0., d, 3. * d], [0., d, d, d]),
            Direction::Right => ([d, 0., d, 3. * d], [2. * d, d, d, d]),
        };
        decoration(
            WidgetNode::overlay([layer(color, line, 0., 0), layer(color, stem, 0., 0)])
                .with_width(Px(3. * d))
                .with_height(Px(3. * d)),
        )
    }

    /// Horizontal segments share the available width according to their lengths.
    pub fn rail(
        &self,
        segments: impl IntoIterator<Item = (Rgba, bbui_layout::UiLength)>,
    ) -> WidgetNode {
        decoration(
            WidgetNode::row(
                segments
                    .into_iter()
                    .map(|(ink, width)| block(ink, 0.).with_width(width)),
            )
            .with_height(Px(self.geometry.bar))
            .with_gap(self.geometry.gap),
        )
    }
    /// Solid plate behind a rail label.
    pub fn plate(&self, content: WidgetNode) -> WidgetNode {
        WidgetNode::column([content])
            .with_rect_fill(self.palette.upper, 0.)
            .with_width(Px(self.geometry.rail))
    }

    /// Paired rules with a recessed, two-color index at the break.
    /// Use [LcarsGeometry::minimum_divider_width] for the minimum allocation.
    pub fn divider(&self) -> WidgetNode {
        let pair = |top: Rgba, bottom: Rgba| {
            WidgetNode::column([
                block(top, 0.).with_height(Px(self.geometry.bar)),
                block(bottom, 0.).with_height(Px(self.geometry.bar)),
            ])
            .with_gap(self.geometry.gap)
            .with_role("presentation")
            .with_hit_test_excluded()
        };
        let turns = WidgetNode::column([
            self.elbow(Corner::BottomLeft, self.palette.upper),
            self.elbow(Corner::TopLeft, self.palette.lower),
        ])
        .with_width(Px(self.geometry.extent()))
        .with_gap(self.geometry.gap)
        .with_role("presentation")
        .with_hit_test_excluded();
        let marks = WidgetNode::row([
            block(self.palette.lower, 0.).with_width(Px(self.geometry.bar * 13. / 12.)),
            block(self.palette.accent, 0.).with_width(Px(self.geometry.bar * 10. / 12.)),
        ])
        .with_padding(bbui_layout::UiEdges {
            left: self.geometry.bar * 5. / 3.,
            ..bbui_layout::UiEdges::ZERO
        })
        .with_gap(self.geometry.bar / 4.)
        .with_height(Px(self.geometry.bar - self.geometry.gap))
        .with_role("presentation")
        .with_hit_test_excluded();
        let notch = WidgetNode::column([
            block(self.palette.upper, 0.).with_height(Px(self.geometry.bar / 2.)),
            marks,
            block(self.palette.lower, 0.).with_height(Px(self.geometry.bar / 2.)),
        ])
        .with_gap(self.geometry.gap)
        .with_width(Px(self.geometry.bar * 4.))
        .with_role("presentation")
        .with_hit_test_excluded();
        let center = WidgetNode::row([
            pair(self.palette.upper, self.palette.lower).with_width(Fill(1.)),
            notch,
        ])
        .with_gap(0.)
        .with_width(Fill(1.))
        .with_role("presentation")
        .with_hit_test_excluded();
        let mut layout = UiLayoutNode::row(self.geometry.gap);
        layout.translation = [0., self.geometry.turn - self.geometry.bar];
        let stripes = WidgetNode::row([
            pair(self.palette.accent, self.palette.lower)
                .with_width(Px(self.geometry.bar * 8. / 3.)),
            center,
            pair(self.palette.lower, self.palette.lower).with_width(Fill(1.14)),
        ])
        .with_layout(layout)
        .with_width(Fill(1.))
        .with_height(Px(2. * self.geometry.bar + self.geometry.gap))
        .with_role("presentation")
        .with_hit_test_excluded();
        WidgetNode::row([turns, stripes])
            .with_gap(self.geometry.gap)
            .with_height(Px(self.geometry.divider_height()))
            .with_role("presentation")
            .with_hit_test_excluded()
    }

    /// Position a telemetry block and a status line on opposite sides of the rules.
    pub fn readouts(&self, summary: WidgetNode, status: WidgetNode) -> WidgetNode {
        WidgetNode::column([
            summary.with_height(Px(self.geometry.turn - self.geometry.bar)),
            status,
        ])
        .with_gap(2. * self.geometry.bar + self.geometry.gap + self.geometry.bar * 0.5)
        .with_height(Px(self.geometry.divider_height()))
    }

    /// Arrange host-owned controls in a rail beside the main display.
    /// The header spans both columns. The summary starts right of the upper bend.
    /// Use [Self::readouts] to occupy the space below the rules as well. The caller supplies the console size.
    pub fn console(
        &self,
        header: WidgetNode,
        summary: WidgetNode,
        rail: WidgetNode,
        body: WidgetNode,
    ) -> WidgetNode {
        let summary = WidgetNode::column([summary])
            .with_padding(bbui_layout::UiEdges {
                left: self.geometry.extent() + self.geometry.gap,
                ..bbui_layout::UiEdges::ZERO
            })
            .with_height(Px(self.geometry.divider_height()));
        let junction = WidgetNode::overlay([self.divider(), summary])
            .with_height(Px(self.geometry.divider_height()));
        let lower = WidgetNode::row([
            rail.with_width(Px(self.geometry.rail)),
            body.with_width(Fill(1.)),
        ])
        .with_gap(self.geometry.bar * 3.5 + 4.)
        .with_height(Fill(1.));
        WidgetNode::column([header, junction, lower])
            .with_rect_fill(self.palette.background, 0.)
            .with_theme_scope(self.scope())
            .with_gap(self.geometry.gap)
    }
}

// Keep the original palette-only builders available for existing hosts.
impl ConsolePalette {
    fn theme(self) -> LcarsTheme {
        LcarsTheme {
            palette: self,
            ..Default::default()
        }
    }
    pub fn plate(self, content: WidgetNode) -> WidgetNode {
        self.theme().plate(content)
    }
    pub fn divider(self) -> WidgetNode {
        self.theme().divider()
    }
    pub fn readouts(summary: WidgetNode, status: WidgetNode) -> WidgetNode {
        LcarsTheme::default().readouts(summary, status)
    }
    pub fn console(
        self,
        header: WidgetNode,
        summary: WidgetNode,
        rail: WidgetNode,
        body: WidgetNode,
    ) -> WidgetNode {
        self.theme().console(header, summary, rail, body)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check_decorations(node: &WidgetNode) {
        assert!(node.hit_test_exclude);
        assert_eq!(node.role.as_deref(), Some("presentation"));
        for child in &node.children {
            check_decorations(child);
        }
    }

    #[test]
    fn dimensions_preserve_clearance() {
        for (rail, turn, bar, gap) in [
            (0., 60., 9., 3.),
            (70., 20., 10., 2.),
            (75., 60., 12., 12.),
            (f32::NAN, 60., 10., 0.),
            (70., f32::INFINITY, 10., 2.),
            (60., 50., 10., -1.),
        ] {
            assert!(LcarsGeometry::new(rail, turn, bar, gap).is_none());
        }
        assert_eq!(
            LcarsGeometry::new(98., 104., 12., 3.),
            Some(LcarsGeometry::default())
        );
    }

    #[test]
    fn chrome_is_passive_and_mirrors_at_two_sizes() -> Result<(), &'static str> {
        for geometry in [
            LcarsGeometry::default(),
            LcarsGeometry::new(60., 64., 8., 2.).ok_or("compact")?,
        ] {
            let t = LcarsTheme {
                geometry,
                ..Default::default()
            };
            let color = t.palette.upper;
            check_decorations(&t.divider());
            check_decorations(&t.rail([(color, Px(12.)), (color, Fill(1.))]));
            for side in [
                Direction::Left,
                Direction::Right,
                Direction::Up,
                Direction::Down,
            ] {
                check_decorations(&t.endcap(side, color));
                check_decorations(&t.tee(side, color));
            }
            let corners = [
                Corner::TopLeft,
                Corner::TopRight,
                Corner::BottomLeft,
                Corner::BottomRight,
            ]
            .map(|corner| t.elbow(corner, color));
            for node in &corners {
                check_decorations(node);
            }
            for i in 0..corners[0].children.len() {
                let layouts = corners
                    .each_ref()
                    .map(|c| c.children[i].layout.unwrap_or_default());
                let [tl, tr, bl, br] = layouts;
                let (Px(w), Px(h)) = (tl.size.width, tl.size.height) else {
                    return Err("fixed elbow layer");
                };
                assert_eq!(tl.translation[0] + tr.translation[0] + w, geometry.extent());
                assert_eq!(
                    tl.translation[1] + bl.translation[1] + h,
                    geometry.turn_height()
                );
                assert_eq!(br.translation, [tr.translation[0], bl.translation[1]]);
            }
        }
        Ok(())
    }
}
