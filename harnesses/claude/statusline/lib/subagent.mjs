/**
 * Subagent rows for `subagentStatusLine`: one JSON line per task, `{"id", "content"}`.
 *
 * Contract (Claude Code 2.1.332, read from the released CLI): stdin carries `columns` and `tasks`,
 * each task having id, name, type, agentType, status, description, label, startTime, model,
 * contextWindowSize and tokenCount. A task without a string id is skipped. Pure: no I/O.
 */
import { renderParts, truncateParts } from "./ansi.mjs";
import { formatElapsed, isNumber, levelStyle, remainingFromUsed, shortModelId } from "./format.mjs";

const SEPARATOR = { text: " · ", style: "gray" };

const STATUS = {
  completed: { text: "done", style: "green" },
  failed: { text: "failed", style: "red" },
  killed: { text: "stopped", style: "yellow" },
};

function text(value) {
  return typeof value === "string" && value.trim() ? value.trim().replace(/\s+/g, " ") : undefined;
}

/** startTime is epoch milliseconds; epoch seconds are tolerated. */
function startMs(value) {
  if (!isNumber(value) || value <= 0) return undefined;
  return value < 1e12 ? value * 1000 : value;
}

function contextRemaining(task) {
  if (!isNumber(task.contextWindowSize) || task.contextWindowSize <= 0 || !isNumber(task.tokenCount)) {
    return undefined;
  }
  return remainingFromUsed((task.tokenCount / task.contextWindowSize) * 100);
}

function taskGroups(task, now) {
  const name = text(task.name);
  const agentType = text(task.agentType);
  const groups = [];

  const title = [{ text: name ?? agentType ?? text(task.type) ?? "agent", style: "blue" }];
  if (name && agentType && name !== agentType) title.push({ text: ` (${agentType})`, style: "gray" });
  groups.push(title);

  const model = shortModelId(task.model);
  if (model) groups.push([{ text: model, style: "cyan" }]);

  const context = contextRemaining(task);
  if (context !== undefined) groups.push([{ text: `ctx ${context}%`, style: levelStyle(context) }]);

  const start = startMs(task.startTime);
  const elapsed = start !== undefined ? formatElapsed(now - start) : undefined;
  if (elapsed) groups.push([{ text: elapsed, style: "gray" }]);

  const status = STATUS[task.status];
  if (status) groups.push([status]);

  const label = text(task.label) ?? text(task.description);
  if (label) groups.push([{ text: label, style: "gray" }]);
  return groups;
}

/** Parts for one row: "reviewer (code-reviewer) · sonnet-4-5 · ctx 85% · 2m · Reading files". */
export function taskParts(task, now = 0) {
  return taskGroups(task, now).flatMap((group, index) => (index ? [SEPARATOR, ...group] : group));
}

/** Public: re-exported as render.mjs renderSubagentRows. Accepts a missing input. */
export function renderSubagentRows(input, { now = Date.now(), columns, color = true } = {}) {
  const tasks = Array.isArray(input?.tasks) ? input.tasks : [];
  const width = isNumber(columns ?? input?.columns) && (columns ?? input.columns) > 0 ? (columns ?? input.columns) : undefined;
  return tasks
    .filter((task) => task && typeof task.id === "string" && task.id)
    .map((task) => JSON.stringify({ id: task.id, content: renderParts(truncateParts(taskParts(task, now), width), color) }))
    .join("\n");
}
