use super::*;
use bbui::widgets::document::DocumentImage;
use bevy::image::{CompressedImageFormats, ImageSampler, ImageType};

macro_rules! assets {
    ($($name:literal),*) => {
        fn bytes(name:&str)->Option<&'static [u8]> {
            match name {
                $($name=>Some(include_bytes!(concat!("../../../docs/visuals/examples/",$name,".png"))),)*
                _=>None
            }
        }
    }
}
assets!(
    "settings-page-dark",
    "workspace-drop",
    "chrome-desktop-dark",
    "command-palette-dark",
    "toasts-dark",
    "fps_world_ui"
);

/// Decode only the media for routes the reader visits.
pub fn prepare(world: &mut World, s: &mut Site) {
    let Some(page) = page(s.current()) else {
        return;
    };
    for name in page
        .source
        .lines()
        .filter(|l| l.starts_with("!["))
        .filter_map(|l| l.split_once("](")?.1.strip_suffix(')'))
    {
        if s.images.contains_key(name) {
            continue;
        }
        let Some(data) = bytes(name) else { continue };
        let Ok(img) = Image::from_buffer(
            data,
            ImageType::Extension("png"),
            CompressedImageFormats::NONE,
            true,
            ImageSampler::linear(),
            default(),
        ) else {
            continue;
        };
        let Some(asset_id) = world
            .resource_mut::<bbui_render::ImageRegistry>()
            .allocate_id()
        else {
            continue;
        };
        s.images.insert(
            name.to_owned(),
            DocumentImage {
                asset_id,
                width: img.width(),
                height: img.height(),
            },
        );
        let handle = world.resource_mut::<Assets<Image>>().add(img);
        world
            .resource_mut::<bbui_render::ImageRegistry>()
            .insert(asset_id, handle);
    }
}
