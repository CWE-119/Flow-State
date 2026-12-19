//! Modular built-in feature plugin registry.
//!
//! Heavy or specialized Academic OS subsystems (3D CAD, interactive plots, technical diagrams,
//! executable code cells, unified linter, AI/OCR, drawing canvas, learning intelligence, academic
//! planner) are toggleable per workspace so users who only need a lean core Markdown + LaTeX
//! workspace pay zero UI clutter and zero CPU/RAM overhead.

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Built-in modular feature plugins that can be enabled or disabled per workspace.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FeaturePlugin {
    TechnicalDiagrams,
    CadOpenScad,
    InteractivePlots,
    CodeRunner,
    AcademicLinter,
    AiAssistant,
    DrawingCanvas,
    LearningIntelligence,
    AcademicPlanner,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginWeight {
    Light,
    Medium,
    Heavy,
}

impl PluginWeight {
    pub fn label(self) -> &'static str {
        match self {
            Self::Light => "Light",
            Self::Medium => "Medium",
            Self::Heavy => "Heavy",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginPreset {
    Minimal,
    Engineering,
    ResearchStudy,
    Full,
}

impl PluginPreset {
    pub const ALL: [Self; 4] = [
        Self::Minimal,
        Self::Engineering,
        Self::ResearchStudy,
        Self::Full,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Minimal => "Core notes only",
            Self::Engineering => "Engineering",
            Self::ResearchStudy => "Research & study",
            Self::Full => "Full workspace",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Minimal => {
                "Lean Markdown, LaTeX, lifecycle states, and tasks with minimal RAM/CPU"
            }
            Self::Engineering => {
                "Adds CircuiTikZ/TikZ, 3D OpenSCAD CAD, interactive plots, code runner, and linter"
            }
            Self::ResearchStudy => {
                "Adds linter, active recall, exam coach, citations, and academic planner"
            }
            Self::Full => "Enables all built-in technical, AI, canvas, and study modules",
        }
    }
}

impl FeaturePlugin {
    pub const ALL: [Self; 9] = [
        Self::TechnicalDiagrams,
        Self::CadOpenScad,
        Self::InteractivePlots,
        Self::CodeRunner,
        Self::AcademicLinter,
        Self::AiAssistant,
        Self::DrawingCanvas,
        Self::LearningIntelligence,
        Self::AcademicPlanner,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::TechnicalDiagrams => "technical-diagrams",
            Self::CadOpenScad => "cad-openscad",
            Self::InteractivePlots => "interactive-plots",
            Self::CodeRunner => "code-runner",
            Self::AcademicLinter => "academic-linter",
            Self::AiAssistant => "ai-assistant",
            Self::DrawingCanvas => "drawing-canvas",
            Self::LearningIntelligence => "learning-intelligence",
            Self::AcademicPlanner => "academic-planner",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.id() == id.trim())
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::TechnicalDiagrams => "Technical Diagrams & CircuiTikZ Studio",
            Self::CadOpenScad => "3D CAD (OpenSCAD Engine)",
            Self::InteractivePlots => "Interactive Math & 3D Plots",
            Self::CodeRunner => "Executable Code Cells",
            Self::AcademicLinter => "Academic & Diagram Linter",
            Self::AiAssistant => "AI Assistant & Handwriting OCR",
            Self::DrawingCanvas => "Freehand Drawing Canvas",
            Self::LearningIntelligence => "Active Recall, Mastery & Exam Coach",
            Self::AcademicPlanner => "Academic Planner & Calendar Sync",
        }
    }

    pub fn phase(self) -> &'static str {
        match self {
            Self::TechnicalDiagrams
            | Self::CadOpenScad
            | Self::InteractivePlots
            | Self::CodeRunner
            | Self::AcademicLinter
            | Self::AiAssistant
            | Self::DrawingCanvas => "Phase 2 · Technical",
            Self::LearningIntelligence => "Phase 3 · Learning",
            Self::AcademicPlanner => "Phase 4 · Planning",
        }
    }

    pub fn weight(self) -> PluginWeight {
        match self {
            Self::CadOpenScad | Self::AiAssistant => PluginWeight::Heavy,
            Self::TechnicalDiagrams
            | Self::InteractivePlots
            | Self::DrawingCanvas
            | Self::AcademicLinter => PluginWeight::Medium,
            Self::CodeRunner | Self::LearningIntelligence | Self::AcademicPlanner => {
                PluginWeight::Light
            }
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::TechnicalDiagrams => {
                "CircuiTikZ/TikZ inline visual editor, Mermaid, DBML, WaveDrom, Schemdraw, and ASCII diagrams"
            }
            Self::CadOpenScad => {
                "Parametric OpenSCAD 3D solid meshing, shaded viewport, orthographic views, and STL/SVG export"
            }
            Self::InteractivePlots => {
                "Slider-driven 2D calculus graphs, vector fields, polar curves, and rotatable 3D surfaces"
            }
            Self::CodeRunner => {
                "Run fenced Python, JavaScript, Bash, Ruby, Lua, Perl, R, or Julia cells locally"
            }
            Self::AcademicLinter => {
                "Real-time 8-category Markdown, LaTeX, TikZ, CircuiTikZ, reference, and knowledge diagnostics"
            }
            Self::AiAssistant => {
                "Contextual AI sidebar (Ollama/OpenAI/Anthropic) and offline handwriting transcription"
            }
            Self::DrawingCanvas => {
                "Infinite freehand whiteboard with ink smoothing, images, and PNG/SVG export"
            }
            Self::LearningIntelligence => {
                "Active recall, multi-type question bank, deterministic grader, concept mastery decay, mistake journal, prerequisite graph, and exam coach"
            }
            Self::AcademicPlanner => {
                "Study workspaces, fixed commitments, sleep protection, workload estimation, constraint-based routine scheduler, knowledge debt recovery, bibliography, and calendar sync"
            }
        }
    }
}

