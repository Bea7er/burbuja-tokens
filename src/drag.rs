//! Máquina de estados del arrastre. Sin ventanas: recibe puntos y devuelve puntos.

use crate::geometry::Point;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Drag {
    #[default]
    Idle,
    /// Botón pulsado, umbral sin superar. Guarda el cursor y la esquina iniciales.
    Pressed { cursor: Point, window: Point },
    /// Mismos valores iniciales: la esquina nueva nunca se acumula y no hay deriva.
    Moving { cursor: Point, window: Point },
}

impl Drag {
    pub fn press(&mut self, cursor: Point, window: Point) {
        *self = Drag::Pressed { cursor, window };
    }

    /// Nueva esquina, o `None` si no se superó el umbral o no hay nada agarrado.
    pub fn moved(&mut self, cursor: Point, threshold: Point) -> Option<Point> {
        let (start, window) = match *self {
            Drag::Idle => return None,
            Drag::Pressed { cursor, window } | Drag::Moving { cursor, window } => (cursor, window),
        };
        let (dx, dy) = (cursor.x - start.x, cursor.y - start.y);
        if !self.is_moving() && dx.abs() < threshold.x && dy.abs() < threshold.y {
            return None;
        }
        *self = Drag::Moving {
            cursor: start,
            window,
        };
        Some(Point {
            x: window.x + dx,
            y: window.y + dy,
        })
    }

    /// Vuelve a `Idle`. `true` solo si de verdad se estaba moviendo.
    pub fn release(&mut self) -> bool {
        let was_moving = self.is_moving();
        *self = Drag::Idle;
        was_moving
    }

    pub fn is_moving(&self) -> bool {
        matches!(self, Drag::Moving { .. })
    }
}
