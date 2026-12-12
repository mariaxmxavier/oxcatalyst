export const meta = {
  name: 'haiku-implement',
  description: 'Implement code with Haiku at medium effort: one coder per work item, then a build check and fix loop.',
}

// Runs as /haiku-implement. Every agent that writes code runs on Haiku at medium effort.
// args: { objective: string, items?: [{ id, brief, files: string[] }], check?: string, maxFixes?: number }
// Without items, a planner (session model, no edits) splits the objective into file-disjoint items.

const CODER = { model: 'haiku', effort: 'medium' }
const objective = args?.objective
if (!objective) {
  log('Pass args.objective: the code to implement.')
  return null
}
const check = args?.check
const maxFixes = args?.maxFixes ?? 2

let items = args?.items
if (!items?.length) {
  phase('Plan')
  const plan = await agent(
    'Split this implementation objective into at most 4 self-contained work items. Give each item the exact ' +
      'files it may create or edit; no two items share a file. Do not edit files yourself. Objective: ' + objective,
    {
      label: 'plan',
      schema: {
        type: 'object',
        required: ['items'],
        properties: {
          items: {
            type: 'array',
            items: {
              type: 'object',
              required: ['id', 'brief', 'files'],
              properties: { id: { type: 'string' }, brief: { type: 'string' }, files: { type: 'array', items: { type: 'string' } } },
            },
          },
        },
      },
    },
  )
  if (!plan) return null
  items = plan.items
}

const DONE = {
  type: 'object',
  required: ['files', 'summary'],
  properties: { files: { type: 'array', items: { type: 'string' } }, summary: { type: 'string' } },
}

phase('Implement')
const done = await pipeline(items, item =>
  agent(
    `Objective: ${objective}\nWork item ${item.id}: ${item.brief}\n` +
      `Create or edit only these files: ${(item.files ?? []).join(', ') || '(named in the brief)'}.\n` +
      'Write a direct, simple implementation that follows the existing patterns of this repository. ' +
      'Report the files you changed and a one-paragraph summary.',
    { ...CODER, label: `implement: ${item.id}`, phase: 'Implement', schema: DONE },
  ),
)
const changed = done.filter(Boolean)
if (changed.length < items.length) log(`${items.length - changed.length} item(s) returned nothing`)

let status = { passed: !check, output: check ? '' : 'no check command given' }
if (check) {
  const CHECK = {
    type: 'object',
    required: ['passed', 'output'],
    properties: { passed: { type: 'boolean' }, output: { type: 'string' } },
  }
  for (let round = 0; round <= maxFixes; round++) {
    status = await agent(
      `Run \`${check}\` in this repository. ` +
        (round === 0 ? 'Do not edit files. ' : 'If it fails, fix the cause in the changed files, then run it again. ') +
        `Changed files: ${changed.flatMap(c => c.files).join(', ')}. ` +
        'Report passed and the last 40 lines of output.',
      { ...CODER, label: round === 0 ? 'check' : `fix ${round}`, phase: 'Check', schema: CHECK },
    )
    if (!status || status.passed) break
  }
  if (status && !status.passed) log(`Check still failing after ${maxFixes} fix round(s)`)
}

return { changed, check: status }
