//! Import/export codecs and atomic file persistence with SHA-256 integrity envelopes.

use crate::coords::{ConnectivityPolicy, GridDims, ProfileConfig, RegionLayout};
use crate::error::{CoreError, CoreResult};
use crate::spec::{
    hex_encode, ArrowConstraint, KillerCage, PuzzleSpec, Thermometer, VariantSet, SCHEMA_VERSION,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::Write;
use std::path::Path;

/// Atomic integrity-checked JSON envelope stored on disk for durable saves and evidence.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IntegrityEnvelope<T> {
    pub schema_version: String,
    pub sha256: String,
    pub payload: T,
}

/// Writes `payload` atomically (`tmp -> sync_all -> rename`) wrapped in an [`IntegrityEnvelope`].
pub fn write_atomic_json<T: Serialize>(path: &Path, payload: &T) -> CoreResult<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    let payload_bytes = serde_json::to_vec(payload)?;
    let mut hasher = Sha256::new();
    hasher.update(&payload_bytes);
    let digest = hex_encode(&hasher.finalize());

    let envelope = IntegrityEnvelope {
        schema_version: SCHEMA_VERSION.to_string(),
        sha256: digest,
        payload,
    };
    let data = serde_json::to_vec_pretty(&envelope)?;

    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("grid_logic");
    let tmp_path = path.with_file_name(format!(".{file_name}.tmp.{}", std::process::id()));
    {
        let mut f = File::create(&tmp_path)?;
        f.write_all(&data)?;
        f.sync_all()?;
    }
    fs::rename(&tmp_path, path)?;
    Ok(())
}

/// Reads an [`IntegrityEnvelope`] from disk and verifies its SHA-256 digest before returning `payload`.
pub fn read_verified_json<T: for<'de> Deserialize<'de> + Serialize>(path: &Path) -> CoreResult<T> {
    let bytes = fs::read(path)?;
    let envelope: IntegrityEnvelope<T> = serde_json::from_slice(&bytes)?;
    if envelope.schema_version != SCHEMA_VERSION {
        return Err(CoreError::UnsupportedSchema(envelope.schema_version));
    }
    let payload_bytes = serde_json::to_vec(&envelope.payload)?;
    let mut hasher = Sha256::new();
    hasher.update(&payload_bytes);
    let actual = hex_encode(&hasher.finalize());
    if actual != envelope.sha256 {
        return Err(CoreError::IntegrityMismatch {
            expected: envelope.sha256,
            actual,
        });
    }
    Ok(envelope.payload)
}

/// Parses a single-line compact puzzle string (81 chars for 9x9, or `size*size` alphanumeric chars,
/// or comma-separated integers for large grids).
pub fn parse_compact_grid(input: &str, dims: GridDims) -> CoreResult<PuzzleSpec> {
    let trimmed = input.trim();
    let expected = dims.cell_count();
    let mut givens = Vec::with_capacity(expected);

    if trimmed.contains(',') {
        for tok in trimmed.split(',') {
            let t = tok.trim();
            if t.is_empty() || t == "." || t == "0" {
                givens.push(0);
            } else {
                let val: u16 = t
                    .parse()
                    .map_err(|_| CoreError::Codec(format!("invalid numeric cell token '{t}'")))?;
                givens.push(val);
            }
        }
    } else {
        let filtered: Vec<char> = trimmed.chars().filter(|c| !c.is_whitespace()).collect();
        if filtered.len() != expected {
            return Err(CoreError::Codec(format!(
                "expected {expected} cells for {}x{}, found {}",
                dims.size,
                dims.size,
                filtered.len()
            )));
        }
        for ch in filtered {
            let v = match ch {
                '.' | '0' | '_' => 0,
                '1'..='9' => (ch as u16) - ('0' as u16),
                'A'..='Z' => (ch as u16) - ('A' as u16) + 10,
                'a'..='z' => (ch as u16) - ('a' as u16) + 10,
                other => {
                    return Err(CoreError::Codec(format!(
                        "unsupported grid symbol character '{other}'"
                    )));
                }
            };
            givens.push(v);
        }
    }

    if givens.len() != expected {
        return Err(CoreError::Codec(format!(
            "parsed {} cells, expected {expected}",
            givens.len()
        )));
    }

    let mut spec = PuzzleSpec::new_classic(dims);
    if spec.dims.size > 25 {
        spec.profile = ProfileConfig::extended();
    }
    spec.givens = givens;
    spec.ensure_id();
    Ok(spec)
}

