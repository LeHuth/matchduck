//! A Model Context Protocol server over the `Session`: Claude Code runs SQL in the
//! app's DuckDB through it, and works through the fill review with the `fill_…` tools;
//! `fill_details` gives the context of one theater for a hard case. The `reference_…` tools
//! do the same for the differences between the sources of the reference.
//!
//! The assistant has no memory of earlier sessions, and clients cut long server instructions.
//! So the instructions only send it to the `briefing` tool, which returns the rules, the notes
//! in `knowledge.json`, and the state of the work, with a token that every tool that changes
//! something requires. The token changes with the rules and the notes.
//! JSON-RPC 2.0 messages in, responses out; the HTTP transport lives in the mcp-http crate.

use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::api::{ROW_LIMIT, Session};
use crate::error::{Error, Result};
use crate::fill::{AssessmentVerdict, DecidedBy, DecisionChange, FillCandidate, FillRow, FillStatus};
use crate::knowledge::KnowledgeStore;
use crate::mask::{self, Masker};
use crate::reference::{IssueVerdict, ReferenceIssue};

const PROTOCOL_VERSIONS: [&str; 3] = ["2025-06-18", "2025-03-26", "2024-11-05"];

const INSTRUCTIONS: &str = "matchduck fills in missing FFA cinema numbers in customers' theater tables from a \
reference of known cinemas. You have no memory of earlier sessions: everything that was decided and learned is \
kept in matchduck. Call the briefing tool before anything else, in every session. It returns the rules for the \
work, the notes that earlier sessions and the users wrote down, the state of the work, and the briefing token \
that every tool that changes something requires. Before you finish, save what the next session should know with \
knowledge_add: a quirk of a source, a rule a user told you, a pattern behind several cases. Don't keep such \
things only in your answer; the next session can't read it.";

/// The rules of the work, as the `briefing` tool returns them.
const RULES: &str = "matchduck is a desktop app with a DuckDB database. The user imports \
CSV files into it, one table per file, named after the file. The query tool runs one SQL \
statement in that database, in DuckDB's dialect, and returns the columns and rows as JSON. To \
see the tables, query information_schema.columns or run SHOW ALL TABLES. Relations between \
tables are foreign keys; list them with SELECT * FROM duckdb_constraints(). matchduck manages \
all primary, unique, and foreign keys itself, so don't change them. The view matching_matrix \
pairs SHARC Kino IDs (sharc_kino_id) with each customer's theater ID, one column per customer; \
its pairs are in matchduck_matches, ambiguous candidates in matchduck_unresolved. Changes you make with the \
query tool are saved in the user's database.

The fill review. matchduck fills in missing FFA numbers (the German film board's cinema numbers) in a \
customer's theater table by comparing each theater with a reference of known cinemas by name and address. \
Each theater has a status: hasNumber (it has a number and nothing speaks against it), differs (it has a \
number, but the reference disagrees; reason says how), auto (no number and exactly one confident match, filled \
automatically), review (no number; there are candidates but none is certain; reason says why), none (no \
candidate), closed (the customer's data marks it as closed; it is left alone). Each candidate has a verdict: same (name and address agree), sameAddress (same address, another \
name), sameName (same name, another address); and a numberStatus: confirmed (several sources agree), single \
(one source), disputed (the sources disagree). numberInUse and numberHolders say which other theaters of the \
customer already have the number. The view matchduck_fill_conflicts lists every differs theater of every \
customer with its own number, the reference cinema that has another number for it (if any), the reason, and the \
assessment; read all conflicts of a customer from it with the query tool.

Work through a customer with the fill tools: fill_customers for the names and counts, then fill_rows in \
batches, fill_decide for review rows and fill_assess for differs rows. For a review row, accept a candidate \
only when you are confident it is the same cinema as the theater, for example a renamed cinema, an operator's \
or association's name for the same venue, or an office or postal address of the same cinema. Choose noNumber \
when the candidate is clearly another venue, for example another cinema in the same building, an open-air \
event of a regular cinema or the other way round, or a festival. When you can't tell, leave the row untouched: \
a person decides it. Look at the context before you decide a hard case: call fill_details for a review row \
before you decide it when a candidate's number is disputed or held by another theater, when the names differ, \
or when two candidates compete, and for a differs row before you assess it. Read the source rows \
(operator-change dates, notes, closed flags, play periods), who else has the number and the differences that \
involve it, and the customer's other theaters at the same place, and say in the note which fact decided it. The \
details never widen what you may decide. A 7-digit number belongs to an open-air or drive-in venue; give it \
only to an open-air or \
drive-in theater, and don't give a 4-digit number of a regular cinema to an open-air or drive-in theater. For a \
differs row no number ever changes, by anyone: record whether the theater's own number looks right \
(theaterRight), the reference's number looks right and someone should check the customer's database \
(referenceRight), or unclear. Your decisions count at once: an accepted number goes into the export script, \
marked as yours, and a person goes through everything you decided afterwards. So give every decision and \
assessment a note of one sentence that says what convinced you. You can't change a person's decision, accept a \
number that isn't a candidate, that another theater has or gets, or that the reference disputes; those stay for \
a person. Never use the query tool to write into the matchduck_fill tables; only the fill tools change the \
review. When you are done, summarize what you decided and what you left open.

The reference differences. The reference is built from several sources, such as SHARC and the customers' \
databases, and they disagree in places. A difference has two sides, a and b, each one row of a source: \
numberDisputed (two sources have one number for different cinemas), cinemaDisputed (two sources have different \
numbers for what looks like one cinema), numberReused (one source has one number for two cinemas). A number in \
an open difference is disputed and is never filled automatically. Work through them with reference_issues in \
batches, reference_details for each one, and reference_assess. Your assessment settles nothing: a person reads \
your note and confirms it, and only then the wrong row leaves the reference. Say aRight or bRight only when the \
data shows which row is wrong, for example when the other sources agree with one side (holders), when a source \
contradicts itself (its hall rows carry another cinema's number, a note says merged, closed, or renamed), or \
when related shows that another source has this very cinema under the other number. Say bothRight when neither \
row is wrong: one cinema under two names or at an old and a new address, or two cinemas that only look alike, \
such as two venues in one building or an open-air event of a regular cinema. Say unclear when the data doesn't \
decide it; someone then checks with the FFA. Two sources against one is a reason, not a proof: look for a second \
fact. In the note, one sentence, name the fact that decided it. Never use the query tool to write into the \
matchduck_reference tables.

Memory. Nothing of this session stays with you. What was decided stays in matchduck: read earlier decisions and \
their notes with fill_rows and undecidedOnly false, earlier assessments with reference_issues and unassessedOnly \
false, and settled differences with reference_issues and settled true. Decide like cases alike: before a batch, \
look at how similar ones were decided. What was learned is in the knowledge notes of the briefing; follow them, \
and where a note of a person contradicts these rules, the note wins. Add a note with knowledge_add when you \
learn something that holds beyond one case; say it so that someone without this conversation understands it, \
with an example ID or number. Don't add a note for a single decision; its own note covers that.";

/// Added to the rules while the user hides the FFA numbers; see [`crate::mask`].
const MASKED_RULES: &str = "Hidden FFA numbers. The user has chosen that no FFA number leaves their computer. \
So every tool shows a token in place of a number: R-… for a 4-digit number, the number of a regular cinema; O-… \
for a 7-digit number, the number of an open-air or drive-in venue; U5-… for a number of another length, here 5 \
digits, which is a typo or an unusual number; X-… for a value that isn't a number; and R-…/01 for a 6-digit number, \
which is hall 01 of the cinema R-…. The same number has the same token in every tool, table, and session, so \
compare, join, and group by tokens as you would by numbers. You can't compare digits: on a differs row, \
resemblesOwnNumber on a candidate says when its number and the theater's own are one digit apart or end alike, \
which points to a typo. 0, an empty text, -, and NULL still mean no number. Pass a candidate's token as ffaNr to \
fill_decide, and write tokens in your notes and in knowledge_add; matchduck shows the user the numbers they stand \
for. Figures of 4, 6, or 7 digits in notes and other free text are replaced as well, so a year or a house number may \
show up as a token; an ID that is named as one stays. The query tool reads a copy of the database in which every \
FFA column holds tokens, as text, also where the column was a number: write FFANr = '0', not FFANr = 0. Views are \
tables in the copy. The copy can't be changed, and the query tool reads no files. Never ask the user for a number \
behind a token, and don't try to work one out.";

const DEFAULT_PAGE: usize = 20;
const MAX_PAGE: usize = 50;
/// Longer texts are cut in the answer of `fill_details`, so one long note can't flood the model.
const MAX_TEXT: usize = 500;

/// The answer to one JSON-RPC message; None for notifications, which get no answer.
pub fn handle_message(session: &Session, message: &Value) -> Option<Value> {
    let id = message.get("id")?.clone();
    let method = message.get("method").and_then(Value::as_str)?;
    let params = message.get("params").cloned().unwrap_or(Value::Null);
    let result = match method {
        "initialize" => Ok(initialize(&params)),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": tool_definitions() })),
        "tools/call" => Ok(call_tool(session, &params)),
        unknown => Err(format!("method not found: {unknown}")),
    };
    Some(match result {
        Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
        Err(message) => json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": { "code": -32601, "message": message }
        }),
    })
}

