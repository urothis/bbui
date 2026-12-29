use bbui_core::{NumericValue, history::History};
use bbui_media::{
    decode_gif_thumbnail, decode_image, decode_image_thumbnail, decode_mp4_h264_thumbnail,
    decode_svg, decode_webm_vp8_thumbnail,
};
use bbui_text::TextDocument;
use bbui_text::{TextLayout, TextPlugin, expression, ui_default_text_font};
use bbui_widgets::NumericField;
use bevy::{
    app::App,
    asset::Assets,
    text::{Font, FontCx, LayoutCx, TextPipeline},
};
use criterion::{BatchSize, BenchmarkId, Criterion, Throughput};
use image::ImageEncoder;
use std::collections::HashMap;
use std::hint::black_box;

fn raster_fixture() -> Result<Vec<u8>, image::ImageError> {
    const SIDE: u32 = 512;
    let mut rgba = Vec::with_capacity((SIDE * SIDE * 4) as usize);
    for y in 0..SIDE {
        for x in 0..SIDE {
            rgba.extend_from_slice(&[(x / 2) as u8, (y / 2) as u8, ((x ^ y) & 0xff) as u8, 255]);
        }
    }
    let mut png = Vec::new();
    image::codecs::png::PngEncoder::new(&mut png).write_image(
        &rgba,
        SIDE,
        SIDE,
        image::ExtendedColorType::Rgba8,
    )?;
    Ok(png)
}

