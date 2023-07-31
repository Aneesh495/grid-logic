//! Resource budgets, cooperative cancellation tokens, and explicit termination reasons.

use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Thread-safe cooperative cancellation flag shared across solver and generator tasks.
#[derive(Debug, Clone, Default)]
pub struct CancellationToken {
    cancelled: Arc<AtomicBool>,
}

impl CancellationToken {
    /// Creates an uncancelled token.
    pub fn new() -> Self {
        Self {
            cancelled: Arc::new(AtomicBool::new(false)),
        }
    }

    /// Signals cancellation to any task polling this token.
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
    }

    /// Returns `true` if cancellation has been requested.
    #[inline]
    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Relaxed)
    }
}

/// Explicit resource bounds enforced during exact solving, counting, and verification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SolverBudget {
    pub max_nodes: Option<u64>,
    pub max_conflicts: Option<u64>,
    pub max_time_ms: Option<u64>,
    pub max_solutions: usize,
    pub memory_cap_bytes: Option<usize>,
}

impl Default for SolverBudget {
    fn default() -> Self {
        Self {
            max_nodes: Some(5_000_000),
            max_conflicts: Some(1_000_000),
            max_time_ms: Some(10_000),
            max_solutions: 2,
            memory_cap_bytes: Some(256 * 1024 * 1024),
        }
    }
}

impl SolverBudget {
    /// Tight interactive budget suitable for browser/CLI responsiveness.
    pub const fn interactive() -> Self {
        Self {
            max_nodes: Some(1_000_000),
            max_conflicts: Some(250_000),
            max_time_ms: Some(3_000),
            max_solutions: 2,
            memory_cap_bytes: Some(128 * 1024 * 1024),
        }
    }

    /// Extended batch budget for hard benchmark and acceptance instances.
    pub const fn batch() -> Self {
        Self {
            max_nodes: Some(50_000_000),
            max_conflicts: Some(10_000_000),
            max_time_ms: Some(60_000),
            max_solutions: 2,
            memory_cap_bytes: Some(512 * 1024 * 1024),
        }
    }
}

/// Reason a bounded solver stopped before exhaustive completion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TerminationReason {
    Completed,
    SolutionLimitReached,
    BudgetNodesExceeded,
    BudgetConflictsExceeded,
    BudgetTimeExceeded,
    MemoryCapExceeded,
    Cancelled,
}

/// Mutable runtime tracker enforcing [`SolverBudget`] and [`CancellationToken`].
#[derive(Debug, Clone)]
pub struct BudgetGuard {
    budget: SolverBudget,
    token: CancellationToken,
    started: Instant,
    pub nodes: u64,
    pub conflicts: u64,
    pub propagations: u64,
    pub peak_estimated_bytes: usize,
}

impl BudgetGuard {
    /// Creates a new guard starting the wall-clock timer immediately.
    pub fn new(budget: SolverBudget, token: CancellationToken) -> Self {
        Self {
            budget,
            token,
            started: Instant::now(),
            nodes: 0,
            conflicts: 0,
            propagations: 0,
            peak_estimated_bytes: 0,
        }
    }

    /// Elapsed wall time since guard construction.
    #[inline]
    pub fn elapsed(&self) -> Duration {
        self.started.elapsed()
    }

    /// Elapsed milliseconds rounded down.
    #[inline]
    pub fn elapsed_ms(&self) -> u64 {
        self.elapsed().as_millis() as u64
    }

    /// Updates peak estimated memory usage in bytes.
    #[inline]
    pub fn observe_memory(&mut self, bytes: usize) {
        if bytes > self.peak_estimated_bytes {
            self.peak_estimated_bytes = bytes;
        }
    }

    /// Checks whether execution must stop immediately due to cancellation or budget.
    #[inline]
    pub fn check(&self) -> Option<TerminationReason> {
        if self.token.is_cancelled() {
            return Some(TerminationReason::Cancelled);
        }
        if let Some(limit) = self.budget.max_nodes {
            if self.nodes >= limit {
                return Some(TerminationReason::BudgetNodesExceeded);
            }
        }
        if let Some(limit) = self.budget.max_conflicts {
            if self.conflicts >= limit {
                return Some(TerminationReason::BudgetConflictsExceeded);
            }
        }
        if let Some(limit_ms) = self.budget.max_time_ms {
            // Poll Instant periodically on tight loops, or directly when nodes are incremented.
            if self.started.elapsed().as_millis() as u64 >= limit_ms {
                return Some(TerminationReason::BudgetTimeExceeded);
            }
        }
        if let Some(cap) = self.budget.memory_cap_bytes {
            if self.peak_estimated_bytes > cap {
                return Some(TerminationReason::MemoryCapExceeded);
            }
        }
        None
    }

    /// Records a search node visit and checks bounds every 256 nodes (and immediately on node cap).
    #[inline]
    pub fn tick_node(&mut self) -> Option<TerminationReason> {
        self.nodes += 1;
        if self.token.is_cancelled() {
            return Some(TerminationReason::Cancelled);
        }
        if let Some(limit) = self.budget.max_nodes {
            if self.nodes >= limit {
                return Some(TerminationReason::BudgetNodesExceeded);
            }
        }
        if (self.nodes & 0xff) == 0 {
            if let Some(limit_ms) = self.budget.max_time_ms {
                if self.started.elapsed().as_millis() as u64 >= limit_ms {
                    return Some(TerminationReason::BudgetTimeExceeded);
                }
            }
        }
        None
    }

    /// Records a conflict and checks conflict budget.
    #[inline]
    pub fn tick_conflict(&mut self) -> Option<TerminationReason> {
        self.conflicts += 1;
        if let Some(limit) = self.budget.max_conflicts {
            if self.conflicts >= limit {
                return Some(TerminationReason::BudgetConflictsExceeded);
            }
        }
        None
    }

    /// Accesses the configured budget.
    pub const fn budget(&self) -> &SolverBudget {
        &self.budget
    }
}
