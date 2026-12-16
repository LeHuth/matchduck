# Task 12: Check the reference stamp on Windows

Read [README.md](README.md) first, above all the rules for every task. This
task runs on a Windows PC and changes no code.

## Goal

Find out whether a `.matchduck` file that the coordinator's Linux build wrote
opens on Windows with the same reference stamp. It's the first open question
of [the decision](../decisions/data-in-out.md).

Each reference file and customer package stores a stamp of the reference:
the row count and the sum of DuckDB's `hash()` over every row
(`fill::reference_stamp`). On opening, matchduck rebuilds the reference from
the file's tables, computes the stamp again, and warns when the two differ.
Linux to Linux they are equal. Nobody has tried Windows.

## What you need

- This repository on the Windows PC, with `scripts/check-handout.py`.
- Rust with the MSVC toolchain, and Python 3.
- A folder with the reference file `matchduck_reference_DATE.matchduck` and
  at least one customer package `CUSTOMER_package_DATE.matchduck`. They aren't
  in the repository; the person who started you gives you the folder.

Ask the person who started you before the first build: it compiles DuckDB and
takes 20 minutes or more. `.cargo/config.toml` caps it at 4 jobs; don't raise
that.

## Steps

1. In the repository, run the check on the folder:

   ```
   python scripts\check-handout.py FOLDER
   ```

   It builds the dev server, starts it on an empty data folder, and opens the
   reference file and each package, as an ops user does.

1. Read the **Result** section of the output:

   - No `PROBLEM` line that names a `.matchduck` file: the stamps are equal.
     The check passed. `No installer in the folder` isn't about the stamp;
     ignore it.
   - `The reference built here from the file's tables and definitions differs
     from the coordinator's (stamp A here, B in the file)`: the stamps differ.
     Go on with the next section.
   - `This run read another reference than the package's run` or `Counts in
     the package / here`: the fill differs. Go on with the next section too.
   - Anything else, such as a refused file or a failed build: report it as it
     is printed. Don't work around it.

## If the stamps differ

Find out whether the rows differ or only the hash. Start the dev server on
the data folder that the check left, and run two queries:

```powershell
target\debug\dev-server.exe --port 8823 --data target\check-handout\data-check
```

In a second terminal:

```powershell
function Query($sql) {
  Invoke-RestMethod -Method Post -Uri http://127.0.0.1:8823/api/query `
    -ContentType 'application/json' -Body (@{ sql = $sql } | ConvertTo-Json) |
    ConvertTo-Json -Depth 5
}
Query "SELECT count(*) AS reference_rows, md5(string_agg(concat_ws('|', r.source, r.source_id, r.ffa_nr, r.name, r.street, r.postal_code, r.city, coalesce(n.status, 'single')), chr(10) ORDER BY r.source, r.source_id, r.ffa_nr, r.name, r.street, r.postal_code, r.city)) AS content FROM matchduck_reference AS r LEFT JOIN matchduck_reference_numbers AS n ON n.ffa_nr = r.ffa_nr"
Query "SELECT CAST(hash('matchduck', 1361) AS VARCHAR) AS hashed"
```

The Linux build gives these values with DuckDB v2.0.1:

| Query | Linux value | Holds for |
| --- | --- | --- |
| `reference_rows`, `content` | `4178`, `736e54477882a6201d83bd5efd09bb4b` | `matchduck_reference_2026-12-14.matchduck` only |
| `hashed` | `8998357273803388894` | any file |

- `content` is equal and `hashed` differs: the rows are the same, and
  DuckDB's `hash()` differs on Windows. The fix is a stamp that matchduck
  computes itself. Don't build it; report it.
- `content` differs: the reference that Windows builds from the same tables
  differs. Report `reference_rows` and both values.

Stop the dev server when you're done.

## Report

- The Windows version, and the DuckDB version from
  `POST /api/status` (`duckdbVersion`) if you ran the queries.
- The **Result** section as printed.
- For a difference: both stamps from the warning, and the results of the two
  queries.

## Out of scope

Fixing a difference, testing the installer, and the Tauri app's window.
