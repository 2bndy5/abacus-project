//! The graph and everything around it.

use super::keypad::{self, Button, Label, cell};
use super::{App, Command, Field, curves, display, grid, shade, theme::Colors};
use crate::session::{
    Action, Edit, Found, GraphAction, GraphLine, Look, Number, Plane, Refused, Slope,
};
use abacus_icons::icons;
use eframe::egui::{
    Color32, CursorIcon, EventFilter, Id, Key, Modifiers, Painter, PointerButton, Popup, Pos2,
    Rect, Response, Role, Sense, Shape, Stroke, StrokeKind, Ui, WidgetInfo, pos2, vec2,
};

/// The rows of the keys, with the row of menus above them.
const KEYS: f32 = 148.0;
/// What the graph should have, if there is any way.
const LEAST: f32 = 150.0;
/// What is said below the graph.
const READOUT: f32 = 62.0;
/// Its first row, which stays when there is little room.
const FIRST_ROW: f32 = 24.0;
/// What is said of an area.
const AREA: f32 = 76.0;
/// The width of the strip beside an axis where it can be dragged.
const STRIP: f32 = 18.0;

/// What is dragged.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Dragged {
    /// The whole plane.
    Plane,
    /// One axis: 0 is x.
    Axis(usize),
    /// The first or second edge of the area.
    Edge(usize),
}

fn graph(action: GraphAction) -> Command {
    Command::Act(Action::Graph(action))
}

/// The part of the window that takes the keys of the graph.
pub fn id() -> Id {
    Id::unique("graph")
}

/// Zooms at the middle.
pub fn zoom(mut view: Plane, is_closer: bool) -> Command {
    let factor = if is_closer { 0.8 } else { 1.25 };
    view.zoom(view.size.map(|size| size / 2.0), [factor; 2]);
    graph(GraphAction::View(view))
}

/// What a key does while the graph has the focus.
pub fn key(key: Key, modifiers: Modifiers, mut view: Plane) -> Option<Command> {
    let (x, y) = match key {
        Key::ArrowLeft => (-1, 0),
        Key::ArrowRight => (1, 0),
        Key::ArrowUp => (0, -1),
        Key::ArrowDown => (0, 1),
        _ => return None,
    };
    Some(graph(if modifiers.shift_only() {
        view.shift([x, y].map(|by| -40.0 * f64::from(by)));
        GraphAction::View(view)
    } else if modifiers.command_only() && x != 0 {
        GraphAction::Jump(x)
    } else if !modifiers.is_none() {
        return None;
    } else if x != 0 {
        GraphAction::Step(x)
    } else {
        GraphAction::Other(y)
    }))
}

/// A number without the mark of a rounded one, for copying.
pub fn plain(number: &Number) -> String {
    number.text.replace('…', "")
}

/// A number as it is shown.
fn shown(number: &Number) -> String {
    number.text.replace('-', "−")
}

/// What is special about a point.
fn describe(found: &[Found]) -> String {
    let names = found.iter().map(|found| match found {
        Found::Zero => "zero",
        Found::Peak => "peak",
        Found::Valley => "valley",
        Found::Crossing { .. } => "crossing",
        Found::CrossesItself => "crosses itself",
        Found::MeetsX => "on the x axis",
        Found::MeetsY => "on the y axis",
        Found::Level => "level",
        Found::Upright => "upright",
    });
    let mut names: Vec<_> = names.collect();
    names.dedup();
    // Where it is comes after what it is.
    names.sort_by_key(|name| name.starts_with("on the"));
    capital(&names.join(", "))
}

