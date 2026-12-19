//! A line drawing of the RC003's face, laid out like the real remote: Power
//! and Voice on top, the ring with OK, then Back/Vol+, Home/Vol−, Menu/TV.
//! Clicking a button selects it.

use std::f32::consts::PI;

use iced::mouse;
use iced::widget::canvas::{self, Frame, Geometry, Path, Stroke, Text};
use iced::widget::text::Alignment;
use iced::{Color, Point, Rectangle, Renderer, Size, Theme, alignment};
use relink_keys::{Action, Button, Keymap};

use crate::Message;

pub const WIDTH: f32 = 180.0;
pub const HEIGHT: f32 = 500.0;

const RING: Point = Point::new(90.0, 175.0);
const RING_OUTER: f32 = 62.0;
const RING_INNER: f32 = 31.0;
const OK_RADIUS: f32 = 27.0;

enum Shape {
    Circle(Point, f32),
    /// A quarter of the ring around `angle` (radians, 0 = right, y down).
    Wedge(f32),
}

fn shape(button: Button) -> Shape {
    let small = |x, y| Shape::Circle(Point::new(x, y), 16.0);
    let large = |x, y| Shape::Circle(Point::new(x, y), 22.0);
    match button {
        Button::Power => small(60.0, 62.0),
        Button::Voice => small(120.0, 62.0),
        Button::Ok => Shape::Circle(RING, OK_RADIUS),
        Button::Right => Shape::Wedge(0.0),
        Button::Down => Shape::Wedge(PI / 2.0),
        Button::Left => Shape::Wedge(PI),
        Button::Up => Shape::Wedge(-PI / 2.0),
        Button::Back => large(64.0, 285.0),
        Button::VolumeUp => large(116.0, 285.0),
        Button::Home => large(64.0, 340.0),
        Button::VolumeDown => large(116.0, 340.0),
        Button::Menu => large(64.0, 395.0),
        Button::Tv => large(116.0, 395.0),
    }
}

/// The button under `point` (canvas coordinates).
pub fn hit(point: Point) -> Option<Button> {
    Button::ALL.into_iter().find(|&button| match shape(button) {
        Shape::Circle(center, radius) => point.distance(center) <= radius,
        Shape::Wedge(angle) => {
            let distance = point.distance(RING);
            let at = (point.y - RING.y).atan2(point.x - RING.x);
            let off = (at - angle + PI).rem_euclid(2.0 * PI) - PI;
            (RING_INNER..=RING_OUTER).contains(&distance) && off.abs() <= PI / 4.0
        }
    })
}

pub struct Remote<'a> {
    pub keymap: &'a Keymap,
    pub selected: Button,
}

impl canvas::Program<Message> for Remote<'_> {
    /// The hovered button.
    type State = Option<Button>;

    fn update(
        &self,
        hovered: &mut Option<Button>,
        event: &canvas::Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<canvas::Action<Message>> {
        let at = cursor.position_in(bounds).and_then(hit);
        match event {
            canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                at.map(|button| canvas::Action::publish(Message::Select(button)).and_capture())
            }
            canvas::Event::Mouse(mouse::Event::CursorMoved { .. } | mouse::Event::CursorLeft) if *hovered != at => {
                *hovered = at;
                Some(canvas::Action::request_redraw())
            }
            _ => None,
        }
    }

    fn draw(
        &self,
        hovered: &Option<Button>,
        renderer: &Renderer,
        theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let palette = theme.extended_palette();
        let mut frame = Frame::new(renderer, bounds.size());

        let body = Path::rounded_rectangle(Point::new(22.0, 12.0), Size::new(136.0, 476.0), 34.0.into());
        frame.fill(&body, palette.background.weak.color);
        frame.stroke(&body, Stroke::default().with_width(1.5).with_color(palette.background.strong.color));

        for button in Button::ALL {
            let assigned = self.keymap.get(button).is_none_or(|binding| binding.action != Action::None);
            let (fill, ink) = if button == self.selected {
                (palette.primary.base.color, palette.primary.base.text)
            } else if *hovered == Some(button) {
                (palette.primary.weak.color, palette.primary.weak.text)
            } else if matches!(button, Button::Power | Button::Voice) {
                // The small top buttons are the body's colour on the real remote.
                (palette.background.base.color, palette.background.base.text)
            } else {
                (palette.background.strongest.color, palette.background.strongest.text)
            };
            let ink = if assigned { ink } else { Color { a: 0.35, ..ink } };
            match shape(button) {
                Shape::Circle(center, radius) => {
                    let path = Path::circle(center, radius);
                    frame.fill(&path, fill);
                    if button == Button::Ok {
                        // The gap between OK and the ring.
                        frame.stroke(&path, Stroke::default().with_width(3.0).with_color(palette.background.weak.color));
                    }
                }
                Shape::Wedge(angle) => frame.fill(&wedge(angle), fill),
            }
            icon(&mut frame, button, ink);
        }
        vec![frame.into_geometry()]
    }

    fn mouse_interaction(&self, _hovered: &Option<Button>, bounds: Rectangle, cursor: mouse::Cursor) -> mouse::Interaction {
        match cursor.position_in(bounds).and_then(hit) {
            Some(_) => mouse::Interaction::Pointer,
            None => mouse::Interaction::default(),
        }
    }
}

