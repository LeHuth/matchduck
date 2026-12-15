# matchduck user guide

In the VS distribution software, each customer has its own SQL Server
database, and the `FFANr` column of its `Theater` table is `0` for many
theaters. matchduck fills in those missing FFA numbers. It compares the
theaters by name and address with the FFA numbers that you already have, and
writes a T-SQL script that sets the numbers it found.

This guide takes you from an empty app to an exported script, shows how a
coordinator and several ops users share the work, and then explains how
matchduck gets its result.

## Fill in a customer's FFA numbers

Before you start, have the following files ready:

- The customer's VS dump: the `Theater`, `Adresse`, and `Ort` tables as `.sql`
  files.
- Each source of FFA numbers, such as the SHARC export: an Excel workbook
  (`.xlsx`) with a cinema sheet and a hall sheet.

You add each source as it is. You don't need to join or prepare tables
yourself, because matchduck reads the tables of a source together.

### Import the files

1. In the sidebar, click **+** next to **Tables**, and select the three `.sql`
   files of the customer's dump. You can also drop the files on the window.
1. In the **Source prefix** field, enter a short name for the customer's
   database, such as `demo`, and then click **Import**.

   The tables appear in the sidebar, named after the prefix and the file.

1. Import each source of FFA numbers the same way, each with its own prefix,
   such as `sharc` for the SHARC workbook. Separate prefixes keep tables from
   different databases from replacing each other. Each sheet of a workbook
   becomes its own table.

### Add the reference sources

The reference is the set of FFA numbers that matchduck fills in from. To add a
source, follow these steps:

1. In the sidebar, click **Reference**, and then click **Add source**.
1. In the **Table** list, select a table of the source. matchduck suggests the
   rest:
   - For a VS dump, select its `Theater` table. matchduck finds the `Adresse`
     and `Ort` tables.
   - For a sheet, check the columns that matchduck chose for **ID**, **Name**,
     **FFA number**, **Street**, **Postal code**, and **Town**. A hall sheet
     has a hall number as well as the cinema's number. Under **FFA number**,
     select the cinema's number, such as `Kino FFA ID`.
1. For a workbook with several sheets, click **Add another table** and select
   the next sheet. The sheets become one source with several tables.
1. Check the **Name** of the source, and then click **Add source**.

Repeat these steps for each source. The page then counts the numbers and lists
the differences between the sources.

### Run the fill

1. In the sidebar, click **Fill**, and then click **Add customer**. If a
   customer is already there, click **More actions** (the **…** button) >
   **Add customer**.
1. In the **Table** list, select the customer's `Theater` table. Check the
   **Customer** name, and then click **Run**.

   The counts on the tabs show how many theaters wait for review, were filled
   automatically, differ from the reference, have no match, or have a number.

1. Point at the **i** next to the customer, and read the matcher check. It
   says how many of the theaters that already have a number the matcher would
   have set to another number. If there are any, click **See them under
   Differ.** and look at those theaters before you trust the automatic fills.

If the reference changes after a run, for example because you reload a source,
the customer card says so. Click **Run again**; until then the counts, the
review, and the export are from the old reference.

### Review the open theaters

This step is optional. Theaters that you leave open stay unchanged in the
script.

The **Review** tab lists each theater with its candidates from the reference.
For each theater, do one of the following:

- Click **Accept** next to a candidate.
- Enter a number in the **FFA number** field, and then click **Accept**.
- Click **No number**.

Each decision is saved at once, and **Undo** removes it. On the **Automatic**
tab, click **Reject** for a fill that's wrong.

To see everything known about a theater, click **Details**: every column of
its row and of its candidates' source rows, who else has each number, near
misses, and the customer's other theaters at the same address.

The **Match** column says how a candidate relates to the theater:

| Match | What it usually means | What to do |
| --- | --- | --- |
| same name, other address | The cinema moved, or a source holds a postal or operator address. | Accept it if you're sure that it's the same venue. |
| same address, other name | Another cinema in the same building, or a renamed one. | Accept it if the cinema was renamed. |
| number in use | Another theater of the customer already has the number. | matchduck asks again when you accept. Click **Accept anyway** for a real duplicate. |
| number disputed | The sources disagree about the number. | Look the number up under **Differences** on the **Reference** page first. |