impl App {
    /// Everything below the header in graphing mode.
    pub(super) fn graphing(&mut self, ui: &mut Ui, rect: Rect, colors: &Colors) -> Vec<Command> {
        let mut commands = Vec::new();
        let is_new = self.renames != self.session.renames();
        if is_new {
            self.renames = self.session.renames();
            display::forget_undo(ui.ctx());
        }
        let is_keypad = self.view.is_keypad;
        let keys = if is_keypad { KEYS } else { 0.0 };
        let area = self.session.graph().area().map_or(0.0, |_| AREA);
        let is_short = !self.view.is_wide && rect.height() - READOUT - area - keys < 190.0;
        let readout = if is_short { FIRST_ROW } else { READOUT };
        let (list, keys, right) = if self.view.is_wide {
            let width = (rect.width() * 0.36).clamp(230.0, 330.0).round();
            let (left, right) = rect.split_left_right_at_x(rect.left() + width);
            let (list, keys) = left.split_top_bottom_at_y(left.bottom() - keys);
            (list, keys, right.with_min_x(right.left() + 8.0))
        } else {
            let content = curves::height(ui, self.session.graph(), rect.width(), colors);
            let free = rect.height() - readout - area - keys;
            let room = (free - LEAST).max(2.0 * curves::ROW);
            // Three lines and the button below them, with what the chosen one has.
            let most = if is_keypad { 3.0 } else { 5.5 } * curves::ROW;
            let height = content.min(most).min(room).round();
            let (list, below) = rect.split_top_bottom_at_y(rect.top() + height);
            let (right, keys) = below.split_top_bottom_at_y(below.bottom() - keys);
            (list, keys, right)
        };
        let field = self.field.as_ref();
        commands.extend(curves::list(
            ui,
            list,
            self.session.graph(),
            field,
            is_new,
            colors,
        ));
        let (right, area) = right.split_top_bottom_at_y((right.bottom() - area).round());
        let (place, readout) = right.split_top_bottom_at_y((right.bottom() - readout).round());
        commands.extend(self.plane(ui, place.shrink2(vec2(2.0, 4.0)).round(), colors));
        commands.extend(self.readout(ui, readout.shrink2(vec2(8.0, 0.0)), colors));
        if area.height() > 0.0 {
            commands.extend(self.area(ui, area.shrink2(vec2(8.0, 0.0)), colors));
        }
        if is_keypad {
            commands.extend(self.graph_keys(ui, keys, colors));
        }
        commands
    }

    fn graph_keys(&self, ui: &mut Ui, rect: Rect, colors: &Colors) -> Option<Command> {
        let (menus, keys) = rect.split_top_bottom_at_y(rect.top() + 28.0);
        let place = |from, to| cell(menus, 6, 1, from, 0).union(cell(menus, 6, 1, to, 0));
        let mut command = self.function_menus(ui, [place(0, 1), place(2, 3)], colors);
        let equals = Button::new(Label::Text("="), "y or r equals");
        if equals.show(ui, place(4, 4), colors).clicked() {
            command = Some(Command::Act(Action::Edit(Edit::Insert("=".into()))));
        }
        let back = Button::new(Label::Icon(icons::BACKSPACE), "Backspace");
        if back.show(ui, place(5, 5), colors).clicked() {
            command = Some(Command::Act(Action::Edit(Edit::Backspace)));
        }
        let line = self
            .field
            .as_ref()
            .map_or_else(|| self.session.line(), |(_, line)| line);
        let open = line.open_brackets();
        keypad::grid(
            ui,
            keys,
            &keypad::GRAPHING,
            false,
            |key| keypad::is_on_line(key, line, open),
            open,
            colors,
        )
        .or(command)
    }

