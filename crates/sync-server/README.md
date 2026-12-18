# Matchduck directory pilot

Run from the workspace root with a new output path and trusted local packages.
The importer opens each customer in a temporary Matchduck session with the same
reference. Supply one package per customer and optionally one decisions JSON
per customer in any order after the reference. JSON entries supplement package
decisions. Conflicting saved decisions stop the import. The output contains
customer data and notes, so keep it in a private directory.

```sh
cargo run -p matchduck-sync -- pilot.sqlite reference.matchduck a.matchduck b.matchduck a_decisions.json
python3 crates/sync-server/review.py pilot.sqlite review.csv
```

This command initializes a new database once. It refuses to overwrite an existing
file. UUIDs and MD display numbers belong to that database. Creating another
database generates new UUIDs. Keep the original database for future updates.
The optional CSV export uses Python 3 and SQLite with JSON support.

## Reading the results

- `imports` preserves package reports, decision snapshots and warnings. Review
  reference version warnings before using results.
- `records` holds each source record with its evidence. Original customer numbers,
  manual fills, assistant fills and automatic results have separate origins.
- `match_groups` groups records connected by equal FFA or a same-venue match
  from address-match. A group can contain several venues through indirect
  matches. A conflict count measures groups requiring investigation.
- Automatic links in `directory` require pairwise venue agreement and at most
  one row per customer. Restricted evidence such as a changed decision result,
  closed theater, rejection, unconfirmed assistant fill or disputed reference
  holds the entire group for review. A lone customer record stays unlinked.
  Only reference-backed identities receive a reference FFA.
- `shared_cinemas` lists UUIDs linked to multiple customers.
- `suggestions` lists missing numbers supported by another customer's existing
  number or manual result. These are review candidates only. Check the original
  customer's eligibility rules before accepting any number in Matchduck.

To inspect conflicting evidence in SQLite, run

```sql
SELECT group_id, customer, theater_id, json_extract(evidence,'$.name') AS name,
       ffa, origin, status
FROM records JOIN match_groups USING(group_id)
WHERE state='conflicting numbers'
ORDER BY group_id, customer, theater_id;
```

## Review and correct identities

Use a private working copy outside the Cargo target directory for persistent work.
Opening a version-zero pilot database migrates its schema in place. Keep a backup
with the server stopped.

```sh
cargo run -p matchduck-sync -- admin pilot.sqlite 8788
```

Open [local administration](http://127.0.0.1:8788/). This is a single-user
tool on a trusted workstation. Local processes can access it without a password.
Keep it on loopback. Stop the process with Ctrl+C before refreshing data.

- In **Review**, select records in one group and choose **Create identity**.
  Each selected record must belong to a different customer or be a reference
  row. Check the addresses and numbers first.
- In **Directory**, split selected records into a new identity, unlink customer
  records, or compare and merge two identities. A merge keeps the target UUID.
  Conflicting numbers and duplicate customers block a merge.
- **Activity** shows the last 100 operations. Undo the latest correction before
  the next import. History uses record row IDs, so avoid external SQLite edits
  and VACUUM between changes and undo.
- **Suggestions** are for review in Matchduck. No action on this page changes
  customer packages, decision files or desktop Fill results.

## Refresh an existing database

```sh
cargo run -p matchduck-sync -- update pilot.sqlite reference.matchduck a.matchduck b.matchduck a_decisions.json
```

Supply a complete snapshot including all existing customers, the current
reference and any supplementary decisions still in use. The importer reruns
the matcher, archives previous evidence in `record_history`, preserves compatible
UUIDs and display numbers, and holds ambiguous links for review. A missing
customer or changed or removed manually corrected record stops the refresh.
Manual memberships remain fixed. Newly matching records can require manual
reconciliation. A failed refresh rolls back its record changes.

The CLI imports packages and decision JSON. CSV input, desktop synchronization
and LAN discovery are outside this local administration tool.
