use crate::Error;
use std::sync::Arc;

pub type FieldId = usize;
pub const MIN_RADIUS: u8 = 1;
pub const MAX_RADIUS: u8 = 7;
pub(crate) const MAX_FIELDS: usize = 3 * MAX_RADIUS as usize * (MAX_RADIUS as usize + 1) + 1;

/// Immutable hexagonal geometry. IDs and neighbour order match the web game.
#[derive(Debug, PartialEq, Eq)]
pub struct Board {
    radius: u8,
    coordinates: Vec<(u8, u8)>,
    neighbors: Vec<Vec<FieldId>>,
    capacity: u32,
}

impl Board {
    /// Radius 3–7 matches the browser's selectable boards; 1–2 are useful
    /// small boards with the same rules.
    pub fn new(radius: u8) -> Result<Arc<Self>, Error> {
        if !(MIN_RADIUS..=MAX_RADIUS).contains(&radius) {
            return Err(Error::BoardRadius(radius));
        }
        let r = i16::from(radius);
        let width = usize::from(radius) * 2 + 1;
        let mut coordinates = Vec::new();
        let mut ids = vec![None; width * width];
        for x in 0..=2 * r {
            for y in 0..=2 * r {
                if (r..=3 * r).contains(&(x + y)) {
                    ids[x as usize * width + y as usize] = Some(coordinates.len());
                    coordinates.push((x as u8, y as u8));
                }
            }
        }
        // Lexicographic order is also ascending ID order in the JS geometry.
        let offsets = [(-1, 0), (-1, 1), (0, -1), (0, 1), (1, -1), (1, 0)];
        let neighbors: Vec<Vec<FieldId>> = coordinates
            .iter()
            .map(|&(x, y)| {
                offsets
                    .iter()
                    .filter_map(|&(dx, dy)| {
                        let nx = i16::from(x) + dx;
                        let ny = i16::from(y) + dy;
                        if nx < 0 || ny < 0 || nx > 2 * r || ny > 2 * r {
                            return None;
                        }
                        ids[nx as usize * width + ny as usize]
                    })
                    .collect()
            })
            .collect();
        let capacity = neighbors.iter().map(|n| n.len() as u32 - 1).sum();
        Ok(Arc::new(Self {
            radius,
            coordinates,
            neighbors,
            capacity,
        }))
    }

    pub fn radius(&self) -> u8 {
        self.radius
    }
    pub fn len(&self) -> usize {
        self.coordinates.len()
    }
    pub fn is_empty(&self) -> bool {
        self.coordinates.is_empty()
    }
    pub fn coordinates(&self, field: FieldId) -> Option<(u8, u8)> {
        self.coordinates.get(field).copied()
    }
    pub fn neighbors(&self, field: FieldId) -> Option<&[FieldId]> {
        self.neighbors.get(field).map(Vec::as_slice)
    }
    pub fn degree(&self, field: FieldId) -> Option<u16> {
        self.neighbors(field).map(|n| n.len() as u16)
    }
    /// Maximum total atoms possible on a fully stable board.
    pub fn stable_capacity(&self) -> u32 {
        self.capacity
    }

    pub(crate) fn adjacent(&self, field: FieldId) -> &[FieldId] {
        &self.neighbors[field]
    }
    pub(crate) fn threshold(&self, field: FieldId) -> u16 {
        self.neighbors[field].len() as u16
    }
}
