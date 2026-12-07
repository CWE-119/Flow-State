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

pub fn inline_icon(ui: &mut egui::Ui, icon: Icon, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(16.), egui::Sense::hover());
    draw(ui, rect, icon, color);
}
