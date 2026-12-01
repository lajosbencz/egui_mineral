//! Fluent messages, locale formatting and [`I18n`], from [`egui_mineral_model::i18n`], plus the egui layout of a
//! [`Direction`] ([`DirectionExt`]).

use egui::Rangef;

pub use egui_mineral_model::i18n::*;

mod sealed {
    pub trait Sealed {}
    impl Sealed for super::Direction {}
}

/// Layout of a [`Direction`] in egui terms; sealed, implemented for [`Direction`] only.
pub trait DirectionExt: Copy + sealed::Sealed {
    /// Horizontal layout in reading order, vertically centered.
    fn row(self) -> egui::Layout;

    /// Vertical layout aligned to the reading start.
    fn column(self) -> egui::Layout;

    /// Logical "next" for a physical horizontal arrow key.
    fn forward_key(self) -> egui::Key;

    /// Left edge of `part`, given as offsets into `rect` from its reading-start edge.
    fn start_x(self, rect: egui::Rect, part: egui::Rangef) -> f32;

    /// [`Self::start_x`] within a horizontal span.
    fn span_x(self, span: egui::Rangef, part: egui::Rangef) -> f32;

    /// Direction measuring from `edge`: itself from the start, reversed from the end.
    #[must_use]
    fn measured_from(self, edge: crate::layout::Edge) -> Self;

    /// Left edge of `part`, given as offsets past `x` in reading order.
    fn offset_x(self, x: f32, part: egui::Rangef) -> f32;

    /// Span `width` wide from `x` toward the reading end; an infinite `width` stays NaN-free.
    fn span_from(self, x: f32, width: f32) -> egui::Rangef;

    /// Physical x of the reading-start edge of `rect`.
    fn start_edge(self, rect: egui::Rect) -> f32;

    /// Physical x of the reading-end edge of `rect`.
    fn end_edge(self, rect: egui::Rect) -> f32;

    /// `rect` laid out in left-to-right terms within `within`, mirrored horizontally for RTL.
    fn mirror(self, rect: egui::Rect, within: egui::Rect) -> egui::Rect;

    /// Horizontal alignment at the reading start.
    fn start_align(self) -> egui::Align;

    /// Horizontal alignment at the reading end.
    fn end_align(self) -> egui::Align;

    /// Cursor taking parts of `rect` in reading order from its start edge.
    fn cursor(self, rect: egui::Rect) -> RowCursor;

    /// Physical `x` in logical (reading-order) coordinates of `within`, and back.
    fn mirror_x(self, x: f32, within: egui::Rect) -> f32;
}

impl DirectionExt for Direction {
    fn row(self) -> egui::Layout {
        match self {
            Direction::Ltr => egui::Layout::left_to_right(egui::Align::Center),
            Direction::Rtl => egui::Layout::right_to_left(egui::Align::Center),
        }
    }

    fn column(self) -> egui::Layout {
        egui::Layout::top_down(self.start_align())
    }

    fn forward_key(self) -> egui::Key {
        match self {
            Direction::Ltr => egui::Key::ArrowRight,
            Direction::Rtl => egui::Key::ArrowLeft,
        }
    }

    fn start_x(self, rect: egui::Rect, part: egui::Rangef) -> f32 {
        self.span_x(rect.x_range(), part)
    }

    fn span_x(self, span: egui::Rangef, part: egui::Rangef) -> f32 {
        let start = match self {
            Direction::Ltr => span.min,
            Direction::Rtl => span.max,
        };
        self.offset_x(start, part)
    }

    fn measured_from(self, edge: crate::layout::Edge) -> Self {
        match edge {
            crate::layout::Edge::Start => self,
            crate::layout::Edge::End => self.reversed(),
        }
    }

    fn offset_x(self, x: f32, part: egui::Rangef) -> f32 {
        match self {
            Direction::Ltr => x + part.min,
            Direction::Rtl => x - part.max,
        }
    }

    fn span_from(self, x: f32, width: f32) -> egui::Rangef {
        match self {
            Direction::Ltr => egui::Rangef::new(x, x + width),
            Direction::Rtl => egui::Rangef::new(x - width, x),
        }
    }

    fn start_edge(self, rect: egui::Rect) -> f32 {
        self.span_x(rect.x_range(), Rangef::point(0.0))
    }

    fn end_edge(self, rect: egui::Rect) -> f32 {
        self.reversed().start_edge(rect)
    }

