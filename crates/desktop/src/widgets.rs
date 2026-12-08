use eframe::egui::{self, Color32, Pos2, Response, Stroke, Vec2};
#[derive(Clone, Copy)]
pub enum Icon {
    Play,
    Pause,
    Save,
    Reset,
    Plus,
    Folder,
    FolderPlus,
    FilePlus,
    Close,
    Sidebar,
    Search,
    Graph,
    Expand,
    Settings,
    File,
    More,
    Flag,
    Clock,
}
pub fn draw(ui: &egui::Ui, rect: egui::Rect, icon: Icon, color: Color32) {
    let p = ui.painter();
    let s = Stroke::new(1.5f32, color);
    let at = |x: f32, y: f32| {
        Pos2::new(
            rect.min.x + x * rect.width() / 24.,
            rect.min.y + y * rect.height() / 24.,
        )
    };
    let line = |pts: &[(f32, f32)]| {
        p.add(egui::Shape::line(
            pts.iter().map(|(x, y)| at(*x, *y)).collect(),
            s,
        ));
    };
    match icon {
        Icon::Play => line(&[(7., 4.), (20., 12.), (7., 20.), (7., 4.)]),
        Icon::Pause => {
            line(&[(7., 4.), (7., 20.)]);
            line(&[(17., 4.), (17., 20.)]);
        }
        Icon::Plus => {
            line(&[(12., 5.), (12., 19.)]);
            line(&[(5., 12.), (19., 12.)]);
        }
        Icon::Save => {
            line(&[
                (4., 3.),
                (17., 3.),
                (21., 7.),
                (21., 21.),
                (3., 21.),
                (3., 3.),
                (4., 3.),
            ]);
            line(&[(7., 3.), (7., 10.), (17., 10.), (17., 3.)]);
            line(&[(7., 21.), (7., 15.), (17., 15.), (17., 21.)]);
        }
        Icon::Reset => {
            p.circle_stroke(at(12., 12.), rect.width() * 0.34, s);
            line(&[(4., 3.), (4., 9.), (10., 9.)]);
        }
        Icon::Folder => line(&[
            (3., 6.),
            (10., 6.),
            (12., 9.),
            (21., 9.),
            (21., 20.),
            (3., 20.),
            (3., 6.),
        ]),
        Icon::FolderPlus => {
            draw(ui, rect, Icon::Folder, color);
            line(&[(12., 11.), (12., 18.)]);
            line(&[(8.5, 14.5), (15.5, 14.5)]);
        }
        Icon::FilePlus => {
            draw(ui, rect, Icon::File, color);
            line(&[(12., 10.), (12., 18.)]);
            line(&[(8., 14.), (16., 14.)]);
        }
        Icon::Close => {
            line(&[(6., 6.), (18., 18.)]);
            line(&[(18., 6.), (6., 18.)]);
        }
        Icon::Sidebar => {
            line(&[(3., 4.), (21., 4.), (21., 20.), (3., 20.), (3., 4.)]);
            line(&[(9., 4.), (9., 20.)]);
        }
        Icon::Search => {
            p.circle_stroke(at(10., 10.), rect.width() * 0.27, s);
            line(&[(15., 15.), (21., 21.)]);
        }
        Icon::Graph => {
            line(&[(5., 5.), (12., 18.), (20., 7.), (5., 5.)]);
            for (x, y) in [(5., 5.), (12., 18.), (20., 7.)] {
                p.circle_filled(at(x, y), 2.5, color);
            }
        }
        Icon::Expand => {
            line(&[(4., 10.), (4., 4.), (10., 4.)]);
            line(&[(14., 20.), (20., 20.), (20., 14.)]);
            line(&[(4., 4.), (10., 10.)]);
            line(&[(20., 20.), (14., 14.)]);
        }
        Icon::Settings => {
            for (y, x) in [(5., 8.), (12., 16.), (19., 10.)] {
                line(&[(3., y), (21., y)]);
                p.circle_filled(at(x, y), 2.5, ui.visuals().panel_fill);
                p.circle_stroke(at(x, y), 2.5, s);
            }
        }
        Icon::More => {
            for x in [5., 12., 19.] {
                p.circle_filled(at(x, 12.), rect.width() / 14., color);
            }
        }
        Icon::Flag => {
            line(&[(5., 22.), (5., 3.)]);
            line(&[
                (5., 4.),
                (11., 2.5),
                (15., 5.),
                (20., 3.5),
                (20., 13.5),
                (15., 15.),
                (11., 12.5),
                (5., 14.),
            ]);
        }
        Icon::Clock => {
            p.circle_stroke(at(12., 12.), rect.width() * 0.4, s);
            line(&[(12., 7.), (12., 12.), (15.5, 14.)]);
        }
        Icon::File => line(&[
            (5., 3.),
            (15., 3.),
            (20., 8.),
            (20., 21.),
            (5., 21.),
            (5., 3.),
            (15., 3.),
            (15., 8.),
            (20., 8.),
        ]),
    }
}
pub fn icon_button(ui: &mut egui::Ui, icon: Icon, hint: &str) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(32.), egui::Sense::click());
    response
        .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), hint));
    if response.hovered() || response.has_focus() {
        ui.painter()
            .rect_filled(rect, 5., ui.visuals().faint_bg_color);
    }
    draw(ui, rect.shrink(8.), icon, ui.visuals().text_color());
    response.on_hover_text(hint)
}

