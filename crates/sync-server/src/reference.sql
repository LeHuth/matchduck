-- Derive authority from current membership, including after split and undo.
CREATE INDEX IF NOT EXISTS reference_numbers ON records(ffa,group_id) WHERE customer IS NULL;
CREATE INDEX IF NOT EXISTS customer_numbers ON records(customer,ffa);
CREATE INDEX IF NOT EXISTS linked_groups ON match_groups(cinema_uuid);
DROP VIEW suggestions;
CREATE TABLE reference_choices(uuid TEXT PRIMARY KEY REFERENCES cinemas(uuid), evidence TEXT NOT NULL, ffa INTEGER UNIQUE NOT NULL);
CREATE VIEW reference_evidence AS
 SELECT r.group_id, CASE WHEN count(DISTINCT r.ffa)=1
   AND min(r.status IN ('single','confirmed'))=1
   AND min(r.ffa BETWEEN 1000 AND 9999 OR r.ffa BETWEEN 1000000 AND 9999999)=1
   AND max(EXISTS(SELECT 1 FROM records x WHERE x.customer IS NULL
       AND x.ffa=r.ffa AND x.group_id<>r.group_id))=0
   THEN min(r.ffa) END AS automatic,
   json_group_array(json_array(r.ffa,r.status,r.evidence)) AS signature
 FROM records r WHERE r.customer IS NULL AND r.ffa IS NOT NULL GROUP BY r.group_id;
CREATE VIEW reference_state AS
 SELECT e.group_id, coalesce(e.automatic,c.ffa) AS approved
 FROM reference_evidence e JOIN match_groups g USING(group_id)
 LEFT JOIN reference_choices c ON c.uuid=g.cinema_uuid AND c.evidence=e.signature
 AND NOT EXISTS(SELECT 1 FROM records x WHERE x.customer IS NULL AND x.ffa=c.ffa AND x.group_id<>e.group_id);
CREATE VIEW suggestions AS
 SELECT a.display_id,a.customer,a.theater_id,s.approved AS ffa
 FROM directory a JOIN reference_state s USING(group_id)
 WHERE a.customer IS NOT NULL AND a.ffa IS NULL AND s.approved IS NOT NULL
 AND a.status NOT IN ('closed','hasNumber','differs')
 AND NOT EXISTS (SELECT 1 FROM records x WHERE x.customer=a.customer AND x.ffa=s.approved);
PRAGMA user_version=2;