/// Persisted workspace feature-plugin toggles.
/// Stores disabled plugin IDs so upgrades keep existing capabilities enabled unless toggled off.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PluginConfig {
    disabled: BTreeSet<FeaturePlugin>,
}

impl PluginConfig {
    pub const SETTING_KEY: &'static str = "ui.plugins.disabled";

    pub fn is_enabled(&self, plugin: FeaturePlugin) -> bool {
        !self.disabled.contains(&plugin)
    }

    pub fn set_enabled(&mut self, plugin: FeaturePlugin, enabled: bool) {
        if enabled {
            self.disabled.remove(&plugin);
        } else {
            self.disabled.insert(plugin);
        }
    }

    pub fn enabled_count(&self) -> usize {
        FeaturePlugin::ALL.len().saturating_sub(self.disabled.len())
    }

    pub fn apply_preset(&mut self, preset: PluginPreset) {
        self.disabled.clear();
        match preset {
            PluginPreset::Full => {}
            PluginPreset::Minimal => {
                for plugin in FeaturePlugin::ALL {
                    self.disabled.insert(plugin);
                }
            }
            PluginPreset::Engineering => {
                self.disabled.insert(FeaturePlugin::AiAssistant);
                self.disabled.insert(FeaturePlugin::LearningIntelligence);
                self.disabled.insert(FeaturePlugin::AcademicPlanner);
            }
            PluginPreset::ResearchStudy => {
                self.disabled.insert(FeaturePlugin::CadOpenScad);
                self.disabled.insert(FeaturePlugin::InteractivePlots);
                self.disabled.insert(FeaturePlugin::CodeRunner);
                self.disabled.insert(FeaturePlugin::DrawingCanvas);
            }
        }
    }

    pub fn serialize_disabled(&self) -> String {
        self.disabled
            .iter()
            .map(|p| p.id())
            .collect::<Vec<_>>()
            .join(",")
    }

    pub fn restore_disabled(&mut self, raw: &str) {
        self.disabled.clear();
        for token in raw.split(',').map(str::trim).filter(|s| !s.is_empty()) {
            if let Some(plugin) = FeaturePlugin::from_id(token) {
                self.disabled.insert(plugin);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plugin_config_presets_and_round_trip() {
        let mut cfg = PluginConfig::default();
        assert_eq!(cfg.enabled_count(), FeaturePlugin::ALL.len());
        assert!(cfg.is_enabled(FeaturePlugin::CadOpenScad));

        cfg.apply_preset(PluginPreset::Minimal);
        assert_eq!(cfg.enabled_count(), 0);
        assert!(!cfg.is_enabled(FeaturePlugin::CadOpenScad));

        cfg.apply_preset(PluginPreset::Engineering);
        assert!(cfg.is_enabled(FeaturePlugin::CadOpenScad));
        assert!(cfg.is_enabled(FeaturePlugin::TechnicalDiagrams));
        assert!(!cfg.is_enabled(FeaturePlugin::AcademicPlanner));

        let serialized = cfg.serialize_disabled();
        let mut restored = PluginConfig::default();
        restored.restore_disabled(&serialized);
        assert_eq!(restored, cfg);
    }
}