/// An icon button that opens a menu, used for per-row actions.
pub fn more_menu<R>(
    ui: &mut egui::Ui,
    hint: &str,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> Option<R> {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(26.), egui::Sense::click());
    response
        .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), hint));
    let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&response));
    if response.hovered() || response.has_focus() || open {
        ui.painter()
            .rect_filled(rect, 5., ui.visuals().faint_bg_color);
    }
    draw(ui, rect.shrink(6.), Icon::More, ui.visuals().text_color());
    let response = response.on_hover_text(hint);
    egui::Popup::menu(&response)
        .show(add_contents)
        .map(|inner| inner.inner)
}

/// A left-aligned, single-line label that fills `width` and truncates with a tooltip.
///
/// `ui.add_sized` centers its contents, which misaligns list titles.
pub fn row_label(ui: &mut egui::Ui, width: f32, text: impl Into<egui::WidgetText>) -> Response {
    let text = text.into();
    let height = ui.spacing().interact_size.y;
    ui.allocate_ui_with_layout(
        egui::vec2(width.max(24.), height),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.set_min_width(width.max(24.));
            ui.add(egui::Label::new(text).truncate())
        },
    )
    .inner
}

/// A rounded pill for tags, categories and filters, matching the web app's badges.
///
/// `color` tints the pill and adds a leading dot. `selected` uses the inverted
/// primary style of the web's active filter.
pub fn chip(
    ui: &mut egui::Ui,
    text: &str,
    color: Option<Color32>,
    selected: bool,
    sense: egui::Sense,
) -> Response {
    let visuals = ui.visuals();
    let foreground = visuals.text_color();
    let background = visuals.panel_fill;
    let (fill, stroke, ink) = if selected {
        (foreground, foreground, background)
    } else if let Some(color) = color {
        (
            crate::theme::surface(background, color, 0.14),
            crate::theme::surface(background, color, 0.38),
            // Darken toward the text color so tinted labels stay readable.
            crate::theme::surface(color, foreground, 0.35),
        )
    } else {
        (
            visuals.faint_bg_color,
            visuals.widgets.noninteractive.bg_stroke.color,
            visuals.weak_text_color(),
        )
    };
    let font = egui::FontId::proportional(12.);
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font, ink);
    let dot = if color.is_some() && !selected {
        10.
    } else {
        0.
    };
    let size = egui::vec2(galley.size().x + dot + 18., 22.);
    let (rect, response) = ui.allocate_exact_size(size, sense);
    if ui.is_rect_visible(rect) {
        let fill = if response.hovered() && sense.senses_click() && !selected {
            crate::theme::surface(fill, foreground, 0.06)
        } else {
            fill
        };
        let painter = ui.painter();
        painter.rect(
            rect,
            egui::CornerRadius::same(11),
            fill,
            Stroke::new(1.0f32, stroke),
            egui::StrokeKind::Inside,
        );
        let mut x = rect.left() + 9.;
        if let Some(color) = color.filter(|_| !selected) {
            painter.circle_filled(Pos2::new(x + 3., rect.center().y), 3., color);
            x += dot;
        }
        painter.galley(
            Pos2::new(x, rect.center().y - galley.size().y / 2.),
            galley,
            ink,
        );
    }
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Button, ui.is_enabled(), selected, text)
    });
    response
}

/// A square checkbox with a full-contrast border, matching the web task lists.
pub fn check(ui: &mut egui::Ui, checked: &mut bool, hint: &str) -> Response {
    let (rect, mut response) = ui.allocate_exact_size(
        Vec2::splat(ui.spacing().interact_size.y),
        egui::Sense::click(),
    );
    if response.clicked() {
        *checked = !*checked;
        response.mark_changed();
    }
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Checkbox, ui.is_enabled(), *checked, hint)
    });
    if ui.is_rect_visible(rect) {
        let visuals = ui.visuals();
        let ink = visuals.text_color();
        let weak = visuals.weak_text_color();
        let boxed = egui::Rect::from_center_size(rect.center(), Vec2::splat(16.));
        let painter = ui.painter();
        if response.hovered() || response.has_focus() {
            painter.rect_filled(boxed.expand(4.), 4., visuals.faint_bg_color);
        }
        if *checked {
            painter.rect_filled(boxed, 2., weak);
            painter.add(egui::Shape::line(
                vec![
                    boxed.left_center() + egui::vec2(3.5, 0.),
                    boxed.center_bottom() + egui::vec2(-1.5, -4.),
                    boxed.right_top() + egui::vec2(-3.5, 4.),
                ],
                Stroke::new(1.8f32, visuals.panel_fill),
            ));
        } else {
            painter.rect_stroke(
                boxed,
                2.,
                Stroke::new(1.5f32, ink),
                egui::StrokeKind::Inside,
            );
        }
    }
    response.on_hover_text(hint)
}

