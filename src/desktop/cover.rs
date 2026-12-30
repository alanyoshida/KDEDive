//! Which parts of the screen the HUD paints, in squares.
use super::Rect;

const TILE: u32 = 16;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Cover {
    columns: u32,
    rows: u32,
    tiles: Vec<bool>,
}

impl Cover {
    pub(crate) fn new(width: u32, height: u32) -> Self {
        let (columns, rows) = (width.div_ceil(TILE), height.div_ceil(TILE));
        Self {
            columns,
            rows,
            tiles: vec![false; columns as usize * rows as usize],
        }
    }

    pub(crate) fn same_size(&self, other: &Self) -> bool {
        (self.columns, self.rows) == (other.columns, other.rows)
    }

    /// First and last column and row that a rectangle touches.
    fn span(&self, r: Rect) -> Option<(u32, u32, u32, u32)> {
        let edge = |at: i32, size: u32, count: u32| {
            let last = i64::from(at) + i64::from(size) - 1;
            let first = i64::from(at).max(0) / i64::from(TILE);
            let last = last.div_euclid(i64::from(TILE)).min(i64::from(count) - 1);
            (size > 0 && first <= last).then_some((first as u32, last as u32))
        };
        let (left, right) = edge(r.x, r.width, self.columns)?;
        let (top, bottom) = edge(r.y, r.height, self.rows)?;
        Some((left, right, top, bottom))
    }

    /// Ask again about every square the rectangle touches.
    pub(crate) fn update(&mut self, area: Rect, mut painted: impl FnMut(Rect) -> bool) {
        let Some((left, right, top, bottom)) = self.span(area) else {
            return;
        };
        for row in top..=bottom {
            for column in left..=right {
                self.tiles[(row * self.columns + column) as usize] = painted(Rect {
                    x: (column * TILE) as i32,
                    y: (row * TILE) as i32,
                    width: TILE,
                    height: TILE,
                });
            }
        }
    }

    pub(crate) fn add(&mut self, area: Rect) {
        self.update(area, |_| true);
    }

    pub(crate) fn merge(&mut self, other: &Self) {
        for (tile, other) in self.tiles.iter_mut().zip(&other.tiles) {
            *tile |= other;
        }
    }

    /// True when nothing is painted outside `other`.
    pub(crate) fn within(&self, other: &Self) -> bool {
        self.same_size(other) && self.tiles.iter().zip(&other.tiles).all(|(a, b)| !a || *b)
    }

    /// The painted squares as rectangles that do not overlap.
    pub(crate) fn areas(&self) -> Vec<Rect> {
        let mut areas: Vec<Rect> = Vec::new();
        for row in 0..self.rows {
            let mut column = 0;
            while column < self.columns {
                let start = column;
                while column < self.columns && self.tiles[(row * self.columns + column) as usize] {
                    column += 1;
                }
                if start == column {
                    column += 1;
                    continue;
                }
                let (x, y) = ((start * TILE) as i32, (row * TILE) as i32);
                let width = (column - start) * TILE;
                match areas
                    .iter_mut()
                    .find(|r| r.x == x && r.width == width && r.y + r.height as i32 == y)
                {
                    Some(above) => above.height += TILE,
                    None => areas.push(Rect {
                        x,
                        y,
                        width,
                        height: TILE,
                    }),
                }
            }
        }
        areas
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: i32, y: i32, width: u32, height: u32) -> Rect {
        Rect {
            x,
            y,
            width,
            height,
        }
    }

    #[test]
    fn areas_hold_every_painted_square_once() {
        let mut cover = Cover::new(100, 60);
        cover.add(rect(17, 1, 40, 40));
        cover.add(rect(-5, 33, 10, 200));
        assert_eq!(
            cover.areas(),
            [
                rect(16, 0, 48, 32),
                rect(0, 32, 64, 16),
                rect(0, 48, 16, 16)
            ]
        );
        cover.add(rect(200, 0, 10, 10));
        cover.add(rect(0, 0, 0, 10));
        cover.add(rect(-20, 0, 10, 10));
        assert_eq!(cover.areas().len(), 3);
    }

    #[test]
    fn growth_is_noticed_and_shrinking_is_not() {
        let mut before = Cover::new(64, 64);
        before.add(rect(0, 0, 32, 32));
        let mut now = before.clone();
        now.update(rect(0, 0, 16, 16), |_| false);
        assert!(now.within(&before));
        assert!(!before.within(&now));
        now.add(rect(50, 50, 1, 1));
        assert!(!now.within(&before));
        before.merge(&now);
        assert!(now.within(&before));
        assert!(!Cover::new(32, 64).within(&before));
    }
}
