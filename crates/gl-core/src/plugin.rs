//! Independently specified variant plugins and compatibility rules.

use crate::coords::RegionLayout;
use crate::error::{ValidationCode, ValidationDiagnostic};
use crate::spec::{PuzzleSpec, VariantSet};
use serde::{Deserialize, Serialize};

/// Solver formulation capability supported by a variant plugin.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FormulationSupport {
    ExactCoverAndSat,
    SatAndCpOnly,
}

/// Static metadata describing a registered variant plugin's semantics.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginMetadata {
    pub key: &'static str,
    pub display_name: &'static str,
    pub semantics_summary: &'static str,
    pub formulation: FormulationSupport,
    pub introduces_houses: bool,
    pub introduces_inequalities: bool,
    pub introduces_arithmetic: bool,
}

/// Trait implemented by every constraint plugin to validate and explain its semantics.
pub trait VariantPlugin: Send + Sync {
    fn metadata(&self) -> PluginMetadata;
    fn is_enabled(&self, variants: &VariantSet) -> bool;
    fn validate_compatibility(&self, spec: &PuzzleSpec, out: &mut Vec<ValidationDiagnostic>);
}

/// Standard row, column, and rectangular block plugin.
pub struct ClassicPlugin;

impl VariantPlugin for ClassicPlugin {
    fn metadata(&self) -> PluginMetadata {
        PluginMetadata {
            key: "classic",
            display_name: "Classic Rectangular Sudoku",
            semantics_summary: "Rows, columns, and rectangular blocks each contain symbols 1..N exactly once.",
            formulation: FormulationSupport::ExactCoverAndSat,
            introduces_houses: true,
            introduces_inequalities: false,
            introduces_arithmetic: false,
        }
    }

    fn is_enabled(&self, variants: &VariantSet) -> bool {
        variants.classic
    }

    fn validate_compatibility(&self, spec: &PuzzleSpec, out: &mut Vec<ValidationDiagnostic>) {
        if spec.variants.classic && !matches!(spec.dims.layout, RegionLayout::Rectangular { .. }) {
            out.push(ValidationDiagnostic::new(
                ValidationCode::IncompatibleVariantCombination,
                "classic rectangular block variant requires RegionLayout::Rectangular (use jigsaw without classic, or switch layout)",
                Vec::new(),
            ));
        }
    }
}

/// Main and anti-diagonal all-different plugin (Sudoku X).
pub struct DiagonalPlugin;

impl VariantPlugin for DiagonalPlugin {
    fn metadata(&self) -> PluginMetadata {
        PluginMetadata {
            key: "diagonal",
            display_name: "Diagonal (Sudoku X)",
            semantics_summary: "Main diagonal (r == c) and anti-diagonal (r + c == N - 1) each contain 1..N exactly once.",
            formulation: FormulationSupport::ExactCoverAndSat,
            introduces_houses: true,
            introduces_inequalities: false,
            introduces_arithmetic: false,
        }
    }

    fn is_enabled(&self, variants: &VariantSet) -> bool {
        variants.diagonal
    }

    fn validate_compatibility(&self, spec: &PuzzleSpec, out: &mut Vec<ValidationDiagnostic>) {
        if spec.variants.diagonal && spec.dims.size < 2 {
            out.push(ValidationDiagnostic::new(
                ValidationCode::InvalidDimensions,
                "diagonal variant requires grid size >= 2",
                Vec::new(),
            ));
        }
    }
}

/// Irregular polyomino region plugin with explicit connectivity policy.
pub struct JigsawPlugin;

impl VariantPlugin for JigsawPlugin {
    fn metadata(&self) -> PluginMetadata {
        PluginMetadata {
            key: "jigsaw",
            display_name: "Jigsaw (Irregular Regions)",
            semantics_summary: "N irregular regions of size N replace rectangular blocks; connectivity follows ConnectivityPolicy.",
            formulation: FormulationSupport::ExactCoverAndSat,
            introduces_houses: true,
            introduces_inequalities: false,
            introduces_arithmetic: false,
        }
    }

    fn is_enabled(&self, variants: &VariantSet) -> bool {
        variants.jigsaw
    }

    fn validate_compatibility(&self, spec: &PuzzleSpec, out: &mut Vec<ValidationDiagnostic>) {
        if spec.variants.jigsaw && !matches!(spec.dims.layout, RegionLayout::Jigsaw { .. }) {
            out.push(ValidationDiagnostic::new(
                ValidationCode::IncompatibleVariantCombination,
                "jigsaw variant flag requires RegionLayout::Jigsaw",
                Vec::new(),
            ));
        }
        if !spec.variants.jigsaw && matches!(spec.dims.layout, RegionLayout::Jigsaw { .. }) {
            out.push(ValidationDiagnostic::new(
                ValidationCode::IncompatibleVariantCombination,
                "RegionLayout::Jigsaw requires variants.jigsaw = true",
                Vec::new(),
            ));
        }
    }
}

/// Anti-knight move inequality plugin.
pub struct AntiKnightPlugin;

impl VariantPlugin for AntiKnightPlugin {
    fn metadata(&self) -> PluginMetadata {
        PluginMetadata {
            key: "anti_knight",
            display_name: "Anti-Knight",
            semantics_summary: "No two cells separated by a chess knight move (+-1,+-2) or (+-2,+-1) may hold equal symbols.",
            formulation: FormulationSupport::ExactCoverAndSat,
            introduces_houses: false,
            introduces_inequalities: true,
            introduces_arithmetic: false,
        }
    }