    /// The plane with its curves.
    fn plane(&mut self, ui: &mut Ui, rect: Rect, colors: &Colors) -> Vec<Command> {
        let mut commands = Vec::new();
        let size = [rect.width().into(), rect.height().into()];
        if *self.session.graph().view()
            != (Plane {
                size,
                ..*self.session.graph().view()
            })
        {
            commands.push(graph(GraphAction::Size(size)));
        }
        let response = ui.interact(rect, id(), Sense::click_and_drag());
        response.widget_info(|| WidgetInfo::labeled(Role::Image, true, "Graph"));
        if response.has_focus() {
            let keys = EventFilter {
                horizontal_arrows: true,
                vertical_arrows: true,
                escape: true,
                ..EventFilter::default()
            };
            ui.memory_mut(|memory| memory.set_focus_lock_filter(id(), keys));
        }
        commands.extend(self.ask(rect, &response));
        if let Some(view) = self.move_view(ui, rect, &response) {
            // It is drawn in the new place at once.
            self.act(ui.ctx(), Action::Graph(GraphAction::View(view)));
        }

        let painter = ui.painter().with_clip_rect(rect);
        painter.rect_filled(rect, 4.0, colors.panel);
        let graph = self.session.graph();
        let view = graph.view();
        grid::draw(&painter, rect, view, colors);
        let shade = graph.area().and_then(|area| {
            let line = &graph.lines()[area.curve];
            let color = curve_color(line, colors).gamma_multiply(0.25);
            let mesh = shade::mesh(graph, rect, color)?;
            line.is_shown().then_some(mesh)
        });
        painter.extend(shade.map(Shape::mesh));
        for line in graph.lines().iter().filter(|line| line.is_shown()) {
            let mut color = curve_color(line, colors);
            if line.is_old() {
                color = color.lerp_to_gamma(colors.panel, 0.6);
            }
            for piece in line.pieces() {
                draw(&painter, rect, view, piece, Stroke::new(2.0, color));
            }
        }
        self.draw_edges(&painter, rect, colors);
        self.draw_asked(&painter, rect, colors);
        let (edge, width) = if response.has_focus() {
            (colors.text, 2.0)
        } else {
            (colors.edge, 1.0)
        };
        let edge = Stroke::new(width, edge);
        ui.painter()
            .rect_stroke(rect, 4.0, edge, StrokeKind::Inside);
        commands
    }

    /// What dragging at a place moves.
    fn part_at(&self, rect: Rect, place: Pos2) -> Dragged {
        let (x, y) = grid::axes(rect, self.session.graph().view());
        // The numbers stand below the one axis and left of the other, if they have room.
        let y = y.min(rect.bottom() - STRIP);
        let x = x.max(rect.left() + STRIP + 8.0);
        let is_x = (y - 3.0..=y + STRIP).contains(&place.y);
        let is_y = (x - STRIP - 8.0..=x + 3.0).contains(&place.x);
        if let Some(edge) = self.edge_at(rect, place) {
            return Dragged::Edge(edge);
        }
        match (is_x, is_y) {
            (true, false) => Dragged::Axis(0),
            (false, true) => Dragged::Axis(1),
            _ => Dragged::Plane,
        }
    }

