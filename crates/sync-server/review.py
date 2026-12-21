"""Export a readable, semicolon-separated review sheet from a pilot database."""
import csv
import sqlite3
import sys
from pathlib import Path

QUERY = """
SELECT s.display_id, s.ffa AS proposed_ffa,
       a.customer, a.theater_id,
       json_extract(a.evidence,'$.name') AS name,
       json_extract(a.evidence,'$.street') AS street,
       json_extract(a.evidence,'$.postal_code') AS postal_code,
       json_extract(a.evidence,'$.city') AS city,
       json_extract(b.evidence,'$.source') AS reference_source, json_extract(b.evidence,'$.source_id') AS source_id,
       b.origin AS source_origin,
       json_extract(b.evidence,'$.name') AS source_name,
       json_extract(b.evidence,'$.street') AS source_street,
       json_extract(b.evidence,'$.postal_code') AS source_postal_code,
       json_extract(b.evidence,'$.city') AS source_city
FROM suggestions s
JOIN directory a ON a.customer=s.customer AND a.theater_id=s.theater_id
JOIN directory b ON b.uuid=a.uuid AND b.customer IS NULL AND b.ffa=s.ffa
WHERE b.origin='reference'
ORDER BY s.display_id,b.customer
"""


def spreadsheet_cell(value):
    if isinstance(value, str) and value.lstrip().startswith(("=", "+", "-", "@")):
        return "'" + value
    return value


if __name__ == "__main__":
    database, output = sys.argv[1:]
    db = sqlite3.connect(Path(database).resolve().as_uri() + "?mode=ro", uri=True)
    rows = db.execute(QUERY)
    with open(output, "x", encoding="utf-8-sig", newline="") as stream:
        writer = csv.writer(stream, delimiter=";")
        writer.writerow(column[0] for column in rows.description)
        writer.writerows(map(spreadsheet_cell, row) for row in rows)
