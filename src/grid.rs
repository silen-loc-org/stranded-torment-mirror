use std::collections::VecDeque;

const DIRECTIONS: [(isize, isize); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];

fn neighbors(pos: Pos) -> impl Iterator<Item = Pos> {
    DIRECTIONS.into_iter().filter_map(move |(dx, dy)| {
        Some(Pos::new(
            pos.x.checked_add_signed(dx)?,
            pos.y.checked_add_signed(dy)?,
        ))
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Pos {
    pub x: usize,
    pub y: usize,
}

impl Pos {
    pub const fn new(x: usize, y: usize) -> Self {
        Self { x, y }
    }

    pub fn chebyshev(self, other: Self) -> usize {
        self.x.abs_diff(other.x).max(self.y.abs_diff(other.y))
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
    pub fn demo() -> Self {
        let width = 14;
        let height = 12;
        let mut grid = Self {
            width,
            height,
            tiles: vec![Tile::Floor; width * height],
        };
        // Broken wall runs leave useful cover and several routes across the arena.
        for x in 4..10 {
            if x != 7 {
                grid.set_wall(Pos::new(x, 5));
            }
        }
        for y in 2..8 {
            if y != 4 {
                grid.set_wall(Pos::new(8, y));
            }
        }
        for x in 2..6 {
            grid.set_wall(Pos::new(x, 9));
        }
        grid.set_wall(Pos::new(11, 6));
        grid.set_wall(Pos::new(12, 6));
        grid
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

    pub fn set_wall(&mut self, pos: Pos) {
        if let Some(index) = self.index(pos) {
            self.tiles[index] = Tile::Wall;
        }
    }

    pub fn has_los(&self, from: Pos, to: Pos) -> bool {
        // Bresenham ray; endpoints are excluded so an occupied target tile does not block itself.
        let (Ok(mut x0), Ok(mut y0), Ok(x1), Ok(y1)) = (
            isize::try_from(from.x),
            isize::try_from(from.y),
            isize::try_from(to.x),
            isize::try_from(to.y),
        ) else {
            return false;
        };
        let start = (x0, y0);
        let dx = (x1 - x0).abs();
        let sx = if x0 < x1 { 1 } else { -1 };
        let dy = -(y1 - y0).abs();
        let sy = if y0 < y1 { 1 } else { -1 };
        let mut error = dx + dy;
        loop {
            if (x0, y0) != start && (x0, y0) != (x1, y1) {
                let (Ok(tile_x), Ok(tile_y)) = (usize::try_from(x0), usize::try_from(y0)) else {
                    return false;
                };
                if self.tile(Pos::new(tile_x, tile_y)) == Some(Tile::Wall) {
                    return false;
                }
            }
            if x0 == x1 && y0 == y1 {
                return true;
            }
            let twice = 2 * error;
            if twice >= dy {
                error += dy;
                x0 += sx;
            }
            if twice <= dx {
                error += dx;
                y0 += sy;
            }
        }
    }

    pub fn next_step_toward<F>(&self, start: Pos, goal: Pos, mut blocked: F) -> Option<Pos>
    where
        F: FnMut(Pos) -> bool,
    {
        let mut queue = VecDeque::new();
        let mut first_step = vec![None; self.tiles.len()];
        let mut visited = vec![false; self.tiles.len()];
        let start_i = self.index(start)?;
        queue.push_back(start);
        visited[start_i] = true;
        while let Some(current) = queue.pop_front() {
            if current == goal {
                return first_step[self.index(current)?];
            }
            for next in neighbors(current) {
                let Some(index) = self.index(next) else {
                    continue;
                };
                if visited[index] || !self.is_floor(next) || (next != goal && blocked(next)) {
                    continue;
                }
                visited[index] = true;
                first_step[index] = if current == start {
                    Some(next)
                } else {
                    first_step[self.index(current)?]
                };
                queue.push_back(next);
            }
        }
        None
    }

    pub fn reachable_within<F>(&self, start: Pos, max_steps: usize, mut blocked: F) -> Vec<Pos>
    where
        F: FnMut(Pos) -> bool,
    {
        let Some(start_i) = self.index(start) else {
            return Vec::new();
        };
        let mut queue = VecDeque::from([(start, 0)]);
        let mut visited = vec![false; self.tiles.len()];
        visited[start_i] = true;
        let mut reachable = Vec::new();

        while let Some((current, distance)) = queue.pop_front() {
            if distance == max_steps {
                continue;
            }
            for next in neighbors(current) {
                let Some(index) = self.index(next) else {
                    continue;
                };
                if visited[index] || !self.is_floor(next) || blocked(next) {
                    continue;
                }
                visited[index] = true;
                reachable.push(next);
                queue.push_back((next, distance + 1));
            }
        }
        reachable
    }

    pub fn path_within<F>(
        &self,
        start: Pos,
        goal: Pos,
        max_steps: usize,
        mut blocked: F,
    ) -> Option<Vec<Pos>>
    where
        F: FnMut(Pos) -> bool,
    {
        let start_i = self.index(start)?;
        let goal_i = self.index(goal)?;
        let mut queue = VecDeque::from([(start, 0)]);
        let mut previous = vec![None; self.tiles.len()];
        let mut visited = vec![false; self.tiles.len()];
        visited[start_i] = true;

        while let Some((current, distance)) = queue.pop_front() {
            if current == goal {
                let mut path = Vec::new();
                let mut cursor = goal_i;
                while cursor != start_i {
                    let pos = Pos::new(cursor % self.width, cursor / self.width);
                    path.push(pos);
                    cursor = previous[cursor]?;
                }
                path.reverse();
                return Some(path);
            }
            if distance == max_steps {
                continue;
            }
            for next in neighbors(current) {
                let Some(index) = self.index(next) else {
                    continue;
                };
                if visited[index] || !self.is_floor(next) || blocked(next) {
                    continue;
                }
                visited[index] = true;
                previous[index] = self.index(current);
                queue.push_back((next, distance + 1));
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn walls_block_line_of_sight() {
        let grid = Grid::demo();
        assert!(!grid.has_los(Pos::new(3, 5), Pos::new(10, 5)));
        assert!(grid.has_los(Pos::new(1, 1), Pos::new(3, 1)));
    }

    #[test]
    fn bfs_returns_a_walkable_first_step() {
        let grid = Grid::demo();
        let start = Pos::new(3, 4);
        let goal = Pos::new(3, 7);
        let step = grid.next_step_toward(start, goal, |_| false).unwrap();
        assert_eq!(start.chebyshev(step), 1);
        assert!(grid.is_floor(step));
    }

    #[test]
    fn reachable_tiles_respect_range_walls_and_occupants() {
        let grid = Grid::demo();
        let start = Pos::new(3, 4);
        let blocked = Pos::new(3, 3);
        let reachable = grid.reachable_within(start, 2, |p| p == blocked);
        assert!(reachable.contains(&Pos::new(3, 5)));
        assert!(!reachable.contains(&blocked));
        assert!(!reachable.contains(&Pos::new(3, 7)));
        assert!(!reachable.contains(&Pos::new(4, 5)));
    }

    #[test]
    fn path_within_returns_a_walkable_route_to_the_destination() {
        let grid = Grid::demo();
        let start = Pos::new(3, 4);
        let goal = Pos::new(3, 6);
        let path = grid.path_within(start, goal, 3, |_| false).unwrap();
        assert_eq!(path.last(), Some(&goal));
        assert!(path.len() <= 3);
        assert!(path.iter().all(|pos| grid.is_floor(*pos)));
        assert_eq!(path.first(), Some(&Pos::new(3, 5)));
    }
}