    /// What dragging, the wheel and fingers make of the view.
    fn move_view(&mut self, ui: &Ui, rect: Rect, response: &Response) -> Option<Plane> {
        let mut view = *self.session.graph().view();
        let before = view;
        let local = |place: Pos2| [place.x - rect.left(), place.y - rect.top()].map(f64::from);
        let touches = ui.input(|input| input.multi_touch());
        if let Some(touches) = touches.filter(|touches| rect.contains(touches.center_pos)) {
            let by = touches.translation_delta;
            view.shift([by.x.into(), by.y.into()]);
            let factor = 1.0 / f64::from(touches.zoom_delta);
            view.zoom(local(touches.center_pos), [factor; 2]);
            self.view.dragged = None;
            return (view != before).then_some(view);
        }
        let origin = ui.input(|input| input.pointer.press_origin());
        if response.drag_started_by(PointerButton::Primary) {
            self.view.dragged = origin.map(|place| self.part_at(rect, place));
        }
        if !response.dragged_by(PointerButton::Primary) {
            self.view.dragged = None;
        }
        let pointer = ui.input(|input| input.pointer.latest_pos());
        if let (Some(dragged), Some(now)) = (self.view.dragged, pointer) {
            // The first step includes what was moved until it counted as dragging.
            let by = if response.drag_started() {
                now - origin.unwrap_or(now)
            } else {
                response.drag_delta()
            };
            match dragged {
                Dragged::Plane => view.shift([by.x.into(), by.y.into()]),
                Dragged::Edge(_) => {}
                Dragged::Axis(axis) => {
                    let center = view.size.map(|size| size / 2.0);
                    let fixed = view.place([0.0; 2])[axis];
                    // The other axis stays, or else the middle.
                    let is_seen = (0.0..=view.size[axis]).contains(&fixed);
                    let mut around = center;
                    if is_seen {
                        around[axis] = fixed;
                    }
                    let now = local(now)[axis] - around[axis];
                    let old = now - f64::from(by[axis]);
                    if now * old > 0.0 && now.abs() > 8.0 {
                        let mut factor = [1.0; 2];
                        factor[axis] = (old / now).clamp(0.5, 2.0);
                        view.zoom(around, factor);
                    }
                }
            }
        }
        if let Some(place) = response.hover_pos() {
            let (scroll, pinch) =
                ui.input(|input| (input.smooth_scroll_delta().y, input.zoom_delta()));
            let factor = f64::from((-scroll / 200.0).exp() / pinch);
            if factor != 1.0 {
                view.zoom(local(place), [factor; 2]);
            }
            let icon = match self
                .view
                .dragged
                .unwrap_or_else(|| self.part_at(rect, place))
            {
                Dragged::Axis(0) | Dragged::Edge(_) => CursorIcon::ResizeHorizontal,
                Dragged::Axis(_) => CursorIcon::ResizeVertical,
                Dragged::Plane if self.view.dragged.is_some() => CursorIcon::Grabbing,
                Dragged::Plane => CursorIcon::Default,
            };
            ui.ctx().set_cursor_icon(icon);
        }
        (view != before).then_some(view)
    }

    /// What the pointer asks for.
    fn ask(&mut self, rect: Rect, response: &Response) -> Vec<Command> {
        let session = &self.session;
        let local = |place: Pos2| [place.x - rect.left(), place.y - rect.top()].map(f64::from);
        let mut commands = Vec::new();
        if let (Some(Dragged::Edge(edge)), Some(place)) =
            (self.view.dragged, response.interact_pointer_pos())
        {
            let area = session.graph().area();
            let text = session.graph().edge_near(local(place));
            let is_new = |text: &String| area.is_some_and(|area| area.edges()[edge] != text);
            if let Some(text) = text.filter(is_new) {
                commands.push(graph(GraphAction::Edge(edge, text)));
            }
            return commands;
        }
        if response.dragged() {
            return commands;
        }
        let place = response.hover_pos();
        let place = place.and_then(|place| session.graph().near(local(place)));
        if place != self.view.pointed {
            self.view.pointed = place;
            commands.push(graph(GraphAction::Ask(place)));
        }
        if response.clicked_by(PointerButton::Primary) {
            let place = response.interact_pointer_pos();
            let place = place.and_then(|place| session.graph().near(local(place)));
            let is_pinned = place.is_some();
            for action in [
                GraphAction::Pin(false),
                GraphAction::Ask(place),
                GraphAction::Pin(is_pinned),
            ] {
                commands.push(graph(action));
            }
        }
        commands
    }

    /// The edge of the area that can be taken at a place.
    fn edge_at(&self, rect: Rect, place: Pos2) -> Option<usize> {
        let graph = self.session.graph();
        let area = graph.area()?;
        let line = graph.lines().get(area.curve)?;
        let points = graph.edge_points()?;
        let distances = [0, 1].map(|edge| {
            let end = if line.has_range() {
                points[edge]
            } else {
                [area.ends()[edge], 0.0]
            };
            let end = to_screen(rect, graph.view(), end);
            if line.has_range() {
                end.distance(place)
            } else {
                (end.x - place.x).abs()
            }
        });
        let nearest = usize::from(distances[1] <= distances[0]);
        (distances[nearest] <= 6.0).then_some(nearest)
    }