/// Points along an arc, for paths drawn as polylines.
fn arc(center: Point, radius: f32, from: f32, to: f32) -> impl Iterator<Item = Point> {
    let steps = 24;
    (0..=steps).map(move |i| {
        let angle = from + (to - from) * i as f32 / steps as f32;
        Point::new(center.x + radius * angle.cos(), center.y + radius * angle.sin())
    })
}

fn polyline(points: impl IntoIterator<Item = Point>, close: bool) -> Path {
    Path::new(|builder| {
        for (i, point) in points.into_iter().enumerate() {
            if i == 0 { builder.move_to(point) } else { builder.line_to(point) }
        }
        if close {
            builder.close();
        }
    })
}

fn wedge(angle: f32) -> Path {
    let (from, to) = (angle - PI / 4.0 + 0.03, angle + PI / 4.0 - 0.03);
    polyline(arc(RING, RING_OUTER, from, to).chain(arc(RING, RING_INNER, to, from)), true)
}

fn icon(frame: &mut Frame, button: Button, ink: Color) {
    let line = Stroke::default().with_width(2.0).with_color(ink).with_line_cap(canvas::LineCap::Round);
    let at = |dx: f32, dy: f32, c: Point| Point::new(c.x + dx, c.y + dy);
    let label = |frame: &mut Frame, content: &str, center: Point, size: f32| {
        frame.fill_text(Text {
            content: content.into(),
            position: center,
            color: ink,
            size: size.into(),
            align_x: Alignment::Center,
            align_y: alignment::Vertical::Center,
            ..Text::default()
        });
    };
    let center = match shape(button) {
        Shape::Circle(center, _) => center,
        Shape::Wedge(angle) => {
            let mark = Point::new(RING.x + 47.0 * angle.cos(), RING.y + 47.0 * angle.sin());
            frame.fill(&Path::circle(mark, 2.5), ink);
            return;
        }
    };
    let c = center;
    match button {
        Button::Power => {
            frame.stroke(&polyline(arc(c, 7.0, -PI / 2.0 + 0.7, 3.0 * PI / 2.0 - 0.7), false), line);
            frame.stroke(&polyline([at(0.0, -9.0, c), at(0.0, -2.0, c)], false), line);
        }
        Button::Voice => {
            frame.stroke(&Path::rounded_rectangle(at(-3.5, -9.0, c), Size::new(7.0, 12.0), 3.5.into()), line);
            frame.stroke(&polyline(arc(at(0.0, -1.0, c), 7.0, 0.0, PI), false), line);
            frame.stroke(&polyline([at(0.0, 6.0, c), at(0.0, 9.0, c)], false), line);
        }
        Button::Ok => label(frame, "OK", c, 14.0),
        Button::Back => frame.stroke(&polyline([at(3.0, -7.0, c), at(-4.0, 0.0, c), at(3.0, 7.0, c)], false), line),
        Button::VolumeUp => {
            frame.stroke(&polyline([at(-6.0, 0.0, c), at(6.0, 0.0, c)], false), line);
            frame.stroke(&polyline([at(0.0, -6.0, c), at(0.0, 6.0, c)], false), line);
        }
        Button::VolumeDown => frame.stroke(&polyline([at(-6.0, 0.0, c), at(6.0, 0.0, c)], false), line),
        Button::Home => {
            frame.stroke(&polyline([at(-8.0, -1.0, c), at(0.0, -8.0, c), at(8.0, -1.0, c)], false), line);
            frame.stroke(&polyline([at(-5.5, -3.0, c), at(-5.5, 7.0, c), at(5.5, 7.0, c), at(5.5, -3.0, c)], false), line);
        }
        Button::Menu => {
            for dy in [-5.0, 0.0, 5.0] {
                frame.stroke(&polyline([at(-7.0, dy, c), at(7.0, dy, c)], false), line);
            }
        }
        Button::Tv => {
            let screen = Path::rounded_rectangle(at(-9.0, -7.0, c), Size::new(18.0, 14.0), 3.0.into());
            frame.stroke(&screen, line.with_width(1.5));
            label(frame, "TV", c, 8.0);
        }
        Button::Up | Button::Down | Button::Left | Button::Right => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_button_is_hit_at_its_centre() {
        for button in Button::ALL {
            let point = match shape(button) {
                Shape::Circle(center, _) => center,
                Shape::Wedge(angle) => Point::new(RING.x + 47.0 * angle.cos(), RING.y + 47.0 * angle.sin()),
            };
            assert_eq!(hit(point), Some(button), "{button:?}");
        }
        assert_eq!(hit(Point::new(5.0, 5.0)), None);
    }
}
