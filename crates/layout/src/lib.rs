use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub type PaneId = Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Direction {
    /// Children run left-to-right (Split Right); the divider is vertical.
    Horizontal,
    /// Children run top-to-bottom (Split Down); the divider is horizontal.
    Vertical,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Layout {
    Pane(PaneId),
    Split {
        direction: Direction,
        ratio: f32,
        first: Box<Layout>,
        second: Box<Layout>,
    },
}

impl Layout {
    pub fn panes(&self) -> Vec<PaneId> {
        match self {
            Self::Pane(id) => vec![*id],
            Self::Split { first, second, .. } => {
                let mut ids = first.panes();
                ids.extend(second.panes());
                ids
            }
        }
    }
    pub fn valid(&self) -> bool {
        match self {
            Self::Pane(_) => true,
            Self::Split {
                ratio,
                first,
                second,
                ..
            } => *ratio > 0.0 && *ratio < 1.0 && first.valid() && second.valid(),
        }
    }
}

/// Logical-point geometry, independent of any UI toolkit or GPU.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}
impl Rect {
    pub fn center(self) -> [f32; 2] {
        [self.x + self.width / 2.0, self.y + self.height / 2.0]
    }
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Navigation {
    Left,
    Right,
    Up,
    Down,
}
#[derive(Debug, Clone)]
pub struct Divider {
    /// false = first child, true = second child; root split has an empty path.
    pub path: Vec<bool>,
    pub direction: Direction,
    pub rect: Rect,
    pub bounds: Rect,
    pub ratio: f32,
    pub min_ratio: f32,
    pub max_ratio: f32,
    pub span: f32,
}
#[derive(Debug, Clone, Default)]
pub struct Geometry {
    pub panes: Vec<(PaneId, Rect)>,
    pub dividers: Vec<Divider>,
}
impl Geometry {
    pub fn neighbor(&self, pane: PaneId, direction: Navigation) -> Option<PaneId> {
        let origin = self.panes.iter().find(|(id, _)| *id == pane)?.1;
        let [ox, oy] = origin.center();
        self.panes
            .iter()
            .filter(|(id, _)| *id != pane)
            .filter_map(|(id, r)| {
                let [x, y] = r.center();
                let (forward, overlap, perpendicular) = match direction {
                    Navigation::Left => (
                        ox - x,
                        (origin.y + origin.height).min(r.y + r.height) - origin.y.max(r.y),
                        (oy - y).abs(),
                    ),
                    Navigation::Right => (
                        x - ox,
                        (origin.y + origin.height).min(r.y + r.height) - origin.y.max(r.y),
                        (oy - y).abs(),
                    ),
                    Navigation::Up => (
                        oy - y,
                        (origin.x + origin.width).min(r.x + r.width) - origin.x.max(r.x),
                        (ox - x).abs(),
                    ),
                    Navigation::Down => (
                        y - oy,
                        (origin.x + origin.width).min(r.x + r.width) - origin.x.max(r.x),
                        (ox - x).abs(),
                    ),
                };
                // A directional neighbor must occupy that half-plane and overlap on
                // the perpendicular axis. Diagonal panes are not directional neighbors.
                (forward > 0.01 && overlap > 0.01)
                    .then_some((*id, forward * forward + perpendicular * perpendicular))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(id, _)| id)
    }
}
impl Layout {
    pub fn split(&mut self, pane: PaneId, new: PaneId, direction: Direction) -> bool {
        if pane == new || self.panes().contains(&new) {
            return false;
        }
        self.split_leaf(pane, new, direction)
    }
    fn split_leaf(&mut self, pane: PaneId, new: PaneId, direction: Direction) -> bool {
        match self {
            Self::Pane(id) if *id == pane => {
                *self = Self::Split {
                    direction,
                    ratio: 0.5,
                    first: Box::new(Self::Pane(pane)),
                    second: Box::new(Self::Pane(new)),
                };
                true
            }
            Self::Split { first, second, .. } => {
                first.split_leaf(pane, new, direction) || second.split_leaf(pane, new, direction)
            }
            _ => false,
        }
    }
    /// Removing the last leaf is refused: a tab never has an empty layout.
    pub fn remove_pane(&mut self, pane: PaneId) -> bool {
        match self {
            Self::Split { first, second, .. } => {
                if matches!(first.as_ref(), Self::Pane(id) if *id == pane) {
                    *self = *second.clone();
                    true
                } else if matches!(second.as_ref(), Self::Pane(id) if *id == pane) {
                    *self = *first.clone();
                    true
                } else {
                    first.remove_pane(pane) || second.remove_pane(pane)
                }
            }
            _ => false,
        }
    }
    pub fn equalize_splits(&mut self) {
        if let Self::Split {
            ratio,
            first,
            second,
            ..
        } = self
        {
            *ratio = 0.5;
            first.equalize_splits();
            second.equalize_splits();
        }
    }
    pub fn minimum_size(&self, gap: f32, leaf: [f32; 2]) -> [f32; 2] {
        match self {
            Self::Pane(_) => leaf,
            Self::Split {
                direction,
                first,
                second,
                ..
            } => {
                let a = first.minimum_size(gap, leaf);
                let b = second.minimum_size(gap, leaf);
                match direction {
                    Direction::Horizontal => [a[0] + gap + b[0], a[1].max(b[1])],
                    Direction::Vertical => [a[0].max(b[0]), a[1] + gap + b[1]],
                }
            }
        }
    }
    pub fn geometry(&self, bounds: Rect, gap: f32, minimum: [f32; 2]) -> Geometry {
        let mut geometry = Geometry::default();
        self.place(bounds, gap, minimum, &mut Vec::new(), &mut geometry);
        geometry
    }
    fn place(
        &self,
        bounds: Rect,
        gap: f32,
        minimum: [f32; 2],
        path: &mut Vec<bool>,
        geometry: &mut Geometry,
    ) {
        match self {
            Self::Pane(id) => geometry.panes.push((*id, bounds)),
            Self::Split {
                direction,
                ratio,
                first,
                second,
            } => {
                let a = first.minimum_size(gap, minimum);
                let b = second.minimum_size(gap, minimum);
                let axis = usize::from(*direction == Direction::Vertical);
                let length = if axis == 0 {
                    bounds.width
                } else {
                    bounds.height
                };
                let gap = gap.min(length.max(0.0));
                let span = (length - gap).max(0.0);
                let (lo, hi) = if span >= a[axis] + b[axis] && span > 0.0 {
                    let lo = a[axis] / span;
                    (lo, (1.0 - b[axis] / span).max(lo))
                } else {
                    let share = if a[axis] + b[axis] > 0.0 {
                        a[axis] / (a[axis] + b[axis])
                    } else {
                        0.5
                    };
                    (share, share)
                };
                let ratio = ratio.clamp(lo, hi);
                let offset = span * ratio;
                let mut first_rect = bounds;
                let mut second_rect = bounds;
                let mut divider = bounds;
                if axis == 0 {
                    first_rect.width = offset;
                    second_rect.x += offset + gap;
                    second_rect.width = span - offset;
                    divider.x += offset;
                    divider.width = gap;
                } else {
                    first_rect.height = offset;
                    second_rect.y += offset + gap;
                    second_rect.height = span - offset;
                    divider.y += offset;
                    divider.height = gap;
                }
                geometry.dividers.push(Divider {
                    path: path.clone(),
                    direction: *direction,
                    rect: divider,
                    bounds,
                    ratio,
                    min_ratio: lo,
                    max_ratio: hi,
                    span,
                });
                path.push(false);
                first.place(first_rect, gap, minimum, path, geometry);
                path.pop();
                path.push(true);
                second.place(second_rect, gap, minimum, path, geometry);
                path.pop();
            }
        }
    }
    pub fn resize_split(&mut self, path: &[bool], requested: f32, geometry: &Geometry) -> bool {
        if !requested.is_finite() {
            return false;
        }
        let Some(divider) = geometry.dividers.iter().find(|d| d.path == path) else {
            return false;
        };
        let mut node = self;
        for second in path {
            let Self::Split {
                first,
                second: other,
                ..
            } = node
            else {
                return false;
            };
            node = if *second { other } else { first };
        }
        let Self::Split { ratio, .. } = node else {
            return false;
        };
        // Keep serialized ratios strictly valid even in a window too small for minimums.
        let value = requested
            .clamp(divider.min_ratio, divider.max_ratio)
            .clamp(0.001, 0.999);
        let changed = (*ratio - value).abs() > f32::EPSILON;
        *ratio = value;
        changed
    }
    fn pane_path(&self, pane: PaneId, path: &mut Vec<bool>) -> bool {
        match self {
            Self::Pane(id) => *id == pane,
            Self::Split { first, second, .. } => {
                path.push(false);
                if first.pane_path(pane, path) {
                    return true;
                }
                path.pop();
                path.push(true);
                if second.pane_path(pane, path) {
                    return true;
                }
                path.pop();
                false
            }
        }
    }
    /// Move the nearest bordering divider 20 logical points in the named direction.
    /// Prefer the requested edge; at an outer edge, move the opposite divider.
    pub fn resize_pane(
        &mut self,
        pane: PaneId,
        direction: Navigation,
        points: f32,
        geometry: &Geometry,
    ) -> bool {
        let mut path = Vec::new();
        if !self.pane_path(pane, &mut path) {
            return false;
        }
        let axis = match direction {
            Navigation::Left | Navigation::Right => Direction::Horizontal,
            _ => Direction::Vertical,
        };
        let negative = matches!(direction, Navigation::Left | Navigation::Up);
        let candidates: Vec<_> = geometry
            .dividers
            .iter()
            .filter(|d| {
                d.direction == axis && d.path.len() < path.len() && path.starts_with(&d.path)
            })
            .collect();
        let divider = candidates
            .iter()
            .rev()
            .find(|d| path[d.path.len()] == negative)
            .copied()
            .or_else(|| candidates.last().copied());
        let Some(divider) = divider else {
            return false;
        };
        if divider.span <= 0.0 {
            return false;
        }
        self.resize_split(
            &divider.path,
            divider.ratio
                + if negative {
                    -points / divider.span
                } else {
                    points / divider.span
                },
            geometry,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn split_layout_round_trip() {
        let first = Uuid::new_v4();
        let second = Uuid::new_v4();
        let layout = Layout::Split {
            direction: Direction::Horizontal,
            ratio: 0.5,
            first: Box::new(Layout::Pane(first)),
            second: Box::new(Layout::Pane(second)),
        };
        let json = serde_json::to_string(&layout).unwrap();
        assert_eq!(serde_json::from_str::<Layout>(&json).unwrap(), layout);
        assert_eq!(layout.panes(), vec![first, second]);
        assert!(layout.valid());
        let invalid = Layout::Split {
            direction: Direction::Vertical,
            ratio: 1.0,
            first: Box::new(Layout::Pane(first)),
            second: Box::new(Layout::Pane(second)),
        };
        assert!(!invalid.valid());
    }
}

#[cfg(test)]
mod split_tests {
    use super::*;
    fn rect() -> Rect {
        Rect {
            x: 0.0,
            y: 0.0,
            width: 1000.0,
            height: 600.0,
        }
    }
    fn tree() -> (Layout, PaneId, PaneId, PaneId) {
        let a = Uuid::new_v4();
        let b = Uuid::new_v4();
        let c = Uuid::new_v4();
        let mut l = Layout::Pane(a);
        assert!(l.split(a, b, Direction::Horizontal));
        assert!(l.split(b, c, Direction::Vertical));
        (l, a, b, c)
    }
    #[test]
    fn right_and_down_geometry_are_not_reversed() {
        let (l, a, b, c) = tree();
        let g = l.geometry(rect(), 0.0, [0.0, 0.0]);
        assert_eq!(
            g.panes,
            vec![
                (
                    a,
                    Rect {
                        x: 0.0,
                        y: 0.0,
                        width: 500.0,
                        height: 600.0
                    }
                ),
                (
                    b,
                    Rect {
                        x: 500.0,
                        y: 0.0,
                        width: 500.0,
                        height: 300.0
                    }
                ),
                (
                    c,
                    Rect {
                        x: 500.0,
                        y: 300.0,
                        width: 500.0,
                        height: 300.0
                    }
                )
            ]
        );
        assert_eq!(g.dividers[0].direction, Direction::Horizontal);
        assert_eq!(g.dividers[1].direction, Direction::Vertical);
    }
    #[test]
    fn nested_splits_keep_ids_and_reject_duplicates_or_missing_targets() {
        let (mut l, a, b, c) = tree();
        let d = Uuid::new_v4();
        assert!(l.split(c, d, Direction::Horizontal));
        assert!(!l.split(a, b, Direction::Vertical));
        assert!(!l.split(Uuid::new_v4(), Uuid::new_v4(), Direction::Horizontal));
        assert_eq!(l.panes(), vec![a, b, c, d]);
        assert!(l.valid());
        let restored: Layout = serde_json::from_str(&serde_json::to_string(&l).unwrap()).unwrap();
        assert_eq!(l, restored);
    }
    #[test]
    fn removal_collapses_nested_and_root_siblings_without_emptying_tree() {
        let (mut l, a, b, c) = tree();
        assert!(l.remove_pane(b));
        assert_eq!(l.panes(), vec![a, c]);
        assert_eq!(l.geometry(rect(), 6.0, [160.0, 100.0]).dividers.len(), 1);
        assert!(l.remove_pane(a));
        assert_eq!(l, Layout::Pane(c));
        assert!(!l.remove_pane(c));
        assert!(!l.remove_pane(Uuid::new_v4()));
        assert!(l.valid());
        assert!(l.geometry(rect(), 6.0, [160.0, 100.0]).dividers.is_empty());
    }
    #[test]
    fn spatial_neighbors_use_geometry_not_creation_order() {
        let (l, a, b, c) = tree();
        let g = l.geometry(rect(), 6.0, [160.0, 100.0]);
        assert_eq!(g.neighbor(a, Navigation::Right), Some(b));
        assert_eq!(g.neighbor(b, Navigation::Down), Some(c));
        assert_eq!(g.neighbor(c, Navigation::Up), Some(b));
        assert_eq!(g.neighbor(c, Navigation::Left), Some(a));
        assert_eq!(g.neighbor(a, Navigation::Left), None);
        assert_eq!(g.neighbor(b, Navigation::Up), None);
        assert_eq!(g.neighbor(c, Navigation::Right), None);
    }
    #[test]
    fn resizing_clamps_nested_minimums_and_equalizes_ratios() {
        let (mut l, a, _, _) = tree();
        let g = l.geometry(rect(), 6.0, [160.0, 100.0]);
        assert!(l.resize_split(&[], 0.95, &g));
        let resized = l.geometry(rect(), 6.0, [160.0, 100.0]);
        assert!(resized
            .panes
            .iter()
            .all(|(_, r)| r.width >= 159.99 && r.height >= 99.99));
        assert!(!l.resize_split(&[true, true], 0.5, &g));
        assert!(!l.resize_split(&[], f32::NAN, &g));
        assert!(l.resize_split(&[true], 0.3, &resized));
        l.equalize_splits();
        assert!(l
            .geometry(rect(), 6.0, [160.0, 100.0])
            .dividers
            .iter()
            .all(|d| d.ratio == 0.5));
        let g = l.geometry(rect(), 6.0, [160.0, 100.0]);
        assert!(l.resize_pane(a, Navigation::Right, 20.0, &g));
        let next = l.geometry(rect(), 6.0, [160.0, 100.0]);
        assert!((next.panes[0].1.width - g.panes[0].1.width - 20.0).abs() < 0.01);
    }
    #[test]
    fn tiny_windows_have_finite_nonnegative_geometry() {
        let (l, _, _, _) = tree();
        for (width, height) in [(0.0, 0.0), (2.0, 1.0), (200.0, 90.0)] {
            let g = l.geometry(
                Rect {
                    width,
                    height,
                    ..rect()
                },
                6.0,
                [160.0, 100.0],
            );
            assert!(g.panes.iter().all(|(_, r)| r.width.is_finite()
                && r.height.is_finite()
                && r.width >= 0.0
                && r.height >= 0.0));
        }
    }
}

#[cfg(test)]
mod resize_direction_tests {
    use super::*;
    #[test]
    fn all_four_resize_directions_move_the_correct_divider() {
        let a = Uuid::new_v4();
        let b = Uuid::new_v4();
        let c = Uuid::new_v4();
        let mut l = Layout::Pane(a);
        l.split(a, b, Direction::Horizontal);
        l.split(b, c, Direction::Vertical);
        let bounds = Rect {
            x: 0.0,
            y: 0.0,
            width: 1000.0,
            height: 600.0,
        };
        for (pane, direction, axis, sign) in [
            (b, Navigation::Left, 0, -1.0),
            (a, Navigation::Right, 0, 1.0),
            (c, Navigation::Up, 1, -1.0),
            (b, Navigation::Down, 1, 1.0),
        ] {
            l.equalize_splits();
            let before = l.geometry(bounds, 6.0, [160.0, 100.0]);
            assert!(l.resize_pane(pane, direction, 20.0, &before));
            let after = l.geometry(bounds, 6.0, [160.0, 100.0]);
            let previous = before.dividers[axis].rect;
            let next = after.dividers[axis].rect;
            let delta = if axis == 0 {
                next.x - previous.x
            } else {
                next.y - previous.y
            };
            assert!((delta - 20.0 * sign).abs() < 0.01);
            assert!(l.valid());
        }
    }
}