    fn draw_edges(&self, painter: &Painter, rect: Rect, colors: &Colors) {
        let graph = self.session.graph();
        let Some((area, points)) = graph.area().zip(graph.edge_points()) else {
            return;
        };
        let line = &graph.lines()[area.curve];
        if !line.is_shown() {
            return;
        }
        for (end, point) in area.ends().into_iter().zip(points) {
            if line.has_range() {
                let place = to_screen(rect, graph.view(), point);
                painter.circle(place, 5.0, colors.panel, Stroke::new(2.0, colors.text));
                continue;
            }
            let x = to_screen(rect, graph.view(), [end, 0.0]).x;
            let dashes = Shape::dashed_line(
                &[pos2(x, rect.top()), pos2(x, rect.bottom())],
                Stroke::new(1.25, colors.text),
                5.0,
                3.0,
            );
            painter.extend(dashes);
            let handle = Rect::from_center_size(pos2(x, rect.bottom() - 12.0), vec2(8.0, 14.0));
            painter.rect_filled(handle, 3.0, colors.text);
        }
    }

    /// The point that was asked for, with its tangent.
    fn draw_asked(&self, painter: &Painter, rect: Rect, colors: &Colors) {
        let graph = self.session.graph();
        let Some(asked) = graph.asked() else { return };
        let view = graph.view();
        let place = to_screen(rect, view, [asked.point[0].value, asked.point[1].value]);
        let along = match &asked.slope {
            Slope::Value(slope) => {
                let along = vec2(
                    (1.0 / view.scale[0]) as f32,
                    (-slope.value / view.scale[1]) as f32,
                );
                Some(along.normalized())
            }
            Slope::Upright => Some(vec2(0.0, 1.0)),
            Slope::None => None,
        };
        if let Some(along) = along.filter(|along| along.is_finite()) {
            let far = along * (rect.width() + rect.height());
            let ends = [place - far, place + far];
            painter.line_segment(ends, Stroke::new(1.5, colors.text.gamma_multiply(0.7)));
        }
        let color = curve_color(&graph.lines()[asked.place.curve], colors);
        let ring = if graph.is_pinned() {
            colors.text
        } else {
            colors.panel
        };
        painter.circle(place, 5.5, color, Stroke::new(2.0, ring));
    }

    /// What is said below the graph.
    fn readout(&self, ui: &mut Ui, rect: Rect, colors: &Colors) -> Option<Command> {
        let mut command = None;
        let graph = self.session.graph();
        let (first, below) = rect.split_top_bottom_at_y(rect.top() + FIRST_ROW);
        let (note, button) = first.split_left_right_at_x(first.right() - 60.0);
        let is_measured = graph.area().is_some();
        let is_possible = is_measured || graph.can_measure();
        let button = button.with_max_y(button.top() + 24.0);
        let area = Button::new(Label::Text("Area"), "Area").chosen(is_measured);
        let area = area.size(13.0).on(is_possible);
        if area.show(ui, button, colors).clicked() {
            command = Some(self::graph(GraphAction::Area(!is_measured)));
        }

        let write = |ui: &Ui, place: Rect, text: &str, size, color| {
            let galley = curves::one_row(ui, text, size, place.width(), color);
            let corner = pos2(place.left(), place.center().y - galley.size().y / 2.0);
            ui.painter().galley(corner, galley, color);
        };
        let Some(asked) = graph.asked() else {
            write(ui, note, "Angles are in radians", 14.0, colors.dim);
            display::name_place(ui, note, "angles", "Angles are in radians");
            if let Some(Err(_)) = graph.specials() {
                let text = "Too many special points to snap to";
                // Without the second row, this matters more.
                if below.height() > 0.0 {
                    let place = below.with_max_y(below.top() + 19.0);
                    write(ui, place, text, 14.0, colors.dim);
                    display::name_place(ui, place, "too many", text);
                }
            }
            return command;
        };
        let line = &graph.lines()[asked.place.curve];
        let name = match &asked.special {
            Some(found) => describe(found),
            None => display::shown_as(line.text()),
        };
        let [x, y] = asked.point.each_ref().map(shown);
        let slope = match &asked.slope {
            Slope::Value(slope) => format!("slope {}", shown(slope)),
            Slope::Upright => "slope upright".into(),
            Slope::None => "no slope here".into(),
        };
        if below.height() <= 0.0 {
            // One row has to do.
            let text = format!("({x}, {y})");
            write(ui, note, &text, 14.0, colors.text);
            display::name_place(
                ui,
                note,
                "point",
                &format!("{name}: x = {x}, y = {y}, {slope}"),
            );
            return command;
        }
        let dot = pos2(note.left() + 5.0, note.center().y);
        let color = curve_color(line, colors);
        ui.painter().circle_filled(dot, 4.5, color);
        write(
            ui,
            note.with_min_x(note.left() + 16.0),
            &name,
            14.0,
            colors.text,
        );
        display::name_place(
            ui,
            below,
            "point",
            &format!("{name}: x = {x}, y = {y}, {slope}"),
        );
        let (second, third) = below.split_top_bottom_at_y(below.center().y);
        let (left, right) = second.split_left_right_at_fraction(0.5);
        let copied = [
            (left, format!("x = {x}"), Some(&asked.point[0])),
            (right, format!("y = {y}"), Some(&asked.point[1])),
            (
                third,
                capital(&slope),
                match &asked.slope {
                    Slope::Value(slope) => Some(slope),
                    _ => None,
                },
            ),
        ];
        for (index, (place, text, number)) in copied.into_iter().enumerate() {
            write(ui, place, &text, 14.0, colors.text);
            command = copy(ui, place, index, number, colors).or(command);
        }
        command
    }

