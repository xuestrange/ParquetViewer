//! Table rows share one logical offset API across the two scrolling modes.
//! GPUI measures wrapped rows. For the ordinary table, keep an integer row
//! anchor and lay out just the viewport, even while a CSV index is growing.
//! A single f32 pixel offset loses whole rows near the end of a large file.

use gpui::{
    AnyElement, App, Bounds, Div, InteractiveElement, IntoElement, ListAlignment, ListOffset,
    ParentElement, Pixels, Point, Size, Styled, Window, canvas, div, point, px, size,
};
use std::{cell::RefCell, ops::Range, rc::Rc};

#[derive(Clone)]
pub(crate) struct ListState {
    measured: gpui::ListState,
    estimate: Pixels,
    fixed: Rc<RefCell<Option<FixedRows>>>,
}

#[derive(Clone, Copy)]
struct FixedRows {
    count: usize,
    height: Pixels,
    top: ListOffset,
    viewport: Bounds<Pixels>,
    drag_height: Option<Pixels>,
}

fn row_start(item_ix: usize) -> ListOffset {
    ListOffset {
        item_ix,
        offset_in_item: px(0.),
    }
}

impl FixedRows {
    // Do arithmetic in local coordinates. Only the scrollbar needs to
    // express the full distance from row zero as a single pixel value.
    fn shift(&self, from: ListOffset, distance: Pixels) -> ListOffset {
        let height = f64::from(f32::from(self.height));
        let local = f64::from(f32::from(from.offset_in_item)) + f64::from(f32::from(distance));
        if !local.is_finite() {
            return row_start(from.item_ix.min(self.count));
        }
        let index =
            (from.item_ix.min(self.count) as i128).saturating_add((local / height).floor() as i128);
        if index < 0 {
            return row_start(0);
        }
        if index >= self.count as i128 {
            return row_start(self.count);
        }
        ListOffset {
            item_ix: index as usize,
            offset_in_item: px(local.rem_euclid(height) as f32),
        }
    }

    fn clamp(&self, top: ListOffset) -> ListOffset {
        let end = self.shift(row_start(self.count), -self.viewport.size.height);
        if (top.item_ix, top.offset_in_item) > (end.item_ix, end.offset_in_item) {
            end
        } else {
            top
        }
    }

    fn visible(&self) -> Range<usize> {
        let start = self.top.item_ix;
        if self.viewport.size.height <= px(0.) {
            return start..start;
        }
        let rows = ((self.viewport.size.height + self.top.offset_in_item) / self.height).ceil();
        start..start.saturating_add(rows as usize).min(self.count)
    }

    fn bounds(&self, index: usize) -> Bounds<Pixels> {
        let y = self.viewport.top() - self.top.offset_in_item
            + self.height * (index - self.top.item_ix) as f32;
        Bounds::new(
            point(self.viewport.left(), y),
            size(self.viewport.size.width, self.height),
        )
    }

    fn reveal(&mut self, index: usize) {
        let index = index.min(self.count.saturating_sub(1));
        if index <= self.top.item_ix || self.viewport.size.height < self.height {
            self.top = row_start(index);
        } else {
            let last = self.shift(row_start(index + 1), -self.viewport.size.height);
            if (last.item_ix, last.offset_in_item) > (self.top.item_ix, self.top.offset_in_item) {
                self.top = last;
            }
        }
    }

    fn splice(&mut self, range: Range<usize>, count: usize) {
        let start = range.start.min(self.count);
        let end = range.end.clamp(start, self.count);
        self.count = (self.count - (end - start)).saturating_add(count);
        if (start..end).contains(&self.top.item_ix) {
            self.top = row_start(start);
        } else if self.top.item_ix >= end {
            self.top.item_ix = (self.top.item_ix - (end - start)).saturating_add(count);
        }
    }

    fn content_height(&self) -> Pixels {
        self.height * self.count as f32
    }

    fn scroll_max(&self) -> Pixels {
        (self.drag_height.unwrap_or_else(|| self.content_height()) - self.viewport.size.height)
            .max(px(0.))
    }
}

impl ListState {
    #[cfg(test)]
    pub(crate) fn new(count: usize, alignment: ListAlignment, overdraw: Pixels) -> Self {
        Self::new_with_estimated_item_height(count, alignment, overdraw, px(0.))
    }