fn initialize(params: &Value) -> Value {
    let requested = params.get("protocolVersion").and_then(Value::as_str);
    let version = requested
        .filter(|version| PROTOCOL_VERSIONS.contains(version))
        .unwrap_or(PROTOCOL_VERSIONS[0]);
    json!({
        "protocolVersion": version,
        "capabilities": { "tools": {} },
        "serverInfo": { "name": "matchduck", "version": env!("CARGO_PKG_VERSION") },
        "instructions": INSTRUCTIONS
    })
}

fn tool_definitions() -> Value {
    json!([
        {
            "name": "briefing",
            "description": "Call this first in every session: you start without memory, and this is where it is kept. \
                Returns briefing, the token that fill_decide, fill_assess, reference_assess, and knowledge_add require; \
                rules, how to do the work; knowledge, the notes that earlier sessions and the users wrote down (id, \
                topic, text, by person or assistant, at); and state, the reference's sources and numbers, the \
                differences (open, waiting for a person's confirmation, settled), and each fill customer's counts. The \
                token changes when the rules or the notes change; a tool then refuses yours, and you call briefing again.",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "knowledge_add",
            "description": "Saves a note for later sessions and the users: something that holds beyond one case, such \
                as a quirk of a source, a rule a user told you, or a pattern behind several cases. topic says what it is \
                about, such as SHARC, open air, or a customer's name, at most 60 characters. text is at most 1,000 \
                characters and must make sense without this conversation; give an example ID or number. Returns the \
                note and the new briefing token to use from now on.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "briefing": { "type": "string" },
                    "topic": { "type": "string", "maxLength": 60 },
                    "text": { "type": "string", "maxLength": 1000 }
                },
                "required": ["briefing", "topic", "text"]
            }
        },
        {
            "name": "query",
            "description": format!(
                "Runs one SQL statement in the app's DuckDB and returns {{columns, rows, truncated}} as JSON. \
                 At most {ROW_LIMIT} rows come back; truncated is true when there were more. \
                 Dates and times are ISO 8601 text; decimals and integers beyond 2^53 are text."
            ),
            "inputSchema": {
                "type": "object",
                "properties": { "sql": { "type": "string" } },
                "required": ["sql"]
            }
        },
        {
            "name": "fill_customers",
            "description": "Lists the customers of the fill with the counts of their last run: theaters per status \
                (hasNumber, differs, auto, review, none, closed), decisions (accepted, rejected, assistantDecisions not yet \
                confirmed by a person), assessments (assessed, assistantAssessments), and toFill, the numbers the \
                export writes. outdated is set when the reference changed after the run: the rows are then from the \
                old reference, so tell the user to run the fill again before you decide anything. Call it first to \
                learn the customer names.",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "fill_rows",
            "description": format!(
                "Reads one batch of a customer's review or differs rows, ordered by theater ID. Each row has the \
                 theater (theaterId, name, street, postalCode, city, currentFfa), the app's reason, numberInUse and \
                 numberHolders, the candidates from the reference (ffaNr, verdict, score, numberStatus, source, id, \
                 name, street, postalCode, city), and its decision or assessment if any. total is the number of \
                 matching rows; page with offset. undecidedOnly (default true) leaves out rows that already have a \
                 decision (review) or an assessment (differs). limit defaults to {DEFAULT_PAGE}, at most {MAX_PAGE}."
            ),
            "inputSchema": {
                "type": "object",
                "properties": {
                    "customer": { "type": "string" },
                    "status": { "type": "string", "enum": ["review", "differs"] },
                    "undecidedOnly": { "type": "boolean" },
                    "offset": { "type": "integer", "minimum": 0 },
                    "limit": { "type": "integer", "minimum": 1, "maximum": MAX_PAGE }
                },
                "required": ["customer", "status"]
            }
        },
        {
            "name": "fill_details",
            "description": format!(
                "Reads the context of one theater of a customer's last run, any status: theater, every column of the \
                 theater's row in the customer's tables (for a VS dump also its address and town rows); row, the fill \
                 row as fill_rows gives it; candidates, per candidate the original rows of its reference source \
                 (sourceRows, up to 10 with their total, or a problem text when the source table is gone); numbers, \
                 per candidate number its status, every reference row that has it (holders), and the differences \
                 that involve it (issues); nearMisses, reference cinemas in the same town whose name or street comes \
                 close but didn't match; otherTheaters, the customer's theaters that have a candidate's number or are \
                 at the same address. Call it before you decide a review row when a candidate's number is disputed \
                 or held by another theater, when the names differ, or when candidates compete, and before you assess \
                 a difference; say in your note which fact decided it. Texts longer than {MAX_TEXT} characters are cut, ending in …."
            ),
            "inputSchema": {
                "type": "object",
                "properties": {
                    "customer": { "type": "string" },
                    "theaterId": { "type": "string" }
                },
                "required": ["customer", "theaterId"]
            }
        },
        {
            "name": "fill_decide",
            "description": "Decides one review row. accept gives the theater ffaNr, which must be one of its \
                candidates; it goes into the export script at once, marked as the assistant's until a person confirms \
                it. noNumber leaves the theater without a number, for a candidate that is clearly another venue. clear \
                removes your own unconfirmed decision. note is required for accept and noNumber: one sentence, at most \
                500 characters, on what convinced you. Refused, with a message, for rows that aren't in the review, \
                rows a person decided, numbers another theater has or gets, and numbers the reference disputes: leave \
                those to a person.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "briefing": { "type": "string" },
                    "customer": { "type": "string" },
                    "theaterId": { "type": "string" },
                    "decision": { "type": "string", "enum": ["accept", "noNumber", "clear"] },
                    "ffaNr": { "type": ["integer", "string"] },
                    "note": { "type": "string", "maxLength": 500 }
                },
                "required": ["briefing", "customer", "theaterId", "decision", "note"]
            }
        },
        {
            "name": "fill_assess",
            "description": "Records an assessment of one differs row; no number changes. theaterRight: the \
                theater's own number looks right. referenceRight: the reference's number looks right, and someone \
                should check the customer's database. unclear: you can't tell. clear removes your own unconfirmed \
                assessment. note is required except for clear: one sentence, at most 500 characters, on what \
                convinced you. A person's assessment can't be changed.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "briefing": { "type": "string" },
                    "customer": { "type": "string" },
                    "theaterId": { "type": "string" },
                    "verdict": { "type": "string", "enum": ["theaterRight", "referenceRight", "unclear", "clear"] },
                    "note": { "type": "string", "maxLength": 500 }
                },
                "required": ["briefing", "customer", "theaterId", "verdict", "note"]
            }
        },
        {
            "name": "reference_issues",
            "description": format!(
                "Reads one batch of the open differences between two cinemas in the reference. Each has its key, \
                 kind (numberDisputed, cinemaDisputed, numberReused), ffaNr (none for cinemaDisputed, whose sides \
                 have different numbers), detail in words, the sides a and b (source, id, ffa, name, street, \
                 postalCode, city), and its assessment if any. total is the number of matching differences; page \
                 with offset. unassessedOnly (default true) leaves out the ones that have an assessment. settled \
                 (default false) reads the settled differences instead, to see how earlier ones were decided. limit \
                 defaults to {DEFAULT_PAGE}, at most {MAX_PAGE}."
            ),
            "inputSchema": {
                "type": "object",
                "properties": {
                    "unassessedOnly": { "type": "boolean" },
                    "settled": { "type": "boolean" },
                    "offset": { "type": "integer", "minimum": 0 },
                    "limit": { "type": "integer", "minimum": 1, "maximum": MAX_PAGE }
                }
            }
        },
        {
            "name": "reference_details",
            "description": format!(
                "Reads the context of one difference: issue, as reference_issues gives it; a and b, every column of \
                 the side's original rows in each table of its source, such as SHARC's cinema and hall sheets or a \
                 VS dump's theater, address, and town; numbers, per side's number its status, every reference row \
                 that has it (holders), and the differences that involve it; related, reference rows with another \
                 number that look like the cinema of a side (side a or b; relation same, sameAddress, or sameName). \
                 Call it before you assess a difference. Texts longer than {MAX_TEXT} characters are cut, ending in …."
            ),
            "inputSchema": {
                "type": "object",
                "properties": { "key": { "type": "string" } },
                "required": ["key"]
            }
        },
        {
            "name": "reference_assess",
            "description": "Records your assessment of one difference between two cinemas; nothing in the reference \
                changes until a person confirms it. aRight: a's row is right and b's is wrong. bRight: the other way \
                round. bothRight: neither row is wrong, the two are one cinema or really two. unclear: the data \
                doesn't decide it. clear removes your own unconfirmed assessment. note is required except for clear: \
                one sentence, at most 500 characters, naming the fact that decided it. Refused for a difference that \
                a person assessed or that is settled.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "briefing": { "type": "string" },
                    "key": { "type": "string" },
                    "verdict": { "type": "string", "enum": ["aRight", "bRight", "bothRight", "unclear", "clear"] },
                    "note": { "type": "string", "maxLength": 500 }
                },
                "required": ["briefing", "key", "verdict", "note"]
            }
        }
    ])
}

