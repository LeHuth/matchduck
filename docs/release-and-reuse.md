# Matchduck release and reuse notes

17 December 2026

The planned production run lasts about a week. Prioritize correct customer updates and recovery during that week. Revisit the architecture when the team knows which workflows it wants to use again.

## Improvement decisions

| Improvement | Decision | Reason |
| --- | --- | --- |
| 1. Transactional safeguards | Implemented | Failed replacements can otherwise lose matches or leave JSON and DuckDB inconsistent. |
| 2. Automated frontend tests | Implemented | The tests cover review, Undo, customer switching, disputes, matrix refresh and export. |
| 3. Centralize review rules in Rust | Defer until after the run | Rust already decides the match. The remaining duplication affects how Vue explains it. Changing that contract close to launch adds regression risk. |
| 4. Split large modules | Revisit when reuse is concrete | A second application will clarify which code needs a separate interface. |

## Production checklist

These are recommended checks. Tick them off as they are completed.

- [ ] Rehearse import, reference setup, fill, manual review and export on a representative copy of customer data.
- [ ] Restart the desktop app and verify that decisions, counts and previews agree with the saved work. Check native file and folder dialogs on the deployment machine.
- [ ] In a disposable data folder, try a failed import and restore a backup. Compare the restored decisions with the result view. A crash between JSON replacement and DuckDB commit can still leave them out of sync.
- [ ] Compare exported theater IDs and FFA numbers against the original customer data and approved decisions. Check that existing numbers are protected. Rehearse the update and undo scripts on a disposable database copy.
- [ ] Freeze features during the run. Fix confirmed defects and add a regression test for each one.
- [ ] After the run, archive the source, lockfiles, build instructions, tests and a short account of what worked. Keep customer data and credentials separate from reusable examples.

Run `cargo test --workspace` and `npm run test:all` for automated verification. The [README](../README.md#test) covers setup. Browser tests use Chromium and the Rust development server. Native Tauri dialogs require a desktop check.

## When to tackle improvement 3

Revisit this first if another application needs human-assisted matching, if a second interface needs the same review explanations, or if reviewers encounter misleading explanations during production.

Rust applies the matching rules in [fill.rs](../crates/matchduck-core/src/fill.rs). The Vue function `issueOf()` in [FillFocus.vue](../src/components/FillFocus.vue) reconstructs the reason for review. One branch looks for the English phrase “would get it as well”. Changing that sentence could change the warning shown to a reviewer.

1. Capture representative cases for each review reason, including disputed numbers, existing holders and several theaters competing for a number.
2. Expose a structured review reason and relevant evidence from Rust. Keep the existing explanation text available for older runs.
3. Have Vue use the reason to choose labels and highlights. Give MCP consumers the same reason and evidence.
4. Compare the old and new results on the same fixtures. Confirm that assignments, decisions and exported SQL remain unchanged.

## What might be worth reusing

| Component | Reuse potential | What to keep separate |
| --- | --- | --- |
| [Address matching](../crates/address-match/) | Very high | Cinema-specific acceptance thresholds |
| CSV, Excel and SQL dump imports | Very high | Customer naming and column conventions |
| DuckDB sessions, table matching and SQL generation | High | Matchduck’s internal tables and views |
| Human and assistant review, confirmation and Undo | High | FFA-specific verdicts and export rules |
| MCP integration | High | Domain-specific tools and instructions |
| FFA rules and customer update scripts | Limited outside this workflow | Keep with the original project until another use emerges |

For improvement 4, start with the smallest component a second project needs. The address matcher already has its own crate. If the review workflow is reused, consider separating matching, decisions and persistence in Rust, then extracting queue navigation and keyboard handling from Vue. Keep the public interfaces stable and run the relevant tests after each extraction.