### Review in Focus mode

To decide the open theaters one at a time with the keyboard, click **Focus
mode** on the **Review** tab. Focus mode shows one theater with its
candidates, says why the theater needs a person, and marks in orange what
differs from the theater. After each decision, it moves on to the next
theater.

| Key | What it does |
| --- | --- |
| **1** to **9** | Accepts the candidate with that number. |
| **F** | Moves to the **FFA number** field. **Enter** accepts the number, and **Esc** leaves the field. |
| **N** | Leaves the theater without a number. |
| **Y** | Accepts the number that the assistant suggests, or confirms the assistant's decision. |
| **D** | Opens the details. |
| **S** | Copies the theater's name and town, to look the cinema up on the web. |
| **C** | Copies a line that names the theater, to give to Claude. |
| **Left arrow** | Goes back to the previous theater. |
| **Right arrow** | Skips the theater. A skipped theater stays open. |
| **Enter** | Accepts a number that another theater already has, after matchduck asks. |
| **Esc** | Exits Focus mode. |

To give the theater a number that isn't among the candidates, press **F**,
enter the number, and then press **Enter**.

After a decision, **Undo** shows at the bottom for a few seconds. To change an
earlier decision, go back to the theater, and click **Undo**.

Focus mode steps through the theaters that still need a person: the undecided
ones, and the ones that only the assistant decided. The top of the window
shows how far you are. You can exit at any time; when you open Focus mode
again, it starts with the first theater that is still open.

### Export the script

1. In the **Export** card on the **Fill** page, check the target under
   **Target table**. The defaults are `dbo.Theater`, `TheaterID`, and `FFANr`.
   To change them, click **Target table**.
1. Optional: To read the script first, click **Preview script**.
1. Click **Export**, and select a folder.

matchduck writes the following five files:

- `CUSTOMER_ffa_fill_DATE.sql`: the fill script.
- `CUSTOMER_ffa_fill_DATE_undo.sql`: the undo script.
- `CUSTOMER_ffa_fill_DATE_report.csv`: a report of every theater, with `;` as
  the separator, for Excel.
- `CUSTOMER_ffa_fill_DATE_conflicts.csv`: the theaters whose own number
  differs from the reference, with the reference's cinema and any assessment,
  in the same format. It has only a header row when there are none. The view
  `matchduck_fill_conflicts` holds the same list.