    pub(crate) fn new_with_estimated_item_height(
        count: usize,
        alignment: ListAlignment,
        overdraw: Pixels,
        estimate: Pixels,
    ) -> Self {
        let estimate = if f32::from(estimate).is_finite() {
            estimate.max(px(0.))
        } else {
            px(0.)
        };
        let measured = gpui::ListState::new(0, alignment, overdraw);
        measured.reset_with_uniform_height(count, estimate);
        Self {
            measured,
            estimate,
            fixed: Rc::default(),
        }
    }

    pub(crate) fn new_with_fixed_item_height(
        count: usize,
        alignment: ListAlignment,
        overdraw: Pixels,
        height: Pixels,
    ) -> Self {
        let state = Self::new_with_estimated_item_height(0, alignment, overdraw, height);
        state.set_fixed_item_height(Some(height));
        state.reset(count);
        state
    }

    pub(crate) fn set_fixed_item_height(&self, height: Option<Pixels>) {
        let height = height.filter(|h| *h > px(0.) && f32::from(*h).is_finite());
        if height == self.fixed_item_height() {
            return;
        }
        let count = self.item_count();
        let mut top = self.logical_scroll_top();
        let viewport = self.viewport_bounds();
        if let Some(height) = height {
            self.measured.reset(0);
            // The viewport can start several lines into a wrapped cell.
            // Keep that row at the top when those extra lines disappear.
            if top.offset_in_item >= height {
                top.offset_in_item = px(0.);
            }
            *self.fixed.borrow_mut() = Some(FixedRows {
                count,
                height,
                top,
                viewport,
                drag_height: None,
            });
        } else {
            self.fixed.borrow_mut().take();
            self.measured
                .reset_with_uniform_height(count, self.estimate);
            self.measured.scroll_to(top);
        }
    }

    pub(crate) fn fixed_item_height(&self) -> Option<Pixels> {
        self.fixed.borrow().as_ref().map(|rows| rows.height)
    }

    pub(crate) fn item_count(&self) -> usize {
        self.fixed
            .borrow()
            .as_ref()
            .map_or_else(|| self.measured.item_count(), |rows| rows.count)
    }

    pub(crate) fn reset(&self, count: usize) {
        if let Some(rows) = self.fixed.borrow_mut().as_mut() {
            rows.count = count;
            rows.top = row_start(0);
            rows.drag_height = None;
        } else {
            self.measured
                .reset_with_uniform_height(count, self.estimate);
        }
    }

    pub(crate) fn splice(&self, range: Range<usize>, count: usize) {
        if let Some(rows) = self.fixed.borrow_mut().as_mut() {
            rows.splice(range, count);
        } else {
            self.measured.splice(range, count);
            if count > 0 {
                self.measured
                    .clone()
                    .with_uniform_item_height(self.estimate);
            }
        }
    }

    pub(crate) fn logical_scroll_top(&self) -> ListOffset {
        self.fixed
            .borrow()
            .as_ref()
            .map_or_else(|| self.measured.logical_scroll_top(), |rows| rows.top)
    }

    pub(crate) fn scroll_to(&self, top: ListOffset) {
        if let Some(rows) = self.fixed.borrow_mut().as_mut() {
            rows.top = rows.shift(top, px(0.));
        } else {
            self.measured.scroll_to(top);
        }
    }

    pub(crate) fn scroll_by(&self, distance: Pixels) {
        if let Some(rows) = self.fixed.borrow_mut().as_mut() {
            rows.top = rows.clamp(rows.shift(rows.top, distance));
        } else {
            self.measured.scroll_by(distance);
        }
    }

    pub(crate) fn scroll_to_reveal_item(&self, index: usize) {
        if let Some(rows) = self.fixed.borrow_mut().as_mut() {
            rows.reveal(index);
        } else {
            self.measured.scroll_to_reveal_item(index);
        }
    }

    pub(crate) fn viewport_bounds(&self) -> Bounds<Pixels> {
        self.fixed
            .borrow()
            .as_ref()
            .map_or_else(|| self.measured.viewport_bounds(), |rows| rows.viewport)
    }

    pub(crate) fn bounds_for_item(&self, index: usize) -> Option<Bounds<Pixels>> {
        if let Some(rows) = self.fixed.borrow().as_ref() {
            rows.visible().contains(&index).then(|| rows.bounds(index))
        } else {
            self.measured.bounds_for_item(index)
        }
    }

    pub(crate) fn scrollbar_drag_started(&self) {
        if let Some(rows) = self.fixed.borrow_mut().as_mut() {
            rows.drag_height = Some(rows.content_height());
        } else {
            self.measured.scrollbar_drag_started();
        }
    }

