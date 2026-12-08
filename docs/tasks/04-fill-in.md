# Task 4: Fill-in

Read [README.md](README.md) first. Task 3 is done before you start: read
`theater_source.rs` and `reference.rs`, and the report of task 3 if you have
it.

## Goal

For one customer's theaters, decide per theater what happens to its FFA
number: keep it, flag it, fill it automatically, ask a person, or leave it
empty. Remember what the person decided.

## What to build

A new module `fill.rs` in `crates/matchduck-core`.

### Customers and decisions

Stored in `fill.json` in the data folder, so they survive a new dump and a
deleted database:

```json
{ "customers": [ { "name": "TOBIS", "source": { "kind": "vs", … },
    "decisions": { "58": { "kind": "accept", "ffaNr": 2098 }, "343": { "kind": "reject" } } } ] }
```

Decisions are keyed by the customer's theater ID as text.

### The run

`run(connection, customer)` reads the customer's theaters with
`TheaterSource::select_sql`, compares them with `matchduck_reference`, and
replaces the customer's rows in two tables, in one transaction:

- `matchduck_fill`: `customer`, `theater_id`, `name`, `street`, `postal_code`,
  `city`, `current_ffa INTEGER` (NULL for no number), `status`, `reason`,
  `proposed_ffa`, `number_in_use BOOLEAN`, `ran_at`.
- `matchduck_fill_candidates`: `customer`, `theater_id`, `rank`, `ffa_nr`,
  `verdict`, `score`, `number_status`, `ref_source`, `ref_id`, `ref_name`,
  `ref_street`, `ref_postal_code`, `ref_city`.

**Candidates.** Compare each theater only with reference rows that share an
`address_match::PlaceKey::blocks` key. Keep the pairs whose verdict isn't
`Different`. Collapse them per number, keeping the best pair (verdict `Same`
before `SameAddress` before `SameName`, then score). Rank by that order.

