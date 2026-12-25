use eframe::egui::{self, Color32, Pos2, Response, Stroke, Vec2};
#[derive(Clone, Copy)]
#[allow(dead_code)]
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
    Trash,
    Pin,
    Star,
    Check,
    Warning,
    Highlight,
    History,
    Focus,
    Sparkle,
    Calendar,
    Pen,
    Speaker,
    Back,
    Forward,
    Power,
    /// A sheet of squared paper.
    Page,
    Outline,
    Eraser,
    /// A dashed loop around something selected.
    Lasso,
    Shapes,
    Text,
    Sticky,
    Undo,
    Redo,
    Eye,
    Copy,
    /// A curve on a pair of axes.
    Curve,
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
        Icon::Back => {
            line(&[(20., 12.), (4., 12.)]);
            line(&[(10., 6.), (4., 12.), (10., 18.)]);
        }
        Icon::Forward => {
            line(&[(4., 12.), (20., 12.)]);
            line(&[(14., 6.), (20., 12.), (14., 18.)]);
        }
        Icon::Power => {
            p.add(egui::Shape::line(
                (0..=40)
                    .map(|i| {
                        // An open ring, from 45° past the top all the way round.
                        let angle = (-45. - 270. * i as f32 / 40.).to_radians();
                        at(12. + 8. * angle.sin(), 13. - 8. * angle.cos())
                    })
                    .collect(),
                s,
            ));
            line(&[(12., 3.), (12., 12.)]);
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
            // A gear: eight teeth around a ring with a hole.
            let unit = rect.width() / 24.;
            p.circle_stroke(at(12., 12.), 6. * unit, s);
            p.circle_stroke(at(12., 12.), 2.5 * unit, s);
            for tooth in 0..8 {
                let angle = std::f32::consts::FRAC_PI_4 * tooth as f32;
                let (sin, cos) = angle.sin_cos();
                line(&[
                    (12. + 6. * cos, 12. + 6. * sin),
                    (12. + 9. * cos, 12. + 9. * sin),
                ]);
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
        Icon::Trash => {
            line(&[(4., 6.), (20., 6.)]);
            line(&[(9., 6.), (9., 3.5), (15., 3.5), (15., 6.)]);
            line(&[(6., 6.), (7., 21.), (17., 21.), (18., 6.)]);
            line(&[(10., 10.), (10., 17.)]);
            line(&[(14., 10.), (14., 17.)]);
        }
        Icon::Pin => {
            line(&[(8., 3.), (16., 3.)]);
            line(&[
                (10., 3.),
                (10., 9.),
                (6.5, 14.),
                (17.5, 14.),
                (14., 9.),
                (14., 3.),
            ]);
            line(&[(12., 14.), (12., 21.)]);
        }
        Icon::Star => {
            let points: Vec<_> = (0..=10)
                .map(|i| {
                    let radius = if i % 2 == 0 { 9.5 } else { 4. };
                    let angle = std::f32::consts::PI * (i as f32 / 5. - 0.5);
                    at(12. + radius * angle.cos(), 13. + radius * angle.sin())
                })
                .collect();
            p.add(egui::Shape::line(points, s));
        }
        Icon::Check => line(&[(5., 12.5), (10., 17.5), (19., 7.)]),
        Icon::Warning => {
            line(&[(12., 3.), (22., 20.), (2., 20.), (12., 3.)]);
            line(&[(12., 9.), (12., 14.)]);
            p.circle_filled(at(12., 17.), rect.width() / 18., color);
        }
        Icon::Highlight => {
            line(&[(9., 15.), (16., 4.), (20., 8.), (11., 17.), (9., 15.)]);
            line(&[(9., 15.), (6., 18.), (8., 20.), (11., 17.)]);
            line(&[(3., 21.5), (21., 21.5)]);
        }
        Icon::History => {
            p.circle_stroke(at(12., 12.), rect.width() * 0.36, s);
            line(&[(12., 7.5), (12., 12.), (15., 14.)]);
            line(&[(2.5, 4.), (3.5, 8.5), (8., 7.5)]);
        }
        Icon::Focus => {
            line(&[(3., 8.), (3., 3.), (8., 3.)]);
            line(&[(16., 3.), (21., 3.), (21., 8.)]);
            line(&[(21., 16.), (21., 21.), (16., 21.)]);
            line(&[(8., 21.), (3., 21.), (3., 16.)]);
            p.circle_stroke(at(12., 12.), rect.width() * 0.13, s);
        }
        Icon::Sparkle => {
            line(&[
                (12., 3.),
                (13.8, 10.2),
                (21., 12.),
                (13.8, 13.8),
                (12., 21.),
                (10.2, 13.8),
                (3., 12.),
                (10.2, 10.2),
                (12., 3.),
            ]);
            line(&[(19., 3.), (19., 7.)]);
            line(&[(17., 5.), (21., 5.)]);
        }
        Icon::Calendar => {
            line(&[(4., 6.), (20., 6.), (20., 21.), (4., 21.), (4., 6.)]);
            line(&[(4., 10.5), (20., 10.5)]);
            line(&[(8.5, 3.), (8.5, 8.)]);
            line(&[(15.5, 3.), (15.5, 8.)]);
        }
        Icon::Pen => {
            line(&[
                (4., 20.),
                (5., 15.),
                (16., 4.),
                (20., 8.),
                (9., 19.),
                (4., 20.),
            ]);
            line(&[(13.5, 6.5), (17.5, 10.5)]);
        }
        Icon::Speaker => {
            line(&[
                (4., 9.),
                (8., 9.),
                (13., 4.5),
                (13., 19.5),
                (8., 15.),
                (4., 15.),
                (4., 9.),
            ]);
            line(&[(16.5, 9.), (17.5, 12.), (16.5, 15.)]);
            line(&[(19.5, 6.5), (21., 12.), (19.5, 17.5)]);
        }
        Icon::Page => {
            line(&[(4., 3.), (20., 3.), (20., 21.), (4., 21.), (4., 3.)]);
            line(&[(4., 9.), (20., 9.)]);
            line(&[(4., 15.), (20., 15.)]);
            line(&[(9.5, 3.), (9.5, 21.)]);
            line(&[(15., 3.), (15., 21.)]);
        }
        Icon::Outline => {
            line(&[(4., 6.), (20., 6.)]);
            line(&[(8., 12.), (20., 12.)]);
            line(&[(8., 18.), (16., 18.)]);
        }
        Icon::Eraser => {
            line(&[
                (3., 15.),
                (13., 4.),
                (20., 10.),
                (11., 20.),
                (7.5, 20.),
                (3., 15.),
            ]);
            line(&[(8., 9.5), (15., 15.5)]);
            line(&[(11., 20.), (21., 20.)]);
        }
        Icon::Lasso => {
            for step in 0..8 {
                let at_angle = |turn: f32| {
                    let angle = turn * std::f32::consts::TAU / 8.;
                    (12. + 9. * angle.cos(), 10.5 + 7. * angle.sin())
                };
                let from = step as f32;
                line(&[at_angle(from), at_angle(from + 0.3), at_angle(from + 0.6)]);
            }
            line(&[(6.5, 16.), (5., 18.5), (7., 21.)]);
        }
        Icon::Shapes => {
            line(&[(3., 11.), (3., 3.), (12., 3.), (12., 11.), (3., 11.)]);
            p.circle_stroke(at(15.5, 15.5), rect.width() * 0.23, s);
        }
        Icon::Text => {
            line(&[(5., 7.), (5., 4.), (19., 4.), (19., 7.)]);
            line(&[(12., 4.), (12., 20.)]);
            line(&[(9., 20.), (15., 20.)]);
        }
        Icon::Sticky => {
            line(&[
                (4., 4.),
                (20., 4.),
                (20., 14.),
                (14., 20.),
                (4., 20.),
                (4., 4.),
            ]);
            line(&[(20., 14.), (14., 14.), (14., 20.)]);
        }
        Icon::Undo | Icon::Redo => {
            let flip = |x: f32| {
                if matches!(icon, Icon::Redo) {
                    24. - x
                } else {
                    x
                }
            };
            let arc: Vec<(f32, f32)> = (0..=14)
                .map(|step| {
                    let angle = (-90. + 200. * step as f32 / 14.).to_radians();
                    (flip(14. + 6. * angle.cos()), 14. + 6. * angle.sin())
                })
                .collect();
            line(&[(flip(4.), 8.), (flip(14.), 8.)]);
            line(&arc);
            line(&[(flip(8.), 4.), (flip(4.), 8.), (flip(8.), 12.)]);
        }
        Icon::Eye => {
            line(&[
                (2., 12.),
                (6.5, 7.),
                (12., 5.),
                (17.5, 7.),
                (22., 12.),
                (17.5, 17.),
                (12., 19.),
                (6.5, 17.),
                (2., 12.),
            ]);
            p.circle_stroke(at(12., 12.), rect.width() * 0.12, s);
        }
        Icon::Copy => {
            line(&[(8., 8.), (20., 8.), (20., 21.), (8., 21.), (8., 8.)]);
            line(&[(5., 16.), (4., 16.), (4., 3.), (16., 3.), (16., 5.)]);
        }
        Icon::Curve => {
            line(&[(4., 3.), (4., 20.), (21., 20.)]);
            line(&[
                (6., 16.),
                (8.5, 9.),
                (11., 6.5),
                (13.5, 10.),
                (16., 13.),
                (18.5, 9.),
                (20., 4.),
            ]);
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
    let color = if ui.is_enabled() {
        ui.visuals().text_color()
    } else {
        ui.visuals().weak_text_color()
    };
    draw(ui, rect.shrink(8.), icon, color);
    response.on_hover_text(hint)
}

/// A button for a row of small text, still tall enough to hit and to read.
pub fn small_button(ui: &mut egui::Ui, text: impl Into<String>) -> Response {
    ui.add(
        egui::Button::new(egui::RichText::new(text).small())
            .small()
            .min_size(Vec2::new(26., 24.)),
    )
}

/// A compact icon button at a fixed rectangle, for actions overlaid on list rows.
pub fn icon_at(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    id: egui::Id,
    icon: Icon,
    hint: &str,
    color: Option<Color32>,
) -> Response {
    let response = ui.interact(rect, id, egui::Sense::click());
    response
        .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), hint));
    let visuals = ui.visuals();
    if response.hovered() || response.has_focus() {
        let fill = crate::theme::surface(visuals.panel_fill, visuals.text_color(), 0.12);
        ui.painter().rect_filled(rect, 4., fill);
    }
    let color = color.unwrap_or(visuals.text_color());
    draw(ui, rect.shrink(rect.width() * 0.2), icon, color);
    response
        .on_hover_text(hint)
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A 28-point icon button; `on` shows the filled, selected state like the web toolbar.
pub fn toggle_icon(ui: &mut egui::Ui, on: bool, icon: Icon, hint: &str) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(28.), egui::Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Button, ui.is_enabled(), on, hint)
    });
    let visuals = ui.visuals();
    let (fill, ink) = if on {
        (visuals.text_color(), visuals.panel_fill)
    } else if response.hovered() || response.has_focus() {
        (
            crate::theme::surface(visuals.panel_fill, visuals.text_color(), 0.1),
            visuals.text_color(),
        )
    } else {
        (Color32::TRANSPARENT, visuals.text_color())
    };
    ui.painter().rect_filled(rect, 5., fill);
    draw(ui, rect.shrink(7.), icon, ink);
    response
        .on_hover_text(hint)
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// One round colour to choose. The current one gets a ring.
pub fn swatch(ui: &mut egui::Ui, fill: Color32, name: &str, current: bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(26.), egui::Sense::click());
    let ink = ui.visuals().text_color();
    let ring = if current {
        Stroke::new(1.75_f32, ink)
    } else if response.hovered() || response.has_focus() {
        Stroke::new(1_f32, ui.visuals().weak_text_color())
    } else {
        Stroke::NONE
    };
    ui.painter().circle(
        rect.center(),
        9.,
        fill,
        Stroke::new(1_f32, crate::theme::surface(fill, ink, 0.22)),
    );
    ui.painter().circle_stroke(rect.center(), 12., ring);
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::WidgetType::RadioButton,
            ui.is_enabled(),
            current,
            name,
        )
    });
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(name)
}