    /// What is said of an area.
    fn area(&self, ui: &mut Ui, rect: Rect, colors: &Colors) -> Vec<Command> {
        let mut commands = Vec::new();
        let graph = self.session.graph();
        let Some(area) = graph.area() else {
            return commands;
        };
        let (edges, below) = rect.split_top_bottom_at_y(rect.top() + curves::ROW);
        let ends = area.edges();
        let fields = [
            (Field::First, "First edge", ends[0]),
            (Field::Second, "Second edge", ends[1]),
        ];
        let line = &graph.lines()[area.curve];
        let name = match (line.has_range(), line.is_polar()) {
            (false, _) => "x",
            (true, true) => "θ",
            (true, false) => "t",
        };
        let field = self.field.as_ref();
        commands.extend(curves::from_and_to(ui, edges, name, fields, field, colors));

        let (second, third) = below.split_top_bottom_at_y(below.center().y);
        let others: Vec<_> = (graph.lines().iter().enumerate())
            .filter(|(index, other)| *index != area.curve && other.is_function())
            .collect();
        let (values, menu) = if line.is_function() && !others.is_empty() {
            third.split_left_right_at_fraction(0.5)
        } else {
            (third, Rect::NOTHING)
        };
        if menu.is_positive() {
            let text = |index: usize| display::shown_as(graph.lines()[index].text());
            let name = area.against.map_or("the x axis".into(), text);
            let short = if name.chars().count() > 12 {
                name.chars().take(11).chain(['…']).collect()
            } else {
                name.clone()
            };
            let label = format!("to {short}");
            let full = format!("To: {name}");
            let button = Button::new(Label::Menu("", &label), &full).id("against");
            let button = button.size(13.0).show(ui, menu, colors);
            Popup::from_toggle_button_response(&button).show(|ui| {
                let axis = (None, "The x axis".to_string());
                let others = others.iter().map(|(index, _)| (Some(*index), text(*index)));
                for (index, name) in std::iter::once(axis).chain(others) {
                    let (place, _) = ui.allocate_exact_size(vec2(190.0, 34.0), Sense::hover());
                    let button = Button::new(Label::Text(&name), &name);
                    if button.show(ui, place, colors).clicked() {
                        commands.push(self::graph(GraphAction::Against(index)));
                        ui.close();
                    }
                }
            });
        }

        let now = graph.measured();
        let color = if now.is_some() {
            colors.text
        } else {
            colors.dim
        };
        if graph.is_unmeasurable() {
            let text = "Finish the line to measure it";
            let galley = curves::one_row(ui, text, 14.0, below.width(), colors.dim);
            ui.painter().galley(second.min, galley, colors.dim);
            display::name_place(ui, second, "unfinished", text);
            return commands;
        }
        let Some(measured) = now.or(graph.last_measured()) else {
            display::label(ui, second.min, "Working…", colors.dim);
            return commands;
        };
        let (left, right) = second.split_left_right_at_fraction(0.5);
        let found = [
            ("Integral", &measured.integral),
            ("Area", &measured.area),
            ("Length", &measured.length),
        ];
        // The first two share a row if both have a value. Reasons take a whole one.
        let mut found = found
            .into_iter()
            .filter_map(|(name, found)| Some((name, found.as_ref()?)));
        let places = if measured.integral.is_some() && measured.area.is_some() {
            [left, right, values]
        } else {
            [second, values, Rect::NOTHING]
        };
        let refusal = |refused: &Refused| match refused {
            Refused::Gap => "the curve has a gap or no bound here",
            Refused::Unreliable => "no reliable value",
        };
        let first = found.clone().next();
        if let Some((name, Err(refused))) = first {
            // All of them fail for the same reason, more or less.
            let text = format!("{name}: {}", refusal(refused));
            let galley = curves::one_row(ui, &text, 14.0, below.width(), color);
            ui.painter().galley(second.min, galley, color);
            display::name_place(ui, second, name, &text);
            return commands;
        }
        for (place, (name, found)) in places.into_iter().zip(&mut found) {
            let (text, number) = match found {
                Ok(number) => (shown(number), Some(number)),
                Err(refused) => (refusal(refused).into(), None),
            };
            let galley = curves::one_row(ui, &format!("{name} {text}"), 14.0, place.width(), color);
            let corner = pos2(place.left(), place.center().y - galley.size().y / 2.0);
            ui.painter().galley(corner, galley, color);
            display::name_place(ui, place, name, &format!("{name}: {text}"));
            commands.extend(copy(ui, place, 10 + name.len(), number, colors));
        }
        commands
    }
}

