//! The list of curves.

use super::keypad::{Button, Label};
use super::{Command, Field, display, fonts, theme::Colors};
use crate::session::{Action, CURVES, Graph, GraphAction, GraphLine, Line};
use abacus_icons::icons;
use eframe::egui::text::{LayoutJob, TextWrapping};
use eframe::egui::{
    self, Align2, Galley, Popup, Rect, Role, ScrollArea, Sense, Stroke, StrokeKind, Ui, UiBuilder,
    WidgetInfo, pos2, vec2,
};
use std::sync::Arc;

/// The height of a line.
pub const ROW: f32 = 30.0;

fn graph(action: GraphAction) -> Command {
    Command::Act(Action::Graph(action))
}

/// The rows that a line takes: itself, its range and its mistake.
fn rows(ui: &Ui, graph: &Graph, index: usize, width: f32, colors: &Colors) -> [f32; 3] {
    let line = &graph.lines()[index];
    let range = if index == graph.chosen() && line.has_range() {
        ROW
    } else {
        0.0
    };
    let mistake = mistake(ui, graph, index, width, colors);
    let mistake = mistake.map_or(0.0, |text| text.size().y + 6.0);
    [ROW, range, mistake]
}

fn mistake(
    ui: &Ui,
    graph: &Graph,
    index: usize,
    width: f32,
    colors: &Colors,
) -> Option<Arc<Galley>> {
    let message = graph.mistake(index)?.message.clone();
    let font = fonts::text(13.0);
    let width = width - 40.0;
    Some(ui.fonts_mut(|fonts| fonts.layout(message, font, colors.mistake, width)))
}

/// How high the whole list is.
pub fn height(ui: &Ui, graph: &Graph, width: f32, colors: &Colors) -> f32 {
    let lines = 0..graph.lines().len();
    let lines = lines.flat_map(|index| rows(ui, graph, index, width, colors));
    lines.sum::<f32>() + adding(graph)
}

fn adding(graph: &Graph) -> f32 {
    if graph.lines().len() < CURVES {
        ROW
    } else {
        0.0
    }
}

/// Shows the lines. The chosen one can be edited, unless something else is.
pub fn list(
    ui: &mut Ui,
    rect: Rect,
    graph: &Graph,
    field: Option<&(Field, Line)>,
    is_new: bool,
    colors: &Colors,
) -> Vec<Command> {
    let mut commands = Vec::new();
    let mut child = ui.new_child(UiBuilder::new().max_rect(rect).id_salt("curves"));
    child.spacing_mut().item_spacing.y = 0.0;
    ScrollArea::vertical()
        .auto_shrink(false)
        .min_scrolled_height(0.0)
        .show(&mut child, |ui| {
            let width = rect.width();
            for index in 0..graph.lines().len() {
                let [row, range, mistaken] = rows(ui, graph, index, width, colors);
                let size = vec2(width, row + range + mistaken);
                let (_, all) = ui.allocate_space(size);
                if is_new && index == graph.chosen() {
                    ui.scroll_to_rect(all, None);
                }
                let (first, below) = all.split_top_bottom_at_y(all.top() + row);
                commands.extend(line(ui, first, graph, index, field, colors));
                let (second, below) = below.split_top_bottom_at_y(below.top() + range);
                if range > 0.0 {
                    let ends = graph.lines()[index].range();
                    let fields = [
                        (Field::From, "From", ends[0].as_str()),
                        (Field::To, "To", ends[1].as_str()),
                    ];
                    let is_polar = graph.lines()[index].is_polar();
                    let name = if is_polar { "θ" } else { "t" };
                    let place = second.with_min_x(second.left() + 36.0);
                    commands.extend(from_and_to(ui, place, name, fields, field, colors));
                }
                if let Some(text) = mistake(ui, graph, index, width, colors) {
                    let place = below.min + vec2(36.0, 1.0);
                    let message = text.text().to_string();
                    display::name_place(ui, below, &format!("mistake {index}"), &message);
                    ui.painter().galley(place, text, colors.mistake);
                }
            }
            if adding(graph) > 0.0 {
                let (_, place) = ui.allocate_space(vec2(width, ROW));
                let label = Label::Item(icons::ADD, "Add a curve");
                let place = place.with_max_x(place.left() + 140.0);
                let button = Button::new(label, "Add a curve").size(14.0);
                if button.show(ui, place, colors).clicked() {
                    commands.push(self::graph(GraphAction::Add));
                }
            }
        });
    commands
}