    fn is_enabled(&self, variants: &VariantSet) -> bool {
        variants.anti_knight
    }

    fn validate_compatibility(&self, _spec: &PuzzleSpec, _out: &mut Vec<ValidationDiagnostic>) {}
}

/// Killer cage arithmetic plugin.
pub struct KillerPlugin;

impl VariantPlugin for KillerPlugin {
    fn metadata(&self) -> PluginMetadata {
        PluginMetadata {
            key: "killer",
            display_name: "Killer Cages",
            semantics_summary: "Cells in each cage sum to target and contain distinct symbols when distinct=true.",
            formulation: FormulationSupport::SatAndCpOnly,
            introduces_houses: true,
            introduces_inequalities: false,
            introduces_arithmetic: true,
        }
    }

    fn is_enabled(&self, variants: &VariantSet) -> bool {
        variants.killer
    }

    fn validate_compatibility(&self, spec: &PuzzleSpec, out: &mut Vec<ValidationDiagnostic>) {
        if !spec.variants.killer && !spec.killer_cages.is_empty() {
            out.push(ValidationDiagnostic::new(
                ValidationCode::IncompatibleVariantCombination,
                "killer cages are defined while variants.killer is false",
                Vec::new(),
            ));
        }
    }
}

/// Thermometer strict monotonicity plugin.
pub struct ThermometerPlugin;

impl VariantPlugin for ThermometerPlugin {
    fn metadata(&self) -> PluginMetadata {
        PluginMetadata {
            key: "thermometer",
            display_name: "Thermometers",
            semantics_summary: "Symbols strictly increase from bulb to tip along every thermometer path.",
            formulation: FormulationSupport::SatAndCpOnly,
            introduces_houses: false,
            introduces_inequalities: true,
            introduces_arithmetic: true,
        }
    }

    fn is_enabled(&self, variants: &VariantSet) -> bool {
        variants.thermometer
    }

    fn validate_compatibility(&self, spec: &PuzzleSpec, out: &mut Vec<ValidationDiagnostic>) {
        if !spec.variants.thermometer && !spec.thermometers.is_empty() {
            out.push(ValidationDiagnostic::new(
                ValidationCode::IncompatibleVariantCombination,
                "thermometers are defined while variants.thermometer is false",
                Vec::new(),
            ));
        }
    }
}

/// Arrow sum plugin.
pub struct ArrowPlugin;

impl VariantPlugin for ArrowPlugin {
    fn metadata(&self) -> PluginMetadata {
        PluginMetadata {
            key: "arrow",
            display_name: "Arrows",
            semantics_summary: "The arithmetic sum of shaft cells equals the bulb value (shaft cells may repeat unless constrained by houses).",
            formulation: FormulationSupport::SatAndCpOnly,
            introduces_houses: false,
            introduces_inequalities: false,
            introduces_arithmetic: true,
        }
    }

    fn is_enabled(&self, variants: &VariantSet) -> bool {
        variants.arrow
    }

    fn validate_compatibility(&self, spec: &PuzzleSpec, out: &mut Vec<ValidationDiagnostic>) {
        if !spec.variants.arrow && !spec.arrows.is_empty() {
            out.push(ValidationDiagnostic::new(
                ValidationCode::IncompatibleVariantCombination,
                "arrows are defined while variants.arrow is false",
                Vec::new(),
            ));
        }
    }
}

/// Registry holding all built-in variant plugins for introspection and validation.
pub struct PluginRegistry {
    plugins: Vec<Box<dyn VariantPlugin>>,
}

impl Default for PluginRegistry {
    fn default() -> Self {
        Self::builtin()
    }
}

impl PluginRegistry {
    /// Constructs the registry with all seven verified built-in variant plugins.
    pub fn builtin() -> Self {
        Self {
            plugins: vec![
                Box::new(ClassicPlugin),
                Box::new(DiagonalPlugin),
                Box::new(JigsawPlugin),
                Box::new(AntiKnightPlugin),
                Box::new(KillerPlugin),
                Box::new(ThermometerPlugin),
                Box::new(ArrowPlugin),
            ],
        }
    }

    /// Returns metadata for every registered plugin.
    pub fn all_metadata(&self) -> Vec<PluginMetadata> {
        self.plugins.iter().map(|p| p.metadata()).collect()
    }

    /// Returns metadata for plugins enabled on `variants`.
    pub fn active_metadata(&self, variants: &VariantSet) -> Vec<PluginMetadata> {
        self.plugins
            .iter()
            .filter(|p| p.is_enabled(variants))
            .map(|p| p.metadata())
            .collect()
    }

    /// Checks whether all enabled plugins support exact-cover (DLX) translation directly.
    pub fn supports_pure_exact_cover(&self, variants: &VariantSet) -> bool {
        self.plugins
            .iter()
            .filter(|p| p.is_enabled(variants))
            .all(|p| p.metadata().formulation == FormulationSupport::ExactCoverAndSat)
    }

    /// Validates plugin compatibility across the specification.
    pub fn validate_all(&self, spec: &PuzzleSpec, diagnostics: &mut Vec<ValidationDiagnostic>) {
        for plugin in &self.plugins {
            plugin.validate_compatibility(spec, diagnostics);
        }
    }
}
