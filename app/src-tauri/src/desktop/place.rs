use tauri::{PhysicalPosition, PhysicalSize};

/// A rectangle on the screen, in physical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Area {
    position: PhysicalPosition<f64>,
    size: PhysicalSize<f64>,
}

impl Area {
    #[must_use]
    pub fn new(position: PhysicalPosition<f64>, size: PhysicalSize<f64>) -> Self {
        Self { position, size }
    }

    #[must_use]
    pub fn center(&self) -> PhysicalPosition<f64> {
        PhysicalPosition::new(
            self.position.x + self.size.width / 2.0,
            self.position.y + self.size.height / 2.0,
        )
    }

    /// Where a window of `size` goes that belongs to this tray icon: centred on it, on the side
    /// with more room, and inside `screen`, which is the screen without the taskbar.
    #[must_use]
    pub fn place_beside(&self, size: PhysicalSize<f64>, screen: &Self) -> PhysicalPosition<f64> {
        let y = if self.center().y > screen.center().y {
            self.position.y - size.height
        } else {
            self.position.y + self.size.height
        };
        PhysicalPosition::new(
            within(
                self.center().x - size.width / 2.0,
                size.width,
                screen.position.x,
                screen.size.width,
            ),
            within(y, size.height, screen.position.y, screen.size.height),
        )
    }
}

/// Moves `start` so that `length` fits between `from` and `from + room`. If it doesn't fit, its
/// start is what stays visible.
fn within(start: f64, length: f64, from: f64, room: f64) -> f64 {
    start.min(from + room - length).max(from)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(x: f64, y: f64, width: f64, height: f64) -> Area {
        Area::new(
            PhysicalPosition::new(x, y),
            PhysicalSize::new(width, height),
        )
    }

    #[test]
    fn the_popup_stays_on_the_screen() {
        let screen = area(0.0, 0.0, 1920.0, 1040.0);
        let popup = PhysicalSize::new(360.0, 480.0);
        let below = area(1880.0, 1050.0, 24.0, 24.0).place_beside(popup, &screen);
        assert_eq!(below, PhysicalPosition::new(1560.0, 560.0));
        let above = area(900.0, 0.0, 20.0, 30.0).place_beside(popup, &screen);
        assert_eq!(above, PhysicalPosition::new(730.0, 30.0));
    }
}
