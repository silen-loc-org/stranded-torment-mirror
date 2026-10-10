#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Pos {
    pub x: usize,
    pub y: usize,
}

impl Pos {
    pub const fn new(x: usize, y: usize) -> Self {
        Self { x, y }
    }

    #[allow(clippy::cast_precision_loss)]
    pub fn center(self) -> ArenaPos {
        ArenaPos {
            x: self.x as f32 + 0.5,
            y: self.y as f32 + 0.5,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArenaPos {
    pub x: f32,
    pub y: f32,
}

impl ArenaPos {
    pub fn distance(self, other: Self) -> f32 {
        (other.x - self.x).hypot(other.y - self.y)
    }

    pub fn move_toward(self, target: Self, max_distance: f32) -> Self {
        let distance = self.distance(target);
        let step = max_distance.max(0.0);
        if distance <= step || distance <= f32::EPSILON {
            target
        } else {
            let ratio = step / distance;
            Self {
                x: self.x + (target.x - self.x) * ratio,
                y: self.y + (target.y - self.y) * ratio,
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tile {
    Floor,
    Wall,
}

pub struct Grid {
    pub width: usize,
    pub height: usize,
    tiles: Vec<Tile>,
}

impl Grid {
    pub fn arena() -> Self {
        let width = 14;
        let height = 12;
        Self {
            width,
            height,
            tiles: vec![Tile::Floor; width * height],
        }
    }

    fn index(&self, pos: Pos) -> Option<usize> {
        (pos.x < self.width && pos.y < self.height).then_some(pos.y * self.width + pos.x)
    }

    pub fn tile(&self, pos: Pos) -> Option<Tile> {
        self.index(pos).map(|i| self.tiles[i])
    }

    pub fn is_floor(&self, pos: Pos) -> bool {
        self.tile(pos) == Some(Tile::Floor)
    }

    pub fn is_player_side(&self, pos: Pos) -> bool {
        pos.x < self.width && pos.y >= self.height / 2 && pos.y < self.height
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tile_center_is_the_continuous_center_of_its_cell() {
        assert_eq!(Pos::new(2, 3).center(), ArenaPos { x: 2.5, y: 3.5 });
        assert_eq!(Pos::new(3, 3).center().x - Pos::new(2, 3).center().x, 1.0);
    }

    #[test]
    fn arena_distance_is_euclidean() {
        let start = ArenaPos { x: 0.0, y: 0.0 };
        let end = ArenaPos { x: 3.0, y: 4.0 };
        assert_eq!(start.distance(end), 5.0);
    }

    #[test]
    fn movement_toward_goal_can_end_between_tiles_without_overshooting() {
        let start = ArenaPos { x: 0.5, y: 0.5 };
        let goal = ArenaPos { x: 3.5, y: 0.5 };
        let fractional = start.move_toward(goal, 0.75);
        assert_eq!(fractional, ArenaPos { x: 1.25, y: 0.5 });
        assert_eq!(goal.move_toward(start, 8.0), start);
    }

    #[test]
    fn player_side_is_the_bottom_half_and_rejects_out_of_bounds_tiles() {
        let grid = Grid::arena();

        assert!(!grid.is_player_side(Pos::new(2, 5)));
        assert!(grid.is_player_side(Pos::new(2, 6)));
        assert!(grid.is_player_side(Pos::new(13, 11)));
        assert!(!grid.is_player_side(Pos::new(14, 6)));
        assert!(!grid.is_player_side(Pos::new(13, 12)));
    }
}
