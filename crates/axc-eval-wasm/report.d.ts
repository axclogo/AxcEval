// Shared public report contract for all npm runtime targets.
// 所有 npm 运行目标共用的公开报告契约。
export type Json = null | boolean | number | string | Json[] | { [key: string]: Json };
export type Path = (string | number)[];
export type HostSkipReason = 'earlierBranchMatched' | 'upstreamFailed' | 'notSelected'
  | 'preconditionFailed' | 'awaitingPlugin';
export type SkipReason = HostSkipReason | 'andShortCircuit' | 'orShortCircuit';
export type EvaluatedStatus = 'matched' | 'notMatched';

interface GroupMetadata {
  kind: 'group'; path: Path; combinator: 'and' | 'or'; negated: boolean;
}
interface RuleMetadata {
  kind: 'rule'; path: Path; field: string; label: string;
  dataType: 'string' | 'number' | 'boolean' | 'date' | 'datetime' | 'enum' | 'array' | 'typedArray' | 'object';
  operator: string; valueSource: 'value' | 'field'; value: Json;
}
export interface EvaluatedGroup extends GroupMetadata {
  status: EvaluatedStatus; rawMatched: boolean; shortCircuitAt?: number; children: ReportNode[];
}
export interface SkippedGroup extends GroupMetadata {
  status: 'skipped'; reason: SkipReason; children: SkippedNode[];
  rawMatched?: never; shortCircuitAt?: never;
}
export interface EvaluatedRule extends RuleMetadata {
  status: EvaluatedStatus; operands: { actual: Json; expected?: Json };
}
export interface SkippedRule extends RuleMetadata {
  status: 'skipped'; reason: SkipReason; operands?: never;
}
export type SkippedNode = SkippedGroup | SkippedRule;
export type ReportNode = EvaluatedGroup | EvaluatedRule | SkippedNode;
export interface EvaluatedConditionReport {
  schemaVersion: 1; matched: boolean; trace: EvaluatedGroup;
  decisiveRules: { path: Path; matched: boolean }[];
}
export interface SkippedConditionReport {
  schemaVersion: 1; matched?: never; trace: SkippedGroup; decisiveRules: [];
}
export type ConditionReport = EvaluatedConditionReport | SkippedConditionReport;
export type PluginReport = { schemaVersion: 1 } & (
  | { status: 'skipped'; pre: EvaluatedConditionReport; post: SkippedConditionReport }
  | { status: 'needPlugin'; requestId: string; input: Record<string, Json>;
      pre: EvaluatedConditionReport | null; post: SkippedConditionReport }
  | { status: 'decided'; requestId: string; matched: boolean; outputs: Record<string, Json>;
      pre: EvaluatedConditionReport | null; post: EvaluatedConditionReport }
);
export type ReportEvidence = {
  snapshotId: string; kind: 'condition' | 'plugin'; input: Json;
  outcome: { status: 'succeeded'; result: EvaluatedConditionReport | PluginReport }
    | { status: 'failed'; error: Json };
};
export type ReportEvidenceCallback = (evidence: ReportEvidence) => void;

// Re-exported by each generated runtime declaration, not a separate runtime implementation.
// 由各运行目标的生成声明重新导出，不提供独立运行时实现。
export function reportCondition(condition: Json, catalog: Json, record: Record<string, Json>,
  allowEmpty: boolean, evidenceCallback?: ReportEvidenceCallback | null): EvaluatedConditionReport;
export function skipCondition(condition: Json, catalog: Json, reason: HostSkipReason,
  allowEmpty: boolean): SkippedConditionReport;
export function reportPlugin(plan: Json, catalog: Json, record: Record<string, Json>,
  reply?: Json, evidenceCallback?: ReportEvidenceCallback | null): PluginReport;