/// Lets a right-click copy a number.
fn copy(
    ui: &Ui,
    place: Rect,
    index: usize,
    number: Option<&Number>,
    colors: &Colors,
) -> Option<Command> {
    let number = number?;
    // Without the focus, which would be a stop for the Tab key.
    let id = ui.scope_id().with(("copy a value", index));
    let response = ui.interact(place, id, Sense::CLICK);
    super::copy_menu(&response, colors).then(|| Command::CopyText(plain(number)))
}

fn capital(text: &str) -> String {
    let mut letters = text.chars();
    let first = letters.next().map(|letter| letter.to_ascii_uppercase());
    first.into_iter().chain(letters).collect()
}

fn curve_color(line: &GraphLine, colors: &Colors) -> Color32 {
    colors.curves[line.color() % colors.curves.len()]
}

/// Where a point is in the window. Those of an earlier view can be very far away.
pub fn to_screen(rect: Rect, view: &Plane, point: [f64; 2]) -> Pos2 {
    let [x, y] = view.place(point).map(|part| part.clamp(-1e5, 1e5) as f32);
    rect.min + vec2(x, y)
}

/// Draws an unbroken piece of a curve.
fn draw(painter: &Painter, rect: Rect, view: &Plane, piece: &[(f64, [f64; 2])], stroke: Stroke) {
    let place = |point: [f64; 2]| to_screen(rect, view, point);
    match piece {
        [] => {}
        [(_, point)] => {
            painter.circle_filled(place(*point), stroke.width / 2.0, stroke.color);
        }
        _ => {
            let points = piece.iter().map(|(_, point)| place(*point)).collect();
            painter.add(Shape::line(points, stroke));
        }
    }
}
