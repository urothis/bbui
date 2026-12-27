//! Shared paint and hit geometry for map chrome.

use super::{EvaTopoMap, TopoView};
use bbui_layout::Rect;
use bbui_render::ClipRect;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TopoChromeHit {
    View(TopoView),
    ZoomIn,
    ZoomOut,
    Fullscreen,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct TopoChromeGeometry {
    pub viewport: ClipRect,
    pub views: Option<[ClipRect; 4]>,
    pub zoom: Option<[ClipRect; 2]>,
    pub fullscreen: Option<ClipRect>,
}

impl TopoChromeGeometry {
    pub fn new(map: &EvaTopoMap, rect: Rect) -> Self {
        let top = if map.header { 58.0 } else { 0.0 };
        let viewport = ClipRect {
            x: rect.x + 2.0,
            y: rect.y + top,
            width: (rect.width - 4.0).max(1.0),
            height: (rect.height - top - 2.0).max(1.0),
        };
        let y = viewport.y + 10.0;
        let views = (map.controls && rect.width >= 260.0).then(|| {
            std::array::from_fn(|index| ClipRect {
                x: rect.x + rect.width - 256.0 + index as f32 * 42.0,
                y,
                width: 40.0,
                height: 24.0,
            })
        });
        let zoom = (map.controls && map.interactive && rect.width >= 260.0).then_some({
            [
                ClipRect {
                    x: rect.x + rect.width - 66.0,
                    y: y + 32.0,
                    width: 26.0,
                    height: 24.0,
                },
                ClipRect {
                    x: rect.x + rect.width - 36.0,
                    y: y + 32.0,
                    width: 26.0,
                    height: 24.0,
                },
            ]
        });
        let fullscreen = map.fullscreen.then_some(ClipRect {
            x: rect.x + rect.width - 80.0,
            y,
            width: 72.0,
            height: 24.0,
        });
        Self {
            viewport,
            views,
            zoom,
            fullscreen,
        }
    }
    pub fn hit(self, position: [f32; 2]) -> Option<TopoChromeHit> {
        if let Some(rect) = self.fullscreen
            && contains(rect, position)
        {
            return Some(TopoChromeHit::Fullscreen);
        }
        if let Some(rects) = self.views {
            for (rect, view) in rects.into_iter().zip([
                TopoView::Perspective,
                TopoView::Top,
                TopoView::Low,
                TopoView::Stack,
            ]) {
                if contains(rect, position) {
                    return Some(TopoChromeHit::View(view));
                }
            }
        }
        if let Some([plus, minus]) = self.zoom {
            if contains(plus, position) {
                return Some(TopoChromeHit::ZoomIn);
            }
            if contains(minus, position) {
                return Some(TopoChromeHit::ZoomOut);
            }
        }
        None
    }
}

fn contains(rect: ClipRect, position: [f32; 2]) -> bool {
    position[0] >= rect.x
        && position[0] < rect.x + rect.width
        && position[1] >= rect.y
        && position[1] < rect.y + rect.height
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn painted_and_hit_control_rects_are_shared() {
        let map = EvaTopoMap::new(
            crate::EvaTheme::new(crate::EvaPreset::Original, bbui_style::ThemeKind::Dark),
            bevy::prelude::Entity::PLACEHOLDER,
        );
        let g = TopoChromeGeometry::new(&map, Rect::new(0.0, 0.0, 402.0, 520.0));
        let top = g.views.unwrap()[1];
        assert_eq!(
            g.hit([top.x + top.width / 2.0, top.y + top.height / 2.0]),
            Some(TopoChromeHit::View(TopoView::Top))
        );
        assert_eq!(
            g.hit([g.fullscreen.unwrap().x + 5.0, g.fullscreen.unwrap().y + 5.0]),
            Some(TopoChromeHit::Fullscreen)
        );
    }

    #[test]
    fn static_map_keeps_views_and_fullscreen_but_hides_zoom() {
        let mut map = EvaTopoMap::new(
            crate::EvaTheme::new(crate::EvaPreset::Original, bbui_style::ThemeKind::Dark),
            bevy::prelude::Entity::PLACEHOLDER,
        );
        map.interactive = false;
        let chrome = TopoChromeGeometry::new(&map, Rect::new(0.0, 0.0, 402.0, 520.0));
        assert!(chrome.views.is_some());
        assert!(chrome.fullscreen.is_some());
        assert!(chrome.zoom.is_none());
    }
}