Leave out reference rows that come from the customer's own theater table
(`source_table` equals the customer's table): TOBIS is a reference source and
a customer, and a theater must not be evidence for itself or for its own
duplicate.

**Status**, one per theater:

| Status | When |
| --- | --- |
| `hasNumber` | It has a number and nothing in the reference speaks against it. |
| `differs` | It has a number, and either a reference cinema compares `Same` and has another number, or the reference has its number only on cinemas that compare `Different`. `reason` says which, with both numbers. |
| `auto` | It has no number and exactly one candidate qualifies; see below. |
| `review` | It has no number and has candidates, but none qualifies. `reason` says why. |
| `none` | It has no number and no candidate. |

A candidate qualifies for `auto` when all of these hold:

1. Its verdict is `Same`.
1. No other candidate with another number has the verdict `Same` or
   `SameAddress`.
1. The number's status in the reference isn't `disputed`.
1. No other theater of this customer already has the number.
1. No other theater of this customer would get the number in this run. When
   two do, both go to `review`.

`reason` for `review` is one of: another cinema at the same address; only the
name agrees; several candidates; the reference disputes the number; theater N
already has the number; theater N would get the same number. When several
apply, name the first in this order. `number_in_use` is true when rule 4 is
the one that failed, so the review can warn and task 5 can drop its duplicate
guard after a person accepted it knowingly.

`proposed_ffa` is the qualifying number for `auto`, and the top candidate's
number for `review`.

**Effective result.** A view `matchduck_fill_result` (`customer`,
`theater_id`, `ffa_nr`, `origin`): the `auto` rows without a `reject`
decision, with origin `auto`, and the theaters with an `accept` decision, with
origin `manual`. It never holds a theater whose `current_ffa` is set; enforce
that in the view's `WHERE`, not only in the code that writes decisions. Task 5
exports exactly this view. Decisions live in JSON, so mirror them into a
table `matchduck_fill_decisions` on every run and every decision, for the view
to join.

### Decisions

- `accept` with a number: any number, a candidate's or one typed in. Refuse it
  when the theater has a number: "Theater N already has FFA number X;
  matchduck never overwrites a number".
- `reject`: leave the theater without a number, also when it was `auto`.
- `clear`: remove the decision.

After a new dump and a new run, a decision for a theater that now has a number
has no effect; count it as `obsolete` and don't delete it.

### Self-check

Each run also answers: how good is the matcher for this customer? Take the
theaters that have a number, pretend they have none, and apply the `auto`
rules, without rules 4 and 5, which would always fail here.

- `correct`: the qualifying candidate is the theater's own number.
- `wrong`: it's another number.
- `undecided`: no candidate qualifies.

Store the three counts with the run. `wrong` is the figure a person looks at
before trusting the automatic fills.

### Commands

| Command | Args | Result |
| --- | --- | --- |
| `fillOverview` | none | `FillCustomer[]` |
| `runFill` | `{ customer, source: TheaterSource }` | `FillCustomer` |
| `fillRows` | `{ customer, status }` | `FillRow[]` |
| `decideFill` | `{ customer, theaterId, decision }` | `{ row: FillRow, customer: FillCustomer }` |
| `removeFillCustomer` | `{ customer }` | `FillCustomer[]` |

```ts
type FillStatus = "hasNumber" | "differs" | "auto" | "review" | "none";
type FillDecision = { kind: "accept"; ffaNr: number } | { kind: "reject" } | { kind: "clear" };
interface FillCustomer {
  customer: string; source: TheaterSource; ranAt: string | null;
  /** Set when the customer's tables are missing; the counts are then from the last run. */
  problem: string | null;
  counts: { theaters: number; hasNumber: number; differs: number; auto: number; review: number; none: number;
            accepted: number; rejected: number; obsolete: number; toFill: number };
  check: { known: number; correct: number; wrong: number; undecided: number };
}
interface FillRow {
  theaterId: string; name: string; street: string; postalCode: string; city: string;
  currentFfa: number | null; status: FillStatus; reason: string | null;
  proposedFfa: number | null; numberInUse: boolean;
  decision: { kind: "accept"; ffaNr: number } | { kind: "reject" } | null;
  candidates: FillCandidate[];
}
interface FillCandidate {
  ffaNr: number; verdict: "same" | "sameAddress" | "sameName"; score: number;
  numberStatus: "confirmed" | "single" | "disputed";
  source: string; id: string; name: string; street: string; postalCode: string; city: string;
}
```

- `runFill` saves the customer in `fill.json` (same name, ignoring case,
  replaces the source and keeps the decisions), then runs. It fails with a
  clear message when the reference is empty.
- `fillRows` returns at most `api::ROW_LIMIT` rows, ordered by theater ID as a
  number. `toFill` is the row count of `matchduck_fill_result` for the
  customer.
- `fillOverview` creates nothing before the first run.

## Tests

In-memory database, a handful of reference rows and theaters:

- One theater per status, with the expected `reason`.
- Each of the five `auto` rules: a case that fails only that rule goes to
  `review` with its reason.
- Two cinemas at one address with different numbers in the reference: a
  theater named like one of them gets that number; a theater named like
  neither goes to `review`.
- The customer's own table as a reference source: its rows are left out.
- `accept`, `reject`, and `clear` change `matchduck_fill_result`; `accept` on a
  theater with a number is refused; a `reject` on an `auto` row removes it
  from the result.
- A second run after the theater got a number: the decision is `obsolete` and
  the theater isn't in the result.
- The self-check counts on a small set with one wrong and one correct case.
- `fill.json` round trip: decisions survive a run with a changed source.

## Check on the real data

Run the fill for `TOBIS` (source `Vs` on the three `tobis_…` tables) against a
reference of `SHARC` and `TOBIS`. Put in your report: the counts, the
self-check, and ten rows each of `auto`, `review`, and `differs` that you read
and judged yourself. For orientation, the prototype found 114 fills and 25 for
review among 950 theaters without a number, and 22 of the fills hit a number
already in use; those 22 must now be in `review`. If the self-check reports
more than a handful of `wrong`, look at them: each is either a real difference
in the data, which is what `differs` is for, or a matcher weakness to fix in
`address-match` with a test.

Measured with the finished `address-match` crate and a simplified form of the
`auto` rules, TOBIS against the SHARC cinemas only (2026-12-08):

- Of the 1,267 theaters with a number: 534 correct, 44 wrong, 296 for review,
  393 without a candidate. In all 44 wrong cases SHARC doesn't know the TOBIS
  number at all: the same cinema at the same address carries another number
  there, often a neighbouring one (`1971`/`1972`) or a typing slip
  (`15130`/`1513`). They are differences in the data, not matcher errors.
- On the 860 numbers that each source holds exactly once: 528 correct, 0
  wrong.
- Of the 950 theaters without a number: 97 fills, 15 more whose number is
  already in use, 113 for review.

Your counts will differ somewhat, because the real rules also use the number
status. A large difference needs an explanation in your report.

## Out of scope

The UI (task 7) and writing files (task 5).
