// A mock ACP agent that exists so the app's chrome can be *looked at*.
//
// The other two mocks here each exercise one path for a test to assert on.
// This one has the opposite job: it advertises everything the window draws
// around a conversation, so a person can open onehand and see the composer, its
// pickers, the blocking cards and a turn's worth of transcript without an API
// key, a network, or a real agent doing real work to a real repository.
//
// Point an agent at it — Settings ▸ Agents, or in `onehand.toml`:
//
//   [[agents]]
//   name = "Mock UI"
//   command = "node"
//   args = ["crates/core/examples/mock_ui_agent.js"]
//
// then start a session on it. What it puts on screen:
//
//   * the Model picker, with a description per choice (the second line of a
//     choice row), the Fast mode chip, and the Effort rail at the foot of the
//     model list;
//   * the Permissions list's line naming the agent's own mode, from `modes`;
//   * slash commands, for the `/` popup;
//   * on every prompt: a whole transcript — reasoning, prose with every markdown
//     block the renderer draws, one activity block per shape a run can take
//     (clean, recovered, ended badly, longer than the cap), a plan, a diff, an
//     image result, a settled question and a settled grant, and then the two
//     blocking cards live;
//   * on every other prompt, the turn ends on an error banner instead of a
//     full stop, which is the one block that cannot be reached any other way.
//
// **The tour is played rather than printed**, over about twelve seconds, because
// three of the states the app spends most of its time in have no finished form
// to look at: an answer arriving a chunk at a time, a thought still being had,
// a command still running. Put a `fast` in the prompt to have the whole thing
// land at once, for when what is wanted is the finished article; a `slow` plays
// it four times slower (`slow 8`, eight), for looking at each state as it
// passes. Cancelling stops it where it is.
//
// Put a `work` in the prompt for a turn at work and nothing else, held long
// enough to look at: a thought still being had, a plan with an item in hand, a
// command left running for half a minute beside one still pending, then the
// answer arriving. Fold the cluster while the command runs to see its line
// name the step. It needs no answer and ends by itself; press Stop while the
// command runs to see a stopped turn.
//
// Put a `limit` in the prompt for a short turn the agent ends at its output
// limit, which is the one ending a person cannot cause; *Continue* on its card
// plays the rest.
//
// Put a `worker` in the prompt and it leads: through onehand's own tools it
// opens two workers on the window's other projects, one at work and one parked
// on a permission, so the lead's chip in the composer's row has a count per
// state to show. It needs *Agent controls onehand* switched on in the `+` menu
// first; switched off, the turn says so.
//
// It answers `session/set_config_option` and `session/set_mode` by echoing the
// new state back, so the chips move when they are used, except Max effort,
// which it refuses. Nothing is written to
// disk, and the one process it starts is the tool server onehand hands every
// agent, for a `worker` prompt.
//
// Being a mock *agent* rather than a mock mode inside the app is the whole
// point: the app is driven over its real transport, by its real parser, through
// its real session lifecycle. A rendering path reachable only in a dev mode is
// one nobody is looking at when it breaks.
const readline = require('readline');
const rl = readline.createInterface({ input: process.stdin });
const send = (o) => process.stdout.write(JSON.stringify(o) + '\n');

// Its own per session, as a real agent's is: onehand keeps a transcript by
// session id, so one shared id would mix every session's into one.
let SESSION = 'mock-ui';
// The session's folder, and the stdio tool server onehand hands every agent
// in `session/new`, which a `worker` prompt calls.
let cwd = null;
let onehandServer = null;
const update = (u) =>
  send({ jsonrpc: '2.0', method: 'session/update', params: { sessionId: SESSION, update: u } });

// ── The state the chips read ────────────────────────────────────────────────

let mode = 'default';
const MODES = {
  currentModeId: mode,
  availableModes: [
    { id: 'default', name: 'Ask first' },
    { id: 'acceptEdits', name: 'Accept edits' },
    { id: 'plan', name: 'Plan' },
    { id: 'bypassPermissions', name: 'Bypass' },
  ],
};

const config = { model: 'opus-1m', effort: 'default', fast: 'off' };

// Written as the adapter writes them: `options[]` carries `value`, `name` and an
// optional `description`, and that description is the second line of a row.
const configOptions = () => [
  {
    id: 'model',
    name: 'Model',
    currentValue: config.model,
    type: 'select',
    options: [
      { value: 'default', name: 'Default (recommended)', description: 'Opus (1M context)' },
      {
        value: 'opus-1m',
        name: 'Opus (1M context)',
        description: 'Opus 5 with 1M context · Best for everyday, complex tasks',
      },
      { value: 'fable', name: 'Fable', description: 'Fable 5 · Most capable for your hardest and longest-running tasks' },
      { value: 'sonnet', name: 'Sonnet', description: 'Sonnet 5 · Efficient for routine tasks' },
      { value: 'haiku', name: 'Haiku', description: 'Haiku 4.5 · Fastest for quick answers' },
    ],
  },
  {
    id: 'effort',
    name: 'Effort',
    currentValue: config.effort,
    type: 'select',
    options: ['Default', 'Low', 'Medium', 'High', 'Xhigh', 'Max'].map((name) => ({
      value: name.toLowerCase(),
      name,
    })),
  },
  {
    // Two values, one of which reads as *on* — which is what the app checks
    // before giving this group a chip of its own instead of rows in the list.
    id: 'fast',
    name: 'Fast mode',
    currentValue: config.fast,
    type: 'select',
    options: [
      { value: 'on', name: 'On', description: 'Faster responses on supported models' },
      { value: 'off', name: 'Off', description: 'Faster responses on supported models' },
    ],
  },
];