/// Formats a grid (givens or solution) into compact single-line notation.
pub fn format_compact_grid(grid: &[u16], size: usize) -> String {
    if size <= 35 {
        let mut out = String::with_capacity(grid.len());
        for &v in grid {
            if v == 0 {
                out.push('.');
            } else if v <= 9 {
                out.push(char::from_digit(v as u32, 10).unwrap_or('?'));
            } else {
                let offset = (v - 10) as u8;
                out.push((b'A' + offset) as char);
            }
        }
        out
    } else {
        grid.iter()
            .map(|v| v.to_string())
            .collect::<Vec<_>>()
            .join(",")
    }
}

/// Parses an extended `.sdk`-style text format supporting headers (`#DIMS`, `#VARIANTS`, `#JIGSAW`,
/// `#KILLER`, `#THERMO`, `#ARROW`) followed by grid lines.
pub fn parse_sdk_document(doc: &str) -> CoreResult<PuzzleSpec> {
    let mut size_opt: Option<usize> = None;
    let mut block_rows_opt: Option<usize> = None;
    let mut block_cols_opt: Option<usize> = None;
    let mut variants = VariantSet::classic_only();
    let mut jigsaw_regions: Option<Vec<u16>> = None;
    let mut connectivity = ConnectivityPolicy::Orthogonal4;
    let mut killer_cages: Vec<KillerCage> = Vec::new();
    let mut thermometers: Vec<Thermometer> = Vec::new();
    let mut arrows: Vec<ArrowConstraint> = Vec::new();
    let mut grid_lines: Vec<String> = Vec::new();

    for raw_line in doc.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(rest) = line.strip_prefix("#DIMS ") {
            let parts: Vec<&str> = rest.split_whitespace().collect();
            if parts.len() == 2 {
                let br: usize = parts[0]
                    .parse()
                    .map_err(|_| CoreError::Codec("invalid block_rows in #DIMS".into()))?;
                let bc: usize = parts[1]
                    .parse()
                    .map_err(|_| CoreError::Codec("invalid block_cols in #DIMS".into()))?;
                block_rows_opt = Some(br);
                block_cols_opt = Some(bc);
                size_opt = Some(br * bc);
            }
        } else if let Some(rest) = line.strip_prefix("#SIZE ") {
            let s: usize = rest
                .trim()
                .parse()
                .map_err(|_| CoreError::Codec("invalid #SIZE".into()))?;
            size_opt = Some(s);
        } else if let Some(rest) = line.strip_prefix("#VARIANTS ") {
            variants = VariantSet::default();
            for v in rest.split(',').map(|x| x.trim().to_ascii_lowercase()) {
                match v.as_str() {
                    "classic" => variants.classic = true,
                    "diagonal" => variants.diagonal = true,
                    "jigsaw" => variants.jigsaw = true,
                    "anti_knight" | "antiknight" => variants.anti_knight = true,
                    "killer" => variants.killer = true,
                    "thermometer" | "thermo" => variants.thermometer = true,
                    "arrow" => variants.arrow = true,
                    _ => {}
                }
            }
        } else if let Some(rest) = line.strip_prefix("#CONNECTIVITY ") {
            connectivity = match rest.trim().to_ascii_lowercase().as_str() {
                "diagonal8" | "diagonal-8" => ConnectivityPolicy::Diagonal8,
                "unconstrained" => ConnectivityPolicy::Unconstrained,
                _ => ConnectivityPolicy::Orthogonal4,
            };
        } else if let Some(rest) = line.strip_prefix("#JIGSAW ") {
            let regs: Result<Vec<u16>, _> = rest
                .split(',')
                .map(|x| x.trim().parse::<u16>())
                .collect();
            jigsaw_regions = Some(regs.map_err(|_| CoreError::Codec("invalid #JIGSAW cell".into()))?);
        } else if let Some(rest) = line.strip_prefix("#KILLER ") {
            // Format: id:target:c0,c1,...
            let parts: Vec<&str> = rest.split(':').collect();
            if parts.len() != 3 {
                return Err(CoreError::Codec("invalid #KILLER directive".into()));
            }
            let target: u32 = parts[1]
                .parse()
                .map_err(|_| CoreError::Codec("invalid #KILLER target".into()))?;
            let cells: Result<Vec<usize>, _> =
                parts[2].split(',').map(|x| x.trim().parse::<usize>()).collect();
            killer_cages.push(KillerCage {
                id: parts[0].to_string(),
                cells: cells.map_err(|_| CoreError::Codec("invalid #KILLER cell".into()))?,
                target,
                distinct: true,
            });
        } else if let Some(rest) = line.strip_prefix("#THERMO ") {
            let parts: Vec<&str> = rest.split(':').collect();
            if parts.len() != 2 {
                return Err(CoreError::Codec("invalid #THERMO directive".into()));
            }
            let cells: Result<Vec<usize>, _> =
                parts[1].split(',').map(|x| x.trim().parse::<usize>()).collect();
            thermometers.push(Thermometer {
                id: parts[0].to_string(),
                cells: cells.map_err(|_| CoreError::Codec("invalid #THERMO cell".into()))?,
            });
        } else if let Some(rest) = line.strip_prefix("#ARROW ") {
            // Format: id:b0,b1:s0,s1,...
            let parts: Vec<&str> = rest.split(':').collect();
            if parts.len() != 3 {
                return Err(CoreError::Codec("invalid #ARROW directive".into()));
            }
            let bulb_cells: Result<Vec<usize>, _> =
                parts[1].split(',').map(|x| x.trim().parse::<usize>()).collect();
            let shaft_cells: Result<Vec<usize>, _> =
                parts[2].split(',').map(|x| x.trim().parse::<usize>()).collect();
            arrows.push(ArrowConstraint {
                id: parts[0].to_string(),
                bulb_cells: bulb_cells.map_err(|_| CoreError::Codec("invalid #ARROW bulb".into()))?,
                shaft_cells: shaft_cells
                    .map_err(|_| CoreError::Codec("invalid #ARROW shaft".into()))?,
                base_size_pill: false,
            });
        } else if !line.starts_with('#') {
            grid_lines.push(line.to_string());
        }
    }

    let size = size_opt.unwrap_or_else(|| {
        if grid_lines.len() >= 2 {
            grid_lines.len()
        } else {
            9
        }
    });

    let layout = if let Some(regions) = jigsaw_regions {
        variants.jigsaw = true;
        variants.classic = false;
        RegionLayout::Jigsaw {
            regions,
            connectivity,
        }
    } else {
        let br = block_rows_opt.unwrap_or_else(|| (size as f64).sqrt() as usize);
        let bc = block_cols_opt.unwrap_or_else(|| if br > 0 { size / br } else { 3 });
        RegionLayout::Rectangular {
            block_rows: br,
            block_cols: bc,
        }
    };

    let joined = if grid_lines.iter().any(|l| l.contains(',')) {
        grid_lines.join(",")
    } else {
        grid_lines.join("")
    };

    let dims = GridDims { size, layout };
    let mut spec = parse_compact_grid(&joined, dims)?;
    spec.variants = variants;
    spec.killer_cages = killer_cages;
    spec.thermometers = thermometers;
    spec.arrows = arrows;
    spec.id = None;
    spec.ensure_id();
    Ok(spec)
}