/// A round button that opens a colour picker below it. It carries the colour while that is not
/// one of the ready-made ones beside it, and a plus otherwise.
pub fn own_color(ui: &mut egui::Ui, color: &mut [u8; 3], in_use: bool) -> Response {
    let (rect, mut response) = ui.allocate_exact_size(Vec2::splat(26.), egui::Sense::click());
    let ink = ui.visuals().text_color();
    let weak = ui.visuals().weak_text_color();
    let [r, g, b] = *color;
    if in_use {
        let fill = Color32::from_rgb(r, g, b);
        ui.painter()
            .circle(rect.center(), 9., fill, Stroke::new(1_f32, weak));
        ui.painter()
            .circle_stroke(rect.center(), 12., Stroke::new(1.75_f32, ink));
    } else {
        let edge = if response.hovered() { ink } else { weak };
        ui.painter()
            .circle_stroke(rect.center(), 9., Stroke::new(1_f32, edge));
        draw(
            ui,
            egui::Rect::from_center_size(rect.center(), Vec2::splat(12.)),
            Icon::Plus,
            edge,
        );
    }
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), "Your own colour")
    });
    let mut picked = Color32::from_rgb(r, g, b);
    let shown = egui::Popup::menu(&response)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            ui.spacing_mut().slider_width = 200.;
            egui::color_picker::color_picker_color32(
                ui,
                &mut picked,
                egui::color_picker::Alpha::Opaque,
            )
        });
    if shown.is_some_and(|shown| shown.inner) {
        *color = [picked.r(), picked.g(), picked.b()];
        response.mark_changed();
    }
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text("Your own colour")
}