/// A single-line input sized to match buttons and dropdowns (30 points).
pub fn field(text: &mut String) -> egui::TextEdit<'_> {
    egui::TextEdit::singleline(text).margin(egui::Margin::symmetric(8, 6))
}

/// The filled, full-width button used for a form's main action.
pub fn primary_button(ui: &mut egui::Ui, text: &str) -> Response {
    let visuals = ui.visuals();
    let (fill, ink) = (visuals.text_color(), visuals.panel_fill);
    ui.add(
        egui::Button::new(egui::RichText::new(text).color(ink))
            .fill(fill)
            .stroke(Stroke::new(1.0f32, fill))
            .min_size(Vec2::new(ui.available_width(), 34.)),
    )
}

/// A dashed outline, used for empty states as in the web app.
pub fn dashed_rect(painter: &egui::Painter, rect: egui::Rect, color: Color32) {
    let stroke = Stroke::new(1.0f32, color);
    let corners = [
        rect.left_top(),
        rect.right_top(),
        rect.right_bottom(),
        rect.left_bottom(),
    ];
    for side in 0..4 {
        painter.add(egui::Shape::dashed_line(
            &[corners[side], corners[(side + 1) % 4]],
            stroke,
            4.,
            3.,
        ));
    }
}

/// A left-aligned selectable row with a truncated label, like the web's lists.
pub fn list_row(ui: &mut egui::Ui, selected: bool, text: &str, width: f32) -> Response {
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(width.max(40.), 30.), egui::Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, selected, text)
    });
    if ui.is_rect_visible(rect) {
        let visuals = ui.visuals();
        let fill = if selected {
            visuals.selection.bg_fill
        } else if response.hovered() {
            visuals.widgets.hovered.weak_bg_fill
        } else {
            Color32::TRANSPARENT
        };
        let color = visuals.text_color();
        ui.painter().rect_filled(rect, 5, fill);
        let galley = egui::WidgetText::from(text).into_galley(
            ui,
            Some(egui::TextWrapMode::Truncate),
            rect.width() - 20.,
            egui::TextStyle::Body,
        );
        let pos = egui::pos2(rect.left() + 10., rect.center().y - galley.size().y / 2.);
        ui.painter().galley(pos, galley, color);
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Width that [`chip`] will allocate for `text`.
pub fn chip_width(ui: &egui::Ui, text: &str, dot: bool) -> f32 {
    let width = ui
        .painter()
        .layout_no_wrap(
            text.to_owned(),
            egui::FontId::proportional(12.),
            Color32::WHITE,
        )
        .size()
        .x;
    width + 18. + if dot { 10. } else { 0. }
}

/// Short, relative day labels: Today, Tomorrow, Fri, Dec 12, Dec 12 2027.
pub fn friendly_day(day: chrono::NaiveDate, today: chrono::NaiveDate) -> String {
    use chrono::Datelike;
    match (day - today).num_days() {
        0 => "Today".into(),
        1 => "Tomorrow".into(),
        -1 => "Yesterday".into(),
        2..=6 => day.format("%a").to_string(),
        _ if day.year() == today.year() => day.format("%b %-d").to_string(),
        _ => day.format("%b %-d, %Y").to_string(),
    }
}

/// A friendly local label for a stored date or timestamp, with the time when one is set.
pub fn friendly_when(value: &str, today: chrono::NaiveDate) -> Option<String> {
    if let Ok(time) = chrono::DateTime::parse_from_rfc3339(value) {
        let local = time.with_timezone(&chrono::Local);
        return Some(format!(
            "{} · {}",
            friendly_day(local.date_naive(), today),
            local.format("%H:%M")
        ));
    }
    focusflow_domain::local_day(value).map(|day| friendly_day(day, today))
}

pub fn inline_icon(ui: &mut egui::Ui, icon: Icon, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(16.), egui::Sense::hover());
    draw(ui, rect, icon, color);
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    #[test]
    fn friendly_days_are_relative_near_today() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 8).unwrap();
        let day = |offset| today + chrono::Days::new(offset);
        assert_eq!(friendly_day(today, today), "Today");
        assert_eq!(friendly_day(day(1), today), "Tomorrow");
        assert_eq!(friendly_day(today.pred_opt().unwrap(), today), "Yesterday");
        assert_eq!(friendly_day(day(4), today), "Sat");
        assert_eq!(friendly_day(day(20), today), "Dec 28");
        assert_eq!(friendly_day(day(40), today), "Jan 17, 2027");
        assert_eq!(
            friendly_when("2026-12-09", today).as_deref(),
            Some("Tomorrow")
        );
        assert_eq!(friendly_when("not a date", today), None);
    }
}
