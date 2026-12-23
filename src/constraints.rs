//! Fixed placements and selvedges: validation, and the split into sparrow's internal items.
//!
//! Sparrow fixes whole items, so an Item with fixed copies becomes one demand-1 internal item per
//! fixed copy, plus one internal item for the remaining (free or selvedge) copies.
//! [`InternalItem`] maps every internal item back to the user's Item.

use crate::{ItemPy, StripPackingInstancePy, to_ext_orientation};
use jagua_rs::io::ext_repr::{
    ExtItem as BaseItem, ExtOrientation, ExtRotation, ExtSPolygon, ExtShape,
};
use jagua_rs::probs::spp::entities::SPInstance;
use jagua_rs::probs::spp::io::ext_repr::{ExtItem, ExtSPInstance};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use sparrow::constraints::{Constraints, PlacementConstraint, Side};

/// Angles (degrees) closer than this are the same orientation.
const ANGLE_TOLERANCE: f64 = 1e-3;

/// How far (shape units) the shape may bulge past a selvedge edge's line: Fashion Marker trusts
/// its outlines only to this curve-flattening tolerance.
const SELVEDGE_STRAIGHTNESS: f64 = 0.1;

/// Where an internal (sparrow) item comes from.
#[derive(Clone, Copy, Debug)]
pub struct InternalItem {
    /// Index of the user's Item.
    pub user: usize,
    /// Index into the Item's `fixed_placements`, for a fixed copy.
    pub fixed: Option<usize>,
}

#[derive(Clone, Copy, PartialEq)]
enum SelvedgeSide {
    Bottom,
    Top,
    Either,
}

fn parse_side(side: &str) -> Result<SelvedgeSide, String> {
    match side {
        "bottom" => Ok(SelvedgeSide::Bottom),
        "top" => Ok(SelvedgeSide::Top),
        "either" => Ok(SelvedgeSide::Either),
        _ => Err(format!(
            "selvedge side must be 'bottom', 'top' or 'either', not {side:?}"
        )),
    }
}

/// The shape's ring, without a repeated closing point.
fn ring(shape: &[(f32, f32)]) -> &[(f32, f32)] {
    match shape {
        [first, .., last] if shape.len() > 3 && first == last => &shape[..shape.len() - 1],
        _ => shape,
    }
}

fn angle_gap(a: f64, b: f64) -> f64 {
    ((a - b + 180.0).rem_euclid(360.0) - 180.0).abs()
}

/// The allowed orientations (degrees); None means free rotation. An empty list means [0].
fn allowed(item: &ItemPy) -> Option<Vec<f32>> {
    if let Some(step) = item.rotation_step {
        let count = (360.0 / step as f64).round() as u32; // `to_ext_rotation` checks that it divides 360
        return Some(
            (0..count)
                .map(|i| (i as f64 * 360.0 / count as f64) as f32)
                .collect(),
        );
    }
    item.allowed_orientations
        .as_ref()
        .map(|v| if v.is_empty() { vec![0.0] } else { v.clone() })
}

/// The allowed orientation equal to `angle`, if any (free rotation allows every angle).
fn matching_orientation(item: &ItemPy, angle: f64) -> Option<f32> {
    match allowed(item) {
        None => Some(angle as f32),
        Some(list) => list
            .into_iter()
            .find(|a| angle_gap(*a as f64, angle) <= ANGLE_TOLERANCE),
    }
}

/// Points of the ring, rotated (degrees) and translated, in f64.
fn placed(ring: &[(f32, f32)], rotation: f64, (tx, ty): (f64, f64)) -> Vec<(f64, f64)> {
    let (sin, cos) = rotation.to_radians().sin_cos();
    ring.iter()
        .map(|&(x, y)| {
            let (x, y) = (x as f64, y as f64);
            (x * cos - y * sin + tx, x * sin + y * cos + ty)
        })
        .collect()
}