/// A dropdown under `button`, open while `open` is set. It stays open while a colour picker
/// inside it is in use, and closes on a click elsewhere, on Escape or on the button.
pub fn dropdown(button: &Response, open: &mut bool, add: impl FnOnce(&mut egui::Ui)) {
    let was_open = *open;
    let picking = egui::Popup::is_any_open(&button.ctx);
    egui::Popup::from_response(button)
        .id(button.id.with("dropdown"))
        .open_bool(open)
        .close_behavior(if picking {
            egui::PopupCloseBehavior::IgnoreClicks
        } else {
            egui::PopupCloseBehavior::CloseOnClickOutside
        })
        .align(egui::RectAlign::BOTTOM_END)
        .gap(6.)
        .frame(egui::Frame::popup(&button.ctx.style()).inner_margin(12))
        .show(|ui| {
            let height = ui.ctx().content_rect().bottom() - button.rect.bottom() - 40.;
            ui.set_max_height(height.max(160.));
            egui::ScrollArea::vertical().show(ui, add);
        });
    if button.clicked() {
        *open = !was_open;
    }
}

/// A filled button in the danger color for destructive confirmations.
pub fn danger_button(ui: &mut egui::Ui, text: &str, enabled: bool) -> Response {
    let fill = ui.visuals().error_fg_color;
    ui.add_enabled(
        enabled,
        egui::Button::new(egui::RichText::new(text).color(Color32::WHITE).strong())
            .fill(fill)
            .stroke(Stroke::new(1.0f32, fill))
            .corner_radius(6.)
            .min_size(Vec2::new(0., 32.)),
    )
}

