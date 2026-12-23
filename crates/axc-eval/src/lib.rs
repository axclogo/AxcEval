//! Pure, deterministic evaluation for Axc condition trees and plugin decision plans.
//!
//! The crate performs no network, filesystem, clock, environment, or database I/O.
//!
//! 为 Axc 条件树和插件决策方案提供纯粹、确定性的求值；本 crate 不做任何网络、文件系统、时钟、环境或数据库 I/O。

mod catalog;
mod date_time;
mod error;
mod evaluate;
mod evidence;
mod model;
mod plugin;
mod report;
mod simulation;
mod sql;
mod validate;

pub use catalog::{operators_for, validate_catalog};
pub use error::{AxcError, CatalogError, Issue, PathItem, RecordTypeError};
pub use evaluate::{condition_fields, matches, simulate_condition};
pub use evidence::{EvaluationEvidence, EvidenceKind, EvidenceOutcome};
pub use model::{Catalog, Column, ConditionGroup, DataType, Dialect, Operator, OperatorShape, SqlOutput};
pub use report::{
    ConditionReport, ReportNode, ReportOperands, ReportSkipReason, ReportState, report_condition, skip_condition,
};
pub use simulation::{ConditionSimulation, ConditionTrace, DecisiveRule, SkipReason};
pub use sql::compile_sql;
pub use validate::validate_condition;

pub use plugin::{
    evaluate_plugin, plugin_fields, plugin_input, project_plugin_outputs, report_plugin, validate_plugin,
};
