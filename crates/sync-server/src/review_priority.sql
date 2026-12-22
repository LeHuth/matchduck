-- Estimate the number of cross-customer fills a review might unlock.
-- This query ranks work only. It never authorizes a suggestion.
SELECT r.group_id, count(*) AS targets
FROM records r
JOIN match_groups g USING(group_id)
JOIN reference_state s USING(group_id)
WHERE g.cinema_uuid IS NULL AND (s.approved IS NOT NULL OR g.state='conflicting numbers')
  AND r.customer IS NOT NULL AND r.ffa IS NULL
  AND r.status NOT IN ('closed','hasNumber','differs')
  AND coalesce(r.evidence->>'decision','') <> 'reject'
  AND EXISTS (SELECT 1 FROM records b WHERE b.group_id=r.group_id AND b.customer<>r.customer)
  AND NOT EXISTS (SELECT 1 FROM records x WHERE x.customer=r.customer AND x.ffa=s.approved)
GROUP BY r.group_id
