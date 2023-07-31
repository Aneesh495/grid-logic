//! Comprehensive static unit validator for puzzle specs and compiled rule graphs.

use crate::coords::{is_region_connected, CellCoord, RegionLayout, STANDARD_MAX_SIZE};
use crate::error::{ValidationCode, ValidationDiagnostic, ValidationReport};
use crate::plugin::PluginRegistry;
use crate::rule_graph::RuleGraph;
use crate::spec::{PuzzleSpec, SCHEMA_VERSION};
use std::collections::HashSet;

/// Performs full static unit validation on a [`PuzzleSpec`].
pub fn validate_puzzle_spec(spec: &PuzzleSpec) -> ValidationReport {
    let mut diagnostics = Vec::new();
    let mut warnings = Vec::new();

    if spec.schema_version != SCHEMA_VERSION {
        diagnostics.push(ValidationDiagnostic::new(
            ValidationCode::MalformedSpecification,
            format!(
                "unsupported schema_version '{}', expected '{}'",
                spec.schema_version, SCHEMA_VERSION
            ),
            Vec::new(),
        ));
    }

    let size = spec.dims.size;
    if size < 2 {
        diagnostics.push(ValidationDiagnostic::new(
            ValidationCode::InvalidDimensions,
            format!("grid size must be >= 2, got {size}"),
            Vec::new(),
        ));
        return ValidationReport::failed(diagnostics, warnings);
    }

    if size > spec.profile.max_size {
        diagnostics.push(ValidationDiagnostic::new(
            ValidationCode::ProfileLimitExceeded,
            format!(
                "grid size {size} exceeds active profile max_size {}",
                spec.profile.max_size
            ),
            Vec::new(),
        ));
    }

    if size > STANDARD_MAX_SIZE && spec.profile.max_size <= STANDARD_MAX_SIZE {
        diagnostics.push(ValidationDiagnostic::new(
            ValidationCode::ProfileLimitExceeded,
            format!(
                "grid size {size} requires Extended64 or Custom profile (standard max is {STANDARD_MAX_SIZE})"
            ),
            Vec::new(),
        ));
    }

    let expected_cells = size * size;
    if spec.givens.len() != expected_cells {
        diagnostics.push(ValidationDiagnostic::new(
            ValidationCode::InvalidDimensions,
            format!(
                "givens length {} does not match {}x{} ({expected_cells})",
                spec.givens.len(),
                size,
                size
            ),
            Vec::new(),
        ));
    }

    // Validate layout geometry
    match &spec.dims.layout {
        RegionLayout::Rectangular {
            block_rows,
            block_cols,
        } => {
            if *block_rows == 0 || *block_cols == 0 || block_rows * block_cols != size {
                diagnostics.push(ValidationDiagnostic::new(
                    ValidationCode::BlockProductMismatch,
                    format!(
                        "rectangular block layout {block_rows}x{block_cols} does not multiply to grid size {size}"
                    ),
                    Vec::new(),
                ));
            }
        }
        RegionLayout::Jigsaw {
            regions,
            connectivity,
        } => {
            if regions.len() != expected_cells {
                diagnostics.push(ValidationDiagnostic::new(
                    ValidationCode::JigsawRegionMismatch,
                    format!(
                        "jigsaw regions vector length {} does not equal {expected_cells}",
                        regions.len()
                    ),
                    Vec::new(),
                ));
            } else {
                let mut per_region = vec![Vec::new(); size];
                for (idx, &r) in regions.iter().enumerate() {
                    if (r as usize) >= size {
                        diagnostics.push(ValidationDiagnostic::new(
                            ValidationCode::JigsawRegionMismatch,
                            format!("cell {idx} assigned invalid jigsaw region {r} >= {size}"),
                            vec![idx],
                        ));
                    } else {
                        per_region[r as usize].push(idx);
                    }
                }
                for (reg, cells) in per_region.iter().enumerate() {
                    if cells.len() != size {
                        diagnostics.push(ValidationDiagnostic::new(
                            ValidationCode::JigsawRegionSizeInvalid,
                            format!(
                                "jigsaw region {} has {} cells, expected {size}",
                                reg + 1,
                                cells.len()
                            ),
                            cells.clone(),
                        ));
                    } else if !is_region_connected(&spec.dims, cells, *connectivity) {
                        diagnostics.push(ValidationDiagnostic::new(
                            ValidationCode::JigsawDisconnected,
                            format!(
                                "jigsaw region {} violates {:?} connectivity policy",
                                reg + 1,
                                connectivity
                            ),
                            cells.clone(),
                        ));
                    }
                }
            }
        }
    }

    // Validate plugin compatibility
    let registry = PluginRegistry::builtin();
    registry.validate_all(spec, &mut diagnostics);

    // Validate given symbols range
    for (idx, &val) in spec.givens.iter().enumerate() {
        if val as usize > size {
            diagnostics.push(ValidationDiagnostic::new(
                ValidationCode::IllegalSymbol,
                format!("cell {idx} has illegal symbol {val} outside 0..={size}"),
                vec![idx],
            ));
        }
    }

    // Early return if geometry/layout is broken so rule graph checks don't index out of bounds
    if !diagnostics.is_empty() {
        return ValidationReport::failed(diagnostics, warnings);
    }

    // Validate killer cages
    let mut cage_seen_cells = HashSet::new();
    for cage in &spec.killer_cages {
        if cage.cells.is_empty() {
            diagnostics.push(
                ValidationDiagnostic::new(
                    ValidationCode::KillerEmptyCage,
                    format!("killer cage '{}' has no cells", cage.id),
                    Vec::new(),
                )
                .with_constraint(cage.id.clone()),
            );
            continue;
        }
        let mut local = HashSet::new();
        let mut oob = false;
        for &c in &cage.cells {
            if c >= expected_cells {
                oob = true;
                diagnostics.push(
                    ValidationDiagnostic::new(
                        ValidationCode::CoordinateOutOfBounds,
                        format!("killer cage '{}' references cell {c} >= {expected_cells}", cage.id),
                        vec![c],
                    )
                    .with_constraint(cage.id.clone()),
                );
            } else if !local.insert(c) {
                diagnostics.push(
                    ValidationDiagnostic::new(
                        ValidationCode::KillerDuplicateCell,
                        format!("killer cage '{}' lists cell {c} more than once", cage.id),
                        vec![c],
                    )
                    .with_constraint(cage.id.clone()),
                );
            } else if !spec.allow_overlapping_cages && !cage_seen_cells.insert(c) {
                diagnostics.push(
                    ValidationDiagnostic::new(
                        ValidationCode::KillerOverlappingCages,
                        format!(
                            "cell {c} belongs to multiple killer cages while allow_overlapping_cages is false"
                        ),
                        vec![c],
                    )
                    .with_constraint(cage.id.clone()),
                );
            }
        }
        if oob {
            continue;
        }
        let k = cage.cells.len();
        if cage.distinct && k > size {
            diagnostics.push(
                ValidationDiagnostic::new(
                    ValidationCode::KillerImpossibleSum,
                    format!(
                        "distinct killer cage '{}' has length {k} > alphabet size {size}",
                        cage.id
                    ),
                    cage.cells.clone(),
                )
                .with_constraint(cage.id.clone()),
            );
            continue;
        }
        let (min_sum, max_sum) = if cage.distinct {
            let min_s: u32 = (1..=k as u32).sum();
            let max_s: u32 = ((size - k + 1) as u32..=size as u32).sum();
            (min_s, max_s)
        } else {
            (k as u32, (k * size) as u32)
        };
        if cage.target < min_sum || cage.target > max_sum {
            diagnostics.push(
                ValidationDiagnostic::new(
                    ValidationCode::KillerImpossibleSum,
                    format!(
                        "killer cage '{}' target {} is outside feasible range [{min_sum}, {max_sum}] for length {k}",
                        cage.id, cage.target
                    ),
                    cage.cells.clone(),
                )
                .with_constraint(cage.id.clone()),
            );
        }
        // Check givens inside cage
        let mut given_sum: u32 = 0;
        let mut given_count = 0usize;
        for &c in &cage.cells {
            let v = spec.givens[c] as u32;
            if v > 0 {
                given_sum += v;
                given_count += 1;
            }
        }
        let rem = k - given_count;
        if given_sum > cage.target || (rem == 0 && given_sum != cage.target) {
            diagnostics.push(
                ValidationDiagnostic::new(
                    ValidationCode::KillerGivenOverflow,
                    format!(
                        "killer cage '{}' givens sum to {given_sum}, incompatible with target {}",
                        cage.id, cage.target
                    ),
                    cage.cells.clone(),
                )
                .with_constraint(cage.id.clone()),
            );
        }
    }

    // Validate thermometers
    for thermo in &spec.thermometers {
        if thermo.cells.len() < 2 {
            diagnostics.push(
                ValidationDiagnostic::new(
                    ValidationCode::ThermometerTooShort,
                    format!("thermometer '{}' must have at least 2 cells", thermo.id),
                    thermo.cells.clone(),
                )
                .with_constraint(thermo.id.clone()),
            );
            continue;
        }
        if thermo.cells.len() > size {
            diagnostics.push(
                ValidationDiagnostic::new(
                    ValidationCode::ThermometerExceedsAlphabet,
                    format!(
                        "thermometer '{}' length {} exceeds strict monotonicity limit {size}",
                        thermo.id,
                        thermo.cells.len()
                    ),
                    thermo.cells.clone(),
                )
                .with_constraint(thermo.id.clone()),
            );
            continue;
        }
        let mut seen = HashSet::new();
        let mut valid_coords = true;
        for &c in &thermo.cells {
            if c >= expected_cells {
                valid_coords = false;
                diagnostics.push(
                    ValidationDiagnostic::new(
                        ValidationCode::CoordinateOutOfBounds,
                        format!("thermometer '{}' cell {c} is out of bounds", thermo.id),
                        vec![c],
                    )
                    .with_constraint(thermo.id.clone()),
                );
            } else if !seen.insert(c) {
                diagnostics.push(
                    ValidationDiagnostic::new(
                        ValidationCode::ThermometerDuplicateCell,
                        format!("thermometer '{}' repeats cell {c}", thermo.id),
                        vec![c],
                    )
                    .with_constraint(thermo.id.clone()),
                );
            }
        }
        if valid_coords {
            let len = thermo.cells.len();
            for (pos, &c) in thermo.cells.iter().enumerate() {
                let v = spec.givens[c] as usize;
                if v != 0 {
                    let min_allowed = pos + 1;
                    let max_allowed = size - (len - 1 - pos);
                    if v < min_allowed || v > max_allowed {
                        diagnostics.push(
                            ValidationDiagnostic::new(
                                ValidationCode::ThermometerMonotonicityViolation,
                                format!(
                                    "thermometer '{}' given {v} at position {pos} violates strict bounds [{min_allowed}, {max_allowed}]",
                                    thermo.id
                                ),
                                vec![c],
                            )
                            .with_constraint(thermo.id.clone()),
                        );
                    }
                }
            }
            // Check pairwise givens along thermometer
            let mut prev: Option<(usize, u16)> = None;
            for (pos, &c) in thermo.cells.iter().enumerate() {
                let v = spec.givens[c];
                if v != 0 {
                    if let Some((p_pos, p_val)) = prev {
                        if v < p_val + (pos - p_pos) as u16 {
                            diagnostics.push(
                                ValidationDiagnostic::new(
                                    ValidationCode::ThermometerMonotonicityViolation,
                                    format!(
                                        "thermometer '{}' givens {p_val}@pos{p_pos} and {v}@pos{pos} cannot strictly increase",
                                        thermo.id
                                    ),
                                    vec![thermo.cells[p_pos], c],
                                )
                                .with_constraint(thermo.id.clone()),
                            );
                        }
                    }
                    prev = Some((pos, v));
                }
            }
        }
    }

    // Validate arrows
    for arrow in &spec.arrows {
        if arrow.bulb_cells.is_empty() {
            diagnostics.push(
                ValidationDiagnostic::new(
                    ValidationCode::ArrowEmptyBulb,
                    format!("arrow '{}' has an empty bulb", arrow.id),
                    Vec::new(),
                )
                .with_constraint(arrow.id.clone()),
            );
            continue;
        }
        if arrow.bulb_cells.len() > 2 {
            diagnostics.push(
                ValidationDiagnostic::new(
                    ValidationCode::ArrowInvalidBulbSize,
                    format!(
                        "arrow '{}' bulb has {} cells; only 1-cell or 2-cell pill bulbs are supported",
                        arrow.id,
                        arrow.bulb_cells.len()
                    ),
                    arrow.bulb_cells.clone(),
                )
                .with_constraint(arrow.id.clone()),
            );
            continue;
        }
        if arrow.shaft_cells.is_empty() {
            diagnostics.push(
                ValidationDiagnostic::new(
                    ValidationCode::ArrowEmptyShaft,
                    format!("arrow '{}' has an empty shaft", arrow.id),
                    Vec::new(),
                )
                .with_constraint(arrow.id.clone()),
            );
            continue;
        }
        let mut bulb_set = HashSet::new();
        let mut oob = false;
        for &c in &arrow.bulb_cells {
            if c >= expected_cells {
                oob = true;
                diagnostics.push(
                    ValidationDiagnostic::new(
                        ValidationCode::CoordinateOutOfBounds,
                        format!("arrow '{}' bulb cell {c} out of bounds", arrow.id),
                        vec![c],
                    )
                    .with_constraint(arrow.id.clone()),
                );
            } else {
                bulb_set.insert(c);
            }
        }
        for &c in &arrow.shaft_cells {
            if c >= expected_cells {
                oob = true;
                diagnostics.push(
                    ValidationDiagnostic::new(
                        ValidationCode::CoordinateOutOfBounds,
                        format!("arrow '{}' shaft cell {c} out of bounds", arrow.id),
                        vec![c],
                    )
                    .with_constraint(arrow.id.clone()),
                );
            } else if bulb_set.contains(&c) {
                diagnostics.push(
                    ValidationDiagnostic::new(
                        ValidationCode::ArrowOverlappingBulbShaft,
                        format!("arrow '{}' cell {c} appears in both bulb and shaft", arrow.id),
                        vec![c],
                    )
                    .with_constraint(arrow.id.clone()),
                );
            }
        }
        if oob {
            continue;
        }
        let radix = if arrow.base_size_pill || size > 9 {
            size
        } else {
            10
        };
        let min_bulb = if arrow.bulb_cells.len() == 1 {
            1usize
        } else {
            radix + 1
        };
        let max_bulb = if arrow.bulb_cells.len() == 1 {
            size
        } else {
            radix * size + size
        };
        let min_shaft = arrow.shaft_cells.len();
        let max_shaft = arrow.shaft_cells.len() * size;
        if max_shaft < min_bulb || min_shaft > max_bulb {
            diagnostics.push(
                ValidationDiagnostic::new(
                    ValidationCode::ArrowImpossibleSum,
                    format!(
                        "arrow '{}' shaft sum range [{min_shaft}, {max_shaft}] cannot match bulb range [{min_bulb}, {max_bulb}]",
                        arrow.id
                    ),
                    arrow
                        .bulb_cells
                        .iter()
                        .chain(arrow.shaft_cells.iter())
                        .copied()
                        .collect(),
                )
                .with_constraint(arrow.id.clone()),
            );
        }
    }

    // Compile rule graph and check static duplicate givens across all houses and anti-knight edges
    let graph = RuleGraph::from_spec(spec);
    for house in &graph.houses {
        let mut seen_vals = vec![None; size + 1];
        for &c in &house.cells {
            let v = spec.givens[c] as usize;
            if v != 0 {
                if let Some(prev_cell) = seen_vals[v] {
                    let coord_a = CellCoord::from_index(prev_cell, size)
                        .map(|x| x.label_1based())
                        .unwrap_or_default();
                    let coord_b = CellCoord::from_index(c, size)
                        .map(|x| x.label_1based())
                        .unwrap_or_default();
                    diagnostics.push(
                        ValidationDiagnostic::new(
                            ValidationCode::DuplicateGivenInHouse,
                            format!(
                                "duplicate given {v} in {} at {coord_a} and {coord_b}",
                                house.label
                            ),
                            vec![prev_cell, c],
                        )
                        .with_constraint(house.label.clone()),
                    );
                } else {
                    seen_vals[v] = Some(c);
                }
            }
        }
    }

    for edge in &graph.inequality_edges {
        match *edge {
            crate::rule_graph::InequalityEdge::AntiKnight { a, b } => {
                let va = spec.givens[a];
                let vb = spec.givens[b];
                if va != 0 && va == vb {
                    diagnostics.push(ValidationDiagnostic::new(
                        ValidationCode::DuplicateGivenAntiKnight,
                        format!("anti-knight conflict between given cells {a} and {b} with value {va}"),
                        vec![a, b],
                    ));
                }
            }
            crate::rule_graph::InequalityEdge::StrictLess { low, high } => {
                let vl = spec.givens[low];
                let vh = spec.givens[high];
                if vl != 0 && vh != 0 && vl >= vh {
                    diagnostics.push(ValidationDiagnostic::new(
                        ValidationCode::ThermometerMonotonicityViolation,
                        format!(
                            "thermometer strict monotonicity violated by givens {vl} >= {vh} at cells {low} -> {high}"
                        ),
                        vec![low, high],
                    ));
                }
            }
        }
    }

    if size > STANDARD_MAX_SIZE && (!spec.killer_cages.is_empty() || !spec.arrows.is_empty()) {
        warnings.push(format!(
            "higher-size profile ({size}x{size}) uses bounded interval propagation for arithmetic constraints"
        ));
    }

    if diagnostics.is_empty() {
        ValidationReport::ok(warnings)
    } else {
        ValidationReport::failed(diagnostics, warnings)
    }
}