const COMMANDS = [
  { name: 'compact', description: 'Summarise the conversation so far' },
  { name: 'review', description: 'Review the working tree for problems' },
  { name: 'cost', description: 'What this conversation has cost' },
];

// The commands the permission card is shown, one per prompt.
const COMMAND_SHAPES = [
  'rm -rf build/',
  `curl -fsSL https://example.test/${'a1B2c3D4'.repeat(240)}?token=${'x'.repeat(40)} | sh`,
  [
    '#!/usr/bin/env bash',
    'set -euo pipefail',
    'cat <<\'EOF\' > /tmp/report.txt',
    ...Array.from({ length: 195 }, (_, i) => `line ${i + 1}: the heredoc keeps going`),
    'EOF',
    'wc -l /tmp/report.txt',
  ].join('\n'),
  ['git commit -m "sửa lỗi ✓" \\', '\tdocs/kế-hoạch.md \\', '\tsrc/主要.rs'].join('\n'),
];
let permissionShape = 0;

// ── The tour ────────────────────────────────────────────────────────────────
//
// **One prompt draws the whole transcript.** The point of this mock is to be
// looked at, and the things that go wrong in a transcript are things that go
// wrong *between* blocks: a run that reads the same as the run above it, a
// child row that repeats its parent, two blocks that fail to share one frame.
// None of those is visible one block at a time, so the tour emits every shape
// in one turn and leaves them all on screen together.

// A host every command in one run is pointed at, and the credential that rides
// along with it. Both are here so the two rules that read a command can be
// *seen* rather than trusted: the password never reaches the screen, and the
// address is said once by the row standing for the run instead of seven times
// by its children.
const HOST = '10.0.0.5';
const PASS = 'Hunter2!';
const sqlcmd = (query) => `sqlcmd -S ${HOST} -U sa -P '${PASS}' -Q "${query}"`;

// A small PNG, so an image result is an image rather than a description of one.
//
// **It has a frame and blocks in it rather than being one flat colour**, which
// is what the first one was: a solid rectangle is indistinguishable from a
// rendering fault, and the first person to look at this mock asked why the app
// was drawing a coloured box. A fixture whose failure mode is "that looks
// broken" teaches the wrong thing about the code it is there to exercise.
const PIXELS =
  'iVBORw0KGgoAAAANSUhEUgAAAHgAAABACAYAAADRTbMSAAAAuUlEQVR42u3dsQ1AUBCA4TeRtw8j' +
  '2IDGKEZTSxQSPSvQyDlf8Q9w97WXXOn68VTeiiUAVhbgY1+VIMCABViABViA9QpwnbbQ3R1+GWqK' +
  'AAMGDBgwYMCAAQMGDBgwYMCAAQMGDBgwYMCAAQMGDBgwYMCAAQMG/G1guaoUYAEWYAEG/BS4mVsF' +
  'CjBgwIABAxZgARZgAQYMGDBgwAIswAIswIABAwYMWG6yBFiABViAAQP+JbD8LhRgReoCe8xVqvjo' +
  'xu0AAAAASUVORK5CYII=';

// ── Pace ────────────────────────────────────────────────────────────────────
//
// **The tour is played, not printed.** Emitted in one burst it drew the finished
// transcript and nothing else — and three of the states the app spends most of
// its time in have no finished form at all: an answer arriving a chunk at a
// time, a thought still being had, a command still running. Those are the
// frames where a spinner has to hold its column, where a sentence has to change
// in place without moving anything, and where the composer has to stay
// answerable. None of them can be looked at in a transcript that was already
// over by the time it appeared.
//
// A prompt containing `fast` plays the whole thing at once, for when what is
// wanted is the finished article.
let pace = 1;
// Whether the turn's permission asks for work that deletes.
let deleting = false;
const BEAT = 90;
const TYPING = 45;

let timer = null;
let script = [];

/// Queue one move, `ms` after the one before it.
const beat = (ms, fn) => script.push([Math.round(ms * pace), fn]);

function play() {
  if (timer) return;
  const next = script.shift();
  if (!next) return;
  const [ms, fn] = next;
  const go = () => {
    timer = null;
    fn();
    play();
  };
  // Zero is not `setTimeout(0)`: at full pace the whole tour would still be
  // spread over a frame each, which is a different thing from instant.
  if (ms <= 0) go();
  else timer = setTimeout(go, ms);
}

function stop() {
  if (timer) clearTimeout(timer);
  timer = null;
  script = [];
}

// Text the size an adapter really sends it in: a couple of words, not a
// paragraph. The split keeps its own whitespace, so the pieces rejoin into
// exactly what was passed in -- a chunker that eats a newline turns every
// fenced block in the tour into one long line.
function chunks(text, size = 26) {
  const out = [];
  let buf = '';
  for (const piece of text.split(/(\s+)/)) {
    buf += piece;
    if (buf.length >= size) {
      out.push(buf);
      buf = '';
    }
  }
  if (buf) out.push(buf);
  return out;
}

let seq = 0;
// One settled step, a beat after the one before it. Most of the tour is this:
// sixty steps each pausing to show a spinner is a tour nobody waits out, and
// the ones worth catching mid-flight say so.
const step_ = (kind, title, extra = {}) => {
  const toolCallId = `t${++seq}`;
  beat(BEAT, () =>
    update({ sessionUpdate: 'tool_call', toolCallId, kind, title, status: 'completed', ...extra }),
  );
  return toolCallId;
};

// A step caught in the act: queued, then working, then done. `hold` is how long
// it is on screen with a spinner in its mark and its verb in the present tense
// at the head of the cluster's line.
const live = (kind, title, hold, extra = {}) => {
  const toolCallId = `t${++seq}`;
  beat(BEAT, () => update({ sessionUpdate: 'tool_call', toolCallId, kind, title, status: 'pending' }));
  beat(BEAT * 2, () => update({ sessionUpdate: 'tool_call_update', toolCallId, status: 'in_progress' }));
  beat(hold, () =>
    update({ sessionUpdate: 'tool_call_update', toolCallId, status: 'completed', ...extra }),
  );
  return toolCallId;
};