pub fn bench(c: &mut Criterion) {
    let mut app = App::new();
    app.add_plugins(TextPlugin);
    let Some(mut pipeline) = app.world_mut().remove_resource::<TextPipeline>() else {
        eprintln!("text benchmark has no text pipeline");
        return;
    };
    let Some(fonts) = app.world_mut().remove_resource::<Assets<Font>>() else {
        eprintln!("text benchmark has no font assets");
        return;
    };
    let Some(mut font_cx) = app.world_mut().remove_resource::<FontCx>() else {
        eprintln!("text benchmark has no font collection");
        return;
    };
    let Some(mut layout_cx) = app.world_mut().remove_resource::<LayoutCx>() else {
        eprintln!("text benchmark has no layout context");
        return;
    };
    let font = ui_default_text_font(14.0);
    let paragraph =
        "NodeGraph · typed sockets · stable links. Drag to move, pan, or connect. ".repeat(12);
    let mut group = c.benchmark_group("text/bevy_shape");
    for (name, text, width) in [
        ("label", "NodeGraph · typed sockets · stable links", 600.0),
        ("wrapped_paragraph", paragraph.as_str(), 360.0),
    ] {
        if let Err(error) = TextLayout::shape_with_bevy(
            text,
            width,
            &font,
            &mut pipeline,
            &fonts,
            &mut font_cx,
            &mut layout_cx,
        ) {
            eprintln!("text benchmark fixture did not shape: {error:?}");
            continue;
        }
        group.throughput(Throughput::Bytes(text.len() as u64));
        group.bench_with_input(BenchmarkId::new("shape", name), &text, |b, text| {
            b.iter(|| {
                let shaped = TextLayout::shape_with_bevy(
                    black_box(text),
                    width,
                    &font,
                    &mut pipeline,
                    &fonts,
                    &mut font_cx,
                    &mut layout_cx,
                );
                black_box(shaped.map(|layout| layout.bounds()).is_ok());
            });
        });
    }
    group.finish();

    let vars = HashMap::from([("x".to_owned(), 1.25)]);
    let mut group = c.benchmark_group("editing/model");
    group.bench_function("expression_evaluate", |b| {
        b.iter(|| {
            black_box(expression::evaluate(black_box("2*pi + min(4, 3) + x"), &vars).is_ok());
        });
    });
    let Ok(mut field) = NumericField::float(1.25) else {
        eprintln!("numeric benchmark field is invalid");
        return;
    };
    let typed_vars = HashMap::from([("x".to_owned(), NumericValue::Float(1.25))]);
    group.bench_function("numeric_field_commit", |b| {
        b.iter(|| {
            black_box(
                field
                    .evaluate_input(black_box("2*pi + min(4, 3)"), &typed_vars)
                    .is_ok(),
            );
        });
    });
    group.bench_function("text_insert_undo_redo", |b| {
        b.iter_batched(
            || {
                use bbui_core::{UiKeyCode, UiModifiers, UiRoutedEvent, UiRoutedEvents};
                let mut world = bevy::prelude::World::new();
                let doc = TextDocument::new("BBUI text field");
                let target = world.spawn(doc.bind_editor()).id();
                let key = |key| UiRoutedEvent::Key {
                    target,
                    window: target,
                    key,
                    pressed: true,
                    repeat: false,
                    modifiers: UiModifiers {
                        control: true,
                        ..Default::default()
                    },
                };
                world.insert_resource(UiRoutedEvents {
                    events: vec![
                        UiRoutedEvent::Text {
                            window: target,
                            target,
                            text: " · edited".into(),
                        },
                        key(UiKeyCode::Z),
                        key(UiKeyCode::Y),
                    ],
                });
                (world, doc)
            },
            |(mut world, doc)| {
                bbui_text::process_text_events(&mut world);
                black_box(doc.text());
            },
            BatchSize::SmallInput,
        );
    });
    group.bench_function("history_transaction_undo_redo", |b| {
        b.iter_batched(
            History::<i64>::default,
            |mut history| {
                if history.begin("number").is_ok()
                    && history.record("field", 1, 2).is_ok()
                    && history.commit().is_ok()
                {
                    black_box(history.undo());
                    black_box(history.redo());
                }
            },
            BatchSize::SmallInput,
        );
    });
    group.finish();

    let Ok(raster) = raster_fixture() else {
        eprintln!("failed to encode PNG benchmark fixture");
        return;
    };
    let svg = include_bytes!("../../../../crates/bbui_media/assets/sample.svg");
    let gif = include_bytes!("../../../../crates/bbui_media/assets/loop.gif");
    let webm = include_bytes!("../../../../crates/bbui_media/assets/sample.webm");
    let mp4 = include_bytes!("../../../../crates/bbui_media/assets/sample-h264.mp4");
    let mut group = c.benchmark_group("media/decode");
    for (name, bytes, decode) in [
        (
            "png_full",
            raster.as_slice(),
            decode_image as fn(&[u8]) -> Result<_, _>,
        ),
        ("svg_full", svg.as_slice(), decode_svg),
    ] {
        if let Err(error) = decode(bytes) {
            eprintln!("invalid {name} media fixture: {error:?}");
            continue;
        }
        group.throughput(Throughput::Bytes(bytes.len() as u64));
        group.bench_with_input(BenchmarkId::new("frame", name), &bytes, |b, bytes| {
            b.iter(|| {
                black_box(
                    decode(black_box(bytes))
                        .map(|frame| frame.pixels.len())
                        .is_ok(),
                );
            });
        });
    }
    for (name, bytes, decode) in [
        (
            "png_thumbnail",
            raster.as_slice(),
            decode_image_thumbnail as fn(&[u8], u32, u32) -> Result<_, _>,
        ),
        ("gif_thumbnail", gif.as_slice(), decode_gif_thumbnail),
        (
            "webm_vp8_thumbnail",
            webm.as_slice(),
            decode_webm_vp8_thumbnail,
        ),
    ] {
        if let Err(error) = decode(bytes, 128, 128) {
            eprintln!("invalid {name} media fixture: {error:?}");
            continue;
        }
        group.throughput(Throughput::Bytes(bytes.len() as u64));
        group.bench_with_input(BenchmarkId::new("poster", name), &bytes, |b, bytes| {
            b.iter(|| {
                black_box(
                    decode(black_box(bytes), 128, 128)
                        .map(|frame| frame.pixels.len())
                        .is_ok(),
                );
            });
        });
    }
    if let Err(error) = decode_mp4_h264_thumbnail(mp4.to_vec(), 128, 128) {
        eprintln!("invalid MP4 media fixture: {error:?}");
        group.finish();
        return;
    }
    group.throughput(Throughput::Bytes(mp4.len() as u64));
    group.bench_function("poster/mp4_h264_thumbnail", |b| {
        b.iter(|| {
            black_box(
                decode_mp4_h264_thumbnail(black_box(mp4.to_vec()), 128, 128)
                    .map(|frame| frame.pixels.len())
                    .is_ok(),
            );
        });
    });
    group.finish();
}
