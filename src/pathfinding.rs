use crate::entities::CombatRole;
use crate::grid::ArenaPos;

const OBSTACLE_CLEARANCE: f32 = 0.25;
const APPROACH_SAMPLES: usize = 24;
const EPSILON: f32 = 0.000_01;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArenaBounds {
    pub min: ArenaPos,
    pub max: ArenaPos,
}

impl ArenaBounds {
    fn contains(self, point: ArenaPos) -> bool {
        point.x >= self.min.x
            && point.x <= self.max.x
            && point.y >= self.min.y
            && point.y <= self.max.y
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Obstacle {
    pub min: ArenaPos,
    pub max: ArenaPos,
}

impl Obstacle {
    pub const fn new(min: ArenaPos, max: ArenaPos) -> Self {
        Self { min, max }
    }

    fn expanded(self, amount: f32) -> Self {
        Self {
            min: ArenaPos {
                x: self.min.x - amount,
                y: self.min.y - amount,
            },
            max: ArenaPos {
                x: self.max.x + amount,
                y: self.max.y + amount,
            },
        }
    }

    fn strictly_contains(self, point: ArenaPos) -> bool {
        point.x > self.min.x && point.x < self.max.x && point.y > self.min.y && point.y < self.max.y
    }
}

#[allow(clippy::cast_precision_loss)]
pub fn find_path_to_range(
    start: ArenaPos,
    target: ArenaPos,
    role: CombatRole,
    attack_range: f32,
    bounds: ArenaBounds,
    obstacles: &[Obstacle],
) -> Option<Vec<ArenaPos>> {
    if !bounds.contains(start) || !bounds.contains(target) {
        return None;
    }

    let blockers: Vec<Obstacle> = obstacles
        .iter()
        .copied()
        .map(|obstacle| obstacle.expanded(OBSTACLE_CLEARANCE))
        .collect();
    if blockers
        .iter()
        .any(|blocker| blocker.strictly_contains(start))
    {
        return None;
    }

    let desired_distance = match role {
        CombatRole::Melee => attack_range * 0.7,
        CombatRole::Ranged => attack_range * 0.9,
    }
    .max(0.25)
    .min(attack_range);

    let mut nodes = vec![start];
    let mut goal_indices = Vec::new();
    for sample in 0..APPROACH_SAMPLES {
        let angle = std::f32::consts::TAU * sample as f32 / APPROACH_SAMPLES as f32;
        let candidate = ArenaPos {
            x: target.x + angle.cos() * desired_distance,
            y: target.y + angle.sin() * desired_distance,
        };
        if bounds.contains(candidate)
            && !blockers
                .iter()
                .any(|blocker| blocker.strictly_contains(candidate))
        {
            goal_indices.push(nodes.len());
            nodes.push(candidate);
        }
    }

    for blocker in &blockers {
        for corner in [
            ArenaPos {
                x: blocker.min.x,
                y: blocker.min.y,
            },
            ArenaPos {
                x: blocker.min.x,
                y: blocker.max.y,
            },
            ArenaPos {
                x: blocker.max.x,
                y: blocker.min.y,
            },
            ArenaPos {
                x: blocker.max.x,
                y: blocker.max.y,
            },
        ] {
            if bounds.contains(corner)
                && !blockers.iter().any(|other| other.strictly_contains(corner))
            {
                nodes.push(corner);
            }
        }
    }

    let mut edges = vec![Vec::new(); nodes.len()];
    for first in 0..nodes.len() {
        for second in (first + 1)..nodes.len() {
            if segment_is_clear(nodes[first], nodes[second], &blockers) {
                let distance = nodes[first].distance(nodes[second]);
                edges[first].push((second, distance));
                edges[second].push((first, distance));
            }
        }
    }

    let (distances, previous) = shortest_paths_from_start(&edges);
    let goal = goal_indices
        .into_iter()
        .filter(|index| distances[*index].is_finite())
        .min_by(|first, second| distances[*first].total_cmp(&distances[*second]))?;

    let mut path = Vec::new();
    let mut current = goal;
    while current != 0 {
        path.push(nodes[current]);
        current = previous[current]?;
    }
    path.reverse();
    Some(path)
}

fn shortest_paths_from_start(edges: &[Vec<(usize, f32)>]) -> (Vec<f32>, Vec<Option<usize>>) {
    let mut distances = vec![f32::INFINITY; edges.len()];
    let mut previous = vec![None; edges.len()];
    let mut visited = vec![false; edges.len()];
    distances[0] = 0.0;

    for _ in 0..edges.len() {
        let Some(current) = (0..edges.len())
            .filter(|index| !visited[*index])
            .min_by(|first, second| distances[*first].total_cmp(&distances[*second]))
        else {
            break;
        };
        if !distances[current].is_finite() {
            break;
        }
        visited[current] = true;

        for &(next, edge_cost) in &edges[current] {
            let candidate = distances[current] + edge_cost;
            if candidate < distances[next] {
                distances[next] = candidate;
                previous[next] = Some(current);
            }
        }
    }

    (distances, previous)
}

fn segment_is_clear(start: ArenaPos, end: ArenaPos, obstacles: &[Obstacle]) -> bool {
    obstacles
        .iter()
        .all(|obstacle| !segment_intersects_interior(start, end, *obstacle))
}

fn segment_intersects_interior(start: ArenaPos, end: ArenaPos, obstacle: Obstacle) -> bool {
    let delta_x = end.x - start.x;
    let delta_y = end.y - start.y;
    let mut enter = 0.0_f32;
    let mut exit = 1.0_f32;

    for (origin, delta, minimum, maximum) in [
        (start.x, delta_x, obstacle.min.x, obstacle.max.x),
        (start.y, delta_y, obstacle.min.y, obstacle.max.y),
    ] {
        if delta.abs() <= EPSILON {
            if origin <= minimum || origin >= maximum {
                return false;
            }
            continue;
        }

        let first = (minimum - origin) / delta;
        let second = (maximum - origin) / delta;
        enter = enter.max(first.min(second));
        exit = exit.min(first.max(second));
        if enter >= exit {
            return false;
        }
    }

    exit > 0.0 && enter < 1.0 && enter < exit
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bounds() -> ArenaBounds {
        ArenaBounds {
            min: ArenaPos { x: 0.5, y: 0.5 },
            max: ArenaPos { x: 13.5, y: 11.5 },
        }
    }

    #[test]
    fn clear_route_does_not_detour() {
        let path = find_path_to_range(
            ArenaPos { x: 1.0, y: 6.0 },
            ArenaPos { x: 10.0, y: 6.0 },
            CombatRole::Ranged,
            2.0,
            bounds(),
            &[],
        )
        .expect("a clear route should exist");

        assert_eq!(path.len(), 1);
        assert!((path[0].distance(ArenaPos { x: 10.0, y: 6.0 }) - 1.8).abs() < 0.001);
    }

    #[test]
    fn route_detours_around_blocker() {
        let blocker = Obstacle::new(ArenaPos { x: 5.0, y: 4.0 }, ArenaPos { x: 7.0, y: 8.0 });
        let start = ArenaPos { x: 2.0, y: 6.0 };
        let target = ArenaPos { x: 10.0, y: 6.0 };
        let path = find_path_to_range(start, target, CombatRole::Ranged, 2.0, bounds(), &[blocker])
            .expect("the fighter can walk around the blocker");

        let mut previous = start;
        for waypoint in &path {
            assert!(segment_is_clear(
                previous,
                *waypoint,
                &[blocker.expanded(OBSTACLE_CLEARANCE)]
            ));
            previous = *waypoint;
        }
        assert!(path.len() >= 3);
        assert!(
            path.iter()
                .any(|point| point.y < blocker.min.y || point.y > blocker.max.y)
        );
    }

    #[test]
    fn route_respects_arena_bounds() {
        let blocker = Obstacle::new(ArenaPos { x: 5.0, y: 4.0 }, ArenaPos { x: 7.0, y: 8.0 });
        let path = find_path_to_range(
            ArenaPos { x: 2.0, y: 6.0 },
            ArenaPos { x: 10.0, y: 6.0 },
            CombatRole::Melee,
            1.0,
            bounds(),
            &[blocker],
        )
        .expect("a route exists within the arena");

        assert!(path.iter().all(|point| bounds().contains(*point)));
    }

    #[test]
    fn unreachable_attack_position_returns_no_path() {
        let barrier = Obstacle::new(ArenaPos { x: 6.0, y: 0.0 }, ArenaPos { x: 7.0, y: 12.0 });

        assert!(
            find_path_to_range(
                ArenaPos { x: 2.0, y: 6.0 },
                ArenaPos { x: 10.0, y: 6.0 },
                CombatRole::Melee,
                1.0,
                bounds(),
                &[barrier],
            )
            .is_none()
        );
    }

    #[test]
    fn melee_path_closes_in_more_than_ranged_path() {
        let start = ArenaPos { x: 1.0, y: 6.0 };
        let target = ArenaPos { x: 10.0, y: 6.0 };
        let ranged = find_path_to_range(start, target, CombatRole::Ranged, 4.0, bounds(), &[])
            .expect("ranged position exists");
        let melee = find_path_to_range(start, target, CombatRole::Melee, 1.0, bounds(), &[])
            .expect("melee position exists");

        assert!(melee.last().unwrap().distance(target) < ranged.last().unwrap().distance(target));
        assert!(melee.last().unwrap().distance(target) <= 1.0);
        assert!(ranged.last().unwrap().distance(target) <= 4.0);
    }
}
