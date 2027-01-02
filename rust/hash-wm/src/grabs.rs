//! Pointer grabs for HashWM (interactive window move).

use crate::compositor::HashWm;
use smithay::{
    desktop::Window,
    input::pointer::{
        AxisFrame, ButtonEvent, GestureHoldBeginEvent, GestureHoldEndEvent, GesturePinchBeginEvent,
        GesturePinchEndEvent, GesturePinchUpdateEvent, GestureSwipeBeginEvent,
        GestureSwipeEndEvent, GestureSwipeUpdateEvent, GrabStartData as PointerGrabStartData,
        MotionEvent, PointerGrab, PointerInnerHandle, RelativeMotionEvent,
    },
    reexports::wayland_server::protocol::wl_surface::WlSurface,
    utils::{Logical, Point},
};

/// Interactive move grab started by an `xdg_toplevel.move` request.
pub struct MoveSurfaceGrab {
    pub start_data: PointerGrabStartData<HashWm>,
    pub window: Window,
    pub initial_window_location: Point<i32, Logical>,
}

impl PointerGrab<HashWm> for MoveSurfaceGrab {
    fn motion(
        &mut self,
        data: &mut HashWm,
        handle: &mut PointerInnerHandle<'_, HashWm>,
        _focus: Option<(WlSurface, Point<f64, Logical>)>,
        event: &MotionEvent,
    ) {
        handle.motion(data, None, event);

        let delta = event.location - self.start_data.location;
        let new_location = self.initial_window_location.to_f64() + delta;
        let location = new_location.to_i32_round();
        data.space.map_element(self.window.clone(), location, true);
        if let Some(id) = data.window_ids.get(&self.window).copied() {
            data.wm.set_position(id, location.x, location.y);
        }
        data.mark_dirty();
    }

    fn relative_motion(
        &mut self,
        data: &mut HashWm,
        handle: &mut PointerInnerHandle<'_, HashWm>,
        focus: Option<(WlSurface, Point<f64, Logical>)>,
        event: &RelativeMotionEvent,
    ) {
        handle.relative_motion(data, focus, event);
    }

    fn button(
        &mut self,
        data: &mut HashWm,
        handle: &mut PointerInnerHandle<'_, HashWm>,
        event: &ButtonEvent,
    ) {
        handle.button(data, event);

        const BTN_LEFT: u32 = 0x110;
        if !handle.current_pressed().contains(&BTN_LEFT) {
            handle.unset_grab(self, data, event.serial, event.time, true);
        }
    }

    fn axis(
        &mut self,
        data: &mut HashWm,
        handle: &mut PointerInnerHandle<'_, HashWm>,
        details: AxisFrame,
    ) {
        handle.axis(data, details);
    }

    fn frame(&mut self, data: &mut HashWm, handle: &mut PointerInnerHandle<'_, HashWm>) {
        handle.frame(data);
    }

    fn gesture_swipe_begin(
        &mut self,
        data: &mut HashWm,
        handle: &mut PointerInnerHandle<'_, HashWm>,
        event: &GestureSwipeBeginEvent,
    ) {
        handle.gesture_swipe_begin(data, event);
    }

    fn gesture_swipe_update(
        &mut self,
        data: &mut HashWm,
        handle: &mut PointerInnerHandle<'_, HashWm>,
        event: &GestureSwipeUpdateEvent,
    ) {
        handle.gesture_swipe_update(data, event);
    }

    fn gesture_swipe_end(
        &mut self,
        data: &mut HashWm,
        handle: &mut PointerInnerHandle<'_, HashWm>,
        event: &GestureSwipeEndEvent,
    ) {
        handle.gesture_swipe_end(data, event);
    }

    fn gesture_pinch_begin(
        &mut self,
        data: &mut HashWm,
        handle: &mut PointerInnerHandle<'_, HashWm>,
        event: &GesturePinchBeginEvent,
    ) {
        handle.gesture_pinch_begin(data, event);
    }

    fn gesture_pinch_update(
        &mut self,
        data: &mut HashWm,
        handle: &mut PointerInnerHandle<'_, HashWm>,
        event: &GesturePinchUpdateEvent,
    ) {
        handle.gesture_pinch_update(data, event);
    }

    fn gesture_pinch_end(
        &mut self,
        data: &mut HashWm,
        handle: &mut PointerInnerHandle<'_, HashWm>,
        event: &GesturePinchEndEvent,
    ) {
        handle.gesture_pinch_end(data, event);
    }

    fn gesture_hold_begin(
        &mut self,
        data: &mut HashWm,
        handle: &mut PointerInnerHandle<'_, HashWm>,
        event: &GestureHoldBeginEvent,
    ) {
        handle.gesture_hold_begin(data, event);
    }

    fn gesture_hold_end(
        &mut self,
        data: &mut HashWm,
        handle: &mut PointerInnerHandle<'_, HashWm>,
        event: &GestureHoldEndEvent,
    ) {
        handle.gesture_hold_end(data, event);
    }

    fn start_data(&self) -> &PointerGrabStartData<HashWm> {
        &self.start_data
    }

    fn unset(&mut self, _data: &mut HashWm) {}
}