- `CUSTOMER_ffa_fill_DATE_decisions.json`: the decisions file. It holds your
  decisions and assessments, each with its time and the theater it was made
  about, and every number that the script sets. With it, you or a coordinator
  can bring the decisions back on any PC. For more information, see
  [Work as a team](#work-as-a-team).

### Run the script

Run the fill script on a test copy of the customer's database first, for
example in SQL Server Management Studio. When the result looks right, run it on
the customer's database.

The script runs in one transaction and ends with a result row of three
values:

- `filled`: the theaters that got a number.
- `skipped`: the theaters that the script left alone, because they got a
  number since the dump, or because another theater has the number by now.
- `expected`: the number of theaters that the script was written for.

If `skipped` is higher than you expect, the database has changed since the
dump. Import a new dump, and on the **Fill** page click **Run again**. If the
new tables have other names, click **More actions** (the **…** button) >
**Change tables** first. Your decisions are kept.

To take the numbers back, run the undo script. It sets a theater back to `0`
while it still holds the number that the fill script wrote.

## Work as a team

A coordinator builds the reference once and hands out the customers. Each ops
user fills the customers they got on their own PC and sends the result back.
Three files travel between them:

| File | What it holds | Made by | Opened by |
| --- | --- | --- | --- |
| Reference file (`.matchduck`) | The tables of the reference sources, their definitions, and the settled differences | The coordinator, once | Everyone |
| Customer package (`.matchduck`) | One customer's tables, its fill, and the decisions made so far | The coordinator, for each customer | The ops user who fills that customer |
| Decisions file (`.json`) | One customer's decisions and assessments, and the numbers that the script sets | Every export | The coordinator, and the ops user after a failure |

You don't need to open matchduck's data folder: the app opens and saves each
file for you.

### Open a file

You open all three files the same way:

1. Click **matchduck** above the page to go to the start page.
1. In the **Team files** card, click **Open a file**, and select the file. You
   can also drop the file on the window.
1. Read the dialog. It shows what the file brings and what it changes. Nothing
   changes until you click one of its buttons:
   - Reference file: **Replace the reference**. The **Reference** page opens.
   - Customer package: **Open**. matchduck runs the fill, and the **Fill** page
     opens with the customer selected.
   - Decisions file: **Load**. The **Fill** page opens with the customer
     selected.

After a file is opened, a report on the page lists the warnings, the entries
that weren't added and why, and for a decisions file, the numbers of the script
that differ from the file. The report stays until you dismiss it.

When you open a decisions file and some of its decisions differ from yours,
the dialog offers two buttons instead of **Load**:

- **Load, the file wins**: the file's decision replaces yours.
- **Load, keep mine**: the file's decisions are added only for theaters that
  you haven't decided.

Either way, matchduck skips the entries whose theater has changed since the
file was saved, and the entries that it would refuse now.

### As the coordinator

To build and send the reference, follow these steps:

1. Import the sources and add them on the **Reference** page, as described in
   [Add the reference sources](#add-the-reference-sources). Settle the
   differences that you can.
1. On the **Reference** page, click **Save reference file**, and select a
   folder.

   matchduck saves `matchduck_reference_DATE.matchduck` there.

1. Send the file to every ops user.

Send the reference file again only when the reference changes. Everyone who
opens it fills against the same numbers with the same rules.

To prepare a customer, follow these steps:

1. Import the customer's dump and run the fill, as described in
   [Run the fill](#run-the-fill).
1. Optional: Let Claude decide the review first, as described in
   [Let Claude do the review](../README.md#let-claude-do-the-review). The
   package carries Claude's decisions, and the ops user confirms or replaces
   them.
1. On the **Fill** page, select the customer, and click **Share** > **Create
   package**.
   Select a folder.

   matchduck saves `CUSTOMER_package_DATE.matchduck` there. If the reference
   has changed since the last run, click **Run again** first.

1. Send the package and the reference file to the ops user who fills the
   customer.

Each ops user sends back their export folder. To see a customer's final
numbers on your PC, follow these steps:

1. Open the decisions file `CUSTOMER_ffa_fill_DATE_decisions.json` from the
   export folder, as described in [Open a file](#open-a-file).
1. In the dialog, click **Load, the file wins**, or **Load** if no decision
   differs.

   The **Fill** page shows the customer with the ops user's decisions. If the
   report lists numbers of the script that differ from the file, your run and
   the ops user's run differ, for example because one of you has an older
   reference.

1. Optional: Export the script yourself, as described in
   [Export the script](#export-the-script).

### As an ops user

1. Open the reference file that you got, and click **Replace the reference**.
1. Open the customer package, and click **Open**.

   If the dialog or the report shows a warning, for example that the counts of
   the run differ from the coordinator's, tell the coordinator before you go
   on. If you already have the customer with decisions, the package keeps
   them and adds its own only for theaters that you haven't decided.

1. Review the open theaters, as described in
   [Review the open theaters](#review-the-open-theaters).
1. Export the script, as described in [Export the script](#export-the-script).
1. Send the whole export folder to the coordinator.

To save your decisions without exporting, for example before you change many
of them, click **Share** > **Save decisions** on the customer card of the
**Fill** page.

### Set a backup folder

matchduck backs up your decisions and the reference every 10 minutes of work.
It keeps the newest 50 backups and one for each older day. To keep a second
copy of every backup, for example on a network share, follow these steps:

1. On the start page, in the **Database** card, next to **Second backup
   folder**, click **Choose**.
1. Select the folder.

To stop the second copy, click **Remove**. If a backup fails, the **Database**
card says why.

### Restore a backup

If matchduck can't read your decisions or the reference, every page shows a
banner with the error. Click **Restore the newest backup**. matchduck puts the
backup back, keeps the broken file, and shows your decisions again. You lose at
most the last 10 minutes of work.

To go back to an earlier backup, for example after a wrong click, follow these
steps:

1. On the start page, in the **Database** card, click **Backups**.
1. Next to the backup that you want, click **Restore**.
1. Check the time and the counts, and then click **Restore**.

A backup of the decisions holds every customer, so restoring it puts back the
decisions of all customers as they were at that time.

### If something goes wrong

- **matchduck can't read your decisions or the reference.** Click **Restore
  the newest backup** in the banner. If there is no backup, quit matchduck,
  move the file that the banner names out of the data folder, and start
  matchduck again. On Windows, the data folder is `%APPDATA%\dev.matchduck.app`.
- **You have a new PC, or lost the data folder.** Install matchduck, and set
  your backup folder.
- **You opened the wrong package**, for example another customer's or an old
  one. Ask the coordinator for the right package. To remove the wrong
  customer, select it on the **Fill** page, and click **More actions** (the
  **…** button) > **Remove customer**.

In each case, finish with these steps:

1. Open the reference file.
1. Open the customer package.
1. Open the decisions file from your last export folder, and click **Load,
   the file wins**, or **Load**. After you restored a backup, click **Load,
   keep mine** instead, so that the decisions you made after that export stay.

## How matchduck gets its result

### The reference

matchduck builds one entry per FFA number across all sources, with the cinema
that the number belongs to. Each number has one of these statuses:

- **Confirmed by two sources**: two or more sources have the number, and they
  agree.
- **From one source**: one source has the number.
- **Disputed**: the sources give the number to different cinemas, one source
  uses it twice, or one cinema has different numbers.

The **Differences** section lists every disagreement. matchduck doesn't correct
anything itself. To fix a difference, correct the source, import it again, and
click **Reload all**.

### Name and address matching

matchduck compares a theater without a number with the reference cinemas in
the same town or postal code. It looks at the name, street, postal code, and
town, and gives each candidate one of three outcomes:

- **Same cinema**: the name and the address agree.
- **Same address, other name**: often another cinema in the same building.
- **Same name, other address**: often a move or a postal address.

A reference cinema that fits none of these isn't a candidate.

### Automatic fills

A theater is filled automatically when exactly one reference cinema is the same
cinema, its number isn't disputed, the number fits the theater, and no other
theater of the customer has or gets that number. Every other theater with a
candidate goes to the review, and a theater without a candidate is listed under
**No match**.

A number fits when it has 4 digits, or 7 digits for an open-air or drive-in
theater. A number of another length is a typo or a hall's number. A 7-digit
number for a theater whose name doesn't say open air, such as `Open Air`, `OA`,
`Freiluft`, `Autokino`, `Sommerkino`, or `Filmnächte`, is often the open-air
event of a regular cinema. Both go to the review.

A theater that has a number keeps it. If its number disagrees with the
reference, the theater is listed under **Differ**, for someone to check in the
customer's database.

A theater that the customer marks as closed is left alone and listed under
**Closed**. matchduck reads the `Geschlossen` flag of a VS dump and the words
`geschlossen`, `geschl.`, and `closed` in the name.

### The self-check

Each run also tests the matcher on the theaters that already have a number. It
treats them as if they had none, applies the same rules, and compares the
result with the real number. The matcher check behind the **i** next to the
customer reports how many it would have set to the number they have, how many to another number, and how
many it would have left open.

Another number doesn't always mean that the matcher is wrong: the customer's
number can be the wrong one. Either way, the two databases disagree about
that cinema, so expect a similar share among the automatic fills.

The customer's dump can be a reference source too. Its rows are never evidence
for its own theaters, and in this test they don't make a number count as
disputed. Otherwise every disagreement with the customer would be left open
and none would show up as another number.

### The script

Each `UPDATE` in the fill script changes a theater while its `FFANr` is still
`0` or empty and no other theater has the number. This check is part of every
statement, so the script doesn't overwrite a number, even if the database
changed after the dump. The duplicate check has one exception: a number that
you accepted with **Accept anyway**. The script allows that one duplicate and
stops any further one. The undo script and the report come with every export.

### More sources

Each source that you add makes the reference bigger, for example another
customer's VS database or a list of open-air venues. When you fill a customer
whose `Theater` table is also a reference source, matchduck leaves out the rows
of that table, so a theater isn't evidence for itself.

To have an assistant work through the review over MCP, see
[Let Claude do the review](../README.md#let-claude-do-the-review) in the
README.