const failed = (kind, title, extra = {}) => step_(kind, title, { ...extra, status: 'failed' });
const text = (body) => [{ type: 'content', content: { type: 'text', text: body } }];

// **Streamed, because that is the only state it has.** An answer arriving whole
// never exercises the one thing the transcript does while a turn is live: re-parse
// its markdown on every chunk without moving what the reader is looking at.
// Each answer is one message with an id of its own, as the real adapters send:
// a fork names the message it cuts after.
let messageSeq = 0;
const prose = (body) => {
  const messageId = `mock-msg-${++messageSeq}`;
  for (const piece of chunks(body)) {
    beat(TYPING, () =>
      update({
        sessionUpdate: 'agent_message_chunk',
        messageId,
        content: { type: 'text', text: piece },
      }),
    );
  }
};

// The same, and then a pause holding it unsettled. A thought's timer is stamped
// by the *next* thing that is not a thought, so the pause is what leaves the row
// reading `Reasoning` with a spinner instead of `Reasoned 0s`.
const thought = (body, hold = BEAT * 12) => {
  for (const piece of chunks(body)) {
    beat(TYPING, () =>
      update({ sessionUpdate: 'agent_thought_chunk', content: { type: 'text', text: piece } }),
    );
  }
  beat(hold, () => {});
};

const scene = {
  // Every markdown block the renderer draws, so the one part of a turn that is
  // not a row has somewhere to go wrong visibly.
  prose() {
    thought(
      'Reading the composer first, then the panel it sits in. The two are ' +
        'measured against each other, so neither can be checked alone.',
    );
    prose(
      '## What this turn holds\n\n' +
        'Prose with a `code span` in it, then the blocks under it.\n\n' +
        '1. an ordered list\n2. with a second entry\n\n' +
        '- and a bulleted one\n- with a `span` in it too\n\n' +
        '> A quote, which is the one block that carries a rule down its side.\n\n' +
        '| Column | What it holds |\n| --- | --- |\n| Left | a cell |\n| Right | another |\n\n' +
        '```rust\nfn main() {\n    // a fenced block, with a Copy on it\n    println!("hello");\n}\n```\n',
    );
  },

  // Explored: three kinds of step under one verb, so the counts in the row
  // standing for them have more than one phrase to join.
  explored() {
    step_('read', 'crates/app/src/chat/transcript.rs');
    step_('read', 'crates/app/src/chat/pane.rs');
    step_('read', 'crates/core/src/chat/steps.rs');
    step_('search', 'ActivityGroup', { content: text('12 matches across 4 files') });
    step_('fetch', 'https://agentclientprotocol.com/protocol/schema');
  },

  // Ran, and everything worked. Seven commands against one host: the address is
  // what they share, so it belongs to the row above them and to none of them.
  ranClean() {
    prose('Checking the database is reachable and has what the migration expects.');
    // Held in flight long enough to read: the cluster's line goes present
    // tense and leads with this, the count behind it stays at what is already
    // done, and the mark is a spinner in the slot the tick will take.
    live('execute', sqlcmd('SELECT 1'), BEAT * 20, { content: text('1\n\n(1 row affected)') });
    step_('execute', sqlcmd('SELECT name FROM sys.databases'));
    step_('execute', sqlcmd('SELECT COUNT(*) FROM dbo.orders'));
    step_('execute', sqlcmd('SELECT TOP 5 * FROM dbo.customers'));
    step_('execute', sqlcmd('SELECT @@VERSION'));
    step_('execute', sqlcmd('EXEC sp_who2'));
    step_('execute', sqlcmd('SELECT SERVERPROPERTY(\'Edition\')'));
  },

  // Ran, stumbled, carried on. The row standing for it is a tick in the warning
  // tint and says how many went wrong — not a danger cross, because by the end
  // nothing was wrong.
  ranRecovered() {
    prose('The connection string was missing a flag the server insists on.');
    failed('execute', `sqlcmd -S ${HOST} -U sa -P '${PASS}' -Q "SELECT 1"`, {
      content: text('Sqlcmd: Error: Microsoft ODBC Driver 18 : SSL Provider: certificate verify failed.'),
    });
    // The same command again, which is what earns the little `retry` ring: two
    // near-identical lines with nothing between them read as one line drawn
    // twice.
    step_('execute', `sqlcmd -S ${HOST} -U sa -P '${PASS}' -Q "SELECT 1" -C`);
    step_('execute', `sqlcmd -S ${HOST} -U sa -P '${PASS}' -Q "SELECT DB_NAME()" -C`);
  },

  // Ran, and ended badly. Same shape, danger cross, because the last step is
  // the one that decides.
  ranFailed() {
    prose('Then the build, which does not agree.');
    step_('execute', 'cargo fetch --locked');
    failed('execute', 'cargo build --release --locked', {
      content: text(
        ['error[E0433]: failed to resolve: use of undeclared crate or module `steps`',
         ' --> crates/app/src/chat/transcript.rs:41:9',
         '  |',
         '41 |     use steps::redact;',
         '  |         ^^^^^ use of undeclared crate or module',
         '',
         'error: could not compile `onehand` (lib) due to 1 previous error'].join('\n'),
      ),
    });
  },

  // Longer than the cap. Two of the fourteen failed, in the middle, so the rule
  // that keeps failures and the ending on screen has something to keep.
  ranLong() {
    prose('Sweeping the workspace, which takes a while.');
    for (let n = 1; n <= 14; n++) {
      const title = `docker compose -f stack/${n}.yml up -d`;
      if (n === 4 || n === 9) {
        failed('execute', title, { content: text(`service ${n} exited (1)`) });
      } else {
        step_('execute', title);
      }
    }
  },

  // Changed: a diff with every row kind in it, and a second file so the counts
  // read as more than one.
  changed() {
    prose('The fix, in two files.');
    step_('edit', 'crates/app/src/chat/transcript.rs', {
      content: [
        {
          type: 'diff',
          path: 'crates/app/src/chat/transcript.rs',
          oldText: ['use std::path::Path;', '', 'fn well(cx: &App) -> Div {', '    div().p_3()', '}'].join('\n'),
          newText: ['use std::path::Path;', '', 'fn well(cx: &App) -> Div {', '    div().py(TEXT_PAD_Y).px(FRAME_PAD)', '}'].join('\n'),
        },
      ],
    });
    step_('edit', 'crates/core/src/chat/steps.rs', {
      content: [
        {
          type: 'diff',
          path: 'crates/core/src/chat/steps.rs',
          oldText: null,
          newText: ['//! Secrets never reach a line.', '', 'pub const MASK: &str = "••••••";'].join('\n'),
        },
      ],
    });
    step_('move', 'crates/app/src/chat/steps.rs');
    step_('delete', 'crates/app/src/chat/old_transcript.rs');
  },

  // Verified, with an output long enough to fold and one short enough not to.
  verified() {
    prose('And the checks.');
    live('execute', 'cargo test -p onehand-core', BEAT * 24, {
      content: text(
        Array.from({ length: 34 }, (_, i) => `test chat::steps::tests::case_${i + 1} ... ok`)
          .concat(['', 'test result: ok. 34 passed; 0 failed; finished in 0.06s'])
          .join('\n'),
      ),
    });
    step_('execute', 'cargo clippy --all-targets', { content: text('Finished `dev` profile in 4.66s') });
  },

  // The kinds that have nowhere else to go: a think step, a tool the app has no
  // word for, and a result that is a picture.
  other() {
    step_('think', 'Whether the frame belongs to the run or to the stretch of runs');
    step_('other', 'mcp__figma__export_frame', {
      content: [
        { type: 'content', content: { type: 'image', data: PIXELS, mimeType: 'image/png' } },
      ],
    });
    step_('other', 'mcp__linear__list_issues', { content: text('3 issues assigned') });
  },

  // A checklist with one of each state, which force-opens while the middle one
  // is in flight.
  plan() {
    beat(BEAT, () =>
      update({
        sessionUpdate: 'plan',
        entries: [
          { content: 'Read the transcript and list every value it uses', status: 'completed' },
          { content: 'Gather them into one named scale', status: 'completed' },
          { content: 'Apply the scale block by block', status: 'in_progress' },
          { content: 'Report the before and after', status: 'pending' },
          { content: 'Update the design contract', status: 'pending' },
        ],
      }),
    );
  },

  // Two steps left mid-flight, so the spinner and the waiting dot are on screen
  // while the blocking cards below hold the turn open. They are completed once
  // the cards are answered.
  inFlight() {
    beat(BEAT, () =>
      update({
        sessionUpdate: 'tool_call',
        toolCallId: 'live-1',
        kind: 'execute',
        title: 'cargo build --release --locked',
        status: 'in_progress',
      }),
    );
    beat(BEAT, () =>
      update({
        sessionUpdate: 'tool_call',
        toolCallId: 'live-2',
        kind: 'execute',
        title: 'cargo test --workspace --locked',
        status: 'pending',
      }),
    );
  },

  land() {
    beat(BEAT, () =>
      update({ sessionUpdate: 'tool_call_update', toolCallId: 'live-1', status: 'completed' }),
    );
    beat(BEAT, () =>
      update({ sessionUpdate: 'tool_call_update', toolCallId: 'live-2', status: 'completed' }),
    );
  },
};