fn line(
    ui: &mut Ui,
    rect: Rect,
    graph: &Graph,
    index: usize,
    field: Option<&(Field, Line)>,
    colors: &Colors,
) -> Option<Command> {
    let line = &graph.lines()[index];
    let number = index + 1;
    let is_chosen = index == graph.chosen();
    let (dot, rest) = rect.split_left_right_at_x(rect.left() + 32.0);
    let (text, menu) = rest.split_left_right_at_x(rest.right() - 32.0);
    let mut command = None;

    if is_chosen {
        let fill = colors.other[0];
        ui.painter()
            .rect_filled(rect.shrink2(vec2(0.0, 1.0)), 4.0, fill);
    }
    let name = if line.is_shown() { "Hide" } else { "Show" };
    let name = format!("{name} curve {number}");
    let id = format!("dot {index}");
    let button = Button::new(Label::Text(""), &name).id(&id);
    if button.show(ui, dot.shrink(1.0), colors).clicked() {
        command = Some(self::graph(GraphAction::Show(index, !line.is_shown())));
    }
    let color = colors.curves[line.color() % colors.curves.len()];
    if line.is_shown() {
        ui.painter().circle_filled(dot.center(), 5.5, color);
    } else {
        let ring = Stroke::new(1.5, colors.dim);
        ui.painter().circle_stroke(dot.center(), 5.0, ring);
    }

    let place = text.shrink2(vec2(4.0, 1.0));
    if is_chosen && field.is_none() {
        let mistake = graph.mistake(index).and_then(|found| found.span.clone());
        let name = format!("Curve {number}");
        let look = display::Look {
            name: &name,
            align: Align2::LEFT_CENTER,
            keeps_focus: false,
            keeps_tab: false,
            size: 17.0,
            mistake,
            closed: None,
            is_math: true,
            has_items: true,
        };
        let edited = display::edit(ui, place, graph.lines()[index].line(), look, colors);
        command = edited.map(Command::Act).or(command);
    } else if choose(ui, place, line, number, colors) {
        command = Some(self::graph(GraphAction::Choose(index)));
    }

    let name = format!("Menu of curve {number}");
    let id = format!("menu {index}");
    let button = Button::new(Label::Icon(icons::MORE), &name).id(&id);
    let button = button.show(ui, menu.shrink(1.0), colors);
    Popup::from_toggle_button_response(&button).show(|ui| {
        let mut item = |ui: &mut Ui, name, is_on, item| {
            let (place, _) = ui.allocate_exact_size(vec2(190.0, 34.0), Sense::hover());
            let button = Button::new(Label::Text(name), name).on(is_on);
            if button.show(ui, place, colors).clicked() {
                command = Some(item);
                ui.close();
            }
        };
        let derivative = self::graph(GraphAction::Derivative(index));
        let is_on = line.is_function() && graph.lines().len() < CURVES;
        item(ui, "Show the derivative", is_on, derivative);
        let text = line.text().to_string();
        let is_on = !text.is_empty();
        item(ui, "Copy the line", is_on, Command::CopyText(text));
        let remove = self::graph(GraphAction::Remove(index));
        item(ui, "Remove", true, remove);
    });
    command
}