#[derive(Deserialize)]
struct KnowledgeAddInput {
    topic: String,
    text: String,
}

#[derive(Deserialize)]
struct QueryInput {
    sql: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FillRowsInput {
    customer: String,
    status: FillStatus,
    undecided_only: Option<bool>,
    offset: Option<usize>,
    limit: Option<usize>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FillDetailsInput {
    customer: String,
    theater_id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum DecideKind {
    Accept,
    NoNumber,
    Clear,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FillDecideInput {
    customer: String,
    theater_id: String,
    decision: DecideKind,
    /// A number, or its token while the numbers are hidden.
    ffa_nr: Option<Value>,
    note: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum AssessKind {
    TheaterRight,
    ReferenceRight,
    Unclear,
    Clear,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FillAssessInput {
    customer: String,
    theater_id: String,
    verdict: AssessKind,
    note: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ReferenceIssuesInput {
    unassessed_only: Option<bool>,
    settled: Option<bool>,
    offset: Option<usize>,
    limit: Option<usize>,
}

#[derive(Deserialize)]
struct ReferenceKeyInput {
    key: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum ReferenceAssessKind {
    ARight,
    BRight,
    BothRight,
    Unclear,
    Clear,
}

#[derive(Deserialize)]
struct ReferenceAssessInput {
    key: String,
    verdict: ReferenceAssessKind,
    note: Option<String>,
}

/// Tool failures are results with `isError`, so the model sees the message and can react.
fn call_tool(session: &Session, params: &Value) -> Value {
    let name = params.get("name").and_then(Value::as_str).unwrap_or("");
    let arguments = params.get("arguments").cloned().unwrap_or(json!({}));
    match run_tool(session, name, arguments) {
        Ok(text) => json!({ "content": [{ "type": "text", "text": text }], "isError": false }),
        Err(error) => json!({
            "content": [{ "type": "text", "text": error.to_string() }],
            "isError": true
        }),
    }
}

/// The tools that change something; they require the token of the current briefing.
const CHANGING_TOOLS: [&str; 4] = ["fill_decide", "fill_assess", "reference_assess", "knowledge_add"];

/// The rules as the briefing gives them; `masked` while the FFA numbers are hidden.
fn rules(masked: bool) -> String {
    if masked { format!("{RULES}\n\n{MASKED_RULES}") } else { RULES.to_owned() }
}

/// Names the rules and the notes the assistant read: FNV-1a over both.
fn briefing_token(knowledge: &KnowledgeStore, masked: bool) -> Result<String> {
    let notes = serde_json::to_string(&knowledge.entries).map_err(Error::Serialize)?;
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in rules(masked).bytes().chain(notes.bytes()) {
        hash = (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
    }
    Ok(format!("b-{:08x}", hash as u32 ^ (hash >> 32) as u32))
}

/// Takes `briefing` out of the arguments of a changing tool and checks it.
fn check_briefing(session: &Session, name: &str, arguments: &mut Value, masked: bool) -> Result<()> {
    let given = arguments
        .as_object_mut()
        .and_then(|fields| fields.remove("briefing"))
        .and_then(|token| token.as_str().map(str::to_owned));
    let current = briefing_token(&session.knowledge()?, masked)?;
    match given {
        Some(token) if token.trim() == current => Ok(()),
        Some(_) => Err(Error::Match(format!(
            "The briefing changed since you read it: someone added or removed a note or changed whether the FFA \
             numbers are hidden, or this is a token of another session. Call briefing again, read the rules and \
             the notes, and call {name} with the new token."
        ))),
        None => Err(Error::Match(format!(
            "{name} needs the briefing token. Call briefing first, read the rules and the notes, and pass its \
             token as briefing."
        ))),
    }
}

fn briefing(session: &Session, masked: bool) -> Result<Value> {
    let knowledge = session.knowledge()?;
    let reference = session.reference_overview()?;
    let differences = |wanted: &dyn Fn(&ReferenceIssue) -> bool| {
        reference.issues.iter().filter(|issue| issue.b.is_some() && wanted(issue)).count()
    };
    let waiting = |issue: &ReferenceIssue| {
        !issue.settled && issue.assessment.as_ref().is_some_and(|assessment| !assessment.confirmed)
    };
    let sources: Vec<Value> = reference
        .sources
        .iter()
        .map(|source| {
            json!({
                "name": source.name,
                "cinemas": source.cinemas,
                "withNumber": source.with_number,
                "loadedAt": source.loaded_at
            })
        })
        .collect();
    let customers: Vec<Value> = session
        .fill_overview()?
        .into_iter()
        .map(|customer| {
            json!({
                "customer": customer.customer,
                "ranAt": customer.ran_at,
                "outdated": customer.outdated,
                "counts": customer.counts
            })
        })
        .collect();
    Ok(json!({
        "briefing": briefing_token(&knowledge, masked)?,
        "rules": rules(masked),
        "knowledge": knowledge.entries,
        "state": {
            "reference": {
                "sources": sources,
                "numbers": reference.numbers,
                "differences": {
                    "open": differences(&|issue| !issue.settled),
                    "assessedWaitingForAPerson": differences(&waiting),
                    "settled": differences(&|issue| issue.settled)
                }
            },
            "fill": customers
        }
    }))
}

/// While the FFA numbers are hidden, nothing leaves here with a number: the answer and the
/// error message are masked, and what the assistant passes is turned back before it is used.
fn run_tool(session: &Session, name: &str, arguments: Value) -> Result<String> {
    let masker = session.masker()?;
    match tool_answer(session, name, arguments, masker.as_ref()) {
        Err(error) => Err(match &masker {
            Some(masker) => Error::Match(masker.text(&error.to_string())),
            None => error,
        }),
        answer => answer,
    }
}

/// `text` as the app keeps it: with the numbers that the assistant's tokens stand for.
fn unmasked(session: &Session, masker: Option<&Masker>, text: &str) -> Result<String> {
    match masker {
        Some(masker) if mask::may_hold_token(text) => Ok(masker.unmask_text(text, &session.known_ffa_values(masker)?)),
        _ => Ok(text.to_owned()),
    }
}

/// The key of a difference as the app knows it, for a key with tokens.
fn real_key(session: &Session, masker: Option<&Masker>, key: &str) -> Result<String> {
    let Some(masker) = masker else { return Ok(key.to_owned()) };
    let issues = session.reference_overview()?.issues;
    let found = issues.iter().find(|issue| masker.key(&issue.key) == key.trim());
    Ok(found.map_or(key.to_owned(), |issue| issue.key.clone()))
}

/// The number that `fill_decide` accepts: a number, or the token of one of the theater's candidates.
fn accepted_number(
    session: &Session,
    masker: Option<&Masker>,
    customer: &str,
    theater_id: &str,
    given: &Value,
) -> Result<u32> {
    let text = match given {
        Value::Number(number) => number.to_string(),
        Value::String(text) => text.trim().to_owned(),
        _ => return Err(Error::Match("Give ffaNr, the candidate's number, to accept it.".to_owned())),
    };
    if let Ok(number) = text.parse() {
        return Ok(number);
    }
    let Some(masker) = masker else {
        return Err(Error::Match(format!("ffaNr must be a number, not {text}.")));
    };
    let row = session.fill_details(customer, theater_id)?.row;
    let candidate = row.candidates.iter().find(|candidate| masker.number(candidate.ffa_nr) == text);
    candidate.map(|candidate| candidate.ffa_nr).ok_or_else(|| {
        Error::Match(format!(
            "{text} isn't a candidate of theater {theater_id}. Pass the ffaNr of one of its candidates, as fill_rows \
             gives it, or choose noNumber, or leave the theater for a person."
        ))
    })
}

fn tool_answer(session: &Session, name: &str, mut arguments: Value, masker: Option<&Masker>) -> Result<String> {
    let masked = masker.is_some();
    if CHANGING_TOOLS.contains(&name) {
        check_briefing(session, name, &mut arguments, masked)?;
    }
    let value = match name {
        "briefing" => briefing(session, masked)?,
        "knowledge_add" => {
            let input: KnowledgeAddInput = input(name, arguments)?;
            let (topic, text) = (unmasked(session, masker, &input.topic)?, unmasked(session, masker, &input.text)?);
            let note = session.add_knowledge(&topic, &text, DecidedBy::Assistant)?;
            json!({ "note": note, "briefing": briefing_token(&session.knowledge()?, masked)? })
        }
        "query" => {
            let input: QueryInput = input(name, arguments)?;
            let result = match masker {
                Some(masker) => session.masked_query(masker, &input.sql)?,
                None => session.query(&input.sql)?,
            };
            return serde_json::to_string(&result).map_err(Error::Serialize);
        }
        "fill_customers" => {
            let customers: Vec<Value> = session
                .fill_overview()?
                .into_iter()
                .map(|customer| {
                    json!({
                        "customer": customer.customer,
                        "ranAt": customer.ran_at,
                        "problem": customer.problem,
                        "outdated": customer.outdated,
                        "counts": customer.counts,
                        "check": customer.check
                    })
                })
                .collect();
            json!(customers)
        }
        "fill_rows" => {
            let input: FillRowsInput = input(name, arguments)?;
            if !matches!(input.status, FillStatus::Review | FillStatus::Differs) {
                return Err(Error::Match(format!(
                    "fill_rows reads only the statuses review and differs, not {}.",
                    input.status.as_str()
                )));
            }
            let offset = input.offset.unwrap_or(0);
            let page = session.assistant_fill_rows(
                &input.customer,
                input.status,
                input.undecided_only.unwrap_or(true),
                offset,
                input.limit.unwrap_or(DEFAULT_PAGE).clamp(1, MAX_PAGE),
            )?;
            let rows: Vec<Value> = page.rows.iter().map(|row| row_json(row, masked)).collect();
            json!({ "status": input.status.as_str(), "total": page.total, "offset": offset, "rows": rows })
        }
        "fill_details" => {
            let input: FillDetailsInput = input(name, arguments)?;
            let details = session.fill_details(&input.customer, &input.theater_id)?;
            shortened(serde_json::to_value(&details).map_err(Error::Serialize)?)
        }
        "fill_decide" => {
            let input: FillDecideInput = input(name, arguments)?;
            let decision = match (input.decision, input.ffa_nr) {
                (DecideKind::Accept, Some(given)) => DecisionChange::Accept {
                    ffa_nr: accepted_number(session, masker, &input.customer, &input.theater_id, &given)?,
                },
                (DecideKind::Accept, None) => {
                    return Err(Error::Match(
                        "Give ffaNr, the candidate's number, to accept it.".to_owned(),
                    ));
                }
                (DecideKind::NoNumber, _) => DecisionChange::Reject,
                (DecideKind::Clear, _) => DecisionChange::Clear,
            };
            let note = unmasked(session, masker, &input.note.unwrap_or_default())?;
            let decided = session.assistant_decide_fill(&input.customer, &input.theater_id, decision, &note)?;
            json!({
                "theaterId": decided.row.theater_id,
                "decision": decided.row.decision,
                "counts": decided.customer.counts
            })
        }
        "fill_assess" => {
            let input: FillAssessInput = input(name, arguments)?;
            let verdict = match input.verdict {
                AssessKind::TheaterRight => Some(AssessmentVerdict::TheaterRight),
                AssessKind::ReferenceRight => Some(AssessmentVerdict::ReferenceRight),
                AssessKind::Unclear => Some(AssessmentVerdict::Unclear),
                AssessKind::Clear => None,
            };
            let note = unmasked(session, masker, &input.note.unwrap_or_default())?;
            let assessed = session.assistant_assess_fill(&input.customer, &input.theater_id, verdict, &note)?;
            json!({
                "theaterId": assessed.row.theater_id,
                "assessment": assessed.row.assessment,
                "counts": assessed.customer.counts
            })
        }
        "reference_issues" => {
            let input: ReferenceIssuesInput = input(name, arguments)?;
            let offset = input.offset.unwrap_or(0);
            let (total, issues) = session.assistant_reference_issues(
                input.settled.unwrap_or(false),
                input.unassessed_only.unwrap_or(true),
                offset,
                input.limit.unwrap_or(DEFAULT_PAGE).clamp(1, MAX_PAGE),
            )?;
            let issues: Vec<Value> = issues.iter().map(issue_json).collect();
            json!({ "total": total, "offset": offset, "issues": issues })
        }
        "reference_details" => {
            let input: ReferenceKeyInput = input(name, arguments)?;
            let details = session.reference_issue_details(&real_key(session, masker, &input.key)?)?;
            shortened(serde_json::to_value(&details).map_err(Error::Serialize)?)
        }
        "reference_assess" => {
            let input: ReferenceAssessInput = input(name, arguments)?;
            let verdict = match input.verdict {
                ReferenceAssessKind::ARight => Some(IssueVerdict::ARight),
                ReferenceAssessKind::BRight => Some(IssueVerdict::BRight),
                ReferenceAssessKind::BothRight => Some(IssueVerdict::BothRight),
                ReferenceAssessKind::Unclear => Some(IssueVerdict::Unclear),
                ReferenceAssessKind::Clear => None,
            };
            let note = unmasked(session, masker, &input.note.unwrap_or_default())?;
            let issue = session.assistant_assess_reference(&real_key(session, masker, &input.key)?, verdict, &note)?;
            json!({ "key": issue.key, "assessment": issue.assessment })
        }
        unknown => return Err(Error::UnknownCommand(format!("tool {unknown}"))),
    };
    let value = match masker {
        Some(masker) => masker.value(value),
        None => value,
    };
    serde_json::to_string(&value).map_err(Error::Serialize)
}

fn input<T: DeserializeOwned>(name: &str, arguments: Value) -> Result<T> {
    serde_json::from_value(arguments).map_err(|source| Error::InvalidArguments {
        command: format!("tool {name}"),
        source,
    })
}

/// The value with every text longer than [`MAX_TEXT`] characters cut, ending in an ellipsis.
fn shortened(value: Value) -> Value {
    match value {
        Value::String(text) if text.chars().count() > MAX_TEXT => {
            Value::String(format!("{}…", text.chars().take(MAX_TEXT).collect::<String>()))
        }
        Value::Array(items) => Value::Array(items.into_iter().map(shortened).collect()),
        Value::Object(fields) => Value::Object(fields.into_iter().map(|(key, field)| (key, shortened(field))).collect()),
        other => other,
    }
}

/// A difference as `reference_issues` gives it.
fn issue_json(issue: &ReferenceIssue) -> Value {
    json!({
        "key": issue.key,
        "kind": issue.kind,
        "ffaNr": issue.ffa_nr,
        "detail": issue.detail,
        "a": issue.a,
        "b": issue.b,
        "assessment": issue.assessment
    })
}

/// A row as `fill_rows` gives it: what the model needs to judge it, and no more. While the
/// numbers are hidden, a candidate says how its number resembles the theater's own.
fn row_json(row: &FillRow, masked: bool) -> Value {
    let candidates: Vec<Value> = row
        .candidates
        .iter()
        .map(|candidate| {
            let mut candidate_json = candidate_json(candidate);
            if let (true, Some(own)) = (masked, row.current_ffa) {
                candidate_json["resemblesOwnNumber"] = json!(mask::resemblance(own, candidate.ffa_nr));
            }
            candidate_json
        })
        .collect();
    json!({
        "theaterId": row.theater_id,
        "name": row.name,
        "street": row.street,
        "postalCode": row.postal_code,
        "city": row.city,
        "currentFfa": row.current_ffa,
        "reason": row.reason,
        "numberInUse": row.number_in_use,
        "numberHolders": row.number_holders,
        "candidates": candidates,
        "decision": row.decision,
        "assessment": row.assessment
    })
}

fn candidate_json(candidate: &FillCandidate) -> Value {
    json!({
        "ffaNr": candidate.ffa_nr,
        "verdict": candidate.verdict,
        "score": (candidate.score * 100.0).round() / 100.0,
        "numberStatus": candidate.number_status,
        "source": candidate.source,
        "id": candidate.id,
        "name": candidate.name,
        "street": candidate.street,
        "postalCode": candidate.postal_code,
        "city": candidate.city
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    fn scratch_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("matchduck-mcp-{name}-{}", std::process::id()));
        fs::remove_dir_all(&dir).ok();
        dir
    }

    /// A customer with one review row (1) and one difference (2), made up.
    fn session_with_a_run(dir: &PathBuf) -> Session {
        let session = Session::open(dir.clone()).unwrap();
        session
            .query(
                "CREATE TABLE ref_kino AS SELECT * FROM (VALUES (1, 'Orbit', 'Lindenallee 4', 'Musterstadt', '4101'), \
                     (2, 'Sternlicht', 'Gartenweg 7', 'Neudorf', '4201')) \
                 t(\"Kino ID\", \"Kino Name\", \"Straße\", Stadt, \"FFA ID\")",
            )
            .unwrap();
        session
            .query(
                "CREATE TABLE kunde AS SELECT * FROM (VALUES ('1', 'Kinowerk', 'Lindenallee 4', 'Musterstadt', '0'), \
                     ('2', 'Sternlicht', 'Gartenweg 7', 'Neudorf', '4209')) t(TheaterID, Theater, Strasse, Ort, FFANr)",
            )
            .unwrap();
        let reference = session.handle("suggestTheaterSource", json!({ "table": "ref_kino" })).unwrap();
        session
            .handle("setReferenceSource", json!({ "source": { "name": "REF", "tables": [reference] } }))
            .unwrap();
        let source = session.handle("suggestTheaterSource", json!({ "table": "kunde" })).unwrap();
        session.handle("runFill", json!({ "customer": "Kunde", "source": source })).unwrap();
        session
    }

    /// Calls a tool; the text comes back as JSON when it is JSON, else as a string.
    fn call(session: &Session, name: &str, mut arguments: Value) -> (bool, Value) {
        if CHANGING_TOOLS.contains(&name) && arguments.get("briefing").is_none() {
            arguments["briefing"] = json!(briefing_token(&session.knowledge().unwrap(), session.masker().unwrap().is_some()).unwrap());
        }
        call_as_given(session, name, arguments)
    }

    fn call_as_given(session: &Session, name: &str, arguments: Value) -> (bool, Value) {
        let response = handle_message(
            session,
            &json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call",
                     "params": { "name": name, "arguments": arguments } }),
        )
        .unwrap();
        let result = &response["result"];
        let text = result["content"][0]["text"].as_str().unwrap();
        let value = serde_json::from_str(text).unwrap_or_else(|_| Value::String(text.to_owned()));
        (result["isError"].as_bool().unwrap(), value)
    }

    #[test]
    fn the_fill_tools_are_listed_and_explained() {
        let dir = scratch_dir("list");
        let session = Session::open(dir.clone()).unwrap();

        let listed = handle_message(&session, &json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" })).unwrap();
        let initialized = handle_message(
            &session,
            &json!({ "jsonrpc": "2.0", "id": 2, "method": "initialize", "params": { "protocolVersion": "2025-06-18" } }),
        )
        .unwrap();

        let names: Vec<&str> = listed["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|tool| tool["name"].as_str().unwrap())
            .collect();
        assert_eq!(
            names,
            [
                "briefing", "knowledge_add", "query", "fill_customers", "fill_rows", "fill_details", "fill_decide",
                "fill_assess", "reference_issues", "reference_details", "reference_assess"
            ]
        );
        let instructions = initialized["result"]["instructions"].as_str().unwrap();
        assert!(instructions.contains("Call the briefing tool before anything else") && instructions.len() < 1200);
        let (_, briefed) = call(&session, "briefing", json!({}));
        let instructions = briefed["rules"].as_str().unwrap();
        for phrase in [
            "sameAddress",
            "noNumber",
            "referenceRight",
            "7-digit",
            "Never use the query tool to write",
            "call fill_details",
            "matchduck_fill_conflicts",
        ] {
            assert!(instructions.contains(phrase), "{phrase}");
        }
        assert_eq!(call(&session, "fill_customers", json!({})), (false, json!([])));
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn the_assistant_reads_decides_and_assesses_through_the_tools() {
        let dir = scratch_dir("fill");
        let session = session_with_a_run(&dir);

        let (failed, customers) = call(&session, "fill_customers", json!({}));
        assert!(!failed);
        assert_eq!(customers[0]["customer"], json!("Kunde"));
        assert_eq!([&customers[0]["counts"]["review"], &customers[0]["counts"]["differs"]], [&json!(1), &json!(1)]);
        assert!(customers[0].get("source").is_none());

        let (failed, page) = call(&session, "fill_rows", json!({ "customer": "kunde", "status": "review" }));
        assert!(!failed, "{page}");
        assert_eq!(page["total"], json!(1));
        let row = &page["rows"][0];
        assert_eq!(row["theaterId"], json!("1"));
        assert_eq!(row["candidates"][0]["ffaNr"], json!(4101));
        assert_eq!(row["candidates"][0]["verdict"], json!("sameAddress"));
        assert_eq!(row["decision"], json!(null));

        let refused = [
            ("fill_rows", json!({ "customer": "kunde", "status": "auto" })),
            ("fill_rows", json!({ "customer": "Nobody", "status": "review" })),
            ("fill_decide", json!({ "customer": "kunde", "theaterId": "1", "decision": "accept", "note": "Same hall." })),
            ("fill_decide", json!({ "customer": "kunde", "theaterId": "1", "decision": "accept", "ffaNr": 4101, "note": " " })),
            ("fill_decide", json!({ "customer": "kunde", "theaterId": "1", "decision": "accept", "ffaNr": 4201, "note": "Same hall." })),
            ("fill_decide", json!({ "customer": "kunde", "theaterId": "2", "decision": "noNumber", "note": "Other venue." })),
            ("fill_assess", json!({ "customer": "kunde", "theaterId": "1", "verdict": "unclear", "note": "Can't tell." })),
        ]
        .map(|(name, arguments)| call(&session, name, arguments));
        assert_eq!(
            refused.map(|(failed, text)| (failed, text.as_str().unwrap_or_default().to_owned())),
            [
                (true, "fill_rows reads only the statuses review and differs, not auto.".to_owned()),
                (true, "There is no fill for Nobody. Run the fill for it first.".to_owned()),
                (true, "Give ffaNr, the candidate's number, to accept it.".to_owned()),
                (
                    true,
                    "Give a note for theater 1: one sentence on what convinced you. A person reads it when checking \
                     the assistant's decisions."
                        .to_owned()
                ),
                (
                    true,
                    "4201 isn't a candidate of theater 1; the assistant may accept only a candidate's number (4101). \
                     Choose noNumber if no candidate is this cinema, or leave the theater for a person."
                        .to_owned()
                ),
                (
                    true,
                    "Theater 2 has the status differs in the last run; the assistant decides only theaters with the \
                     status review. Use fill_assess for a theater that differs."
                        .to_owned()
                ),
                (
                    true,
                    "Theater 1 has the status review in the last run; only a theater with the status differs gets an \
                     assessment. Use fill_decide for a theater in the review."
                        .to_owned()
                ),
            ]
        );

        let (failed, decided) = call(
            &session,
            "fill_decide",
            json!({ "customer": "kunde", "theaterId": "1", "decision": "accept", "ffaNr": 4101,
                    "note": "Same address; the reference lists the operator's name." }),
        );
        assert!(!failed, "{decided}");
        assert_eq!(
            decided["decision"],
            json!({ "kind": "accept", "ffaNr": 4101, "by": "assistant",
                    "note": "Same address; the reference lists the operator's name.", "confirmed": false })
        );
        assert_eq!(decided["counts"]["toFillAssistant"], json!(1));
        let (_, open) = call(&session, "fill_rows", json!({ "customer": "kunde", "status": "review" }));
        assert_eq!((&open["total"], &open["rows"]), (&json!(0), &json!([])));
        let (_, all) = call(&session, "fill_rows", json!({ "customer": "kunde", "status": "review", "undecidedOnly": false }));
        assert_eq!(all["rows"][0]["decision"]["by"], json!("assistant"));
        let (_, result) = call(&session, "query", json!({ "sql": "SELECT origin FROM matchduck_fill_result" }));
        assert_eq!(result["rows"], json!([["assistant"]]));

        let (failed, assessed) = call(
            &session,
            "fill_assess",
            json!({ "customer": "kunde", "theaterId": "2", "verdict": "referenceRight",
                    "note": "Two digits are swapped in the theater's number." }),
        );
        assert!(!failed, "{assessed}");
        assert_eq!(
            assessed["assessment"],
            json!({ "verdict": "referenceRight", "note": "Two digits are swapped in the theater's number.",
                    "by": "assistant", "confirmed": false })
        );
        assert_eq!(
            [&assessed["counts"]["assessed"], &assessed["counts"]["assistantAssessments"]],
            [&json!(1), &json!(1)]
        );

        session.handle("confirmFillDecisions", json!({ "customer": "kunde", "theaterIds": ["1"] })).unwrap();
        let (_, result) = call(&session, "query", json!({ "sql": "SELECT origin FROM matchduck_fill_result" }));
        assert_eq!(result["rows"], json!([["manual"]]));
        let (failed, text) = call(
            &session,
            "fill_decide",
            json!({ "customer": "kunde", "theaterId": "1", "decision": "clear", "note": "" }),
        );
        assert!(failed);
        assert_eq!(
            text,
            json!("A person decided theater 1 already; the assistant can't change or clear that decision. Leave the \
                   theater as it is.")
        );
        let (failed, _) = call(
            &session,
            "fill_assess",
            json!({ "customer": "kunde", "theaterId": "2", "verdict": "clear", "note": "" }),
        );
        assert!(!failed);
        fs::remove_dir_all(dir).ok();
    }
    #[test]
    fn with_the_numbers_hidden_no_tool_gives_one_away_and_the_app_still_gets_numbers() {
        let dir = scratch_dir("hidden");
        let session = session_with_a_run(&dir);
        fs::write(dir.join("mask-key"), "a-key-for-this-test").unwrap();
        let status = session.handle("setHideFfaNumbers", json!({ "hide": true })).unwrap();
        assert_eq!(status["hideFfaNumbers"], json!(true));
        let masker = session.masker().unwrap().unwrap();
        let token = |number: u32| masker.number(number);
        let said = std::cell::RefCell::new(Vec::new());
        let ask = |name: &str, arguments: Value| {
            let (failed, answer) = call(&session, name, arguments);
            said.borrow_mut().push(format!("{name}: {answer}"));
            (failed, answer)
        };

        let (_, briefed) = ask("briefing", json!({}));
        assert!(briefed["rules"].as_str().unwrap().contains("Hidden FFA numbers"));

        let (_, review) = ask("fill_rows", json!({ "customer": "Kunde", "status": "review" }));
        assert_eq!(review["rows"][0]["candidates"][0]["ffaNr"], json!(token(4101)));
        assert_eq!(review["rows"][0]["currentFfa"], json!(null));
        let (_, differs) = ask("fill_rows", json!({ "customer": "Kunde", "status": "differs" }));
        let row = &differs["rows"][0];
        assert_eq!(
            (&row["currentFfa"], &row["candidates"][0]["ffaNr"], &row["candidates"][0]["resemblesOwnNumber"]),
            (&json!(token(4209)), &json!(token(4201)), &json!("one digit apart"))
        );
        assert_eq!(
            row["reason"],
            json!(format!(
                "REF has {} for Sternlicht, Gartenweg 7, Neudorf, which looks like the same cinema; the customer has {}.",
                token(4201),
                token(4209)
            ))
        );
        let (failed, details) = ask("fill_details", json!({ "customer": "Kunde", "theaterId": "2" }));
        assert!(!failed, "{details}");
        let own_number = details["theater"]["rows"][0][0]["fields"]
            .as_array()
            .unwrap()
            .iter()
            .find(|field| field["column"] == json!("FFANr"))
            .unwrap();
        assert_eq!(own_number["value"], json!(token(4209)));

        // The assistant passes tokens; the app keeps numbers.
        let (failed, refused) = ask(
            "fill_decide",
            json!({ "customer": "Kunde", "theaterId": "1", "decision": "accept", "ffaNr": token(4201), "note": "Wrong one." }),
        );
        assert!(failed && refused.as_str().unwrap().contains("isn't a candidate of theater 1"), "{refused}");
        let note = format!("The same house, and {} is the only cinema there.", token(4101));
        let (failed, decided) = ask(
            "fill_decide",
            json!({ "customer": "Kunde", "theaterId": "1", "decision": "accept", "ffaNr": token(4101), "note": note }),
        );
        assert!(!failed, "{decided}");
        assert_eq!((&decided["decision"]["ffaNr"], &decided["decision"]["note"]), (&json!(token(4101)), &json!(note)));
        let kept = session.query("SELECT ffa_nr, note FROM matchduck_fill_decisions").unwrap();
        assert_eq!(kept.rows, [[json!(4101), json!("The same house, and 4101 is the only cinema there.")]]);
        let (failed, assessed) = ask(
            "fill_assess",
            json!({ "customer": "Kunde", "theaterId": "2", "verdict": "referenceRight",
                    "note": format!("{} and {} are one digit apart, a typo.", token(4209), token(4201)) }),
        );
        assert!(!failed, "{assessed}");
        let (failed, noted) = ask(
            "knowledge_add",
            json!({ "topic": "REF", "text": format!("REF has {} for Orbit, Kino ID 1.", token(4101)) }),
        );
        assert!(!failed, "{noted}");
        assert_eq!(session.knowledge().unwrap().entries[0].text, "REF has 4101 for Orbit, Kino ID 1.");
        let (_, briefed) = ask("briefing", json!({}));
        assert_eq!(briefed["knowledge"][0]["text"], json!(format!("REF has {} for Orbit, Kino ID 1.", token(4101))));

        // The query tool reads the copy, which follows the database.
        let (failed, numbers) = ask("query", json!({ "sql": "SELECT FFANr FROM kunde ORDER BY TheaterID" }));
        assert!(!failed, "{numbers}");
        assert_eq!(numbers["rows"], json!([["0"], [token(4209)]]));
        let (_, decisions) = ask("query", json!({ "sql": "SELECT theater_id, ffa_nr, note FROM matchduck_fill_decisions" }));
        assert_eq!(decisions["rows"], json!([["1", token(4101), note]]));
        let (_, joined) = ask(
            "query",
            json!({ "sql": "SELECT k.Theater FROM kunde AS k JOIN matchduck_reference AS r ON r.ffa_nr = k.FFANr" }),
        );
        assert_eq!(joined["rows"], json!([]));
        let (failed, written) = ask("query", json!({ "sql": "UPDATE kunde SET FFANr = '1'" }));
        assert!(failed && written.as_str().unwrap().contains("can't change"), "{written}");
        let (failed, read) = ask(
            "query",
            json!({ "sql": format!("SELECT * FROM '{}'", dir.join("matchduck.duckdb").display()) }),
        );
        assert!(failed && read.as_str().unwrap().contains("disabled by configuration"), "{read}");

        // A second source disagrees with the first: the keys of the difference carry tokens.
        session
            .query(
                "CREATE TABLE ref2_kino AS SELECT * FROM (VALUES ('4102', 'Orbit', 'Lindenallee 4', 'Musterstadt', '4102')) \
                 t(\"Kino ID\", \"Kino Name\", \"Straße\", Stadt, \"FFA ID\")",
            )
            .unwrap();
        let second = session.handle("suggestTheaterSource", json!({ "table": "ref2_kino" })).unwrap();
        session
            .handle("setReferenceSource", json!({ "source": { "name": "REF2", "tables": [second] } }))
            .unwrap();
        let (_, issues) = ask("reference_issues", json!({}));
        let key = issues["issues"][0]["key"].as_str().unwrap().to_owned();
        assert_eq!(key, format!("cinema_disputed:ref/1/{}|ref2/{1}/{1}", token(4101), token(4102)));
        assert_eq!(issues["issues"][0]["b"]["id"], json!(token(4102)));
        let (failed, issue) = ask("reference_details", json!({ "key": key }));
        assert!(!failed, "{issue}");
        let (failed, verdict) = ask(
            "reference_assess",
            json!({ "key": key, "verdict": "aRight", "note": format!("The customer's dump has {} as well.", token(4101)) }),
        );
        assert!(!failed, "{verdict}");
        assert_eq!(verdict["key"], json!(key));
        let stored = fs::read_to_string(dir.join("reference.json")).unwrap();
        assert!(stored.contains("cinema_disputed:ref/1/4101|ref2/4102/4102") && stored.contains("has 4101 as well"), "{stored}");
        let (failed, references) = ask("query", json!({ "sql": "SELECT source_id, ffa_nr FROM matchduck_reference ORDER BY source" }));
        assert!(!failed, "{references}");
        assert_eq!(references["rows"], json!([["1", token(4101)], ["2", token(4201)], [token(4102), token(4102)]]));

        // The copy is also built while the app keeps the database file open and locked.
        session.handle("setShareDatabase", json!({ "share": false })).unwrap();
        session.query("INSERT INTO kunde VALUES ('3', 'Neu', 'Weg 1', 'Neudorf', '4201')").unwrap();
        let (failed, kept_open) = ask("query", json!({ "sql": "SELECT FFANr FROM kunde WHERE TheaterID = '3'" }));
        assert!(!failed, "{kept_open}");
        assert_eq!(kept_open["rows"], json!([[token(4201)]]));
        session.handle("setShareDatabase", json!({ "share": true })).unwrap();

        for answer in said.borrow().iter() {
            for number in ["4101", "4102", "4201", "4209"] {
                assert!(!answer.contains(number), "{number} in {answer}");
            }
        }

        // Off again, the tools give numbers, and a token of the old briefing is refused.
        session.handle("setHideFfaNumbers", json!({ "hide": false })).unwrap();
        let (_, plain) = call(&session, "fill_rows", json!({ "customer": "Kunde", "status": "differs", "undecidedOnly": false }));
        assert_eq!(plain["rows"][0]["currentFfa"], json!(4209));
        assert!(plain["rows"][0]["candidates"][0].get("resemblesOwnNumber").is_none());
        let (failed, _) = call_as_given(
            &session,
            "knowledge_add",
            json!({ "briefing": briefed["briefing"], "topic": "REF", "text": "Another note." }),
        );
        assert!(failed);
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn fill_details_gives_the_source_rows_and_cuts_long_texts_only_for_the_model() {
        let dir = scratch_dir("details");
        let session = session_with_a_run(&dir);
        session.query("ALTER TABLE kunde ADD COLUMN Notiz VARCHAR").unwrap();
        session.query("UPDATE kunde SET Notiz = repeat('x', 600) WHERE TheaterID = '1'").unwrap();

        let (failed, details) = call(&session, "fill_details", json!({ "customer": "kunde", "theaterId": "1" }));

        assert!(!failed, "{details}");
        assert_eq!((&details["customer"], &details["theaterId"]), (&json!("Kunde"), &json!("1")));
        assert_eq!(details["row"]["status"], json!("review"));
        let field = |fields: &Value, column: &str| -> Value {
            fields
                .as_array()
                .unwrap()
                .iter()
                .find(|field| field["column"] == json!(column))
                .map(|field| field["value"].clone())
                .unwrap_or(Value::Null)
        };
        let theater = &details["theater"]["rows"][0][0]["fields"];
        let note = field(theater, "Notiz");
        let note = note.as_str().unwrap();
        assert_eq!(note.chars().count(), 501);
        assert!(note.ends_with("x…"), "{note}");
        assert_eq!(field(theater, "Theater"), json!("Kinowerk"));
        let candidate = &details["candidates"][0];
        assert_eq!((&candidate["ffaNr"], &candidate["source"]), (&json!(4101), &json!("REF")));
        assert_eq!(field(&candidate["sourceRows"]["rows"][0][0]["fields"], "Kino Name"), json!("Orbit"));
        assert_eq!(details["numbers"][0]["holders"][0]["name"], json!("Orbit"));
        assert_eq!(details["numbers"][0]["status"], json!("single"));

        let uncut = session.handle("fillDetails", json!({ "customer": "kunde", "theaterId": "1" })).unwrap();
        let note = field(&uncut["theater"]["rows"][0][0]["fields"], "Notiz");
        assert_eq!(note.as_str().unwrap().chars().count(), 600);

        let refused = [
            json!({ "customer": "Nobody", "theaterId": "1" }),
            json!({ "customer": "kunde", "theaterId": "9" }),
            json!({ "customer": "kunde" }),
        ]
        .map(|arguments| call(&session, "fill_details", arguments));
        assert_eq!(
            refused[..2].iter().map(|(failed, text)| (*failed, text.as_str().unwrap_or_default().to_owned())).collect::<Vec<_>>(),
            [
                (true, "There is no fill for Nobody. Run the fill for it first.".to_owned()),
                (true, "Theater 9 isn't in the last fill run for Kunde. Run the fill again.".to_owned()),
            ]
        );
        assert!(refused[2].0);
        let (_, decisions) = call(&session, "query", json!({ "sql": "SELECT count(*) FROM matchduck_fill_decisions" }));
        assert_eq!(decisions["rows"], json!([[0]]));
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn the_assistant_reads_and_assesses_a_reference_difference_and_a_person_confirms_it() {
        let dir = scratch_dir("reference");
        let session = Session::open(dir.clone()).unwrap();
        session
            .query(
                "CREATE TABLE a_kino AS SELECT * FROM (VALUES (1, 'Orbit', 'Lindenallee 4', 'Musterstadt', '4101')) \
                 t(\"Kino ID\", \"Kino Name\", \"Straße\", Stadt, \"FFA ID\")",
            )
            .unwrap();
        session
            .query(
                "CREATE TABLE b_kino AS SELECT * FROM (VALUES (7, 'Orbit Kino', 'Lindenallee 4', 'Musterstadt', '4102'), \
                     (8, 'Sternlicht', 'Gartenweg 7', 'Neudorf', '4201')) \
                 t(\"Kino ID\", \"Kino Name\", \"Straße\", Stadt, \"FFA ID\")",
            )
            .unwrap();
        for (name, table) in [("A", "a_kino"), ("B", "b_kino")] {
            let source = session.handle("suggestTheaterSource", json!({ "table": table })).unwrap();
            session.handle("setReferenceSource", json!({ "source": { "name": name, "tables": [source] } })).unwrap();
        }
        let key = "cinema_disputed:a/1/4101|b/7/4102";

        let (failed, page) = call(&session, "reference_issues", json!({}));
        assert!(!failed);
        assert_eq!((&page["total"], &page["issues"][0]["key"], &page["issues"][0]["a"]["ffa"]), (&json!(1), &json!(key), &json!("4101")));

        let (failed, details) = call(&session, "reference_details", json!({ "key": key }));
        assert!(!failed, "{details}");
        assert_eq!(details["b"][0]["rows"][0][0]["fields"][1], json!({ "column": "Kino Name", "value": "Orbit Kino" }));
        assert_eq!(details["numbers"][0]["status"], json!("disputed"));

        let (failed, assessed) =
            call(&session, "reference_assess", json!({ "key": key, "verdict": "bRight", "note": "B's row is newer." }));
        assert!(!failed, "{assessed}");
        assert_eq!(assessed["assessment"]["verdict"], json!("bRight"));
        assert_eq!(call(&session, "reference_issues", json!({})).1["total"], json!(0));
        let (_, numbers) = call(&session, "query", json!({ "sql": "SELECT count(*) FROM matchduck_reference_numbers WHERE status = 'disputed'" }));
        assert_eq!(numbers["rows"], json!([[2]]));

        let confirmed = session.handle("confirmReferenceAssessments", json!({})).unwrap();
        assert_eq!(confirmed["numbers"]["disputed"], json!(0));
        assert_eq!(confirmed["issues"][0]["settled"], json!(true));
        let (failed, refused) = call(&session, "reference_assess", json!({ "key": key, "verdict": "clear", "note": "" }));
        assert!(failed, "{refused}");

        let undone = session.handle("assessReferenceIssue", json!({ "key": key, "assessment": null })).unwrap();
        assert_eq!((&undone["numbers"]["disputed"], &undone["issues"][0]["settled"]), (&json!(2), &json!(false)));
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn a_changing_tool_needs_the_token_of_the_current_briefing_and_notes_reach_the_next_session() {
        let dir = scratch_dir("briefing");
        let session = session_with_a_run(&dir);
        let decide = |briefing: Option<&str>| {
            let mut arguments =
                json!({ "customer": "kunde", "theaterId": "2", "verdict": "unclear", "note": "Can't tell." });
            if let Some(briefing) = briefing {
                arguments["briefing"] = json!(briefing);
            }
            call_as_given(&session, "fill_assess", arguments)
        };

        let (failed, first) = call(&session, "briefing", json!({}));
        assert!(!failed, "{first}");
        let token = first["briefing"].as_str().unwrap().to_owned();
        assert_eq!(first["knowledge"], json!([]));
        assert_eq!(first["state"]["fill"][0]["customer"], json!("Kunde"));
        assert_eq!(first["state"]["reference"]["sources"][0]["name"], json!("REF"));

        assert_eq!(
            decide(None),
            (
                true,
                json!("fill_assess needs the briefing token. Call briefing first, read the rules and the notes, and pass its token as briefing.")
            )
        );
        assert!(decide(Some("b-00000000")).0);
        assert!(!decide(Some(&token)).0);

        let (failed, added) = call_as_given(
            &session,
            "knowledge_add",
            json!({ "briefing": token, "topic": "REF", "text": "Kino ID 2 moved in 2024; the old address is in the customer's data." }),
        );
        assert!(!failed, "{added}");
        assert_eq!((&added["note"]["id"], &added["note"]["by"]), (&json!(1), &json!("assistant")));
        let renewed = added["briefing"].as_str().unwrap().to_owned();
        assert_ne!(renewed, token);
        let (failed, stale) = decide(Some(&token));
        assert!(failed && stale.as_str().unwrap().starts_with("The briefing changed since you read it"), "{stale}");
        assert!(!decide(Some(&renewed)).0);

        // The next session, and a person who removes the note in the app.
        let (_, next) = call(&session, "briefing", json!({}));
        assert_eq!(next["briefing"], json!(renewed));
        assert_eq!(next["knowledge"][0]["topic"], json!("REF"));
        let left = session.handle("removeKnowledge", json!({ "id": 1 })).unwrap();
        assert_eq!(left, json!([]));
        assert_eq!(call(&session, "briefing", json!({})).1["briefing"], json!(token));
        let person = session.handle("addKnowledge", json!({ "topic": "SHARC", "text": "Hall sheets win." })).unwrap();
        assert_eq!((&person[0]["id"], &person[0]["by"]), (&json!(2), &json!("person")));
        fs::remove_dir_all(dir).ok();
    }
}
