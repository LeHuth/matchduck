# matchduck user guide

In the VS distribution software, each customer has its own SQL Server
database, and the `FFANr` column of its `Theater` table is `0` for many
theaters. matchduck fills in those missing FFA numbers. It compares the
theaters by name and address with the FFA numbers that you already have, and
writes a T-SQL script that sets the numbers it found.

This guide takes you from an empty app to an exported script, and then
explains how matchduck gets its result.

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

1. In the sidebar, click **Fill**, and then click **Add customer**.
1. In the **Table** list, select the customer's `Theater` table. Check the
   **Customer** name, and then click **Run**.

   The counts show how many theaters have a number, were filled
   automatically, wait for review, have no match, or differ from the
   reference.

1. Read the sentence under the counts. It says how many of the theaters that
   already have a number the matcher would have set to another number. If there
   are any, click **See them under Differ.** and look at those theaters before
   you trust the automatic fills.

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

### Export the script

1. In the **Export** card on the **Fill** page, check the target under
   **Target table**. The defaults are `dbo.Theater`, `TheaterID`, and `FFANr`.
   To change them, click **Target table**.
1. Optional: To read the script first, click **Preview script**.
1. Click **Export**, and select a folder.

matchduck writes the following four files:

- `CUSTOMER_ffa_fill_DATE.sql`: the fill script.
- `CUSTOMER_ffa_fill_DATE_undo.sql`: the undo script.
- `CUSTOMER_ffa_fill_DATE_report.csv`: a report of every theater, with `;` as
  the separator, for Excel.
- `CUSTOMER_ffa_fill_DATE_conflicts.csv`: the theaters whose own number
  differs from the reference, with the reference's cinema and any assessment,
  in the same format. It has only a header row when there are none. The view
  `matchduck_fill_conflicts` holds the same list.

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
new tables have other names, click **Change the tables** (the pencil icon)
first. Your decisions are kept.

To take the numbers back, run the undo script. It sets a theater back to `0`
while it still holds the number that the fill script wrote.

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
result with the real number. The sentence under the counts reports how many it
would have set to the number they have, how many to another number, and how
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