    pub(crate) fn scrollbar_drag_ended(&self) {
        if let Some(rows) = self.fixed.borrow_mut().as_mut() {
            rows.drag_height = None;
        } else {
            self.measured.scrollbar_drag_ended();
        }
    }

    pub(crate) fn set_offset_from_scrollbar(&self, offset: Point<Pixels>) {
        if let Some(rows) = self.fixed.borrow_mut().as_mut() {
            rows.top = rows.shift(row_start(0), (-offset.y).clamp(px(0.), rows.scroll_max()));
        } else {
            self.measured.set_offset_from_scrollbar(offset);
        }
    }

    pub(crate) fn max_offset_for_scrollbar(&self) -> Size<Pixels> {
        let height = self.fixed.borrow().as_ref().map_or_else(
            || self.measured.max_offset_for_scrollbar().y,
            FixedRows::scroll_max,
        );
        size(px(0.), height)
    }

    pub(crate) fn scroll_px_offset_for_scrollbar(&self) -> Point<Pixels> {
        if let Some(rows) = self.fixed.borrow().as_ref() {
            point(
                px(0.),
                -(rows.height * rows.top.item_ix as f32 + rows.top.offset_in_item),
            )
        } else {
            self.measured.scroll_px_offset_for_scrollbar()
        }
    }

    // GPUI 0.3 clears even uniform size hints on its first layout and on
    // every width change. Let it invalidate an empty list before restoring
    // the estimates, so the full wrapped result remains reachable on frame one.
    fn prepare_width(&self, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
        if self.measured.viewport_bounds().size.width == bounds.size.width {
            return;
        }
        let count = self.measured.item_count();
        let top = self.measured.logical_scroll_top();
        let dragging = self.measured.is_scrollbar_dragging();
        self.measured.reset(0);
        let _ = window.transact(|window| {
            gpui::list(self.measured.clone(), |_, _, _| unreachable!())
                .size_full()
                .into_any_element()
                .prepaint_as_root(bounds.origin, bounds.size.into(), window, cx);
            // Keep the layout width but discard the temporary list's hitbox.
            Err::<(), ()>(())
        });
        self.measured
            .reset_with_uniform_height(count, self.estimate);
        self.measured.scroll_to(top);
        if dragging {
            self.measured.scrollbar_drag_started();
        }
    }
}