/// Checks an Item on its own (the strip is checked in [`StripPackingInstancePy::constraints`]).
pub fn validate_item(item: &ItemPy) -> Result<(), String> {
    let id = &item.id;
    let ring = ring(&item.shape);
    if let Some(fixed) = &item.fixed_placements {
        if fixed.len() as u64 > item.demand.get() {
            return Err(format!(
                "Item {id}: {} fixed placements exceed its demand of {}",
                fixed.len(),
                item.demand
            ));
        }
        for (i, &(rotation, (x, y))) in fixed.iter().enumerate() {
            if ![rotation, x, y].iter().all(|v| v.is_finite()) {
                return Err(format!("Item {id}: fixed placement {i} is not finite"));
            }
            if matching_orientation(item, rotation as f64).is_none() {
                return Err(format!(
                    "Item {id}: fixed placement {i} has rotation {rotation}, which is not an allowed orientation"
                ));
            }
        }
    }
    if let Some((edge, side)) = &item.selvedge {
        parse_side(side).map_err(|e| format!("Item {id}: {e}"))?;
        if *edge >= ring.len() {
            return Err(format!(
                "Item {id}: selvedge edge {edge} does not exist ({} edges)",
                ring.len()
            ));
        }
        if ring[*edge] == ring[(*edge + 1) % ring.len()] {
            return Err(format!("Item {id}: selvedge edge {edge} has no length"));
        }
    }
    Ok(())
}

/// The (rotation in degrees, side) pairs that put the selvedge edge on a strip edge.
///
/// For the edge direction φ, a rotation of −φ or 180° − φ makes the edge horizontal. It is on
/// the bottom (top) line only if the rest of the shape lies above (below) it, to within
/// [`SELVEDGE_STRAIGHTNESS`], which also requires the edge to be on the convex hull.
pub fn edge_lines(item: &ItemPy) -> Result<Vec<(f32, Side)>, String> {
    let Some((edge, side)) = &item.selvedge else {
        return Ok(vec![]);
    };
    let side = parse_side(side)?;
    let ring = ring(&item.shape);
    let (p0, p1) = (ring[*edge], ring[(*edge + 1) % ring.len()]);
    let phi = ((p1.1 - p0.1) as f64)
        .atan2((p1.0 - p0.0) as f64)
        .to_degrees();
    let mut lines = vec![];
    for theta in [(-phi).rem_euclid(360.0), (180.0 - phi).rem_euclid(360.0)] {
        let Some(extreme) = extreme_side(ring, *edge, theta) else {
            continue;
        };
        let wanted = matches!(
            (side, extreme),
            (SelvedgeSide::Either, _)
                | (SelvedgeSide::Bottom, Side::Bottom)
                | (SelvedgeSide::Top, Side::Top)
        );
        if let (true, Some(rotation)) = (wanted, matching_orientation(item, theta)) {
            lines.push((rotation, extreme));
        }
    }
    if lines.is_empty() {
        return Err(format!(
            "Item {}: no allowed orientation puts selvedge edge {edge} on the strip edge \
             (the edge must lie on the shape's convex hull)",
            item.id
        ));
    }
    Ok(lines)
}

/// Whether the (horizontal) edge is the lowest or highest line of the shape at this rotation,
/// to within [`SELVEDGE_STRAIGHTNESS`].
fn extreme_side(ring: &[(f32, f32)], edge: usize, rotation: f64) -> Option<Side> {
    let points = placed(ring, rotation, (0.0, 0.0));
    let ys = points.iter().map(|p| p.1);
    let (min, max) = ys.fold((f64::MAX, f64::MIN), |(lo, hi), y| (lo.min(y), hi.max(y)));
    let edge_y = (points[edge].1 + points[(edge + 1) % points.len()].1) / 2.0;
    if edge_y <= min + SELVEDGE_STRAIGHTNESS {
        Some(Side::Bottom)
    } else if edge_y >= max - SELVEDGE_STRAIGHTNESS {
        Some(Side::Top)
    } else {
        None
    }
}

/// Exactly these angles (degrees), never mirrored.
fn only(angles: Vec<f32>) -> ExtOrientation {
    ExtOrientation {
        rotation: ExtRotation::Discrete { angles },
        reflection_axes: vec![],
    }
}

fn ext_item(id: usize, item: &ItemPy, demand: u64, orientation: ExtOrientation) -> ExtItem {
    ExtItem {
        base: BaseItem {
            id: id as u64,
            orientation,
            shape: ExtShape::SimplePolygon(ExtSPolygon(item.shape.clone())),
            min_quality: None,
        },
        demand,
    }
}

