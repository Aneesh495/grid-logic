//! `grid-logic` CLI entrypoint.

mod booklet;
mod commands;
mod extra_cmds;
mod tui_render;

use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser)]
#[command(
    name = "grid-logic",
    version,
    about = "General Sudoku constraint engine, exact solver, uniqueness verifier, generator, and interactive puzzle lab"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Solve a puzzle and prove uniqueness (or UNSAT / Multiple).
    Solve {
        #[arg(long)]
        input: String,
        #[arg(long, default_value_t = 3)]
        block_rows: usize,
        #[arg(long, default_value_t = 3)]
        block_cols: usize,
        #[arg(long, default_value = "auto")]
        strategy: String,
        #[arg(long, default_value_t = 10_000)]
        max_time_ms: u64,
        #[arg(long, default_value_t = 5_000_000)]
        max_nodes: u64,
        #[arg(long)]
        out_cert: Option<PathBuf>,
    },
    /// Count solutions up to a declared limit.
    Count {
        #[arg(long)]
        input: String,
        #[arg(long, default_value_t = 3)]
        block_rows: usize,
        #[arg(long, default_value_t = 3)]
        block_cols: usize,
        #[arg(long, default_value_t = 10)]
        limit: usize,
        #[arg(long, default_value = "auto")]
        strategy: String,
        #[arg(long, default_value_t = 10_000)]
        max_time_ms: u64,
        #[arg(long)]
        out_cert: Option<PathBuf>,
    },
    /// Independently verify a serialized certificate against a puzzle specification.
    VerifyProof {
        #[arg(long)]
        input: String,
        #[arg(long, default_value_t = 3)]
        block_rows: usize,
        #[arg(long, default_value_t = 3)]
        block_cols: usize,
        #[arg(long)]
        cert: PathBuf,
        #[arg(long, default_value_t = 200_000)]
        oracle_budget: u64,
    },
    /// Generate a deterministic uniquely solvable puzzle with difficulty calibration.
    Generate {
        #[arg(long, default_value_t = 42)]
        seed: u64,
        #[arg(long, default_value_t = 3)]
        block_rows: usize,
        #[arg(long, default_value_t = 3)]
        block_cols: usize,
        #[arg(long, default_value = "classic")]
        variants: String,
        #[arg(long, default_value = "rot180")]
        symmetry: String,
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Generate and verify the full seeded puzzle corpus (5,000+ puzzles).
    Corpus {
        #[arg(long, default_value_t = 20261212)]
        seed: u64,
        #[arg(long, default_value = "evidence/corpus")]
        out_dir: PathBuf,
    },
    /// Run the human-readable deduction tutor on a puzzle.
    Tutor {
        #[arg(long)]
        input: String,
        #[arg(long, default_value_t = 3)]
        block_rows: usize,
        #[arg(long, default_value_t = 3)]
        block_cols: usize,
        #[arg(long, default_value_t = 500)]
        max_steps: usize,
    },
    /// Run the integrated diagonal killer demonstration and save exact inputs and outputs.
    Demo {
        #[arg(long, default_value = "evidence/demo-diagonal-killer")]
        out: PathBuf,
    },
    /// Run solver heuristic comparison and size-scaling benchmarks.
    Bench {
        #[arg(long, default_value = "evidence/benchmarks")]
        out: PathBuf,
    },
    /// Import a grid image (PNG/PGM/PPM) with per-cell editable confidence.
    OcrImport {
        #[arg(long)]
        image: PathBuf,
        #[arg(long, default_value_t = 9)]
        size: usize,
        #[arg(long, default_value_t = 0.70)]
        threshold: f32,
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Serve the Interactive Puzzle Lab HTTP API and web frontend.
    Serve {
        #[arg(long, default_value = "127.0.0.1:8787")]
        bind: String,
        #[arg(long, default_value = "web/dist")]
        static_dir: PathBuf,
        #[arg(long, default_value = ".sessions")]
        session_dir: PathBuf,
    },
    /// Inspect runtime environment and capabilities.
    Doctor,
    /// Export a puzzle specification as a standalone SVG board diagram.
    ExportSvg {
        #[arg(long)]
        input: String,
        #[arg(long, default_value_t = 3)]
        block_rows: usize,
        #[arg(long, default_value_t = 3)]
        block_cols: usize,
        #[arg(long)]
        out: PathBuf,
    },
    /// Estimate Exact Cover and SAT resource costs before solving.
    CostEstimate {
        #[arg(long)]
        input: String,
        #[arg(long, default_value_t = 3)]
        block_rows: usize,
        #[arg(long, default_value_t = 3)]
        block_cols: usize,
    },
    /// Audit static puzzle validity and rule-graph symmetry.
    AuditSpec {
        #[arg(long)]
        input: String,
        #[arg(long, default_value_t = 3)]
        block_rows: usize,
        #[arg(long, default_value_t = 3)]
        block_cols: usize,
    },
    /// Cross-check solver backends across seeded synthetic boards.
    CrossCheck {
        #[arg(long, default_value_t = 2026)]
        seed: u64,
        #[arg(long, default_value_t = 100)]
        count: usize,
    },
    /// Generate a printable HTML/SVG puzzle booklet and CSV catalog.
    ExportBooklet {
        #[arg(long, default_value_t = 42)]
        seed: u64,
        #[arg(long, default_value_t = 6)]
        count: usize,
        #[arg(long, default_value_t = 3)]
        block_rows: usize,
        #[arg(long, default_value_t = 3)]
        block_cols: usize,
        #[arg(long, default_value = "classic")]
        variants: String,
        #[arg(long, default_value = "rot180")]
        symmetry: String,
        #[arg(long, default_value = "evidence/booklet")]
        out_dir: PathBuf,
    },
    /// Render a puzzle board, active constraints, and human deduction summary in the terminal.
    RenderBoard {
        #[arg(long)]
        input: String,
        #[arg(long, default_value_t = 3)]
        block_rows: usize,
        #[arg(long, default_value_t = 3)]
        block_cols: usize,
        #[arg(long, default_value_t = false)]
        with_tutor: bool,
        #[arg(long, default_value_t = false)]
        with_solve: bool,
    },
}

fn main() {
    let cli = Cli::parse();
    let res = match cli.command {
        Commands::Solve {
            input,
            block_rows,
            block_cols,
            strategy,
            max_time_ms,
            max_nodes,
            out_cert,
        } => commands::cmd_solve(
            &input,
            block_rows,
            block_cols,
            &strategy,
            max_time_ms,
            max_nodes,
            out_cert.as_deref(),
        ),
        Commands::Count {
            input,
            block_rows,
            block_cols,
            limit,
            strategy,
            max_time_ms,
            out_cert,
        } => commands::cmd_count(
            &input,
            block_rows,
            block_cols,
            limit,
            &strategy,
            max_time_ms,
            out_cert.as_deref(),
        ),
        Commands::VerifyProof {
            input,
            block_rows,
            block_cols,
            cert,
            oracle_budget,
        } => commands::cmd_verify_proof(&input, block_rows, block_cols, &cert, oracle_budget),
        Commands::Generate {
            seed,
            block_rows,
            block_cols,
            variants,
            symmetry,
            out,
        } => commands::cmd_generate(
            seed,
            block_rows,
            block_cols,
            &variants,
            &symmetry,
            out.as_deref(),
        ),
        Commands::Corpus { seed, out_dir } => commands::cmd_corpus(seed, &out_dir),
        Commands::Tutor {
            input,
            block_rows,
            block_cols,
            max_steps,
        } => commands::cmd_tutor(&input, block_rows, block_cols, max_steps),
        Commands::Demo { out } => commands::cmd_demo(&out),
        Commands::Bench { out } => commands::cmd_bench(&out),
        Commands::OcrImport {
            image,
            size,
            threshold,
            out,
        } => commands::cmd_ocr_import(&image, size, threshold, out.as_deref()),
        Commands::Serve {
            bind,
            static_dir,
            session_dir,
        } => commands::cmd_serve(&bind, static_dir, session_dir),
        Commands::Doctor => commands::cmd_doctor(),
        Commands::ExportSvg {
            input,
            block_rows,
            block_cols,
            out,
        } => extra_cmds::cmd_export_svg(&input, block_rows, block_cols, &out),
        Commands::CostEstimate {
            input,
            block_rows,
            block_cols,
        } => extra_cmds::cmd_cost_estimate(&input, block_rows, block_cols),
        Commands::AuditSpec {
            input,
            block_rows,
            block_cols,
        } => extra_cmds::cmd_audit_spec(&input, block_rows, block_cols),
        Commands::CrossCheck { seed, count } => extra_cmds::cmd_cross_check(seed, count),
        Commands::ExportBooklet {
            seed,
            count,
            block_rows,
            block_cols,
            variants,
            symmetry,
            out_dir,
        } => booklet::cmd_export_booklet(
            seed,
            count,
            block_rows,
            block_cols,
            &variants,
            &symmetry,
            &out_dir,
        ),
        Commands::RenderBoard {
            input,
            block_rows,
            block_cols,
            with_tutor,
            with_solve,
        } => extra_cmds::cmd_render_board(&input, block_rows, block_cols, with_tutor, with_solve),
    };

    match res {
        Ok(code) => std::process::exit(code),
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    }
}
