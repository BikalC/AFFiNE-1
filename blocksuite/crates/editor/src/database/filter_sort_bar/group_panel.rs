//! Full `Group` settings panel (`0.27.5` `core/group-by/setting.ts` `GroupSetting` +
//! `buildGroupSettingItems`), including `Group By`, date-column `Date by` / `Start week on` /
//! `Sort` submenus, `Hide empty groups`, `Groups` (`Hide All` / `Show All`, reorder, eye hide),
//! and Table-only `Remove Grouping`.

use std::collections::BTreeMap;

use blocksuite_playground_doc::read::{
    DatabaseColumn, DatabaseData, DatabaseGroupBy, DatabaseView, DatabaseViewMode,
};
use ui::Direction;
use ui_tokens::icons;

use crate::{
    block_flow::{FlowRect, InlineAlign, InlineStyle},
    database::{
        DatabaseAuthoringHit, DatabaseAuthoringHitKind as Hit, DatabasePrim, DatabaseViewAction,
        GroupLabel, column_icon_name, format::resolve_tag_color, resolve_effective_group_by,
        resolve_grouped_view_buckets,
    },
    i18n::{Key, Locale},
    theme::{FONT_SANS, IconPaint, TYPOGRAPHY},
};

use super::DbRenderCtx;

const PANEL_W: f32 = 264.0;
const PANEL_MAX_H: f32 = 360.0;
const MIN_PANEL_H: f32 = HEADER_H + ROW_H + BOTTOM_PAD;
pub(super) const SUBMENU_W: f32 = 160.0;
pub(super) const ROW_H: f32 = 28.0;
const DIVIDER_H: f32 = 9.0;
const HEADER_H: f32 = 30.0;
const BOTTOM_PAD: f32 = 6.0;

/// Clamps `GroupSettings` panel height to fit inside `viewport_h` with `margin` on top and bottom.
pub(in crate::database) fn clamp_group_settings_height(
    measured_h: f32,
    viewport_h: f32,
    margin: f32,
) -> f32 {
    measured_h.min((viewport_h - 2.0 * margin).max(MIN_PANEL_H))
}

/// Active floating submenu opened from a date-column row in the `Group` settings panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GroupSettingSubmenu {
    DateBy,
    StartWeekOn,
    Sort,
}

impl GroupSettingSubmenu {
    pub(crate) fn snapshot_segment(self) -> &'static str {
        match self {
            Self::DateBy => "date_by_menu",
            Self::StartWeekOn => "start_week_menu",
            Self::Sort => "sort_menu",
        }
    }

    pub(crate) fn snapshot_key(self) -> &'static str {
        match self {
            Self::DateBy => "date_by",
            Self::StartWeekOn => "start_week",
            Self::Sort => "sort",
        }
    }
}

pub(crate) fn is_date_group_column(col: &DatabaseColumn) -> bool {
    col.column_type == "date"
}

pub(crate) fn effective_hide_empty(group_by: &DatabaseGroupBy, col: &DatabaseColumn) -> bool {
    let default_hide_empty = !matches!(col.column_type.as_str(), "select" | "multi-select");
    group_by.hide_empty.unwrap_or(default_hide_empty)
}

fn date_mode_label(mode: &str, locale: Locale) -> &'static str {
    match mode {
        "date-day" => Key::EditorDatabaseGroupSettingsDateDay.t(locale),
        "date-week-mon" | "date-week-sun" => Key::EditorDatabaseGroupSettingsDateWeek.t(locale),
        "date-month" => Key::EditorDatabaseGroupSettingsDateMonth.t(locale),
        "date-year" => Key::EditorDatabaseGroupSettingsDateYear.t(locale),
        _ => Key::EditorDatabaseGroupSettingsDateRelative.t(locale),
    }
}

/// Ordered group entries `(key, label, color, hidden)` for the `Groups` section of `GroupSetting`.
pub(crate) fn resolve_setting_groups(
    view: &DatabaseView,
    data: &DatabaseData,
    now_ms: i64,
    offset_at_ms: &dyn Fn(i64) -> i32,
    page_titles: &BTreeMap<String, String>,
) -> Vec<(String, GroupLabel, Option<String>, bool)> {
    let Some((_, _, full_buckets)) =
        resolve_grouped_view_buckets(view, data, now_ms, offset_at_ms, page_titles)
    else {
        return Vec::new();
    };
    full_buckets
        .into_iter()
        .map(|bucket| {
            let hidden = view
                .group_properties
                .iter()
                .find(|gp| gp.key == bucket.key)
                .is_some_and(|gp| gp.hide);
            (bucket.key, bucket.label, bucket.color, hidden)
        })
        .collect()
}