impl StripPackingInstancePy {
    /// Whether any Item has fixed copies or a selvedge.
    pub(crate) fn is_constrained(&self) -> bool {
        self.items.iter().any(|item| {
            item.selvedge.is_some()
                || item
                    .fixed_placements
                    .as_ref()
                    .is_some_and(|f| !f.is_empty())
        })
    }

    /// The sparrow instance: one internal item per fixed copy, one for the remaining copies.
    /// Without constraints, the internal items are the user's Items in order.
    pub(crate) fn to_ext_instance(
        &self,
        py: Python,
        min_item_separation: Option<f32>,
    ) -> PyResult<(ExtSPInstance, Vec<InternalItem>)> {
        let mut items = vec![];
        let mut mapping = vec![];
        for (user, item) in self.items.iter().enumerate() {
            // attributes are settable, so check again
            let orientation = to_ext_orientation(
                &item.allowed_orientations,
                item.rotation_step,
                item.reflection_axis,
            )
            .map_err(|e| {
                PyValueError::new_err(format!("Invalid Item '{}': {}", item.id, e.value(py)))
            })?;
            validate_item(item).map_err(PyValueError::new_err)?;
            let fixed = item.fixed_placements.as_deref().unwrap_or_default();
            for (index, &(rotation, _)) in fixed.iter().enumerate() {
                items.push(ext_item(items.len(), item, 1, only(vec![rotation])));
                mapping.push(InternalItem {
                    user,
                    fixed: Some(index),
                });
            }
            let remaining = item.demand.get() - fixed.len() as u64;
            if remaining > 0 {
                let orientation = match item.selvedge {
                    Some(_) => {
                        let lines = edge_lines(item).map_err(PyValueError::new_err)?;
                        only(lines.into_iter().map(|(r, _)| r).collect())
                    }
                    None => orientation,
                };
                items.push(ext_item(items.len(), item, remaining, orientation));
                mapping.push(InternalItem { user, fixed: None });
            }
        }
        let instance = ExtSPInstance {
            name: self.name.clone(),
            min_item_separation: min_item_separation.unwrap_or(0.0),
            strip_height: self.strip_height,
            items,
        };
        Ok((instance, mapping))
    }

    /// The sparrow constraints of the internal items.
    pub(crate) fn constraints(
        &self,
        instance: &SPInstance,
        mapping: &[InternalItem],
    ) -> Result<Constraints, String> {
        let per_item = mapping
            .iter()
            .enumerate()
            .map(|(id, internal)| {
                let item = &self.items[internal.user];
                Ok(match internal.fixed {
                    Some(index) => {
                        let (rotation, translation) =
                            item.fixed_placements.as_ref().expect("fixed copy")[index];
                        self.check_inside(item, index, rotation, translation)?;
                        PlacementConstraint::fixed_from_ext(
                            instance.item(id),
                            rotation,
                            translation,
                        )
                    }
                    None if item.selvedge.is_some() => {
                        PlacementConstraint::edge_lines(instance.item(id), &edge_lines(item)?)
                    }
                    None => PlacementConstraint::Free,
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        Constraints::new(instance, per_item)
    }

    /// A fixed copy must lie inside the strip (x ≥ 0, 0 ≤ y ≤ strip_height).
    fn check_inside(
        &self,
        item: &ItemPy,
        index: usize,
        rotation: f32,
        (x, y): (f32, f32),
    ) -> Result<(), String> {
        let height = self.strip_height as f64;
        let tolerance = f64::max(1e-3, 1e-4 * height);
        let points = placed(ring(&item.shape), rotation as f64, (x as f64, y as f64));
        let x_min = points.iter().map(|p| p.0).fold(f64::MAX, f64::min);
        let y_min = points.iter().map(|p| p.1).fold(f64::MAX, f64::min);
        let y_max = points.iter().map(|p| p.1).fold(f64::MIN, f64::max);
        if x_min < -tolerance || y_min < -tolerance || y_max > height + tolerance {
            return Err(format!(
                "Item {}: fixed placement {index} lies outside the strip",
                item.id
            ));
        }
        Ok(())
    }
}
