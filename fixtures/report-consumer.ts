import { reportCondition, reportPlugin, skipCondition } from '@axclogo/eval';
import type { Json, ReportNode, ConditionReport, SkippedRule, EvaluatedRule } from '@axclogo/eval';

const catalog = { fields: [{ name: 'score', label: 'Score', dataType: 'number' }] };
const condition = { combinator: 'and', not: false, rules: [{ field: 'score', operator: '>=', value: 60 }] };
const evaluated = reportCondition(condition, catalog, { score: 80 }, false, (evidence) => {
  if (evidence.outcome.status === 'failed') {
    const error: Json = evidence.outcome.error;
    void error;
  }
});
const matched: boolean = evaluated.matched;
// @ts-expect-error Reports are typed, not any. 报告有明确类型，不能退化为 any。
const wrongReturn: number = evaluated;
const skipped = skipCondition(condition, catalog, 'earlierBranchMatched', false);
// @ts-expect-error Skipped reports have no boolean result. 未执行报告没有布尔结果。
const wrongMatch: boolean = skipped.matched;
// @ts-expect-error Only declared host reasons are allowed. 只接受已声明的宿主跳过原因。
skipCondition(condition, catalog, 'andShortCircuit', false);

const metadata = { kind: 'rule', path: [], field: 'score', label: 'Score', dataType: 'number',
  operator: '>=', valueSource: 'value', value: 60 } as const;
// @ts-expect-error Evaluated rules require operands. 已执行规则必须有操作数。
const missingOperands: EvaluatedRule = { ...metadata, path: [], status: 'matched' };
// @ts-expect-error Skipped rules cannot contain operands. 未执行规则不能携带操作数。
const inventedOperands: SkippedRule = { ...metadata, path: [], status: 'skipped', reason: 'notSelected', operands: { actual: 1 } };
// @ts-expect-error A skipped report cannot claim a result. 未执行报告不能声称有结果。
const inventedResult: ConditionReport = { schemaVersion: 1, matched: true, trace: skipped.trace, decisiveRules: [] };

function render(node: ReportNode): Json {
  if (node.kind === 'rule') {
    if (node.status === 'skipped') {
      // @ts-expect-error Skipped operands are absent. 未执行规则不存在操作数。
      const actual: Json = node.operands.actual;
      return node.reason;
    }
    return node.operands.actual;
  }
  if (node.status !== 'skipped') {
    const beforeNegation: boolean = node.rawMatched;
    return beforeNegation;
  }
  return node.children.map(render);
}

// Three-argument calls must compile; callers have no reply in phase one.
// 第一阶段没有回复，三个参数的调用必须通过类型检查。
const plugin = reportPlugin({}, catalog, { score: 80 });
if (plugin.status === 'decided') {
  const final: boolean = plugin.post.matched;
  void final;
} else {
  // @ts-expect-error Pending/skipped phases have no decision. 等待或跳过阶段没有决策。
  const premature: boolean = plugin.post.matched;
}
void [matched, wrongReturn, wrongMatch, missingOperands, inventedOperands, inventedResult, render];
