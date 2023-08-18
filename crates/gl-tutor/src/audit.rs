//! Replayable audit helper validating human deduction steps against board state.

use crate::model::{DeductionStep, TutorBoard};
use gl_core::{PuzzleSpec, RuleGraph};

/// Verifies that a sequence of [`DeductionStep`] records replays cleanly on `spec`
/// without skipping contradictions or inventing out-of-domain placements.
pub fn replay_and_verify_tutor_steps(
    spec: &PuzzleSpec,
    steps: &[DeductionStep],
) -> Result<TutorBoard, String> {
    let graph = RuleGraph::from_spec(spec);
    let mut board = TutorBoard::from_spec(spec, &graph)?;

    for (idx, step) in steps.iter().enumerate() {
        if step.placements.is_empty() && step.eliminations.is_empty() {
            return Err(format!("step {} has neither placements nor eliminations", idx + 1));
        }
        board.apply_step(&graph, step)?;
    }

    Ok(board)
}