fn content_height(data: &DatabaseData, view: &DatabaseView, group_count: usize) -> f32 {
    let Some(group_by) = resolve_effective_group_by(view, data) else {
        return HEADER_H + ROW_H + BOTTOM_PAD;
    };
    let is_date = data
        .columns
        .iter()
        .find(|c| c.id == group_by.column_id)
        .is_some_and(is_date_group_column);
    let mut h = HEADER_H;
    // Group By row
    h += ROW_H;
    if is_date {
        // Date by
        h += DIVIDER_H + ROW_H;
        // Start week on (only for date-week-*)
        if group_by.name.starts_with("date-week") {
            h += DIVIDER_H + ROW_H;
        }
        // Sort
        h += DIVIDER_H + ROW_H;
    }
    // Hide empty groups
    h += DIVIDER_H + ROW_H;
    // Groups header + rows
    h += DIVIDER_H + ROW_H + group_count as f32 * ROW_H;
    // Remove grouping (Table only)
    if view.mode == DatabaseViewMode::Table {
        h += DIVIDER_H + ROW_H;
    }
    h + BOTTOM_PAD
}

pub(super) fn measure_group_settings_size(
    ctx: &DbRenderCtx<'_>,
    view: &DatabaseView,
) -> (f32, f32) {
    let groups = resolve_setting_groups(
        view,
        ctx.data,
        ctx.now_ms,
        ctx.offset_at_ms,
        ctx.page_titles,
    );
    let h = content_height(ctx.data, view, groups.len()).min(PANEL_MAX_H);
    (PANEL_W, h)
}

pub(super) fn group_settings_scroll_limit(
    data: &DatabaseData,
    view: &DatabaseView,
    clock_ms: i64,
    panel_height: f32,
) -> f32 {
    let empty_titles = BTreeMap::new();
    let groups = resolve_setting_groups(view, data, clock_ms, &|_| 0, &empty_titles);
    (content_height(data, view, groups.len()) - panel_height).max(0.0)
}

