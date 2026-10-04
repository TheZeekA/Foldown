use crate::settings::store::WindowState;

/// Windows reports minimized windows at (-32000, -32000).
const MINIMIZED_SENTINEL: i32 = -32000;
/// Smallest saved size worth restoring; anything smaller is a minimized/iconic rect.
const MIN_RESTORE_WIDTH: u32 = 400;
const MIN_RESTORE_HEIGHT: u32 = 300;
/// How much of the window must overlap a monitor for it to be reachable.
const MIN_VISIBLE_WIDTH: i64 = 200;
const MIN_VISIBLE_HEIGHT: i64 = 100;

/// A monitor's physical bounds: (x, y, width, height).
pub type MonitorRect = (i32, i32, u32, u32);

/// Returns true when the saved state describes a real, on-screen window.
/// Guards against minimized-at-close sentinels and monitors that were unplugged.
pub fn is_restorable(state: &WindowState, monitors: &[MonitorRect]) -> bool {
    if state.x <= MINIMIZED_SENTINEL || state.y <= MINIMIZED_SENTINEL {
        return false;
    }
    if state.width < MIN_RESTORE_WIDTH || state.height < MIN_RESTORE_HEIGHT {
        return false;
    }
    let (wx, wy) = (state.x as i64, state.y as i64);
    let (ww, wh) = (state.width as i64, state.height as i64);
    monitors.iter().any(|&(mx, my, mw, mh)| {
        let (mx, my, mw, mh) = (mx as i64, my as i64, mw as i64, mh as i64);
        let overlap_w = (wx + ww).min(mx + mw) - wx.max(mx);
        let overlap_h = (wy + wh).min(my + mh) - wy.max(my);
        overlap_w >= MIN_VISIBLE_WIDTH && overlap_h >= MIN_VISIBLE_HEIGHT
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(x: i32, y: i32, width: u32, height: u32) -> WindowState {
        WindowState {
            x,
            y,
            width,
            height,
            maximized: false,
        }
    }

    const MONITORS: &[MonitorRect] = &[(0, 0, 1920, 1200), (1920, 124, 1920, 1080)];

    #[test]
    fn rejects_minimized_sentinel() {
        assert!(!is_restorable(&state(-32000, -32000, 283, 245), MONITORS));
        assert!(!is_restorable(&state(-32000, -32000, 1280, 800), MONITORS));
    }

    #[test]
    fn rejects_tiny_sizes() {
        assert!(!is_restorable(&state(100, 100, 160, 28), MONITORS));
    }

    #[test]
    fn rejects_window_on_unplugged_monitor() {
        assert!(!is_restorable(&state(4000, 100, 1280, 800), MONITORS));
    }

    #[test]
    fn accepts_window_on_either_monitor() {
        assert!(is_restorable(&state(100, 100, 1280, 800), MONITORS));
        assert!(is_restorable(&state(2000, 200, 1280, 800), MONITORS));
    }

    #[test]
    fn accepts_window_partially_off_screen() {
        assert!(is_restorable(&state(-500, 50, 1280, 800), MONITORS));
    }
}
