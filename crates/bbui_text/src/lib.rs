//! Public text API. Editing storage belongs to the internal ECS implementation.
pub use bbui_text_internal::{
    AnchorBias, BevyTextLayoutConfig, CaretAffinity, DocumentLink, EditorState, GlyphPlacement,
    ImeComposition, InvalidTextEdit, MonospaceMeasurer, TextAnchor, TextBounds, TextCaretPosition,
    TextDocument, TextEdit, TextLayout, TextMeasurer, TextPlugin, TextRange, TextRect,
    UI_DEFAULT_FONT_DATA, UI_DEFAULT_FONT_FAMILY, UI_MONO_FONT_DATA, UI_SYMBOL_FONT_DATA,
    UI_SYMBOL_FONT_FAMILY, UiCaption, UiClipboard, UiEmbeddedFontCatalog, UiExternalClipboard,
    UiFontAsset, UiFontAssetState, UiFontAssetStatus, UiFontFace, UiMultiline, UiReadOnly,
    UiSubmitOnEnter, UiTextLayout, UiTextRun, UiTextRuns, UiTextUndoFallback,
    barlow_condensed_medium, collect_text_widget_changes, expression, font_assets, format_float,
    formatting, layout, measure_text_intrinsics, process_text_events,
    register_barlow_condensed_medium, register_default_ui_font, register_embedded_ui_font,
    register_ui_font_face_if_used, resolve_text_font, sync_ui_font_assets, take_text_sync,
    ui_default_text_font, ui_layout, update_text_layouts, update_text_layouts_if_dirty,
};