/// A line that is not edited now. Returns whether it was chosen.
fn choose(ui: &mut Ui, rect: Rect, line: &GraphLine, number: usize, colors: &Colors) -> bool {
    let response = ui.interact(rect, ui.scope_id().with(("line", number)), Sense::click());
    let name = format!("Curve {number}: {}", line.text());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, &name));
    if response.has_focus() {
        let ring = Stroke::new(2.0, colors.text);
        ui.painter()
            .rect_stroke(rect, 4.0, ring, StrokeKind::Inside);
    }
    if response.gained_focus() {
        response.scroll_to_me(None);
    }
    let color = if line.is_shown() {
        colors.text
    } else {
        colors.dim
    };
    let text = one_row(
        ui,
        &display::shown_as(line.text()),
        17.0,
        rect.width(),
        color,
    );
    let place = pos2(rect.left(), rect.center().y - text.size().y / 2.0);
    ui.painter().galley(place, text, color);
    response.clicked()
}

/// Text that ends in `…` where it is too long.
pub fn one_row(ui: &Ui, text: &str, size: f32, width: f32, color: egui::Color32) -> Arc<Galley> {
    let mut job = LayoutJob::simple_singleline(text.into(), fonts::text(size), color);
    job.wrap = TextWrapping::truncate_at_width(width);
    ui.fonts_mut(|fonts| fonts.layout_job(job))
}

/// Two values that can be typed, such as those of a range. `name` stands before them.
pub fn from_and_to(
    ui: &mut Ui,
    rect: Rect,
    name: &str,
    fields: [(Field, &'static str, &str); 2],
    active: Option<&(Field, Line)>,
    colors: &Colors,
) -> Option<Command> {
    let mut command = None;
    let mut left = rect.left();
    let mut write = |ui: &Ui, text: &str| {
        let galley = one_row(ui, text, 14.0, 200.0, colors.dim);
        let place = pos2(left, rect.center().y - galley.size().y / 2.0);
        left += galley.size().x + 6.0;
        ui.painter().galley(place, galley, colors.dim);
        left
    };
    let start = write(ui, &format!("{name} from"));
    let gap = 24.0;
    let width = ((rect.right() - start - gap - 6.0) / 2.0).clamp(20.0, 110.0);
    let [first, second] = fields;
    let place = |left| Rect::from_min_size(pos2(left, rect.top() + 2.0), vec2(width, ROW - 4.0));
    command = value(ui, place(start), first, active, colors).or(command);
    let middle = one_row(ui, "to", 14.0, gap, colors.dim);
    let x = start + width + (gap - middle.size().x) / 2.0;
    let corner = pos2(x, rect.center().y - middle.size().y / 2.0);
    ui.painter().galley(corner, middle, colors.dim);
    value(ui, place(start + width + gap), second, active, colors).or(command)
}

/// A value that can be typed after a click.
fn value(
    ui: &mut Ui,
    rect: Rect,
    (field, name, text): (Field, &'static str, &str),
    active: Option<&(Field, Line)>,
    colors: &Colors,
) -> Option<Command> {
    let inner = rect.shrink2(vec2(6.0, 1.0));
    if let Some((_, line)) = active.filter(|(active, _)| *active == field) {
        let stroke = Stroke::new(1.5, colors.accent[0]);
        let fill = colors.digit[0];
        ui.painter()
            .rect(rect, 4.0, fill, stroke, StrokeKind::Inside);
        let is_wrong = crate::session::read_number(line.text()).is_none();
        let look = display::Look {
            name,
            align: Align2::LEFT_CENTER,
            keeps_focus: false,
            keeps_tab: false,
            size: 14.0,
            mistake: (is_wrong && !line.text().is_empty()).then(|| 0..line.text().len()),
            closed: None,
            is_math: true,
            has_items: true,
        };
        return display::edit(ui, inner, line, look, colors).map(Command::Act);
    }
    let shown = display::shown_as(text);
    let full = format!("{name}: {shown}");
    // The text is drawn here, so that a long one is cut.
    let button = Button::new(Label::Text(""), &full).id(name).boxed();
    let is_clicked = button.show(ui, rect, colors).clicked();
    let galley = one_row(ui, &shown, 14.0, inner.width(), colors.text);
    let corner = pos2(inner.left(), rect.center().y - galley.size().y / 2.0);
    ui.painter().galley(corner, galley, colors.text);
    is_clicked.then_some(Command::Field(field))
}
