//! Strict verification gate for externally generated formal certificates and proof bundles.

use crate::proof_checker::{CertificateVerifier, VerificationVerdict};
use gl_core::{PuzzleSpec, TypedCertificate};
use serde::{Deserialize, Serialize};

/// Envelope describing an externally generated certificate submission.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExternalProofSubmission {
    pub producer_tool: String,
    pub producer_version: String,
    pub puzzle_id: Option<String>,
    pub certificate: TypedCertificate,
}

/// Result of validating an [`ExternalProofSubmission`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExternalVerificationOutcome {
    pub producer_tool: String,
    pub producer_version: String,
    pub verdict: VerificationVerdict,
}

/// Parses and validates an external proof submission JSON against `spec`.
///
/// External certificates are accepted ONLY if `CertificateVerifier::verify` accepts
/// every semantic and cryptographic check independently.
pub fn verify_external_submission(
    spec: &PuzzleSpec,
    submission_json: &str,
    oracle_node_budget: u64,
) -> Result<ExternalVerificationOutcome, String> {
    let sub: ExternalProofSubmission = serde_json::from_str(submission_json)
        .map_err(|e| format!("invalid external submission JSON: {e}"))?;

    if sub.producer_tool.trim().is_empty() {
        return Err("external submission missing producer_tool".into());
    }
    if let (Some(ref exp_id), Some(ref got_id)) = (&spec.id, &sub.puzzle_id) {
        if exp_id != got_id {
            return Ok(ExternalVerificationOutcome {
                producer_tool: sub.producer_tool,
                producer_version: sub.producer_version,
                verdict: VerificationVerdict {
                    accepted: false,
                    reason: format!("puzzle_id mismatch: spec={exp_id}, external={got_id}"),
                    checked_oracle_replay: false,
                    errors: vec![format!("puzzle_id mismatch ({exp_id} != {got_id})")],
                },
            });
        }
    }

    let verdict = CertificateVerifier::verify(spec, &sub.certificate, oracle_node_budget);
    Ok(ExternalVerificationOutcome {
        producer_tool: sub.producer_tool,
        producer_version: sub.producer_version,
        verdict,
    })
}