/// A rounded on/off chip with an icon, for note flags such as pinned and important.
pub fn flag_chip(ui: &mut egui::Ui, on: bool, icon: Icon, label: &str, color: Color32) -> Response {
    let visuals = ui.visuals();
    let paper = visuals.panel_fill;
    let ink = if on {
        crate::theme::surface(color, visuals.text_color(), 0.35)
    } else {
        visuals.weak_text_color()
    };
    let galley =
        ui.painter()
            .layout_no_wrap(label.to_owned(), egui::FontId::proportional(12.), ink);
    let size = Vec2::new(galley.size().x + 40., 24.);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Checkbox, ui.is_enabled(), on, label)
    });
    if ui.is_rect_visible(rect) {
        let visuals = ui.visuals();
        let hovered = response.hovered() || response.has_focus();
        let fill = if on {
            crate::theme::surface(paper, color, if hovered { 0.24 } else { 0.16 })
        } else if hovered {
            crate::theme::surface(paper, visuals.text_color(), 0.06)
        } else {
            Color32::TRANSPARENT
        };
        let stroke = if on {
            crate::theme::surface(paper, color, 0.5)
        } else {
            visuals.widgets.noninteractive.bg_stroke.color
        };
        ui.painter().rect(
            rect,
            12.,
            fill,
            Stroke::new(1.0f32, stroke),
            egui::StrokeKind::Inside,
        );
        let mid = rect.center().y;
        draw(
            ui,
            egui::Rect::from_center_size(Pos2::new(rect.left() + 17., mid), Vec2::splat(14.)),
            icon,
            if on { color } else { ink },
        );
        ui.painter().galley(
            Pos2::new(rect.left() + 29., mid - galley.size().y * 0.5),
            galley,
            ink,
        );
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// The color a tag keeps everywhere it appears.
pub fn tag_color(tag: &str) -> Color32 {
    const TONES: [Color32; 6] = [
        Color32::from_rgb(79, 146, 201),
        Color32::from_rgb(120, 160, 70),
        Color32::from_rgb(214, 150, 40),
        Color32::from_rgb(132, 120, 205),
        Color32::from_rgb(205, 96, 120),
        Color32::from_rgb(60, 160, 150),
    ];
    let hash = tag.to_lowercase().bytes().fold(5381u32, |hash, byte| {
        hash.wrapping_mul(33) ^ u32::from(byte)
    });
    TONES[hash as usize % TONES.len()]
}

/// An editable tag: clicking the body returns `Clicked`, the × returns `Remove`.
pub enum TagClick {
    None,
    Clicked,
    Remove,
}

pub fn tag_chip(ui: &mut egui::Ui, tag: &str, hint: &str) -> TagClick {
    let paper = ui.visuals().panel_fill;
    let text = ui.visuals().text_color();
    let color = tag_color(tag);
    let ink = crate::theme::surface(color, text, 0.4);
    let galley =
        ui.painter()
            .layout_no_wrap(format!("#{tag}"), egui::FontId::proportional(12.), ink);
    let size = Vec2::new(galley.size().x + 36., 24.);
    let (rect, body) = ui.allocate_exact_size(size, egui::Sense::click());
    let cross = egui::Rect::from_center_size(
        Pos2::new(rect.right() - 13., rect.center().y),
        Vec2::splat(16.),
    );
    let remove = ui.interact(cross, body.id.with("remove"), egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let hot = body.hovered() || remove.hovered();
        ui.painter().rect(
            rect,
            12.,
            crate::theme::surface(paper, color, if hot { 0.22 } else { 0.14 }),
            Stroke::new(1.0f32, crate::theme::surface(paper, color, 0.4)),
            egui::StrokeKind::Inside,
        );
        ui.painter().galley(
            Pos2::new(rect.left() + 10., rect.center().y - galley.size().y * 0.5),
            galley,
            ink,
        );
        if remove.hovered() {
            ui.painter().circle_filled(
                cross.center(),
                8.,
                crate::theme::surface(paper, color, 0.4),
            );
        }
        let x = Stroke::new(1.25f32, if remove.hovered() { text } else { ink });
        let c = cross.center();
        ui.painter()
            .line_segment([c + Vec2::new(-3., -3.), c + Vec2::new(3., 3.)], x);
        ui.painter()
            .line_segment([c + Vec2::new(-3., 3.), c + Vec2::new(3., -3.)], x);
    }
    if remove
        .on_hover_text(format!("Remove #{tag}"))
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
    {
        TagClick::Remove
    } else if body
        .on_hover_text(hint)
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
    {
        TagClick::Clicked
    } else {
        TagClick::None
    }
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

/// A slider in Flow State's style: a thin rail, the chosen part filled in ink, and a round
/// handle. egui draws rails in the resting widget fill, which this theme keeps the same as
/// the page, so a plain `Slider` shows only its handle.
pub fn slider(ui: &mut egui::Ui, slider: egui::Slider<'_>) -> Response {
    ui.scope(|ui| {
        let visuals = ui.visuals_mut();
        let (paper, ink) = (visuals.panel_fill, visuals.text_color());
        visuals.widgets.inactive.bg_fill = crate::theme::surface(paper, ink, 0.16);
        visuals.widgets.hovered.bg_fill = crate::theme::surface(paper, ink, 0.22);
        visuals.widgets.active.bg_fill = crate::theme::surface(paper, ink, 0.28);
        visuals.selection.bg_fill = crate::theme::surface(paper, ink, 0.62);
        visuals.handle_shape = egui::style::HandleShape::Circle;
        visuals.slider_trailing_fill = true;
        ui.spacing_mut().slider_rail_height = 4.;
        ui.spacing_mut().interact_size.y = 24.;
        ui.add(slider)
    })
    .inner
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
    flowstate_domain::local_day(value).map(|day| friendly_day(day, today))
}

pub fn inline_icon(ui: &mut egui::Ui, icon: Icon, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(16.), egui::Sense::hover());
    draw(ui, rect, icon, color);
}

/// A tinted notice with an accent bar, for warnings and privacy notes.
pub fn callout(ui: &mut egui::Ui, color: egui::Color32, text: &str) {
    let fill = color.gamma_multiply(0.12);
    let response = egui::Frame::new()
        .fill(fill)
        .corner_radius(6)
        .inner_margin(egui::Margin {
            left: 12,
            right: 10,
            top: 7,
            bottom: 7,
        })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(text);
        })
        .response;
    let bar = egui::Rect::from_min_size(response.rect.min, egui::vec2(3., response.rect.height()));
    ui.painter().rect_filled(bar, 2., color);
}

/// An on/off switch that animates between states.
pub fn switch(ui: &mut egui::Ui, on: &mut bool) -> Response {
    let size = egui::vec2(38., 22.);
    let (rect, mut response) = ui.allocate_exact_size(size, egui::Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Checkbox, ui.is_enabled(), *on, "")
    });
    let t = ui.ctx().animate_bool_responsive(response.id, *on);
    let visuals = ui.visuals();
    let (paper, ink) = (visuals.panel_fill, visuals.text_color());
    let track = crate::theme::surface(paper, ink, egui::lerp(0.22..=1., t));
    let radius = rect.height() / 2.;
    ui.painter().rect_filled(rect, radius, track);
    let x = egui::lerp(rect.left() + radius..=rect.right() - radius, t);
    ui.painter()
        .circle_filled(egui::pos2(x, rect.center().y), radius - 3., paper);
    response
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
