# LCARS visual coverage

[Console guide](../../crates/bbui_lcars/README.md) · [Reference board](README.md) · [Implementation boundaries](sharing.md)

The table inventories the public method names in the theme package. It includes model helpers and geometry measurements. The four palette convenience methods share names with their theme equivalents. The screenshots exercise the families listed here. They cannot prove that every state matches the photographed props.

| Family | Public methods | Visual evidence |
| --- | --- | --- |
| Dimensions | `new` `rail_width` `turn_height` `rule_thickness` `gap` `key_height` `extent` `divider_height` `minimum_divider_width` | [Two scales](geometry.png) |
| Structure | `elbow` `endcap` `tee` `rail` `plate` `divider` `readouts` `console` | [Layout](deck-wide-geometry.png) |
| Type and scope | `size` `scope` `label` `label_in` | [Science](deck-wide-science.png) |
| Palette and condition | `preset` `with_alert` | [Station transitions](stations.webp) |
| Navigation and commands | `station_button` `pill_button` `button_bank` `channel_key` `rail_key` | [Compact rail and channels](deck-compact-science.png) |
| Choice and adjustment | `tabs` `segmented_control` `radio_group` `slider` `range_slider` | [Controls](deck-wide-controls.png) |
| Editors | `text_input` `numeric_input` `dropdown` `keypad` | [Sensor archive](deck-wide-archive.png) |
| Collections | `table` `scrolling_list` | [Stacked archive](deck-compact-archive.png) |
| Information | `data_field` `numeric_grid` `status_indicator` `trailing_readout` | [Science detail](console.png) |
| Telemetry | `meter` `level_bars` `telemetry_chart` | [Power](deck-wide-telemetry.png) |
| Feedback | `alert_banner` `progress` `loading` | [Operations](deck-wide-operations.png) |
| Overlays | `dialog` `confirmation` `tooltip` `context_menu` | [Confirmation](confirmation.png) and [menu and tooltip triggers](deck-normal-operations.png) |
| Tree and navigation | `tree` `disclosure` `scrollbar` `pagination` | [Log](deck-normal-operations.png) |
| Live signals | `waveform` `spectrum` `scanner` `schematic` | [Scan](deck-wide-diagnostics.png) |
| Diagnostic sequence | `advance` `phase` `frame` `diagnostic_matrix` | [Full sweep](diagnostics.webp) |

## Frame comparison

| Stored reference | GPU capture | Review |
| --- | --- | --- |
| ![Voyager Flashback](frames/monitor-voy-flashback.jpg) | ![Compact science console](deck-compact-science.png) | The upper block of small readings sits above the paired rules. The compact elbow leaves room for all five lines. Voyager uses blue and lavender rails with a warm selection color. The monitor perspective limits exact color comparison. |
| ![DS9 The Collaborator](frames/monitor-ds913-status-thecollaborator.jpg) | ![Science station](deck-wide-science.png) | Rectangular keys share a left edge and narrow black gaps. The six banks use fixed digit widths. The DS9 Federation preset pairs yellow-green fields with blue readouts. The outer station selector and focus outline serve keyboard navigation. |
| ![DS9 Whispers](frames/monitor-ds913-keypad-whispers.jpg) | ![Archive](deck-wide-archive.png) | The photographed keypad is a separate physical surface. The accessible on-screen keypad, Enter and delete behavior are BBUI choices. |
| ![First Contact](frames/04-firstcontact.jpg) | ![Sensor diagnostics](deck-wide-diagnostics.png) | The small blue display groups signals between strips of status information. The film preset follows that grouping. The sweep, lock brackets, simulated wave and four diagnostic stages are original demonstration data and timing. |

The ON and OFF captions on channel keys and the station selection marker carry state independently of color. The current condensed face is a substitute. The stored frames do not establish animation speed, keyboard behavior or exact dimensions. See the [series and film source notes](across-series.md) for provenance.

## Verification

Run `python3 -B scripts/check_lcars.py` to compare this inventory against the source and check the linked images and loop timing. The GPU test exercises Tab, Shift+Tab, Enter and accessible names on the rail. It checks the active page after every change. The state regression test covers edits, selection and scroll retention across a resize and a palette change. Native screen reader output still needs manual review on the target platform.
