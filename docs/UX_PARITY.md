# UX parity with the Python port

Compared against the `Wiselfx/mini-swe-agent` fork at 2.4.6 (`run/mini.py`,
`agents/interactive.py`, `run/utilities/config.py`, `run/utilities/sessions.py`,
`run/utilities/mini_extra.py`, `run/benchmarks/utils/batch_progress.py`).

Behavior (agent loop, parsing, config, trajectory schema, accounting) is
unchanged; this pass only closes presentation and input-UX gaps.

## Closed in this pass

| Surface | Python | Rust before | Rust now |
| --- | --- | --- | --- |
| ANSI styling | Rich markup everywhere | none | `src/style.rs`, disabled for non-terminals and `NO_COLOR`/`TERM=dumb` |
| Status footer | profile name, step, cost, `ctx used/window %`, `cache X read, N% hit`, `written` | last usage only, no cache lines, `ctx` only with a known window, `self.cost` | totals summed across messages, cache read/hit/write lines, `ctx` without a window, cost from message records |
| Model picker (`preflight`, `/model`) | numbered rows, aligned profile column, model name, `(current)` marker | `N. name` only | same table, with `(current)` and truncated model column |
| Thinking picker | numbered levels, `(current)` marker, number **and** name input | one comma-separated line, numbers rejected as unknown | numbered list, `(current)` marker, numbers resolve |
| No reasoning support | `accepts no reasoning level, skipping` | silent skip | same message |
| `/h` | one line per command with current mode/level/model | single dense line | same per-command list with live values |
| Wait for model | Rich spinner | silent | spinner on stdout, cleared before output |
| Assistant block | red bold `mini-swe-agent:`, italic reasoning, tool-call echo when observations are hidden | plain label, string-only reasoning, folded content only | same rendering; reasoning also read from list/dict shapes |
| Observation preview | `↳ exit N`, width-clamped lines, head/tail elision | no clamping | same, including `not executed` and blank-output handling |
| Step separator | full-width dim rule | 40 dashes | full-width dim rule |
| Confirmation prompt | coloured command list, Enter/comment/`/h` hint | plain | same, multi-line commands indented |
| Compact / limits / exit prompts | coloured, same wording | plain, shortened | same wording and colours |
| `mini` resume | `Resuming …`, "ran in another directory" warning, `Last reply:`, `Got that, thanks!` | no cross-directory warning, no acknowledgement | parity |
| `mini-extra config setup` | popular models + keys, config path, API-key note, finish line | short paragraph | same text |
| `mini-extra` dispatcher | `config`, `inspect`/`i`/`inspector`, `swebench`, `swebench-single`, `programbench` | `config` only | dispatches to the sibling binaries, same help screen |
| `mini -r` session picker | current directory first, relative names, age, count summary | absolute paths, mtime-only order | same ordering and naming, age column, `N sessions (M in this directory)` |
| Batch progress | bar, counts, cost, elapsed, status breakdown | partial line, no bar | bar, percent, cost, elapsed, status breakdown; newline-per-update when piped |

## Presentation layer

The agent no longer prints anything itself. `src/agents/default.rs` emits events
to a `Ui` trait (`src/ui/mod.rs`): `rule`, `messages`, `footer`, `line`,
`read_line`, `read_multiline`, `picker`, `actions`, `spinner`. `Console`
(`src/ui/console.rs`) draws them; the line editor lives in `src/ui/prompt.rs`;
`src/style.rs` holds ANSI primitives. `DefaultAgent::with_ui` swaps the whole
front end, and `tests/ui.rs` runs the agent against a recording UI.

Changing what the user sees means editing `src/ui/`; changing what the agent
does means editing `src/agents/`.

## Beyond parity

- Line editing with rustyline: arrows, Ctrl+R search, persistent history in
  `interactive_history.txt`, and Tab completion for slash commands. The task
  prompt uses the same editor.
- Numbers work everywhere a numbered list is shown: `/e 2`, `/model 2`, and the
  pre-flight pickers all resolve by index.
- The thinking-level picker lists one level per row (Python prints them inline).
- The footer wraps on segment boundaries, so a narrow terminal gets a second
  line instead of a ragged break inside "cache 11.0k read, 92% hit".
- Long notices wrap with a hanging indent rather than running to the edge.
- Non-zero exit codes are drawn in red; observations keep `↳ exit N` instead of
  a `Tool:` heading.
- Ctrl+C at any prompt interrupts the turn (`Interrupted by user: ...`) instead
  of killing the process.
- Footer adds elapsed time and `step N/M` when a step limit is set.
- One-line run summary before the loop: model, mode, step limit, budget.
- Errors print as `✖ message` with a dim `caused by:` line, not log records.
- `mini --help` documents every flag and shows examples.

## Remaining gaps

- **Session picker filtering.** Python filters as you type with a fuzzy
  completer. Rust matches a number or substring after Enter, and lists the
  first 20 sessions.
- **Multiline input.** Python uses Esc-then-Enter with a bottom toolbar; Rust
  keeps the documented single `.` terminator. Rustyline edits each line, but a
  whole multi-line block is not one editable buffer.
- **Help layout.** `--help` uses clap rather than typer's rich panels; flags,
  defaults, and short options match.
- **Long text reflow.** Rich word-wraps message bodies at the console width;
  Rust leaves wrapping to the terminal (and only clamps observation previews).
- **Ctrl+C during a blocking provider request** is still not equivalent; at any
  prompt it now interrupts the turn instead of killing the run.
- **Inspector** stays native Ratatui, with the original keys and grouping.
