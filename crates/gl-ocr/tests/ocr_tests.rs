use gl_core::*;
use gl_ocr::*;

#[test]
fn ocr_png_roundtrip_and_editable_confidence() {
    let s = "53..7....6..195....98....6.8...6...34..8.3..17...2...6.6....28....419..5....8..79";
    let spec = parse_compact_grid(s, GridDims::classic_9x9()).unwrap();

    let img = render_grid_image(&spec.givens, 9, 44);
    let png_bytes = img.encode_png().unwrap();
    let decoded = LumaImage::decode_bytes(&png_bytes).unwrap();

    let mut ocr = recognize_grid(&decoded, 9, 0.70).unwrap();
    assert_eq!(ocr.cells.len(), 81);

    let mut matches = 0usize;
    for (idx, &expected) in spec.givens.iter().enumerate() {
        if ocr.cells[idx].predicted_symbol == expected {
            matches += 1;
        } else {
            eprintln!(
                "mismatch cell {idx} (r={},c={}): expected {expected}, got {} (conf={:.2})",
                idx / 9,
                idx % 9,
                ocr.cells[idx].predicted_symbol,
                ocr.cells[idx].confidence
            );
        }
    }
    assert!(
        matches == 81,
        "expected 81/81 OCR cell accuracy on rendered PNG, got {matches}/81"
    );

    // Edit confidence and override one cell explicitly
    ocr.set_cell_override(2, 4, Some(0.95));
    let imported = ocr.to_puzzle_spec(GridDims::classic_9x9());
    assert_eq!(imported.givens[2], 4);

    let sauvola_bin = sauvola_binarize(&decoded, 15, 0.25);
    assert_eq!(sauvola_bin.len(), decoded.width * decoded.height);
    let h_lines = refine_grid_line_positions(&sauvola_bin, decoded.width, decoded.height, true, 9);
    assert_eq!(h_lines.len(), 10);
}
