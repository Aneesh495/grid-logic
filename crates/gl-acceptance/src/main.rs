//! `gl-acceptance`: Separate acceptance workload execution and independent bundle verification.

use clap::{Parser, Subcommand};
use gl_acceptance::{runner, verifier};
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "gl-acceptance", about = "Acceptance workload runner and independent verifier")]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Execute declared acceptance workloads and emit an evidence bundle.
    Run {
        #[arg(long, default_value = "evidence/acceptance-bundle")]
        out: PathBuf,
        #[arg(long, default_value_t = 20261212)]
        seed: u64,
        #[arg(long, default_value_t = 10000)]
        crosscheck_count: usize,
        #[arg(long, default_value_t = true)]
        full_corpus: bool,
    },
    /// Independently verify an existing evidence bundle and run semantic negative controls.
    Verify {
        #[arg(long, default_value = "evidence/acceptance-bundle")]
        bundle: PathBuf,
        #[arg(long, default_value_t = true)]
        negative_controls: bool,
    },
}

fn main() {
    let cli = Cli::parse();
    match cli.cmd {
        Cmd::Run {
            out,
            seed,
            crosscheck_count,
            full_corpus,
        } => match runner::run_acceptance(&out, seed, crosscheck_count, full_corpus) {
            Ok(man) => {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&man).unwrap_or_default()
                );
                let ok = man.gates.iter().all(|g| g.status == "passed");
                std::process::exit(if ok { 0 } else { 1 });
            }
            Err(e) => {
                eprintln!("acceptance run failed: {e}");
                std::process::exit(1);
            }
        },
        Cmd::Verify {
            bundle,
            negative_controls,
        } => match verifier::verify_evidence_bundle(&bundle, negative_controls) {
            Ok(rep) => {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&rep).unwrap_or_default()
                );
                std::process::exit(if rep.accepted { 0 } else { 1 });
            }
            Err(e) => {
                eprintln!("verification failed: {e}");
                std::process::exit(1);
            }
        },
    }
}
