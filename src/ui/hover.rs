//! Transparent overlay that maps the cursor to the nearest chart point index and draws a
//! vertical guide line. Stacked on top of a rasterized chart image so individual values
//! can be read without re-rasterizing on every mouse move.

use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer;
use iced::advanced::widget::{Tree, Widget};
use iced::advanced::{Clipboard, Shell};
use iced::{event, mouse, Color, Element, Event, Length, Rectangle, Size};

pub struct HoverScrubber<Message> {
    count: usize,
    /// Horizontal plot padding as a fraction of the widget width (left == right).
    pad_frac: f32,
    hovered: Option<usize>,
    line_color: Color,
    on_hover: Box<dyn Fn(Option<usize>) -> Message>,
}

impl<Message> HoverScrubber<Message> {
    pub fn new(
        count: usize,
        pad_frac: f32,
        hovered: Option<usize>,
        line_color: Color,
        on_hover: impl Fn(Option<usize>) -> Message + 'static,
    ) -> Self {
        Self {
            count,
            pad_frac,
            hovered,
            line_color,
            on_hover: Box::new(on_hover),
        }
    }
}

/// X coordinate (in widget space) of point `idx` out of `count`, matching the chart rasterizer.
pub fn x_for_index(bounds: Rectangle, pad_frac: f32, count: usize, idx: usize) -> f32 {
    let pad = bounds.width * pad_frac;
    let cw = (bounds.width - 2.0 * pad).max(1.0);
    if count <= 1 {
        bounds.x + pad + cw * 0.5
    } else {
        bounds.x + pad + cw * (idx as f32 / (count - 1) as f32)
    }
}

/// Nearest point index for an absolute cursor x coordinate.
pub fn index_at(bounds: Rectangle, pad_frac: f32, count: usize, x: f32) -> Option<usize> {
    if count == 0 {
        return None;
    }
    if count == 1 {
        return Some(0);
    }
    let pad = bounds.width * pad_frac;
    let cw = (bounds.width - 2.0 * pad).max(1.0);
    let t = ((x - bounds.x - pad) / cw).clamp(0.0, 1.0);
    Some(((t * (count - 1) as f32).round() as usize).min(count - 1))
}

impl<Message, Theme, Renderer> Widget<Message, Theme, Renderer> for HoverScrubber<Message>
where
    Renderer: renderer::Renderer,
{
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(&self, _tree: &mut Tree, _renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::Node::new(limits.resolve(Length::Fill, Length::Fill, Size::ZERO))
    }

    fn draw(
        &self,
        _tree: &Tree,
        renderer: &mut Renderer,
        _theme: &Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
        let Some(i) = self.hovered else {
            return;
        };
        if i >= self.count {
            return;
        }
        let b = layout.bounds();
        let x = x_for_index(b, self.pad_frac, self.count, i);
        renderer.fill_quad(
            renderer::Quad {
                bounds: Rectangle {
                    x: x - 0.75,
                    y: b.y,
                    width: 1.5,
                    height: b.height,
                },
                ..renderer::Quad::default()
            },
            self.line_color,
        );
    }

    fn on_event(
        &mut self,
        _state: &mut Tree,
        event: Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _viewport: &Rectangle,
    ) -> event::Status {
        if let Event::Mouse(mouse::Event::CursorMoved { .. } | mouse::Event::CursorLeft) = event {
            let b = layout.bounds();
            let new = cursor
                .position_over(b)
                .and_then(|p| index_at(b, self.pad_frac, self.count, p.x));
            if new != self.hovered {
                self.hovered = new;
                shell.publish((self.on_hover)(new));
            }
        }
        event::Status::Ignored
    }

    fn mouse_interaction(
        &self,
        _state: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &Renderer,
    ) -> mouse::Interaction {
        if cursor.is_over(layout.bounds()) && self.count > 0 {
            mouse::Interaction::Crosshair
        } else {
            mouse::Interaction::None
        }
    }
}

impl<'a, Message: 'a, Theme, Renderer> From<HoverScrubber<Message>> for Element<'a, Message, Theme, Renderer>
where
    Renderer: renderer::Renderer,
{
    fn from(w: HoverScrubber<Message>) -> Self {
        Element::new(w)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn index_mapping_round_trips_through_x_for_index() {
        let b = Rectangle {
            x: 10.0,
            y: 0.0,
            width: 500.0,
            height: 100.0,
        };
        let pad = 32.0 / 1960.0;
        for count in [1usize, 2, 7, 40] {
            for i in 0..count {
                let x = x_for_index(b, pad, count, i);
                assert_eq!(index_at(b, pad, count, x), Some(i));
            }
        }
        assert_eq!(index_at(b, pad, 0, 50.0), None);
    }
}
