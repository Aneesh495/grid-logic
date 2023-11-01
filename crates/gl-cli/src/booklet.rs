//! Printable puzzle booklet generation subcommand for `grid-logic`.

use crate::commands::{parse_symmetry, parse_variants};
use gl_core::ConnectivityPolicy;
use gl_generator::{export_catalog_csv, generate_puzzle, render_html_booklet, GenerateConfig};
use std::fs;
use std::path::Path;

pub fn cmd_export_booklet(
    seed: u64,
    count: usize,
    block_rows: usize,
    block_cols: usize,
    variants_csv: &str,
    symmetry_str: &str,
    out_dir: &Path,
) -> Result<i32, String> {
    fs::create_dir_all(out_dir).map_err(|e| e.to_string())?;
    let variants = parse_variants(variants_csv);
    let symmetry = parse_symmetry(symmetry_str);
    let mut puzzles = Vec::with_capacity(count);

    for i in 0..count {
        let item_seed = seed.wrapping_add((i as u64).wrapping_mul(0x9e3779b97f4a7c15));
        let gp = generate_puzzle(&GenerateConfig {
            seed: item_seed,
            block_rows,
            block_cols,
            variants,
            symmetry,
            target_difficulty: None,
            connectivity: ConnectivityPolicy::Orthogonal4,
            target_given_ratio: None,
            max_attempts: 4,
        })?;
        puzzles.push(gp);
    }

    let html = render_html_booklet("Grid Logic Verified Puzzle Booklet", &puzzles);
    let csv = export_catalog_csv(&puzzles);
    fs::write(out_dir.join("booklet.html"), &html).map_err(|e| e.to_string())?;
    fs::write(out_dir.join("catalog.csv"), &csv).map_err(|e| e.to_string())?;

    println!(
        "{}",
        serde_json::to_string_pretty(&serde_json::json!({
            "count": puzzles.len(),
            "booklet_html": out_dir.join("booklet.html"),
            "catalog_csv": out_dir.join("catalog.csv"),
        }))
        .map_err(|e| e.to_string())?
    );
    Ok(0)
}
