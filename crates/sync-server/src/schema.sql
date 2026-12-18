CREATE TABLE imports (report TEXT NOT NULL);
CREATE TABLE cinemas (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    uuid TEXT UNIQUE NOT NULL,
    reference_ffa INTEGER UNIQUE
);
CREATE TABLE match_groups (
    group_id INTEGER PRIMARY KEY,
    state TEXT NOT NULL,
    cinema_uuid TEXT REFERENCES cinemas(uuid)
);
CREATE TABLE records (
    group_id INTEGER NOT NULL REFERENCES match_groups(group_id),
    customer TEXT COLLATE NOCASE,
    theater_id TEXT,
    ffa INTEGER,
    origin TEXT NOT NULL,
    status TEXT NOT NULL,
    evidence TEXT NOT NULL,
    UNIQUE(customer, theater_id)
);
CREATE INDEX group_records ON records(group_id);
CREATE VIEW summary AS
    SELECT state,count(DISTINCT group_id) AS groups_count,count(customer) AS customer_records
    FROM records JOIN match_groups USING(group_id) GROUP BY state;
CREATE VIEW directory AS
    SELECT printf('MD-%06d',c.id) AS display_id,c.uuid,c.reference_ffa,r.*
    FROM cinemas c JOIN match_groups g ON c.uuid=g.cinema_uuid JOIN records r USING(group_id);
CREATE VIEW shared_cinemas AS
    SELECT uuid FROM directory GROUP BY uuid HAVING count(DISTINCT customer)>1;
-- Never infer a new number from another automatic fill.
CREATE VIEW suggestions AS
    SELECT DISTINCT a.display_id,a.customer,a.theater_id,b.ffa
    FROM directory a JOIN directory b USING(uuid)
    WHERE a.customer IS NOT NULL AND a.ffa IS NULL AND b.customer<>a.customer
      AND b.origin IN ('customer','manual') AND b.ffa IS NOT NULL
      AND NOT EXISTS (SELECT 1 FROM records x WHERE x.customer=a.customer AND x.ffa=b.ffa);
