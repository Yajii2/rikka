use rikka_compositor_geometry::{Direction, Logical, Point, Rect, Size};

const TARGET: f64 = 44.0;

const SPACING: f64 = 8.0;

const SIDES: [Direction; 4] = [
    Direction::Left,
    Direction::Right,
    Direction::Up,
    Direction::Down,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Aim {
    Tab,
    Side(Direction),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Guide {
    centre: Point<f64, Logical>,
}

impl Guide {
    pub fn over(pane: Rect<i32, Logical>) -> Self {
        Self {
            centre: pane.to_f64().centre(),
        }
    }

    pub fn targets(&self) -> impl Iterator<Item = (Aim, Rect<f64, Logical>)> + '_ {
        let step = TARGET + SPACING;
        let square = move |dx: f64, dy: f64| {
            Rect::new(
                Point::new(
                    self.centre.x + dx * step - TARGET / 2.0,
                    self.centre.y + dy * step - TARGET / 2.0,
                ),
                Size::new(TARGET, TARGET),
            )
        };
        std::iter::once((Aim::Tab, square(0.0, 0.0))).chain(SIDES.into_iter().map(move |side| {
            let (dx, dy) = offset(side);
            (Aim::Side(side), square(dx, dy))
        }))
    }

    pub fn aim_at(&self, point: Point<f64, Logical>) -> Option<Aim> {
        self.targets()
            .find(|(_, rect)| rect.contains(point))
            .map(|(aim, _)| aim)
    }
}

fn offset(side: Direction) -> (f64, f64) {
    match side {
        Direction::Left => (-1.0, 0.0),
        Direction::Right => (1.0, 0.0),
        Direction::Up => (0.0, -1.0),
        Direction::Down => (0.0, 1.0),
    }
}

pub fn landing(pane: Rect<i32, Logical>, aim: Aim) -> Rect<i32, Logical> {
    let Aim::Side(side) = aim else {
        return pane;
    };
    let (half_w, half_h) = (pane.size.w / 2, pane.size.h / 2);
    match side {
        Direction::Left => Rect::new(pane.loc, Size::new(half_w, pane.size.h)),
        Direction::Right => Rect::new(
            Point::new(pane.loc.x + pane.size.w - half_w, pane.loc.y),
            Size::new(half_w, pane.size.h),
        ),
        Direction::Up => Rect::new(pane.loc, Size::new(pane.size.w, half_h)),
        Direction::Down => Rect::new(
            Point::new(pane.loc.x, pane.loc.y + pane.size.h - half_h),
            Size::new(pane.size.w, half_h),
        ),
    }
}