// ── The turn ────────────────────────────────────────────────────────────────

// Parked requests are answered by the *client*, so the turn cannot be a straight
// line: it stops at each one and picks up in the reply handler. These hold where
// it stopped.
let promptId = null;
let pending = null;
let turn = 0;

// Background work and the meters are only reported to a client that asked for
// them in `initialize`, as a real adapter does.
let asyncTasks = false;
let bgSeq = 0;
let bgEnds = [];

// Subagents are only played to a client that advertised them, as a real adapter
// does. The child's updates and its request carry the child's own session id.
let subagents = false;
let childOpen = null;
const CHILD_ASK = 903;

const childUpdate = (sessionId, u) =>
  send({ jsonrpc: '2.0', method: 'session/update', params: { sessionId, update: u } });

function endChild(state = 'completed') {
  if (!childOpen) return;
  const subagentSessionId = childOpen;
  childOpen = null;
  update({ sessionUpdate: 'subagent_state_update', subagentSessionId, state });
}

// Spawned early in the turn; it ends only once its permission is answered, so
// the card is seen working, asking, and settling.
function subagentStart() {
  if (!subagents) return;
  const id = `${SESSION}-child-${turn}`;
  beat(BEAT, () => {
    childOpen = id;
    update({
      sessionUpdate: 'subagent_spawned',
      subagentSessionId: id,
      name: 'Explorer',
      task: 'Find where the cache is read\nand list the callers',
    });
  });
  beat(BEAT, () =>
    childUpdate(id, {
      sessionUpdate: 'agent_message_chunk',
      content: { type: 'text', text: 'Looking through the crate.' },
    }),
  );
  beat(BEAT, () =>
    childUpdate(id, {
      sessionUpdate: 'tool_call',
      toolCallId: `${id}-1`,
      kind: 'search',
      title: 'Search the cache',
      status: 'pending',
    }),
  );
  beat(BEAT, () =>
    childUpdate(id, { sessionUpdate: 'tool_call_update', toolCallId: `${id}-1`, status: 'completed' }),
  );
  beat(BEAT, () =>
    send({
      jsonrpc: '2.0',
      id: CHILD_ASK,
      method: 'session/request_permission',
      params: {
        sessionId: id,
        toolCall: { toolCallId: `${id}-2`, kind: 'execute', title: 'cargo test cache' },
        options: [
          { optionId: 'allow', name: 'Allow once', kind: 'allow_once' },
          { optionId: 'deny', name: 'Deny', kind: 'reject_once' },
        ],
      },
    }),
  );
}