pub(super) fn render_group_settings_at(
    ctx: &DbRenderCtx<'_>,
    view: &DatabaseView,
    rect: FlowRect,
    prims: &mut Vec<DatabasePrim>,
    hits: &mut Vec<DatabaseAuthoringHit>,
) {
    prims.push(DatabasePrim::Quad {
        rect,
        fill: Some(ctx.palette.panel),
        border: Some(ctx.palette.border),
        radius: 8.0,
        dashed: false,
    });
    let rtl = ctx.direction == Direction::Rtl;
    let title_style = InlineStyle::new(
        FONT_SANS,
        TYPOGRAPHY.font_xs_px + 1.0,
        500.0,
        ctx.palette.text_primary,
    );
    let back = ctx.ui_state.authoring.toolbar_from_settings;
    if back {
        let bx = if rtl {
            rect.right() - 30.0
        } else {
            rect.x + 6.0
        };
        let back_icon = if rtl {
            &icons::ARROW_RIGHT_SMALL
        } else {
            &icons::ARROW_LEFT_SMALL
        };
        prims.push(DatabasePrim::Icon {
            rect: FlowRect::new(bx + 4.0, rect.y + 8.0, 16.0, 16.0),
            icon: IconPaint::from_def(back_icon),
            color: ctx.palette.icon,
        });
        hits.push(DatabaseAuthoringHit {
            rect: FlowRect::new(bx, rect.y + 4.0, 24.0, 24.0),
            kind: Hit::View(DatabaseViewAction::ToggleViewOptions),
            scrolls_x: false,
        });
    }
    let title_x = if back && !rtl {
        rect.x + 32.0
    } else {
        rect.x + 12.0
    };
    prims.push(ctx.single_line_clipped(
        Key::EditorDatabaseViewSettingsGroup.t(ctx.locale),
        title_style.clone(),
        title_x,
        rect.y + 4.0,
        rect.w - 44.0,
        24.0,
        if rtl {
            InlineAlign::Right
        } else {
            InlineAlign::Left
        },
    ));

    let Some(group_by) = resolve_effective_group_by(view, ctx.data) else {
        return;
    };
    let Some(col) = ctx.data.columns.iter().find(|c| c.id == group_by.column_id) else {
        return;
    };
    let groups = resolve_setting_groups(
        view,
        ctx.data,
        ctx.now_ms,
        ctx.offset_at_ms,
        ctx.page_titles,
    );
    let top = rect.y + HEADER_H;
    let bottom = rect.bottom() - BOTTOM_PAD;
    let max_scroll = (content_height(ctx.data, view, groups.len()) - rect.h).max(0.0);
    let scroll = ctx
        .ui_state
        .authoring
        .toolbar_scroll_y
        .clamp(0.0, max_scroll);
    let mut y = top - scroll;
    let row_x = rect.x + 8.0;
    let row_w = rect.w - 16.0;
    let chevron = if rtl {
        &icons::ARROW_LEFT_SMALL
    } else {
        &icons::ARROW_RIGHT_SMALL
    };

    let push_divider = |y: &mut f32, prims: &mut Vec<DatabasePrim>| {
        let dy = *y + 4.0;
        if dy >= top && dy <= bottom {
            prims.push(DbRenderCtx::hairline(
                FlowRect::new(row_x, dy, row_w, 1.0),
                ctx.palette.border,
            ));
        }
        *y += DIVIDER_H;
    };

    let push_row_bg = |r: FlowRect, clip: FlowRect, danger: bool, prims: &mut Vec<DatabasePrim>| {
        let (bg, icon_color, ink) = ctx.menu_item_colors(r, danger);
        if let Some(fill) = bg {
            prims.push(DatabasePrim::Quad {
                rect: clip,
                fill: Some(fill),
                border: None,
                radius: 4.0,
                dashed: false,
            });
        }
        (icon_color, ink)
    };

    let push_nav_row = |y: &mut f32,
                        label: &str,
                        detail: &str,
                        detail_icon: Option<IconPaint>,
                        kind: Hit,
                        prims: &mut Vec<DatabasePrim>,
                        hits: &mut Vec<DatabaseAuthoringHit>| {
        let r = FlowRect::new(row_x, *y, row_w, ROW_H);
        *y += ROW_H;
        if r.bottom() <= top || r.y >= bottom {
            return;
        }
        let clip = FlowRect::new(
            r.x,
            r.y.max(top),
            r.w,
            r.bottom().min(bottom) - r.y.max(top),
        );
        let (_, ink) = push_row_bg(r, clip, false, prims);
        let label_style = InlineStyle::new(FONT_SANS, TYPOGRAPHY.font_xs_px + 1.0, 400.0, ink);
        let detail_style = InlineStyle::new(
            FONT_SANS,
            TYPOGRAPHY.font_xs_px + 1.0,
            400.0,
            ctx.palette.text_secondary,
        );
        let (chev_x, label_x, detail_x, detail_icon_x) = if rtl {
            (r.x + 2.0, r.x + r.w * 0.45, r.x + 22.0, r.x + 22.0)
        } else {
            (
                r.right() - 18.0,
                r.x + 4.0,
                r.x + r.w * 0.42,
                r.right() - 18.0,
            )
        };
        if r.y + 6.0 >= top && r.y + 22.0 <= bottom {
            prims.push(DatabasePrim::Icon {
                rect: FlowRect::new(chev_x, r.y + 6.0, 16.0, 16.0),
                icon: IconPaint::from_def(chevron),
                color: ctx.palette.icon,
            });
        }
        let (_, l_lay) = ctx.truncate_text(label, label_style, (r.w * 0.46).max(1.0), ROW_H);
        let lx = if rtl {
            (r.right() - 4.0 - l_lay.content_width()).max(label_x)
        } else {
            label_x
        };
        prims.push(DatabasePrim::Text {
            x: lx,
            y: r.y,
            layout: l_lay,
            clip: Some(clip),
        });
        let (_, d_lay) =
            ctx.truncate_text(detail, detail_style, (r.w * 0.50 - 22.0).max(1.0), ROW_H);
        let d_w = d_lay.content_width();
        let dx = if rtl {
            detail_x + if detail_icon.is_some() { 20.0 } else { 0.0 }
        } else {
            (r.right() - 22.0 - d_w).max(detail_x)
        };
        if let Some(icon) = detail_icon
            && r.y + 6.0 >= top
            && r.y + 22.0 <= bottom
        {
            let ix = if rtl {
                detail_icon_x
            } else {
                (dx - 20.0).max(r.x + r.w * 0.36)
            };
            prims.push(DatabasePrim::Icon {
                rect: FlowRect::new(ix, r.y + 6.0, 16.0, 16.0),
                icon,
                color: ctx.palette.icon,
            });
        }
        prims.push(DatabasePrim::Text {
            x: dx,
            y: r.y,
            layout: d_lay,
            clip: Some(clip),
        });
        hits.push(DatabaseAuthoringHit {
            rect: clip,
            kind,
            scrolls_x: false,
        });
    };

    // 1. Group By row
    push_nav_row(
        &mut y,
        Key::EditorDatabaseGroupBy.t(ctx.locale),
        &col.name,
        Some(IconPaint::named(column_icon_name(&col.column_type))),
        Hit::View(DatabaseViewAction::OpenGroupSelect),
        prims,
        hits,
    );

    // 2. Date-column controls (`Date by`, optional `Start week on`, `Sort`)
    if is_date_group_column(col) {
        push_divider(&mut y, prims);
        push_nav_row(
            &mut y,
            Key::EditorDatabaseGroupSettingsDateBy.t(ctx.locale),
            date_mode_label(&group_by.name, ctx.locale),
            None,
            Hit::View(DatabaseViewAction::ToggleGroupSubmenu {
                submenu: GroupSettingSubmenu::DateBy,
            }),
            prims,
            hits,
        );
        if group_by.name.starts_with("date-week") {
            push_divider(&mut y, prims);
            let week_label = if group_by.name == "date-week-mon" {
                Key::EditorDatabaseGroupSettingsMonday.t(ctx.locale)
            } else {
                Key::EditorDatabaseGroupSettingsSunday.t(ctx.locale)
            };
            push_nav_row(
                &mut y,
                Key::EditorDatabaseGroupSettingsStartWeekOn.t(ctx.locale),
                week_label,
                None,
                Hit::View(DatabaseViewAction::ToggleGroupSubmenu {
                    submenu: GroupSettingSubmenu::StartWeekOn,
                }),
                prims,
                hits,
            );
        }
        push_divider(&mut y, prims);
        let sort_label = if group_by.sort.as_deref() == Some("desc") {
            Key::EditorDatabaseGroupSettingsNewestFirst.t(ctx.locale)
        } else {
            Key::EditorDatabaseGroupSettingsOldestFirst.t(ctx.locale)
        };
        push_nav_row(
            &mut y,
            Key::EditorCommonSort.t(ctx.locale),
            sort_label,
            None,
            Hit::View(DatabaseViewAction::ToggleGroupSubmenu {
                submenu: GroupSettingSubmenu::Sort,
            }),
            prims,
            hits,
        );
    }

    // 3. Hide empty groups toggle
    push_divider(&mut y, prims);
    {
        let r = FlowRect::new(row_x, y, row_w, ROW_H);
        y += ROW_H;
        if r.bottom() > top && r.y < bottom {
            let clip = FlowRect::new(
                r.x,
                r.y.max(top),
                r.w,
                r.bottom().min(bottom) - r.y.max(top),
            );
            let (_, ink) = push_row_bg(r, clip, false, prims);
            let style = InlineStyle::new(FONT_SANS, TYPOGRAPHY.font_xs_px + 1.0, 400.0, ink);
            let (_, lay) = ctx.truncate_text(
                Key::EditorDatabaseGroupSettingsHideEmpty.t(ctx.locale),
                style,
                (r.w - 40.0).max(1.0),
                ROW_H,
            );
            let hx = if rtl {
                (r.right() - 4.0 - lay.content_width()).max(r.x + 36.0)
            } else {
                r.x + 4.0
            };
            prims.push(DatabasePrim::Text {
                x: hx,
                y: r.y,
                layout: lay,
                clip: Some(clip),
            });
            if r.y + 6.0 >= top && r.y + 22.0 <= bottom {
                let on = effective_hide_empty(&group_by, col);
                let track_w = 28.0;
                let track_h = 16.0;
                let track_x = if rtl {
                    r.x + 4.0
                } else {
                    r.right() - track_w - 4.0
                };
                let track_y = r.y + (ROW_H - track_h) * 0.5;
                let track_fill = if on {
                    ctx.palette.brand
                } else {
                    ctx.theme
                        .css_var("--affine-v2-switch-background-inactive")
                        .unwrap_or(ctx.palette.border)
                };
                prims.push(DatabasePrim::Quad {
                    rect: FlowRect::new(track_x, track_y, track_w, track_h),
                    fill: Some(track_fill),
                    border: None,
                    radius: track_h * 0.5,
                    dashed: false,
                });
                let knob = 12.0;
                let knob_x = if on != rtl {
                    track_x + track_w - knob - 2.0
                } else {
                    track_x + 2.0
                };
                prims.push(DatabasePrim::Quad {
                    rect: FlowRect::new(knob_x, track_y + 2.0, knob, knob),
                    fill: Some(ui::white()),
                    border: None,
                    radius: knob * 0.5,
                    dashed: false,
                });
            }
            hits.push(DatabaseAuthoringHit {
                rect: clip,
                kind: Hit::View(DatabaseViewAction::ToggleGroupHideEmpty),
                scrolls_x: false,
            });
        }
    }

    // 4. Groups header (`Groups` + `Hide All` / `Show All`)
    push_divider(&mut y, prims);
    {
        let r = FlowRect::new(row_x, y, row_w, ROW_H);
        y += ROW_H;
        if r.bottom() > top && r.y < bottom {
            let is_all_shown = groups.iter().all(|(_, _, _, hidden)| !hidden);
            let y1 = r.y.max(top);
            let h = r.bottom().min(bottom) - y1;
            let bulk_rect = FlowRect::new(if rtl { r.x } else { r.right() - 72.0 }, y1, 72.0, h);
            prims.push(ctx.single_line_clipped(
                Key::EditorDatabaseGroupSettingsGroups.t(ctx.locale),
                InlineStyle::new(
                    FONT_SANS,
                    TYPOGRAPHY.font_xs_px,
                    500.0,
                    ctx.palette.text_secondary,
                ),
                if rtl { r.x + 76.0 } else { r.x + 4.0 },
                r.y,
                (r.w - 80.0).max(1.0),
                ROW_H,
                if rtl {
                    InlineAlign::Right
                } else {
                    InlineAlign::Left
                },
            ));
            if !groups.is_empty() {
                let bulk_key = if is_all_shown {
                    Key::EditorDatabaseHideAll
                } else {
                    Key::EditorDatabaseShowAll
                };
                prims.push(ctx.single_line_clipped(
                    bulk_key.t(ctx.locale),
                    InlineStyle::new(FONT_SANS, TYPOGRAPHY.font_xs_px, 500.0, ctx.palette.brand),
                    bulk_rect.x,
                    r.y,
                    bulk_rect.w,
                    ROW_H,
                    if rtl {
                        InlineAlign::Left
                    } else {
                        InlineAlign::Right
                    },
                ));
                hits.push(DatabaseAuthoringHit {
                    rect: bulk_rect,
                    kind: Hit::View(DatabaseViewAction::SetAllGroupsHidden {
                        hidden: is_all_shown,
                    }),
                    scrolls_x: false,
                });
            }
        }
    }

    // 5. Individual group rows (label + optional tag pill + up/down reorder + eye visibility toggle)
    let group_len = groups.len();
    for (idx, (g_key, g_label, g_color, hidden)) in groups.into_iter().enumerate() {
        let r = FlowRect::new(row_x, y, row_w, ROW_H);
        y += ROW_H;
        if r.bottom() <= top || r.y >= bottom {
            continue;
        }
        let y1 = r.y.max(top);
        let y2 = r.bottom().min(bottom);
        let eye_x = if rtl { r.x } else { r.right() - 26.0 };
        let down_x = if rtl { r.x + 26.0 } else { r.right() - 52.0 };
        let up_x = if rtl { r.x + 52.0 } else { r.right() - 78.0 };

        let mut push_icon_btn = |ix: f32, icon: IconPaint, kind: Hit| {
            let img = FlowRect::new(ix + 5.0, r.y + 6.0, 16.0, 16.0);
            if img.y >= top && img.bottom() <= bottom {
                prims.push(DatabasePrim::Icon {
                    rect: img,
                    icon,
                    color: ctx.palette.icon,
                });
                hits.push(DatabaseAuthoringHit {
                    rect: FlowRect::new(ix, y1, 26.0, y2 - y1),
                    kind,
                    scrolls_x: false,
                });
            }
        };

        push_icon_btn(
            eye_x,
            IconPaint::from_def(if hidden {
                &icons::INVISIBLE
            } else {
                &icons::VIEW
            }),
            Hit::View(DatabaseViewAction::SetGroupHidden {
                group_key: g_key.clone(),
                hidden: !hidden,
            }),
        );
        if let Some(prev) = idx.checked_sub(1) {
            push_icon_btn(
                up_x,
                IconPaint::from_def(&icons::ARROW_UP_SMALL),
                Hit::View(DatabaseViewAction::ReorderGroup {
                    group_key: g_key.clone(),
                    to_index: prev,
                }),
            );
        }
        if idx + 1 < group_len {
            push_icon_btn(
                down_x,
                IconPaint::from_def(&icons::ARROW_DOWN_SMALL),
                Hit::View(DatabaseViewAction::ReorderGroup {
                    group_key: g_key.clone(),
                    to_index: idx + 1,
                }),
            );
        }

        let text_x = if rtl { r.x + 80.0 } else { r.x + 4.0 };
        let text_w = (r.w - 84.0).max(1.0);
        let g_text = g_label.text(ctx.locale);
        if let Some(color_var) = g_color.as_deref()
            && r.y + 4.0 >= top
            && r.bottom() - 4.0 <= bottom
        {
            let (fill, pill_ink) = resolve_tag_color(color_var, ctx.theme);
            let ink = if hidden {
                ctx.palette.text_secondary
            } else {
                pill_ink
            };
            let label_style = InlineStyle::new(FONT_SANS, TYPOGRAPHY.font_xs_px + 1.0, 400.0, ink);
            let (_, lay) = ctx.truncate_text(&g_text, label_style, (text_w - 12.0).max(1.0), ROW_H);
            let pill_w = (lay.content_width() + 12.0).min(text_w);
            let pill_x = if rtl {
                text_x + text_w - pill_w
            } else {
                text_x
            };
            prims.push(DatabasePrim::Quad {
                rect: FlowRect::new(pill_x, r.y + 4.0, pill_w, ROW_H - 8.0),
                fill: Some(fill),
                border: None,
                radius: 4.0,
                dashed: false,
            });
            prims.push(DatabasePrim::Text {
                x: pill_x + 6.0,
                y: r.y,
                layout: lay,
                clip: Some(FlowRect::new(pill_x, y1, pill_w, y2 - y1)),
            });
        } else {
            let ink = if hidden {
                ctx.palette.text_secondary
            } else {
                ctx.palette.text_primary
            };
            let label_style = InlineStyle::new(FONT_SANS, TYPOGRAPHY.font_xs_px + 1.0, 400.0, ink);
            let (_, lay) = ctx.truncate_text(&g_text, label_style, text_w, ROW_H);
            prims.push(DatabasePrim::Text {
                x: text_x,
                y: r.y,
                layout: lay,
                clip: Some(FlowRect::new(text_x, y1, text_w, y2 - y1)),
            });
        }
    }

    // 6. Remove grouping (Table only, matching `0.27.5` `setting.ts:563`)
    if view.mode == DatabaseViewMode::Table {
        push_divider(&mut y, prims);
        let r = FlowRect::new(row_x, y, row_w, ROW_H);
        if r.bottom() > top && r.y < bottom {
            let clip = FlowRect::new(
                r.x,
                r.y.max(top),
                r.w,
                r.bottom().min(bottom) - r.y.max(top),
            );
            let (icon_color, ink) = push_row_bg(r, clip, true, prims);
            if r.y + 6.0 >= top && r.y + 22.0 <= bottom {
                let ix = if rtl { r.right() - 20.0 } else { r.x + 4.0 };
                prims.push(DatabasePrim::Icon {
                    rect: FlowRect::new(ix, r.y + 6.0, 16.0, 16.0),
                    icon: IconPaint::from_def(&icons::DELETE),
                    color: icon_color,
                });
            }
            let style = InlineStyle::new(FONT_SANS, TYPOGRAPHY.font_xs_px + 1.0, 500.0, ink);
            let (_, lay) = ctx.truncate_text(
                Key::EditorDatabaseRemoveGrouping.t(ctx.locale),
                style,
                (r.w - 30.0).max(1.0),
                ROW_H,
            );
            let rx = if rtl {
                (r.right() - 26.0 - lay.content_width()).max(r.x + 4.0)
            } else {
                r.x + 26.0
            };
            prims.push(DatabasePrim::Text {
                x: rx,
                y: r.y,
                layout: lay,
                clip: Some(clip),
            });
            hits.push(DatabaseAuthoringHit {
                rect: clip,
                kind: Hit::ToolbarSetGroupBy { column_id: None },
                scrolls_x: false,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use blocksuite_playground_doc::{
        read::BlockContent,
        schema::{BlockSpec, DatabaseColumnSpec, DatabaseSpec, DatabaseViewSpec},
        session::PageDocSession,
    };
    use serde_json::json;

    use crate::database::{
        ActiveToolbarPanel, DatabaseAuthoringHit, DatabaseAuthoringHitKind as Hit,
        DatabaseFlowState, DatabaseViewAction, handle_authoring_hit,
    };

    use super::*;

    fn seed_grouped_db() -> PageDocSession {
        let mut page = PageDocSession::new("page-gs", 1).unwrap();
        page.add_block(
            "p1",
            BlockSpec::Page { title: "GS".into() },
            None,
            None,
            100,
        )
        .unwrap();
        page.add_block("n1", BlockSpec::Note { xywh: None }, Some("p1"), None, 100)
            .unwrap();
        page.add_block(
            "db1",
            BlockSpec::Database(DatabaseSpec {
                title: "Tasks".into(),
                columns: vec![
                    DatabaseColumnSpec {
                        id: "title".into(),
                        column_type: "title".into(),
                        name: "Title".into(),
                        data: json!({}),
                    },
                    DatabaseColumnSpec {
                        id: "status".into(),
                        column_type: "select".into(),
                        name: "Status".into(),
                        data: json!({
                            "options": [
                                {"id": "todo", "value": "Todo", "color": "var(--affine-tag-blue)"},
                                {"id": "doing", "value": "Doing", "color": "var(--affine-tag-yellow)"},
                                {"id": "done", "value": "Done", "color": "var(--affine-tag-green)"}
                            ]
                        }),
                    },
                    DatabaseColumnSpec {
                        id: "due".into(),
                        column_type: "date".into(),
                        name: "Due".into(),
                        data: json!({}),
                    },
                ],
                views: vec![
                    DatabaseViewSpec {
                        id: "v-kanban".into(),
                        name: "Kanban".into(),
                        mode: "kanban".into(),
                        raw: json!({
                            "id": "v-kanban",
                            "name": "Kanban",
                            "mode": "kanban",
                            "columns": [],
                            "groupBy": {"type": "groupBy", "columnId": "status", "name": "select", "hideEmpty": false},
                            "groupProperties": []
                        }),
                    },
                    DatabaseViewSpec {
                        id: "v-table".into(),
                        name: "Table".into(),
                        mode: "table".into(),
                        raw: json!({
                            "id": "v-table",
                            "name": "Table",
                            "mode": "table",
                            "columns": []
                        }),
                    },
                ],
                cells: BTreeMap::new(),
            }),
            Some("n1"),
            None,
            100,
        )
        .unwrap();
        page
    }

    fn db_data(page: &PageDocSession) -> DatabaseData {
        let snap = page.read_page_snapshot().unwrap();
        match &snap.block("db1").unwrap().content {
            BlockContent::Database(d) => d.clone(),
            _ => panic!("expected database"),
        }
    }

    fn dispatch(
        page: &mut PageDocSession,
        flow: &mut DatabaseFlowState,
        kind: Hit,
        now_ms: u64,
    ) -> bool {
        let data = db_data(page);
        let hit = DatabaseAuthoringHit {
            rect: FlowRect::new(0.0, 0.0, 10.0, 10.0),
            kind,
            scrolls_x: false,
        };
        handle_authoring_hit(page, flow, "db1", &data, &hit, &|_| 0, now_ms)
            .unwrap()
            .doc_mutated
    }

    #[test]
    fn group_settings_routing_date_options_visibility_and_reorder() {
        let mut page = seed_grouped_db();
        let mut flow = DatabaseFlowState::default();

        // 1. Grouped Kanban: ToolbarToggleGroupBy opens GroupSettings (not GroupBy).
        dispatch(&mut page, &mut flow, Hit::ToolbarToggleGroupBy, 200);
        assert_eq!(
            flow.state_for("db1").authoring.toolbar_panel,
            Some(ActiveToolbarPanel::GroupSettings)
        );

        // 2. GroupSettings -> OpenGroupSelect -> BackToGroupSettings round-trip.
        dispatch(
            &mut page,
            &mut flow,
            Hit::View(DatabaseViewAction::OpenGroupSelect),
            210,
        );
        assert_eq!(
            flow.state_for("db1").authoring.toolbar_panel,
            Some(ActiveToolbarPanel::GroupBy)
        );
        assert!(flow.state_for("db1").authoring.group_by_from_settings_page);
        dispatch(
            &mut page,
            &mut flow,
            Hit::View(DatabaseViewAction::BackToGroupSettings),
            220,
        );
        assert_eq!(
            flow.state_for("db1").authoring.toolbar_panel,
            Some(ActiveToolbarPanel::GroupSettings)
        );

        // 3. Hide empty groups, single group hide, bulk Hide All / Show All, and reorder.
        assert!(dispatch(
            &mut page,
            &mut flow,
            Hit::View(DatabaseViewAction::ToggleGroupHideEmpty),
            230,
        ));
        assert_eq!(
            db_data(&page).views[0]
                .group_by
                .as_ref()
                .unwrap()
                .hide_empty,
            Some(true)
        );

        assert!(dispatch(
            &mut page,
            &mut flow,
            Hit::View(DatabaseViewAction::SetGroupHidden {
                group_key: "todo".into(),
                hidden: true,
            }),
            240,
        ));
        assert!(
            db_data(&page).views[0]
                .group_properties
                .iter()
                .find(|g| g.key == "todo")
                .unwrap()
                .hide
        );

        assert!(dispatch(
            &mut page,
            &mut flow,
            Hit::View(DatabaseViewAction::SetAllGroupsHidden { hidden: false }),
            250,
        ));
        assert!(
            db_data(&page).views[0]
                .group_properties
                .iter()
                .all(|g| !g.hide)
        );

        assert!(dispatch(
            &mut page,
            &mut flow,
            Hit::View(DatabaseViewAction::ReorderGroup {
                group_key: "done".into(),
                to_index: 0,
            }),
            260,
        ));
        assert_eq!(db_data(&page).views[0].group_properties[0].key, "done");

        // 4. Ungrouped Table: ToolbarToggleGroupBy opens GroupBy directly.
        flow.set_active_view("db1", "v-table");
        flow.authoring_mut("db1").dismiss_popovers();
        dispatch(&mut page, &mut flow, Hit::ToolbarToggleGroupBy, 300);
        assert_eq!(
            flow.state_for("db1").authoring.toolbar_panel,
            Some(ActiveToolbarPanel::GroupBy)
        );

        // 5. Group Table by Date -> opens GroupSettings; test Date by / Week / Sort wire values.
        flow.authoring_mut("db1").toolbar_from_settings = true;
        assert!(dispatch(
            &mut page,
            &mut flow,
            Hit::ToolbarSetGroupBy {
                column_id: Some("due".into()),
            },
            310,
        ));
        assert_eq!(
            flow.state_for("db1").authoring.toolbar_panel,
            Some(ActiveToolbarPanel::GroupSettings)
        );
        assert!(dispatch(
            &mut page,
            &mut flow,
            Hit::View(DatabaseViewAction::SetGroupDateMode {
                mode: "date-week-mon".into(),
            }),
            320,
        ));
        assert_eq!(
            db_data(&page).views[1].group_by.as_ref().unwrap().name,
            "date-week-mon"
        );
        assert!(dispatch(
            &mut page,
            &mut flow,
            Hit::View(DatabaseViewAction::SetGroupDateSort { ascending: false }),
            330,
        ));
        assert_eq!(
            db_data(&page).views[1]
                .group_by
                .as_ref()
                .unwrap()
                .sort
                .as_deref(),
            Some("desc")
        );

        // 6. Table Remove Grouping clears group_by.
        assert!(dispatch(
            &mut page,
            &mut flow,
            Hit::ToolbarSetGroupBy { column_id: None },
            340,
        ));
        assert!(db_data(&page).views[1].group_by.is_none());
    }

    #[test]
    fn group_settings_clamps_to_short_360px_viewport_margin() {
        let viewport = FlowRect::new(0.0, 0.0, 800.0, 360.0);
        let anchor = FlowRect::new(500.0, 60.0, 28.0, 24.0);
        let margin = 16.0;
        let clamped_h = clamp_group_settings_height(PANEL_MAX_H, viewport.h, margin);
        let placed = crate::overlays::place_popover(
            anchor,
            (PANEL_W, clamped_h),
            viewport,
            crate::overlays::Placement::BelowStart,
            4.0,
            margin,
        );
        assert!(
            placed.rect.y >= viewport.y + margin - 0.01,
            "top {:?} must respect margin",
            placed.rect
        );
        assert!(
            placed.rect.bottom() <= viewport.bottom() - margin + 0.01,
            "bottom {:?} must stay within 360px viewport margin",
            placed.rect
        );
    }
}