    fn mirror(self, rect: egui::Rect, within: egui::Rect) -> egui::Rect {
        match self {
            Direction::Ltr => rect,
            Direction::Rtl => egui::Rect::from_x_y_ranges(
                self.mirror_x(rect.right(), within)..=self.mirror_x(rect.left(), within),
                rect.y_range(),
            ),
        }
    }

    fn start_align(self) -> egui::Align {
        match self {
            Direction::Ltr => egui::Align::Min,
            Direction::Rtl => egui::Align::Max,
        }
    }

    fn end_align(self) -> egui::Align {
        self.reversed().start_align()
    }

    fn cursor(self, rect: egui::Rect) -> RowCursor {
        RowCursor {
            rect,
            dir: self,
            offset: 0.0,
        }
    }

    fn mirror_x(self, x: f32, within: egui::Rect) -> f32 {
        match self {
            Direction::Ltr => x,
            Direction::Rtl => within.left() + within.right() - x,
        }
    }
}

/// Reading-order layout of one row ([`Direction::cursor`]): parts advance from the start edge, mirrored in RTL.
#[derive(Clone, Copy, Debug)]
pub struct RowCursor {
    rect: egui::Rect,
    dir: Direction,
    offset: f32,
}

impl RowCursor {
    /// Moves `w` points toward the end edge.
    pub fn skip(&mut self, w: f32) {
        self.offset += w;
    }

    /// `w` x `h` slot at the cursor, vertically centered in the row; the cursor stays.
    pub fn peek(&self, w: f32, h: f32) -> egui::Rect {
        let x = self.dir.start_x(self.rect, Rangef::new(self.offset, self.offset + w));
        egui::Rect::from_min_size(egui::pos2(x, self.rect.center().y - h / 2.0), egui::vec2(w, h))
    }

    /// [`Self::peek`], then moves past the slot.
    pub fn take(&mut self, w: f32, h: f32) -> egui::Rect {
        let r = self.peek(w, h);
        self.skip(w);
        r
    }

    /// Physical x of the cursor: where the next part's start edge sits.
    pub fn x(&self) -> f32 {
        self.dir.start_x(self.rect, Rangef::point(self.offset))
    }

    /// Points taken from the start edge so far.
    pub fn offset(&self) -> f32 {
        self.offset
    }

    /// Row width left between the cursor and the end edge.
    pub fn remaining(&self) -> f32 {
        (self.rect.width() - self.offset).max(0.0)
    }
}

messages!(
    pub(crate) mod msg = "src/i18n/en-US.ftl",
    prefix = "mineral-",
    crate = crate,
    export = core_messages
);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn direction_places_parts_from_the_reading_start() {
        let r = egui::Rect::from_min_max(egui::pos2(10.0, 0.0), egui::pos2(110.0, 20.0));
        assert_eq!(Direction::Ltr.start_x(r, Rangef::new(5.0, 5.0 + 20.0)), 15.0);
        assert_eq!(Direction::Rtl.start_x(r, Rangef::new(5.0, 5.0 + 20.0)), 85.0);
        let part = egui::Rect::from_min_max(egui::pos2(15.0, 0.0), egui::pos2(35.0, 20.0));
        assert_eq!(Direction::Rtl.mirror(part, r).x_range(), egui::Rangef::new(85.0, 105.0));
        assert_eq!(Direction::Ltr.mirror(part, r), part);
        let mut c = Direction::Rtl.cursor(r);
        assert_eq!(c.take(20.0, 10.0).x_range(), egui::Rangef::new(90.0, 110.0));
        c.skip(4.0);
        assert_eq!(c.x(), 86.0);
        assert_eq!(c.remaining(), 76.0);
        assert_eq!(
            Direction::Rtl.sides("start", "end"),
            Sides {
                left: "end",
                right: "start"
            }
        );
        assert_eq!(
            (Direction::Rtl.start_edge(r), Direction::Rtl.end_edge(r)),
            (110.0, 10.0)
        );
        assert_eq!(Direction::Rtl.offset_x(50.0, Rangef::new(5.0, 5.0 + 10.0)), 35.0);
        assert_eq!(
            Direction::Rtl.span_from(50.0, f32::INFINITY),
            egui::Rangef::new(f32::NEG_INFINITY, 50.0)
        );
        assert_eq!((Direction::Ltr.slot(1, 7), Direction::Rtl.slot(1, 7)), (1, 5));
    }
}
