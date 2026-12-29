//! Floating date-column submenus (`Date by`, `Start week on`, `Sort`) of the `Group` settings
//! panel (`0.27.5` `core/group-by/setting.ts`).

use blocksuite_playground_doc::read::DatabaseView;
use ui::Direction;
use ui_tokens::icons;

use crate::{
    block_flow::{FlowRect, InlineStyle},
    database::{
        DatabaseAuthoringHit, DatabaseAuthoringHitKind as Hit, DatabasePrim, DatabaseViewAction,
        resolve_effective_group_by,
    },
    i18n::Key,
    theme::{FONT_SANS, IconPaint, TYPOGRAPHY},
};

use super::{
    DbRenderCtx,
    group_panel::{GroupSettingSubmenu, ROW_H, SUBMENU_W, is_date_group_column},
};

pub(super) fn measure_group_submenu_size(
    ctx: &DbRenderCtx<'_>,
    view: &DatabaseView,
) -> Option<(f32, f32)> {
    let sub = ctx.ui_state.authoring.group_submenu?;
    let group_by = resolve_effective_group_by(view, ctx.data)?;
    let col = ctx
        .data
        .columns
        .iter()
        .find(|c| c.id == group_by.column_id)?;
    if !is_date_group_column(col) {
        return None;
    }
    let rows = match sub {
        GroupSettingSubmenu::DateBy => 5,
        GroupSettingSubmenu::StartWeekOn => {
            if !group_by.name.starts_with("date-week") {
                return None;
            }
            2
        }
        GroupSettingSubmenu::Sort => 2,
    };
    Some((SUBMENU_W, 12.0 + rows as f32 * ROW_H))
}

pub(super) fn render_group_submenu_at(
    ctx: &DbRenderCtx<'_>,
    view: &DatabaseView,
    rect: FlowRect,
    prims: &mut Vec<DatabasePrim>,
    hits: &mut Vec<DatabaseAuthoringHit>,
) {
    let Some(sub) = ctx.ui_state.authoring.group_submenu else {
        return;
    };
    let Some(group_by) = resolve_effective_group_by(view, ctx.data) else {
        return;
    };
    prims.push(DatabasePrim::Quad {
        rect,
        fill: Some(ctx.palette.panel),
        border: Some(ctx.palette.border),
        radius: 8.0,
        dashed: false,
    });
    let rtl = ctx.direction == Direction::Rtl;
    let items: Vec<(&'static str, bool, Hit)> = match sub {
        GroupSettingSubmenu::DateBy => {
            let week_key = if group_by.name == "date-week-mon" {
                "date-week-mon"
            } else {
                "date-week-sun"
            };
            [
                (
                    Key::EditorDatabaseGroupSettingsDateRelative,
                    "date-relative",
                ),
                (Key::EditorDatabaseGroupSettingsDateDay, "date-day"),
                (Key::EditorDatabaseGroupSettingsDateWeek, week_key),
                (Key::EditorDatabaseGroupSettingsDateMonth, "date-month"),
                (Key::EditorDatabaseGroupSettingsDateYear, "date-year"),
            ]
            .into_iter()
            .map(|(k, mode)| {
                let selected = if mode.starts_with("date-week") {
                    group_by.name.starts_with("date-week")
                } else {
                    group_by.name == mode
                };
                (
                    k.t(ctx.locale),
                    selected,
                    Hit::View(DatabaseViewAction::SetGroupDateMode {
                        mode: mode.to_string(),
                    }),
                )
            })
            .collect()
        }
        GroupSettingSubmenu::StartWeekOn => [
            (Key::EditorDatabaseGroupSettingsMonday, "date-week-mon"),
            (Key::EditorDatabaseGroupSettingsSunday, "date-week-sun"),
        ]
        .into_iter()
        .map(|(k, mode)| {
            (
                k.t(ctx.locale),
                group_by.name == mode,
                Hit::View(DatabaseViewAction::SetGroupDateMode {
                    mode: mode.to_string(),
                }),
            )
        })
        .collect(),
        GroupSettingSubmenu::Sort => {
            let asc = group_by.sort.as_deref() != Some("desc");
            vec![
                (
                    Key::EditorDatabaseGroupSettingsOldestFirst.t(ctx.locale),
                    asc,
                    Hit::View(DatabaseViewAction::SetGroupDateSort { ascending: true }),
                ),
                (
                    Key::EditorDatabaseGroupSettingsNewestFirst.t(ctx.locale),
                    !asc,
                    Hit::View(DatabaseViewAction::SetGroupDateSort { ascending: false }),
                ),
            ]
        }
    };
    for (idx, (label, selected, kind)) in items.into_iter().enumerate() {
        let r = FlowRect::new(
            rect.x + 6.0,
            rect.y + 6.0 + idx as f32 * ROW_H,
            rect.w - 12.0,
            ROW_H,
        );
        let (bg, _, ink) = ctx.menu_item_colors(r, false);
        if let Some(fill) = bg {
            prims.push(DatabasePrim::Quad {
                rect: r,
                fill: Some(fill),
                border: None,
                radius: 4.0,
                dashed: false,
            });
        }
        let text_color = if selected { ctx.palette.brand } else { ink };
        let style = InlineStyle::new(FONT_SANS, TYPOGRAPHY.font_xs_px + 1.0, 400.0, text_color);
        let (_, lay) = ctx.truncate_text(label, style, (r.w - 26.0).max(1.0), ROW_H);
        prims.push(DatabasePrim::Text {
            x: if rtl { r.x + 22.0 } else { r.x + 6.0 },
            y: r.y,
            layout: lay,
            clip: Some(r),
        });
        if selected {
            let cx = if rtl { r.x + 4.0 } else { r.right() - 20.0 };
            prims.push(DatabasePrim::Icon {
                rect: FlowRect::new(cx, r.y + 6.0, 16.0, 16.0),
                icon: IconPaint::from_def(&icons::DONE),
                color: ctx.palette.brand,
            });
        }
        hits.push(DatabaseAuthoringHit {
            rect: r,
            kind,
            scrolls_x: false,
        });
    }
}