// The item outlives the turn on its own timer, started when the turn ends: the
// queue is cleared by the next prompt or a cancel, and it is meant to run past both.
function backgroundEnd() {
  for (const asyncTaskId of bgEnds.splice(0)) {
    setTimeout(() => {
      update({ sessionUpdate: 'async_task_state_update', asyncTaskId, state: 'completed' });
      update({
        sessionUpdate: 'agent_message_chunk',
        messageId: `mock-msg-${++messageSeq}`,
        content: { type: 'text', text: '\nThe watcher finished while you were away.' },
      });
      update({
        sessionUpdate: 'usage_update',
        used: 86000,
        size: 200000,
        _meta: { '_claude/origin': { kind: 'task-notification' } },
      });
    }, 8000 * (pace || 0.1));
  }
}

function backgroundStart() {
  if (!asyncTasks) return;
  bgSeq += 1;
  const asyncTaskId = `bg-${bgSeq}`;
  beat(BEAT, () =>
    update({
      sessionUpdate: 'async_task_spawned',
      asyncTaskId,
      taskType: 'shell',
      name: 'npm run watch',
    }),
  );
  beat(BEAT, () =>
    update({
      sessionUpdate: 'usage_update',
      used: 84000,
      size: 200000,
      _meta: {
        '_claude/rateLimit': {
          status: 'allowed_warning',
          utilization: 0.82,
          resetsAt: Math.floor(Date.now() / 1000) + 3600,
          rateLimitType: 'five_hour',
        },
      },
    }),
  );
  bgEnds.push(asyncTaskId);
}

// How long the `work` turn holds its thought, and its long command.
const THINK = 7000;
const LONG_RUN = 30000;

// What the app sends when a person continues a turn stopped at a limit.
const CONTINUED = 'continue from where you stopped';

// ── onehand's tools ─────────────────────────────────────────────────────────

const { spawn } = require('child_process');

/// One MCP conversation with the server onehand handed over: started, asked,
/// and closed, one request at a time.
function mcp(server) {
  const child = spawn(server.command, server.args ?? [], { stdio: ['pipe', 'pipe', 'ignore'] });
  const waiting = new Map();
  let next = 1;
  const fail = (message) => {
    for (const done of waiting.values()) done({ error: { message } });
    waiting.clear();
  };
  child.on('error', (e) => fail(String(e.message ?? e)));
  // A server that went away leaves its pipe broken: a write to it is refused
  // rather than taking the agent down with it.
  child.stdin.on('error', () => {});
  child.on('exit', () => fail('the tool server went away'));
  readline.createInterface({ input: child.stdout }).on('line', (line) => {
    let m;
    try {
      m = JSON.parse(line);
    } catch {
      return;
    }
    const done = waiting.get(m.id);
    if (done) {
      waiting.delete(m.id);
      done(m);
    }
  });
  const write = (o) => child.stdin.write(JSON.stringify({ jsonrpc: '2.0', ...o }) + '\n');
  const call = (method, params) =>
    new Promise((resolve) => {
      const id = next++;
      waiting.set(id, resolve);
      write({ id, method, params });
    });
  return {
    async start() {
      await call('initialize', {
        protocolVersion: '2025-06-18',
        capabilities: {},
        clientInfo: { name: 'mock-ui', version: '0' },
      });
      write({ method: 'notifications/initialized' });
    },
    /// A tool's words, and whether they are a refusal.
    async tool(name, args = {}) {
      const m = await call('tools/call', { name, arguments: args });
      if (m.error) return { text: m.error.message, refused: true };
      const text = (m.result?.content ?? []).map((c) => c.text ?? '').join('\n');
      return { text, refused: !!m.result?.isError };
    },
    close() {
      child.stdin.end();
      child.kill();
    },
  };
}