/// Formats a [`PuzzleSpec`] into the extended `.sdk` text format.
pub fn format_sdk_document(spec: &PuzzleSpec) -> String {
    let mut lines = Vec::new();
    match &spec.dims.layout {
        RegionLayout::Rectangular {
            block_rows,
            block_cols,
        } => lines.push(format!("#DIMS {block_rows} {block_cols}")),
        RegionLayout::Jigsaw {
            regions,
            connectivity,
        } => {
            lines.push(format!("#SIZE {}", spec.dims.size));
            lines.push(format!("#CONNECTIVITY {:?}", connectivity).to_lowercase());
            let reg_str = regions
                .iter()
                .map(|r| r.to_string())
                .collect::<Vec<_>>()
                .join(",");
            lines.push(format!("#JIGSAW {reg_str}"));
        }
    }
    let vars = spec.variants.enabled_names().join(",");
    if !vars.is_empty() {
        lines.push(format!("#VARIANTS {vars}"));
    }
    for cage in &spec.killer_cages {
        let cells = cage
            .cells
            .iter()
            .map(|c| c.to_string())
            .collect::<Vec<_>>()
            .join(",");
        lines.push(format!("#KILLER {}:{}:{}", cage.id, cage.target, cells));
    }
    for thermo in &spec.thermometers {
        let cells = thermo
            .cells
            .iter()
            .map(|c| c.to_string())
            .collect::<Vec<_>>()
            .join(",");
        lines.push(format!("#THERMO {}:{}", thermo.id, cells));
    }
    for arrow in &spec.arrows {
        let bulb = arrow
            .bulb_cells
            .iter()
            .map(|c| c.to_string())
            .collect::<Vec<_>>()
            .join(",");
        let shaft = arrow
            .shaft_cells
            .iter()
            .map(|c| c.to_string())
            .collect::<Vec<_>>()
            .join(",");
        lines.push(format!("#ARROW {}:{}:{}", arrow.id, bulb, shaft));
    }
    let s = spec.dims.size;
    for r in 0..s {
        let row_slice = &spec.givens[r * s..(r + 1) * s];
        lines.push(format_compact_grid(row_slice, s));
    }
    lines.join("\n")
}