pub(crate) fn list(
    state: ListState,
    mut render: impl FnMut(usize, &mut Window, &mut App) -> AnyElement + 'static,
) -> Div {
    if state.fixed_item_height().is_none() {
        return div().child(
            canvas(
                move |bounds, window, cx| {
                    state.prepare_width(bounds, window, cx);
                    let mut list = gpui::list(state.measured, render)
                        .size_full()
                        .into_any_element();
                    list.prepaint_as_root(bounds.origin, bounds.size.into(), window, cx);
                    list
                },
                |_, mut list, window, cx| list.paint(window, cx),
            )
            .size_full(),
        );
    }

    // The table's outer scroll listener synchronizes the other pane and
    // requests a repaint after this listener has applied the vertical delta.
    let wheel = state.clone();
    div()
        .overflow_hidden()
        .on_scroll(move |event, _, _| {
            wheel.scroll_by(-event.delta.pixel_delta(px(20.)).y);
        })
        .child(
            canvas(
                move |bounds, window, cx| {
                    // Release the state borrow before calling into the viewer.
                    let rows = {
                        let mut fixed = state.fixed.borrow_mut();
                        let Some(rows) = fixed.as_mut() else {
                            return Vec::new();
                        };
                        rows.viewport = bounds;
                        rows.top = rows.clamp(rows.top);
                        *rows
                    };
                    rows.visible()
                        .map(|index| {
                            let mut row = render(index, window, cx);
                            let bounds = rows.bounds(index);
                            row.prepaint_as_root(bounds.origin, bounds.size.into(), window, cx);
                            row
                        })
                        .collect::<Vec<_>>()
                },
                |_, rows, window, cx| {
                    for mut row in rows {
                        row.paint(window, cx);
                    }
                },
            )
            .size_full(),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[gpui::test]
    fn changing_wrap_and_width_preserves_visible_rows_and_scroll_range(
        cx: &mut gpui::TestAppContext,
    ) {
        use gpui::{AppContext, Context, Render, test::TestWindowExt};

        struct Table(ListState);
        impl Render for Table {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                list(self.0.clone(), |_, _, _| {
                    div().w_full().h(px(28.)).into_any_element()
                })
                .size_full()
            }
        }

        let rows =
            ListState::new_with_fixed_item_height(10_000, ListAlignment::Top, px(28.), px(28.));
        rows.scroll_to(row_start(9_700));
        let handle = cx.open_window(size(px(200.), px(84.)), |_, _| Table(rows.clone()));
        for (width, height) in [
            (200., Some(px(28.))),
            (200., None),
            (300., None),
            (300., Some(px(28.))),
        ] {
            rows.set_fixed_item_height(height);
            cx.simulate_window_resize(handle.into(), size(px(width), px(84.)));
            cx.update_window(handle.into(), |_, window, cx| {
                window.render_frame(cx);
                assert_eq!(rows.logical_scroll_top(), row_start(9_700));
                assert_eq!(rows.bounds_for_item(9_700).unwrap().size.width, px(width));
                assert_eq!(rows.bounds_for_item(9_702).unwrap().bottom(), px(84.));
                assert_eq!(rows.max_offset_for_scrollbar().height, px(9_997. * 28.));
            })
            .unwrap();
        }
    }

    fn billion_rows() -> ListState {
        let state = ListState::new_with_fixed_item_height(
            1_000_000_000,
            ListAlignment::Top,
            px(120.),
            px(28.),
        );
        state.fixed.borrow_mut().as_mut().unwrap().viewport =
            Bounds::new(point(px(7.), px(10.)), size(px(200.), px(84.)));
        state
    }

    #[test]
    fn wheel_and_bounds_keep_fractional_pixels_far_down_the_table() {
        let state = billion_rows();
        assert_eq!(state.measured.item_count(), 0);
        state.scroll_to(row_start(900_000_000));
        state.scroll_by(px(0.5));
        assert_eq!(state.logical_scroll_top().offset_in_item, px(0.5));
        assert_eq!(state.bounds_for_item(900_000_000).unwrap().top(), px(9.5));
        assert_eq!(state.bounds_for_item(900_000_003).unwrap().top(), px(93.5));
        assert_eq!(state.bounds_for_item(900_000_004), None);
        state.scroll_by(-px(1.));
        assert_eq!(state.logical_scroll_top().item_ix, 899_999_999);
        assert_eq!(state.logical_scroll_top().offset_in_item, px(27.5));
        state.scroll_by(px(0.5));
        assert_eq!(state.logical_scroll_top(), row_start(900_000_000));
    }

    #[test]
    fn reveal_and_wheel_clamp_both_ends_of_a_large_viewport() {
        let state = billion_rows();
        state.scroll_to_reveal_item(999_999_999);
        state.scroll_by(px(100.));
        assert_eq!(state.logical_scroll_top(), row_start(999_999_997));
        assert_eq!(
            state.bounds_for_item(999_999_999).unwrap().bottom(),
            px(94.)
        );
        state.scroll_to_reveal_item(0);
        state.scroll_by(-px(100.));
        assert_eq!(state.logical_scroll_top(), row_start(0));
        state.reset(2);
        state.scroll_by(px(100.));
        assert_eq!(state.logical_scroll_top(), row_start(0));
        assert_eq!(state.max_offset_for_scrollbar().height, px(0.));
    }

    #[test]
    fn growing_csv_preserves_anchor_and_frozen_drag_range_without_per_row_state() {
        let state = billion_rows();
        state.scrollbar_drag_started();
        let max = state.max_offset_for_scrollbar().height;
        state.set_offset_from_scrollbar(point(px(0.), -max / 2.));
        let anchor = state.logical_scroll_top();
        state.splice(state.item_count()..state.item_count(), 5_000_000);
        assert_eq!(state.logical_scroll_top(), anchor);
        assert_eq!(state.measured.item_count(), 0);
        assert_eq!(state.max_offset_for_scrollbar().height, max);
        state.scrollbar_drag_ended();
        assert!(state.max_offset_for_scrollbar().height > max);
    }

    #[test]
    fn wrapped_insertions_have_height_hints_and_unwrapping_keeps_the_anchor_row() {
        let state =
            ListState::new_with_estimated_item_height(20, ListAlignment::Top, px(120.), px(28.));
        state.splice(0..1, 3);
        assert_eq!(state.max_offset_for_scrollbar().height, px(22. * 28.));
        state.scroll_to(ListOffset {
            item_ix: 10,
            offset_in_item: px(85.),
        });
        state.set_fixed_item_height(Some(px(28.)));
        assert_eq!(state.logical_scroll_top(), row_start(10));
        assert_eq!(state.measured.item_count(), 0);
    }
}