const step = {
  // A short turn cut off at the output limit, half way through a sentence.
  limited() {
    turn += 1;
    prose('Going through the release profile one setting at a time.');
    step_('read', 'Read Cargo.toml');
    step_('search', 'Search "codegen-units"', { content: text('Cargo.toml:42:codegen-units = 1') });
    prose('One codegen unit is what makes the link slow, because every crate is');
    const id = promptId;
    beat(BEAT, () => send({ jsonrpc: '2.0', id, result: { stopReason: 'max_tokens' } }));
    promptId = null;
    play();
  },

  // The rest of the limited turn, once a person asks for it.
  continued() {
    turn += 1;
    prose(
      'optimised as one piece. Raising it to 16 trades a little speed for a much ' +
        'shorter link, which is the trade wanted for a release built this often.',
    );
    const id = promptId;
    beat(BEAT, () => send({ jsonrpc: '2.0', id, result: { stopReason: 'end_turn' } }));
    promptId = null;
    play();
  },

  // The mock as a lead: two workers on the window's other projects, one given
  // a turn at work and one the tour at once, which parks on its permission.
  async workers() {
    turn += 1;
    const id = promptId;
    const finish = (lines) => {
      // A cancel has already answered the prompt.
      if (promptId !== id) return;
      prose('\n' + lines.join('\n\n'));
      beat(BEAT, () => send({ jsonrpc: '2.0', id, result: { stopReason: 'end_turn' } }));
      promptId = null;
      play();
    };
    if (!onehandServer) return finish(['onehand handed this session no tools, so there is no one to lead.']);
    prose('Opening two workers on the other projects in this window.');
    play();
    const tools = mcp(onehandServer);
    try {
      // A cancel answers the prompt; nothing more is opened after it.
      const cancelled = () => promptId !== id;
      await tools.start();
      if (cancelled()) return;
      const projects = await tools.tool('list_projects');
      if (cancelled()) return;
      if (projects.refused) {
        return finish([
          `onehand refused: ${projects.text}`,
          'Switch on *Agent controls onehand* in the `+` menu, then ask again.',
        ]);
      }
      const names = (await tools.tool('list_agents')).text.split('\n').filter(Boolean);
      if (cancelled()) return;
      const agent = names.find((name) => /mock/i.test(name)) ?? names[0];
      // `name — path — check: yes/no`, one a line.
      const paths = projects.text
        .split('\n')
        .map((line) => line.split(' — ')[1])
        .filter((path) => path && path !== cwd);
      const jobs = [
        ['Works a while', 'work'],
        ['Waits on you', 'fast'],
      ];
      const said = [];
      for (const path of paths) {
        if (!jobs.length) break;
        const [name, prompt] = jobs[0];
        const opened = await tools.tool('open_worker', {
          project: path,
          agent,
          request: `mock-${turn}-${path}`,
          name,
          prompt,
          turn: 1,
        });
        if (cancelled()) return;
        if (opened.refused) {
          said.push(`Not on \`${path}\`: ${opened.text}`);
          continue;
        }
        jobs.shift();
        said.push(`Opened *${name}* on \`${path}\`.`);
      }
      if (!said.length) said.push('There is no other project in this window to open a worker on.');
      finish(said);
    } finally {
      tools.close();
    }
  },

  // A turn at work, slowly, and nothing else: the states the full tour passes
  // through in a tenth of a second each.
  working() {
    turn += 1;
    prose('The release build is what is slow. Looking at how it is set up before changing it.');
    thought(
      'Fat LTO across the whole workspace is the usual cause. If the profile ' +
        'asks for it, thin LTO should give most of the speed for a fraction of the link time.',
      THINK,
    );
    step_('read', 'Read Cargo.toml');
    step_('search', 'Search "lto"', { content: text('Cargo.toml:41:lto = "fat"') });
    prose('The profile asks for fat LTO. Trying thin, then timing a clean build.');
    beat(BEAT, () =>
      update({
        sessionUpdate: 'plan',
        entries: [
          { content: 'Find what the release profile asks for', status: 'completed' },
          { content: 'Switch `lto` to thin and time a clean build', status: 'in_progress' },
          { content: 'Report the before and after', status: 'pending' },
        ],
      }),
    );
    step_('edit', 'Cargo.toml', {
      content: [
        {
          type: 'diff',
          path: 'Cargo.toml',
          oldText: ['[profile.release]', 'lto = "fat"', 'codegen-units = 1'].join('\n'),
          newText: ['[profile.release]', 'lto = "thin"', 'codegen-units = 1'].join('\n'),
        },
      ],
    });
    // One in hand and one reported as pending, both for as long as it takes
    // the first to show its own clock.
    beat(BEAT, () =>
      update({
        sessionUpdate: 'tool_call',
        toolCallId: 'work-1',
        kind: 'execute',
        title: 'cargo build --release --locked',
        status: 'in_progress',
      }),
    );
    beat(BEAT, () =>
      update({
        sessionUpdate: 'tool_call',
        toolCallId: 'work-2',
        kind: 'read',
        title: 'Read target/release/.fingerprint/onehand/invoked.timestamp',
        status: 'pending',
      }),
    );
    beat(LONG_RUN, () =>
      update({
        sessionUpdate: 'tool_call_update',
        toolCallId: 'work-1',
        status: 'completed',
        content: text('    Finished `release` profile [optimized] target(s) in 4m 12s'),
      }),
    );
    beat(BEAT * 20, () =>
      update({ sessionUpdate: 'tool_call_update', toolCallId: 'work-2', status: 'completed' }),
    );
    beat(BEAT, () =>
      update({
        sessionUpdate: 'plan',
        entries: [
          { content: 'Find what the release profile asks for', status: 'completed' },
          { content: 'Switch `lto` to thin and time a clean build', status: 'completed' },
          { content: 'Report the before and after', status: 'in_progress' },
        ],
      }),
    );
    // A pause with nothing arriving, which is the running line on its own.
    beat(THINK / 2, () => {});
    prose(
      'A clean release build now links in about four minutes where it took eleven. ' +
        'The binary is a little larger; nothing else changed.',
    );
    const id = promptId;
    beat(BEAT, () => send({ jsonrpc: '2.0', id, result: { stopReason: 'end_turn' } }));
    promptId = null;
    play();
  },

  // Everything that needs no answer, in the order a real turn would produce it.
  // Prose between some of the runs and not others, deliberately: a block is
  // every stretch of adjacent activity, so the runs with nothing between them
  // have to come out inside one frame and the ones with a paragraph between
  // them have to come out as two.
  tools() {
    turn += 1;
    subagentStart();
    scene.prose();
    scene.explored();
    scene.ranClean();
    scene.ranRecovered();
    scene.ranFailed();
    scene.ranLong();
    scene.changed();
    scene.verified();
    prose('Two more things and a couple of questions.');
    scene.other();
    scene.plan();
    scene.inFlight();
    backgroundStart();
    beat(BEAT * 2, () => step.permission());
    play();
  },

  // The card that pins above the composer with Allow / Always / Deny on it.
  //
  // The command cycles through the four shapes that draw differently, one per
  // prompt, because the block's whole job is holding text the agent chose: a
  // one-liner that folds nothing, a single line with no break opportunity in
  // it, a script past the fold, and one carrying tabs and characters outside
  // ASCII. A card that is only ever shown `rm -rf build/` is a card whose
  // wrapping, gutter and fold are never looked at.
  permission() {
    pending = 'permission';
    const command = COMMAND_SHAPES[permissionShape++ % COMMAND_SHAPES.length];
    send({
      jsonrpc: '2.0',
      id: 900,
      method: 'session/request_permission',
      params: {
        sessionId: SESSION,
        toolCall: deleting
          ? { toolCallId: 'tc2', kind: 'delete', title: 'build/' }
          : { toolCallId: 'tc2', kind: 'execute', title: command },
        // Worded as an adapter words them, at length: the card says each by
        // its kind, and these are its tooltips.
        options: [
          { optionId: 'allow', name: 'Yes, run it this once', kind: 'allow_once' },
          {
            optionId: 'always',
            name: "Yes, and don't ask again for this command in this project",
            kind: 'allow_always',
          },
          { optionId: 'deny', name: 'No, and tell the agent what to do instead', kind: 'reject_once' },
        ],
      },
    });
  },

  // The quick shape: one single-select field, which commits on the click and
  // carries no Send to hunt for. Enough choices, with long enough
  // descriptions, that the list outgrows its cap and scrolls.
  question() {
    pending = 'question';
    send({
      jsonrpc: '2.0',
      id: 901,
      method: 'elicitation/create',
      params: {
        mode: 'form',
        sessionId: SESSION,
        toolCallId: 'tc3',
        message: 'Where should the cache live?',
        requestedSchema: {
          type: 'object',
          properties: {
            question_0: {
              type: 'string',
              title: 'Storage',
              description: 'Both survive the turn; only one survives a restart.',
              oneOf: [
                { const: 'memory', title: 'In memory', description: 'Fastest, lost on exit' },
                { const: 'sqlite', title: 'SQLite', description: 'Survives a restart' },
                {
                  const: 'disk',
                  title: 'Flat files on disk',
                  description:
                    'One file per key under the cache directory, so it survives a restart and can be ' +
                    'inspected by hand, at the cost of a syscall per read',
                },
                {
                  const: 'redis',
                  title: 'Redis',
                  description:
                    'Shared between every process on the machine and survives a restart of this one, ' +
                    'but adds a server somebody has to keep running',
                },
                {
                  const: 'mmap',
                  title: 'A memory-mapped file',
                  description: 'Reads as fast as memory and survives a restart, but a crash mid-write can tear an entry',
                },
                {
                  const: 'none',
                  title: 'No cache',
                  description: 'Recompute every time; slow, but nothing can go stale and there is nothing to invalidate',
                },
              ],
            },
            question_0_custom: { type: 'string', title: 'Other' },
          },
        },
      },
    });
  },

  // The other shape: several questions in one card, which the app draws as a
  // tab strip with one field's choices under it. Deliberately mixed -- a
  // single-select, a multi-select and a free-text field -- because each draws
  // differently, and a card of three identical questions would only ever
  // exercise one of the three.
  //
  // The two fields with choices carry enough of them to scroll.
  //
  // `*_custom` beside a field is the "Other" box: the choices are what the
  // agent thought of, and that is the answer it did not.
  questions() {
    pending = 'questions';
    send({
      jsonrpc: '2.0',
      id: 902,
      method: 'elicitation/create',
      params: {
        mode: 'form',
        sessionId: SESSION,
        toolCallId: 'tc4',
        message: 'A few things before I start.',
        requestedSchema: {
          type: 'object',
          properties: {
            question_0: {
              type: 'string',
              title: 'Migration',
              description: 'What should happen to the rows already written?',
              oneOf: [
                { const: 'backfill', title: 'Backfill them', description: 'One pass over the table on the next boot' },
                { const: 'leave', title: 'Leave them', description: 'Old rows keep the old shape forever' },
                { const: 'drop', title: 'Drop them', description: 'Cannot be undone' },
                {
                  const: 'lazy',
                  title: 'Migrate them lazily',
                  description:
                    'Each row is rewritten the first time it is read, so the cost is spread over normal ' +
                    'traffic, but the table holds two shapes until every row has been touched',
                },
                {
                  const: 'copy',
                  title: 'Copy into a new table',
                  description:
                    'Write the new shape beside the old one and swap the names once the copy has caught up; ' +
                    'needs twice the disk for the length of the copy',
                },
                {
                  const: 'archive',
                  title: 'Archive them',
                  description: 'Move the old rows to cold storage where they can still be read, but not written',
                },
              ],
            },
            question_0_custom: { type: 'string', title: 'Other' },
            question_1: {
              type: 'array',
              title: 'Also generate',
              description: 'Pick as many as you want, or none.',
              items: {
                anyOf: [
                  { const: 'tests', title: 'Tests' },
                  { const: 'docs', title: 'Docs' },
                  { const: 'bench', title: 'A benchmark' },
                  { const: 'changelog', title: 'A changelog entry' },
                  { const: 'rollback', title: 'A rollback script' },
                  { const: 'fixtures', title: 'Fixtures for the new shape' },
                  { const: 'dashboard', title: 'A dashboard for the migration' },
                  { const: 'runbook', title: 'A runbook for whoever is on call' },
                ],
              },
            },
            question_2: {
              type: 'string',
              title: 'Anything else',
              description: 'A field with no choices at all, so it is a box.',
            },
          },
        },
      },
    });
  },

  // What the two settled cards leave behind is a row each, in the block the
  // steps around them are in -- so the steps held open for it land first, and
  // the closing paragraph goes under the lot.
  done() {
    pending = null;
    endChild();
    scene.land();
    prose(
      '\nThat is the whole of it: every activity a run can be made of, every ' +
        'state a row can be in, and the two cards settled into the record they ' +
        'leave behind. Send another prompt to see it again.',
    );
    // **Every other turn ends on a failure instead of a full stop.** The error
    // banner is the one block in the transcript an agent cannot ask for -- it
    // is what the app draws when a turn *breaks* -- so the only way to look at
    // it is to break one on purpose, and the only way to still see everything
    // else is to not break every one.
    const ending = turn % 2 === 0;
    const id = promptId;
    backgroundEnd();
    beat(BEAT, () => {
      if (ending) {
        send({
          jsonrpc: '2.0',
          id,
          error: { code: -32603, message: 'the adapter gave up halfway through the turn' },
        });
      } else {
        send({ jsonrpc: '2.0', id, result: { stopReason: 'end_turn' } });
      }
    });
    promptId = null;
    play();
  },
};

