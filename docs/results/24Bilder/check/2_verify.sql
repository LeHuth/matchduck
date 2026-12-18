-- State of dbo.Theater against the dump and the fills of the run. Run with -d VS24Bilder_matchduck_test; 1_setup_test_db.sql lists what to expect when.
SET NOCOUNT ON;
SELECT
  (SELECT COUNT(*) FROM dbo.Theater t JOIN dbo.matchduck_dump d ON d.TheaterID = t.TheaterID LEFT JOIN dbo.matchduck_expected e ON e.TheaterID = t.TheaterID WHERE t.FFANr <> d.FFANr) AS changed_rows,
  (SELECT COUNT(*) FROM dbo.Theater t JOIN dbo.matchduck_dump d ON d.TheaterID = t.TheaterID LEFT JOIN dbo.matchduck_expected e ON e.TheaterID = t.TheaterID WHERE t.FFANr = e.FFANr) AS fills_present,
  (SELECT COUNT(*) FROM dbo.Theater t JOIN dbo.matchduck_dump d ON d.TheaterID = t.TheaterID LEFT JOIN dbo.matchduck_expected e ON e.TheaterID = t.TheaterID WHERE t.FFANr <> e.FFANr) AS fills_missing,
  (SELECT COUNT(*) FROM dbo.Theater t JOIN dbo.matchduck_dump d ON d.TheaterID = t.TheaterID LEFT JOIN dbo.matchduck_expected e ON e.TheaterID = t.TheaterID WHERE d.FFANr <> 0 AND t.FFANr <> d.FFANr) AS existing_number_changed_must_be_0,
  (SELECT COUNT(*) FROM dbo.Theater t JOIN dbo.matchduck_dump d ON d.TheaterID = t.TheaterID LEFT JOIN dbo.matchduck_expected e ON e.TheaterID = t.TheaterID WHERE t.FFANr <> d.FFANr AND (e.TheaterID IS NULL OR e.FFANr <> t.FFANr)) AS unexpected_change_must_be_0,
  (SELECT COUNT(*) FROM (SELECT t.FFANr FROM dbo.Theater t WHERE t.FFANr > 0 GROUP BY t.FFANr
     HAVING COUNT(*) > (SELECT COUNT(*) FROM dbo.matchduck_dump d WHERE d.FFANr = t.FFANr) AND COUNT(*) > 1) x) AS numbers_shared_more_than_before,  -- 124 after the samecinema script
  (SELECT COUNT(*) FROM dbo.Theater_Backup) AS backup_rows,
  (SELECT CASE WHEN LetzteChangeUID IS NULL THEN 0 ELSE 1 END FROM dbo.Loeschzeit WHERE Tabelle = 'Theater') AS change_marker_set;

-- Changes the run doesn't explain (should be empty).
SELECT t.TheaterID, t.Theater, d.FFANr AS in_dump, t.FFANr AS now, e.FFANr AS expected FROM dbo.Theater t JOIN dbo.matchduck_dump d ON d.TheaterID = t.TheaterID LEFT JOIN dbo.matchduck_expected e ON e.TheaterID = t.TheaterID
 WHERE t.FFANr <> d.FFANr AND (e.TheaterID IS NULL OR e.FFANr <> t.FFANr);

-- Fills that aren't there, with who holds the number (empty after the samecinema script; all 370 before it and after the undo).
SELECT t.TheaterID, t.Theater, e.FFANr AS expected, e.origin, h.TheaterID AS held_by, h.Theater AS holder FROM dbo.Theater t JOIN dbo.matchduck_dump d ON d.TheaterID = t.TheaterID LEFT JOIN dbo.matchduck_expected e ON e.TheaterID = t.TheaterID
  LEFT JOIN dbo.Theater h ON h.FFANr = e.FFANr AND h.TheaterID <> t.TheaterID
 WHERE t.FFANr <> e.FFANr ORDER BY t.TheaterID;