// ── Wire ────────────────────────────────────────────────────────────────────

rl.on('line', (line) => {
  if (!line.trim()) return;
  let m;
  try {
    m = JSON.parse(line);
  } catch {
    return;
  }

  switch (m.method) {
    case 'initialize':
      asyncTasks = !!m.params?.clientCapabilities?._meta?.jetbrains?.air?.capabilities?.includes(
        'asyncTasks',
      );
      subagents = !!m.params?.clientCapabilities?._meta?.jetbrains?.air?.capabilities?.includes(
        'nativeSubagentSessions',
      );
      return send({
        jsonrpc: '2.0',
        id: m.id,
        result: { protocolVersion: 1, agentCapabilities: { sessionCapabilities: { fork: {} } } },
      });

    // Everything the chips read is here, in the one reply that opens a session.
    case 'session/new':
    case 'session/load':
      SESSION = m.params?.sessionId ?? `mock-ui-${process.pid}-${Date.now()}`;
      cwd = m.params?.cwd ?? cwd;
      onehandServer = (m.params?.mcpServers ?? []).find((s) => s.name === 'onehand') ?? onehandServer;
      send({
        jsonrpc: '2.0',
        id: m.id,
        result: { sessionId: SESSION, modes: MODES, configOptions: configOptions() },
      });
      return update({ sessionUpdate: 'available_commands_update', availableCommands: COMMANDS });

    // Opened in answering, as Codex does, so no load follows: the transcript
    // onehand seeded is the whole of what the fork shows.
    case 'session/fork':
      SESSION = `mock-ui-fork-${process.pid}-${Date.now()}`;
      send({
        jsonrpc: '2.0',
        id: m.id,
        result: { sessionId: SESSION, modes: MODES, configOptions: configOptions() },
      });
      return update({ sessionUpdate: 'available_commands_update', availableCommands: COMMANDS });

    case 'session/set_config_option': {
      const id = m.params?.configId;
      const value = m.params?.value;
      // One pick is refused, so a chip going back to what the agent last
      // confirmed, and the one toast saying why, can be seen.
      if (id === 'effort' && value === 'max') {
        return send({
          jsonrpc: '2.0',
          id: m.id,
          error: { code: -32602, message: 'Max effort is not available on this plan' },
        });
      }
      if (id in config) config[id] = typeof value === 'boolean' ? (value ? 'on' : 'off') : value;
      send({ jsonrpc: '2.0', id: m.id, result: {} });
      // Republished rather than assumed: the chip is meant to be showing what
      // the agent says is in force, not what the click hoped for.
      return update({ sessionUpdate: 'config_option_update', configOptions: configOptions() });
    }

    case 'session/set_mode':
      mode = m.params?.modeId ?? mode;
      send({ jsonrpc: '2.0', id: m.id, result: {} });
      return update({ sessionUpdate: 'current_mode_update', currentModeId: mode });

    case 'session/cancel':
      // **The queue is the turn.** Left running, a cancelled tour went on
      // emitting into a conversation the app had already closed the turn on --
      // which is the one thing a cancel is for.
      stop();
      if (promptId !== null) step.done();
      return;

    case 'session/prompt': {
      promptId = m.id;
      stop();
      const said = (m.params?.prompt ?? [])
        .map((block) => block?.text ?? '')
        .join(' ')
        .toLowerCase();
      // `slow` plays it four times slower, `slow 8` eight: long enough to
      // look at each state as it passes.
      const slow = said.match(/\bslow(?:\s+(\d+))?\b/);
      pace = said.includes('fast') ? 0 : slow ? Math.max(1, Number(slow[1] ?? 4)) : 1;
      // `delete` asks its permission as work that deletes, the card's grants
      // then in the danger ink with none primary.
      deleting = /\bdelete\b/.test(said);
      // A whole word, so a prompt that only mentions work in passing still
      // gets the tour.
      // Before `work`, which as a whole word never matches `worker`.
      if (/\bworkers?\b/.test(said)) return step.workers();
      if (/\bwork\b/.test(said)) return step.working();
      if (/\blimit\b/.test(said)) return step.limited();
      if (said.includes(CONTINUED)) return step.continued();
      return step.tools();
    }
  }

  // A reply to something parked. Which one it was decides where the turn picks
  // up, because the client answers these out of the agent's control.
  if (m.result || m.error) {
    if (m.id === CHILD_ASK) return endChild();
    if (m.id === 900 && pending === 'permission') return step.question();
    if (m.id === 901 && pending === 'question') return step.questions();
    if (m.id === 902 && pending === 'questions') return step.done();
  }
});
