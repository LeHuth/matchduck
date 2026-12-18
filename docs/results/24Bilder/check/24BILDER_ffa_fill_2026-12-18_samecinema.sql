-- matchduck: FFA numbers for 24BILDER, written 2026-12-18 11:04 UTC
-- TEST VARIANT, made by hand from the app's script, not app output: a number that the review accepted for several records
-- of one cinema goes to all of them. Those UPDATEs set SelDum as well, which makes TRG_Theater_Update return before its
-- duplicate check; a second UPDATE that changes nothing then runs the trigger, so the backup row and the change marker are written.
-- Theater table of the dump: vs24bilder_dbo_Theater_2026_12_11_122437_24bilder (4,166 theaters), fill run of 2026-12-18 11:03 UTC
-- Sets FFANr on 370 theaters that have none: 170 matched automatically, 197 accepted in the review, 3 accepted by the assistant and not yet confirmed by a person.
-- Not changed: 1,375 theaters that have a number, 135 that differ from the reference (listed at the end),
-- 129 open in the review, 106 rejected, 1,427 without a match.
-- Left alone as closed: 624 theaters.
-- No statement changes a row whose FFANr is not 0.
SET XACT_ABORT ON;
SET NOCOUNT ON;
BEGIN TRANSACTION;
DECLARE @filled int, @skipped int, @rows int;
SET @filled = 0;
SET @skipped = 0;

-- 32 Universum, Grosse Str. 38, 49565 Bramsche  <-  SHARC 440: Universum Filmtheater Kino Umbau, Georgstr.2 (Eingang Heinrichstr.), Bramsche (accepted in the review)
UPDATE [dbo].[Theater] SET [FFANr] = 1148
 WHERE [TheaterID] = 32 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1148);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 38 Loe Studio, Hülsstr. 23, 45772 Marl-Hüls  <-  TOBIS 4083: Loe Studios, Hülsstraße 23, 45772 Marl (accepted in the review)
-- Theater 4657 has 1624 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 1624, [SelDum] = [SelDum]
 WHERE [TheaterID] = 38 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1624 AND [TheaterID] NOT IN (4657));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 38;

-- 77 Emscenter, Hauptkanal rechts 27, 26871 Papenburg  <-  SHARC 60: Kino Papenburg, Hauptkanal rechts 27, Papenburg (accepted in the review)
-- Theater 4045 has 4144 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 4144, [SelDum] = [SelDum]
 WHERE [TheaterID] = 77 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 4144 AND [TheaterID] NOT IN (4045));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 77;

-- 83 Binchen - Kommunales Kino Eutin, Albert-Mahlstedt-Str. 2, 23701 Eutin  <-  FILMAGENTIN 1511: Binchen - Kommunales Kino Eutin, Albert -Mahlstedt-Str. 2, 23701 Eutin (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1019
 WHERE [TheaterID] = 83 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1019);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 103 Phönix Kurlichtspiele, Hauptstr. 4, 31542 Bad Nenndorf  <-  SHARC 3051: PHÖNIX Kurlichtspiele, Hauptstraße 4 - 0177-8025993, Bad Nenndorf (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1141
 WHERE [TheaterID] = 103 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1141);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 122 Kino Lumiere, Geismar Landstr. 19, 37083 Göttingen  <-  SHARC 1716: Kino Lumiere, Geismar Landstraße 19, Göttingen (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1196
 WHERE [TheaterID] = 122 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1196);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 148 Schiller-Lichtspiele, Lange Str. 20, 34346 Hann.-Münden  <-  FILMAGENTIN 6516: Schiller-Lichtspiele 2, Lange Str. 47, 34346 Hann.Münden (accepted in the review)
-- Theater 5074 gets it in this script. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 1209, [SelDum] = [SelDum]
 WHERE [TheaterID] = 148 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1209 AND [TheaterID] NOT IN (5074));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 148;

-- 189 Filmtheater, Adolfstr. 120, 65307 Bad Schwalbach  <-  TOBIS 189: Bambi und Camera, Adolfstr. 120, 65307 Bad Schwalbach (accepted in the review)
-- Theater 188 has 1773 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 1773, [SelDum] = [SelDum]
 WHERE [TheaterID] = 189 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1773 AND [TheaterID] NOT IN (188));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 189;

-- 203 Kur Lichtspiele, Kirchstr.5, 49214 Bad Rothenfelde  <-  SHARC 2514: Kur-Lichtspiele Bad Rothenfelde, Kirchstraße 5, Bad Rothenfelde (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1143
 WHERE [TheaterID] = 203 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1143);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 206 Kur, Königsseerstr. 1, 83471 Berchtesgaden  <-  SHARC 2003: Kino im Kongresshaus ( Kurkino), An der Achen 3, Berchtesgaden - Schönau/Königssee (accepted in the review)
UPDATE [dbo].[Theater] SET [FFANr] = 2378
 WHERE [TheaterID] = 206 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 2378);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 219 Kino-Center, Jahnstr. 60, 95100 Selb  <-  TOBIS 219: Spectrum, Jahnstr. 60, 95100 Selb (accepted in the review)
-- Theater 4724 has 2657 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 2657, [SelDum] = [SelDum]
 WHERE [TheaterID] = 219 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 2657 AND [TheaterID] NOT IN (4724));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 219;

-- 284 Traumpalast, Waldseer Str. 3, 88400 Biberach  <-  TOBIS 284: Cineplex Biberach, Waldseer Str. 3, 88400 Biberach (accepted in the review)
-- Theater 5223 has 2045 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 2045, [SelDum] = [SelDum]
 WHERE [TheaterID] = 284 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 2045 AND [TheaterID] NOT IN (5223));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 284;

-- 301 Paradies Lichtspiele, Bahnhofstr. 76, 74321 Bietigheim  <-  FILMAGENTIN 6421: Olympia- und Paradies-Lichtspiele, Steigstr. 1, 74321 Bietigheim-Bissingen (accepted in the review)
-- Theater 300 has 2049 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 2049, [SelDum] = [SelDum]
 WHERE [TheaterID] = 301 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 2049 AND [TheaterID] NOT IN (300));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 301;

-- 328 Filmtheater, Härterichstr. 2, 97980 Bad Mergentheim  <-  FILMAGENTIN 974: Casablanca/Cinestar (GESCHLOSSEN), Härterichstr. 2, 97980 Bad Mergentheim (accepted in the review)
UPDATE [dbo].[Theater] SET [FFANr] = 2036
 WHERE [TheaterID] = 328 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 2036);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 353 Wohnstift Augustinum, Am Augustinerberg 1, 86911 Diessen  <-  FILMAGENTIN 3158: Augustinum - Kino im Stiftstheater, Am Augustinerberg 1, 86911 Diessen/Ammersee (accepted in the review)
UPDATE [dbo].[Theater] SET [FFANr] = 3569
 WHERE [TheaterID] = 353 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 3569);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 382 Lichtblick, Süderstr. 22-24, 25746 Heide/Holstein  <-  SHARC 539: Lichtblick, Süderstraße 22-24, Heide / Holstein (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1030
 WHERE [TheaterID] = 382 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1030);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 386 Lichtblick, Triihuk 19, 25946 Norddorf/Amrum  <-  FILMAGENTIN 2427: Kino-LichtBlick, Triihuk 1, 25946 Norddorf/Amrum (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1069
 WHERE [TheaterID] = 386 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1069);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 393 Filmtheater am Sandwall, Am Sandwall 40, 25938 Wyk auf Föhr  <-  SHARC 205: Filmtheater am Sandwall (Kurhaus), Sandwall 40, Wyk/Föhr (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1096
 WHERE [TheaterID] = 393 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1096);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 400 Cinema - Die Linse e.V., Warendorfer Str. 45-47, 48145 Münster  <-  SHARC 1241: Cinema Filmtheater / Kurbelkiste /Linse/Open Air, Warendorfer Straße 45- 47, Münster (accepted in the review)
-- Theater 465 has 1658 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 1658, [SelDum] = [SelDum]
 WHERE [TheaterID] = 400 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1658 AND [TheaterID] NOT IN (465));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 400;

-- 454 Kinocenter, Bahnhofstr. 32, 31655 Stadthagen  <-  FILMAGENTIN 2837: Kinocenter Stadthagen, Bahnhofstr. 32, 31655 Stadthagen (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1309
 WHERE [TheaterID] = 454 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1309);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 456 Der Tu-Film, Arcisstr. 21, 80333 München  <-  SHARC 1372: der tu film - Filmclub an der Technischen Universität München e.V., Arcisstraße 21, München (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 2516
 WHERE [TheaterID] = 456 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 2516);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 460 Kurbel, Obere Münsterstr. 4, 44575 Castrop-Rauxel  <-  FILMAGENTIN 1284: Die Kurbel, Obere Münsterstr. 4, 44575 Castrop-Rauxel (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1432
 WHERE [TheaterID] = 460 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1432);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 607 Open-Air Mond + Sterne, Westendstr. 300, 81377 München  <-  openair 1003228: Kino, Mond & Sterne, Seebühne im Westpark, 81377 München (accepted by the assistant: Open-air theater 'Open-Air Mond + Sterne' at Westendstr. 300 (Westpark, 81377) is the openair list's 'Kino, Mond & Sterne' at the Seebühne im Westpark, 81377 München; same event and park, 7-digit open-air number fits.)
UPDATE [dbo].[Theater] SET [FFANr] = 1003228
 WHERE [TheaterID] = 607 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1003228);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 612 Kino in der Alten Brauerei, Landsberger Str: 57, 82266 Inning  <-  TOBIS 612: Kino in der Alten Brauerei, Landsberger Str: 57, 82266 Inning (accepted in the review)
-- Theater 4158 gets it in this script. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 2249, [SelDum] = [SelDum]
 WHERE [TheaterID] = 612 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 2249 AND [TheaterID] NOT IN (4158));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 612;

-- 629 Kino im Kurhaus, Fischbacherstr. 7, 79859 Schluchsee  <-  TOBIS 629: Kino im Kurhaus, Fischbacherstr. 7, 79859 Schluchsee (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 2221
 WHERE [TheaterID] = 629 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 2221);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 753 Rio, Fürther Str. 61, 90429 Nürnberg  <-  SHARC 2383: Rio Palast, Fürther Straße 61, Nürnberg (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 2578
 WHERE [TheaterID] = 753 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 2578);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 836 Orfeo, Butterstr. 1, 70736 Fellbach  <-  TOBIS 836: Orfeo, Butterstr. 1, 70736 Fellbach (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 2078
 WHERE [TheaterID] = 836 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 2078);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 933 C`est la vie, Am Freiheitsplatz 12, 63450 Hanau  <-  FILMAGENTIN 1790: Central Kino Center (GESCHLOSSEN), Am Freiheitsplatz 12a, 63450 Hanau (accepted in the review)
-- Theaters 932, 2702 have 1840 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 1840, [SelDum] = [SelDum]
 WHERE [TheaterID] = 933 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1840 AND [TheaterID] NOT IN (932, 2702));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 933;

-- 1024 Fth.Corso St.Vith, Bahnhofstr. 14, B4780 St.Vith (Belgien)  <-  SHARC 997: Kino Corso St. Vith, Bahnhofstraße 14, St. Vith (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 9331
 WHERE [TheaterID] = 1024 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 9331);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 1044 Kur, Zillenbachstr.22, 87541 Hindelang  <-  FILMAGENTIN 1885: Kur-Filmtheater (GESCHLOSSEN), Zillenbachstr. 22, 87541 Bad Hindelang (accepted in the review)
-- Theater 3883 gets it in this script. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 2457, [SelDum] = [SelDum]
 WHERE [TheaterID] = 1044 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 2457 AND [TheaterID] NOT IN (3883));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 1044;

-- 1224 VHS Cuxhaven, Abendrothstr. 16, 27474 Cuxhaven  <-  SHARC 444: Bali-Kino-Center ( inkl. VHS - Cuxhaven), Holstenstraße 5, Cuxhaven (accepted in the review)
-- Theater 1367 has 1174 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 1174, [SelDum] = [SelDum]
 WHERE [TheaterID] = 1224 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1174 AND [TheaterID] NOT IN (1367));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 1224;

-- 1239 Filmmuseum, St.-Jakobs-Platz 1, 80331 München  <-  SHARC 143: Filmmuseum München, St.-Jakobs-Platz 1, München (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 2560
 WHERE [TheaterID] = 1239 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 2560);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 1242 Griesbräu-Kino, Obstmarkt 37, 82418 Murnau  <-  TOBIS 1242: Kino im Griesbräu, Obstmarkt 37, 82418 Murnau (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 2566
 WHERE [TheaterID] = 1242 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 2566);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 1418 Rex - Palast, Frankfurter Str. 52, 63303 Dreieich  <-  FILMAGENTIN 1385: Rex-Palast, Frankfurter Str. 52, 63303 Dreieich (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1793
 WHERE [TheaterID] = 1418 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1793);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 1440 Herzog-Filmtheater, Herzog-Anger 4, 86529 Schrobenhausen  <-  TOBIS 1440: Herzog-Filmtheater, Herzog-Anger 4, 86529 Schrobenhausen (accepted in the review)
-- Theater 5500 has 2646 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 2646, [SelDum] = [SelDum]
 WHERE [TheaterID] = 1440 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 2646 AND [TheaterID] NOT IN (5500));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 1440;

-- 1458 Filmtheater, Bauerngasse 10, 97421 Schweinfurt  <-  TOBIS 1458: Filmtheater, Bauerngasse 10, 97421 Schweinfurt (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 2652
 WHERE [TheaterID] = 1458 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 2652);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 1545 D´linse, Liebfrauenstr. 58, 88250 Weingarten  <-  SHARC 2142: Kulturzentrum Linse e.V. inkl Autokino, Liebfrauenstraße 58, Weingarten (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 2311
 WHERE [TheaterID] = 1545 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 2311);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 1563 FT Hollywood/Thalia, Kirchgasse 72, 65183 Wiesbaden  <-  FILMAGENTIN 3057: Hollywood / Thalia, Kirchgasse 72, 65183 Wiesbaden (accepted in the review)
-- Theater 1559 has 1908 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 1908, [SelDum] = [SelDum]
 WHERE [TheaterID] = 1563 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1908 AND [TheaterID] NOT IN (1559));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 1563;

-- 1574 Kinocenter, Am Starzenbach 12, 85283 Wolnzach  <-  FILMAGENTIN 3100: Kino Center Wolnzach (GESCHLOSSEN), Am Starzenbach 12, 85283 Wolnzach (accepted in the review)
UPDATE [dbo].[Theater] SET [FFANr] = 2701
 WHERE [TheaterID] = 1574 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 2701);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 1579 Donau, Donaustr. 7, 93086 Wörth/Donau  <-  SHARC 663: Donau-Lichtspiele, Donaustrasse 7, Wörth an der Donau (accepted in the review)
UPDATE [dbo].[Theater] SET [FFANr] = 2703
 WHERE [TheaterID] = 1579 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 2703);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 1672 Kapellenplatz Lichtspiele, Kapellenplatz 14-15, 91541 Rothenburg/ Tauber  <-  SHARC 204: Forum Rothenburg  ehem. Kapellenplatz Lichtspiele / Open Air, Nördlinger Straße 1, Rothenburg ob der Tauber (accepted in the review)
-- Theater 3987 has 4145 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 4145, [SelDum] = [SelDum]
 WHERE [TheaterID] = 1672 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 4145 AND [TheaterID] NOT IN (3987));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 1672;

-- 1721 Universum, Neue Str. 8, 38100 Braunschweig  <-  SHARC 1884: Universum  Filmtheater Braunschweig, Neue Straße 8, Braunschweig (auto)
-- Theater 1893 gets it in this script. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 1156, [SelDum] = [SelDum]
 WHERE [TheaterID] = 1721 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1156 AND [TheaterID] NOT IN (1893));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 1721;

-- 1747 Scala Filmtheater Herr R. Stoffels, Fliederweg 2, B4760 Büllingen (Belgien)  <-  SHARC 848: Kino Scala, Fliederweg 2, Büllingen (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 9020
 WHERE [TheaterID] = 1747 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 9020);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 1846 stop - Zoom Brühler Kino - doppel angelegt, Uhlstr. 3 im Rathaus / Poststelle, 50321 Brühl/RHLD.  <-  SHARC 1776: Zoom, Uhlstraße 3, Brühl (accepted in the review)
-- Theater 4118 has 1430 already; theater 5003 gets it in this script. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 1430, [SelDum] = [SelDum]
 WHERE [TheaterID] = 1846 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1430 AND [TheaterID] NOT IN (4118, 5003));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 1846;

-- 1850 Ferienkino Schloss Dankern, Feriencentrum, 49733 Haren/Ems  <-  FILMAGENTIN 1813: Dankern-Kino, Schloß Dankern, 49733 Haren/Ems (accepted in the review)
-- Theater 4580 gets it in this script. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 1223, [SelDum] = [SelDum]
 WHERE [TheaterID] = 1850 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1223 AND [TheaterID] NOT IN (4580));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 1850;

-- 1892 Kinocenter, Am Alten Stadtgraben 4, 73441 Bopfingen  <-  openair 1000227: Open Air Kino Bopfingen, Im Stadtgarten, 73441 Bopfingen (accepted in the review)
UPDATE [dbo].[Theater] SET [FFANr] = 1000227
 WHERE [TheaterID] = 1892 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1000227);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 1893 Internationales Filmfest Braunschweig e.V., Neue Straße 8, 38100 Braunschweig  <-  SHARC 1884: Universum  Filmtheater Braunschweig, Neue Straße 8, Braunschweig (accepted in the review)
-- Theater 1721 gets it in this script. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 1156, [SelDum] = [SelDum]
 WHERE [TheaterID] = 1893 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1156 AND [TheaterID] NOT IN (1721));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 1893;

-- 1894 Mobiles Kino, Bottwartstr. 10, 71679 Asperg  <-  FILMAGENTIN 5916: MoKi, Bottwarstr. 10, 71679 Ludwigsburg/Asperg (accepted in the review)
UPDATE [dbo].[Theater] SET [FFANr] = 3363
 WHERE [TheaterID] = 1894 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 3363);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 1962 Kino Center Leer, Mühlenstr. 88, 26765 Leer  <-  SHARC 57: Kinocenter Leer, Mühlenstraße 88, Leer (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1244
 WHERE [TheaterID] = 1962 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1244);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 1981 Kino Im Komm, Königstr. 93, 90402 Nürnberg  <-  TOBIS 3189: Filmhaus, Königstr. 93, 90402 Nürnberg (accepted in the review)
-- Theater 3189 has 2584 already; theater 3526 gets it in this script. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 2584, [SelDum] = [SelDum]
 WHERE [TheaterID] = 1981 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 2584 AND [TheaterID] NOT IN (3189, 3526));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 1981;

-- 2070 alltours Kino - Filmnächte unter Sternen, Robert Lehr Ufer 8, 40474 Düsseldorf  <-  TOBIS 4252: alltours Kino - Filmnächte unter Sternen(2), Robert Lehr Ufer 8, 40747 Düsseldorf (accepted in the review)
-- Theater 4783 gets it in this script. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 1470, [SelDum] = [SelDum]
 WHERE [TheaterID] = 2070 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1470 AND [TheaterID] NOT IN (4783));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 2070;

-- 2078 Lichtspiele Dt.Haus, Süderstr. 14, 25704 Meldorf  <-  SHARC 1196: Kino Deutsches Haus Meldorf (schliesst Ende November 2026), Süderstraße 14, Meldorf (accepted in the review)
UPDATE [dbo].[Theater] SET [FFANr] = 1061
 WHERE [TheaterID] = 2078 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1061);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 2178 Steinhaus e.V., Steinstraße 37, 02625 Bautzen  <-  SHARC 2098: SteinhausKino, Steinstraße 37, Bautzen (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 4028
 WHERE [TheaterID] = 2178 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 4028);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 2249 Movieland, Friedrichstr. 58, 15537 Erkner  <-  SHARC 988: Movieland, Friedrichstraße 58, Erkner (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 2908
 WHERE [TheaterID] = 2249 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 2908);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 2410 Union Theater, Wollweberstr. 10, 19348 Perleberg  <-  SHARC 1326: Movie Star Kino Perleberg, Wollweberstraße 10, Perleberg (accepted in the review)
-- Theater 4071 has 2940 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 2940, [SelDum] = [SelDum]
 WHERE [TheaterID] = 2410 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 2940 AND [TheaterID] NOT IN (4071));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 2410;

-- 2448 Altes Kino Lychen, Kirchstraße 3a, 17279 Lychen  <-  FILMAGENTIN 6778: Altes Kino Lychen, Kirchstr. 3, 17279 Lychen (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 4081
 WHERE [TheaterID] = 2448 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 4081);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 2452 Capitol, Dresdner Str. 161, 01705 Freital  <-  FILMAGENTIN 1580: Filmtheater Capitol (GESCHLOSSEN), Dresdner Str. 161, 01705 Freital (accepted in the review)
UPDATE [dbo].[Theater] SET [FFANr] = 3109
 WHERE [TheaterID] = 2452 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 3109);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 2463 Linden-Kino, Am Markt 17, 16868 Wusterhausen/Dosse  <-  SHARC 1035: Linden Kino, Am Markt 17, Wusterhausen-Dosse (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 2969
 WHERE [TheaterID] = 2463 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 2969);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 2467 Volksbühne, An der Volksbühne 4, 17368 Ueckermünde  <-  SHARC 2509: Volksbühne Ueckermünde, Zarowmühle 3, Ueckermünde (accepted in the review)
UPDATE [dbo].[Theater] SET [FFANr] = 3044
 WHERE [TheaterID] = 2467 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 3044);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 2482 Event-Theater/Fontane Klub, Ritterstr. 69, 14770 Brandenburg  <-  FILMAGENTIN 5869: event-theater, Ritterstr. 69, 14770 Brandenburg (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 3360
 WHERE [TheaterID] = 2482 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 3360);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 2495 Kino im Multikulturellen Centrum, Prenzlauer Allee 6, 17268 Templin  <-  SHARC 1173: Kino im Multikulturellen Centrum Templin // Mobiles Kino Uckermark, Prenzlauer Allee 6, Templin (accepted in the review)
-- Theater 5098 gets it in this script. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 2963, [SelDum] = [SelDum]
 WHERE [TheaterID] = 2495 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 2963 AND [TheaterID] NOT IN (5098));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 2495;

-- 2508 Kulturfabrik, Hainewalder Str. 33-35, 02763 Mittelherwigsdorf  <-  2808 (typed in during the review)
-- Theater 485 has 2808 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 2808, [SelDum] = [SelDum]
 WHERE [TheaterID] = 2508 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 2808 AND [TheaterID] NOT IN (485));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 2508;

-- 2510 Moritzhof, Moritzplatz 1, 39124 Magdeburg  <-  SHARC 2415: ARTist! e.V. Kulturzentrum Moritzhof, Moritzplatz 1, Magdeburg (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 3512
 WHERE [TheaterID] = 2510 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 3512);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 2513 Freiluftkino Friedrichshain, Volkspark Friedrichshain, 10247 Berlin  <-  openair 1003229: Freiluftkino Friedrichshain, Ernst-Zinna-Weg, 10249 Berlin (accepted by the assistant: Open-air theater in Volkspark Friedrichshain is the openair list's Freiluftkino Friedrichshain at Ernst-Zinna-Weg (inside the Volkspark), run by freiluftkino.berlin; the 4-digit candidates are SHARC's office-address record (2798, also held by Tutzing) and the regular FaF cinema.)
UPDATE [dbo].[Theater] SET [FFANr] = 1003229
 WHERE [TheaterID] = 2513 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1003229);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 2566 Cinematheque Leipzig, Karl-Liebknecht-Str. 48, 04275 Leipzig  <-  FILMAGENTIN 4864: Cinémathèque, Karl-Liebknecht-Strasse 46, 04275 Leipzig (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 3137
 WHERE [TheaterID] = 2566 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 3137);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 2573 Schukurama, Bahnhofstr. 14a, 15848 Beeskow  <-  SHARC 477: Schukurama, Bahnhofstr. 14a, Beeskow (accepted in the review)
-- Theater 3463 gets it in this script. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 2890, [SelDum] = [SelDum]
 WHERE [TheaterID] = 2573 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 2890 AND [TheaterID] NOT IN (3463));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 2573;

-- 2578 Kino im COMMA, Heinrichstr. 47, 07545 Gera  <-  TOBIS 2578: Kino im COMMA, Heinrichstr. 47, 07545 Gera (accepted in the review)
-- Theater 1804 has 3276 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 3276, [SelDum] = [SelDum]
 WHERE [TheaterID] = 2578 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 3276 AND [TheaterID] NOT IN (1804));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 2578;

-- 2603 Kiez e.V., Bertolt-Brecht-Str. 29a, 06844 Dessau  <-  TOBIS 2603: Kiez Kino, Bertolt-Brecht-Str. 29a, 06844 Dessau (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 4260
 WHERE [TheaterID] = 2603 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 4260);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 2636 Freiluftkino Kreuzberg, Mariannenplatz 2, 10997 Berlin  <-  openair 1003230: Freiluftkino Kreuzberg, Mariannenplatz, 10997 Berlin (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1003230
 WHERE [TheaterID] = 2636 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1003230);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 2646 Filmtheater Movie Marienberg, Freiberger Str. 14, 09496 Marienberg  <-  SHARC 1218: Movie Kinocenter, Freiberger Straße 14, Marienberg (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 3146
 WHERE [TheaterID] = 2646 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 3146);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 2653 Kino im Badehaus Masserberg, Kurhausstr. 8, 98666 Masserberg  <-  FILMAGENTIN 6602: Kino Masserberg, Kurhausstr. 8, 98666 Masserberg (accepted in the review)
UPDATE [dbo].[Theater] SET [FFANr] = 3193
 WHERE [TheaterID] = 2653 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 3193);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 2676 Kulturhaus-Lichtspiele, Straße Der Jugend 10 b, 07356 Bad Lobenstein  <-  TOBIS 2676: Kino am Park, Straße Der Jugend 10 b, 07356 Bad Lobenstein (accepted in the review)
-- Theater 3982 has 3288 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 3288, [SelDum] = [SelDum]
 WHERE [TheaterID] = 2676 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 3288 AND [TheaterID] NOT IN (3982));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 2676;

-- 2787 Li-Lo Lichtspiele, Postr. 7, 49624 Löningen  <-  SHARC 579: Li-Lo Servicekino, Poststraße 7, Löningen (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1251
 WHERE [TheaterID] = 2787 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1251);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 2819 Passage-Kinocenter, Bürgermeister-Smidt-Str. 20, 27568 Bremerhaven  <-  SHARC 2896: Passage Kino Bremerhaven, Bürgermeister-Schmidt-Str. 20, Bremerhaven (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1355
 WHERE [TheaterID] = 2819 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1355);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 2822 Filmclub, Melcherstr. 81, 48149 Münster  <-  TOBIS 1736: Schloß, Melcherstr. 81, 48149 Münster (accepted in the review)
-- Theater 1736 has 1656 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 1656, [SelDum] = [SelDum]
 WHERE [TheaterID] = 2822 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1656 AND [TheaterID] NOT IN (1736));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 2822;

-- 2860 KinoNEA, Untere Waaggasse 1a, 91413 Neustadt/Aisch  <-  SHARC 1893: KinoNEA, Untere Waaggasse 1a, Neustadt an der Aisch (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 2571
 WHERE [TheaterID] = 2860 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 2571);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 2891 mon ami, Goetheplatz 11, 99423 Weimar  <-  SHARC 2386: Kino mon ami Weimar, Goetheplatz 11, Weimar (accepted in the review)
UPDATE [dbo].[Theater] SET [FFANr] = 3357
 WHERE [TheaterID] = 2891 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 3357);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 2898 Grenzland Lichtspiele Neustadt, Markt 5, 01844 Neustadt/Sachsen  <-  SHARC 3605: Grenzland Lichtspiele Neustadt + Sommerkino 2025, Markt 5, Neustadt in Sachsen (accepted in the review)
UPDATE [dbo].[Theater] SET [FFANr] = 3583
 WHERE [TheaterID] = 2898 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 3583);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 2918 Apollo Programm-Kino, Bahnhofstr. 22, 26382 Wilhelmshaven  <-  SHARC 191: UCI Wilhelmshaven, Bahnhofstraße 22, Wilhelmshaven (accepted in the review)
-- Theater 3482 has 3425 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 3425, [SelDum] = [SelDum]
 WHERE [TheaterID] = 2918 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 3425 AND [TheaterID] NOT IN (3482));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 2918;

-- 2938 CCCL-Centre Culturel, Kurfürstendamm 211, 10719 Berlin  <-  SHARC 1499: Cinema Paris, Kurfürstendamm 211, Berlin-Charlottenburg (accepted in the review)
-- Theater 1988 has 2819 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 2819, [SelDum] = [SelDum]
 WHERE [TheaterID] = 2938 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 2819 AND [TheaterID] NOT IN (1988));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 2938;

-- 2948 UT 99, Thomas Str. 6, 07962 Greiz  <-  SHARC 930: Kinocenter Greiz / UT 99, Thomasstraße 6, Greiz (accepted in the review)
-- Theater 3779 has 3280 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 3280, [SelDum] = [SelDum]
 WHERE [TheaterID] = 2948 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 3280 AND [TheaterID] NOT IN (3779));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 2948;

-- 2953 CT Lichtspiele, Karl-Große-Str. 2, 04425 Taucha  <-  SHARC 643: CT-Lichtspiele Taucha, Karl-Große-Str.2, Taucha (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 3173
 WHERE [TheaterID] = 2953 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 3173);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 2991 Kinocenter, Kieler Str. 54, 24340 Eckernförde  <-  SHARC 508: Kino-Center Eckernförde / ABGERISSEN!!, Kieler Straße 54, Eckernförde (accepted in the review)
UPDATE [dbo].[Theater] SET [FFANr] = 1016
 WHERE [TheaterID] = 2991 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1016);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 2994 Kommunales Kino, Reeperbahn 28, 24340 Eckernförde  <-  SHARC 2543: Das Haus // Kommunales Kino im Haus, Grasholz 56, Eckernförde (accepted in the review)
UPDATE [dbo].[Theater] SET [FFANr] = 3516
 WHERE [TheaterID] = 2994 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 3516);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 3020 Eisenstein, Reichenstr. 1, 06484 Quedlinburg  <-  SHARC 3210: Studiokino Eisenstein, Reichenstraße 1, Quedlinburg (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 3663
 WHERE [TheaterID] = 3020 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 3663);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 3021 Filmtheater, Bahnhofstr. 14, 02730 Ebersbach/Sachsen  <-  TOBIS 3021: Filmtheater, Bahnhofstr. 14, 02730 Ebersbach-Neugersdorf (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 3099
 WHERE [TheaterID] = 3021 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 3099);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 3054 Landesfilmdienst Sachsen, K.-Heine-Str. 83, 04229 Leipzig  <-  TOBIS 3063: Cineding2, Karl-Heine-Str. 83, 04229 Leipzig (accepted in the review)
-- Theater 3063 has 3136 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 3136, [SelDum] = [SelDum]
 WHERE [TheaterID] = 3054 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 3136 AND [TheaterID] NOT IN (3063));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 3054;

-- 3086 Casablanca, Amtshofstr. 2, 55606 Kirn/ Nahe  <-  TOBIS 3086: Casablanca, Amtshofstr. 2, 55606 Kirn/ Nahe (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 3374
 WHERE [TheaterID] = 3086 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 3374);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 3119 Filmnächte am Elbufer, Königsufer Dresden, 01097 Dresden  <-  openair 1003232: Filmnächte am Elbufer, Königsufer, 01097 Dresden (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1003232
 WHERE [TheaterID] = 3119 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1003232);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 3125 Open-Air-Kino, Heegermühler Str. 25, 16225 Eberswalde  <-  TOBIS 2651: Movie Magic, Heegermühler Str. 25, 16225 Eberswalde (accepted in the review)
-- Theater 2651 has 2906 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 2906, [SelDum] = [SelDum]
 WHERE [TheaterID] = 3125 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 2906 AND [TheaterID] NOT IN (2651));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 3125;

-- 3140 Moviestar, Am Kühlhausberg 16, 17235 Neustrelitz  <-  SHARC 600: Movie Star Neustrelitz, Kühlhausberg 16, Neustrelitz (accepted in the review)
-- Theater 3346 has 3687 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 3687, [SelDum] = [SelDum]
 WHERE [TheaterID] = 3140 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 3687 AND [TheaterID] NOT IN (3346));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 3140;

-- 3143 Extra-Kinowelt im Freizeitpark Wandelhof, Ruhlander Str. 37-38, 01987 Schwarzheide  <-  SHARC 435: Kino im Hof Schwarzheide (ehem. Extra Kinowelt), Ruhlander Straße 37/38, Schwarzheide (accepted in the review)
UPDATE [dbo].[Theater] SET [FFANr] = 3553
 WHERE [TheaterID] = 3143 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 3553);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 3146 Kinemathek, Kaiserpassage 6, 76133 Karlsruhe  <-  FILMAGENTIN 6821: Die Kurbel, Kaiserpassage 6, 76133 Karlsruhe (accepted in the review)
-- Theater 2928 has 2129 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 2129, [SelDum] = [SelDum]
 WHERE [TheaterID] = 3146 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 2129 AND [TheaterID] NOT IN (2928));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 3146;

-- 3176 Filmeck Tivoli Demmin, August-Bebel-Str. 6, 17109 Demmin  <-  SHARC 2074: Filmeck Demmin \Tivoli\"", August-Bebel-Straße 6, Demmin (accepted in the review)
-- Theater 2614 has 2980 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 2980, [SelDum] = [SelDum]
 WHERE [TheaterID] = 3176 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 2980 AND [TheaterID] NOT IN (2614));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 3176;

-- 3190 Mobiles Kino, Bahnhofstr. 21, 26122 Oldenburg/O.  <-  SHARC 1478: Cine K in der Kulturetage / Mobiles Kino/ inkl Kultursommer Open Air 2024, Bahnhofstraße 11, Oldenburg (accepted in the review)
-- Theater 3414 has 3696 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 3696, [SelDum] = [SelDum]
 WHERE [TheaterID] = 3190 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 3696 AND [TheaterID] NOT IN (3414));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 3190;

-- 3200 Hitch (neu), Oberstr. 95, 41460 Neuss  <-  SHARC 2314: Hitch, Oberstraße 95, Neuss (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1664
 WHERE [TheaterID] = 3200 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1664);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 3230 Oscars Kinotechnik, Strombergstr. 17, 71636 Ludwigsburg  <-  SHARC 2339: 2Oscars Kinotechnik Grethen & Borkowski GbR Herrenberg/Mosbach Elspark/Altensteig/ Ludwigsburg Karlskaserne/Sindelfingen Badezentrum Gaildorf Schloss/Kirchheim u.Teck/ Esslingen Burg/ Wertheim Burg/Ludwigsbg.Sommernacht, Strombergstraße 17, Ludwigsburg (accepted in the review)
-- Theater 4043 has 4160 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 4160, [SelDum] = [SelDum]
 WHERE [TheaterID] = 3230 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 4160 AND [TheaterID] NOT IN (4043));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 3230;

-- 3247 Filmtage, Hintere Grabenstr. 20, 72070 Tübingen  <-  SHARC 1480: Atelier, Hintere Grabenstr. 20, Tübingen (accepted in the review)
-- Theater 4122 has 2283 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 2283, [SelDum] = [SelDum]
 WHERE [TheaterID] = 3247 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 2283 AND [TheaterID] NOT IN (4122));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 3247;

-- 3291 Caligari für DFF, Friedrich Bergius Ring 56, 65203 Wiesbaden  <-  TOBIS 3291: Caligari für DFF, Friedrich-Bergius-Str. 5, 65203 Wiesbaden (accepted in the review)
-- Theater 1759 has 1909 already; theaters 4321, 4329, 5085 get it in this script. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 1909, [SelDum] = [SelDum]
 WHERE [TheaterID] = 3291 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1909 AND [TheaterID] NOT IN (1759, 4321, 4329, 5085));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 3291;

-- 3316 CineKursaal, 8, rue des Martyrs, L-3739 Rumelange (Lux) - falsch  <-  SHARC 1292: CineKursaal, 8 Rue des Matyrs, Rumelange (accepted in the review)
-- Theater 4771 gets it in this script. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 9343, [SelDum] = [SelDum]
 WHERE [TheaterID] = 3316 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 9343 AND [TheaterID] NOT IN (4771));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 3316;

-- 3336 Augustinum Stuttgart-Sillenbuch, Florentiner Str. 20, 70619 Stuttgart  <-  FILMAGENTIN 6687: Augustinum Stuttgart-Sillenbuch, Florentiner Str. 20, 70619 Stuttgart (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 4184
 WHERE [TheaterID] = 3336 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 4184);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 3359 Filmforum im Kuk, Ignaz Schön Str. 32, 97421 Schweinfurt  <-  TOBIS 368: KuK, Ignaz Schön Str. 32, 97421 Schweinfurt (accepted in the review)
-- Theater 368 has 2653 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 2653, [SelDum] = [SelDum]
 WHERE [TheaterID] = 3359 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 2653 AND [TheaterID] NOT IN (368));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 3359;

-- 3382 Kasseler Open-Air, Untere Karlstr. 4, 34117 Kassel  <-  openair 1001667: Open-Air-Kino Kassel, Untere Karlsstraße 4, 34117 Kassel (accepted by the assistant: 'Kasseler Open-Air' at Untere Karlstr. 4, 34117 Kassel is the openair list's Open-Air-Kino Kassel at the same address; same open-air venue, 7-digit number fits.)
UPDATE [dbo].[Theater] SET [FFANr] = 1001667
 WHERE [TheaterID] = 3382 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1001667);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 3384 Stormarnsaal des SWF Reinbek, Hamburger Str. 8, 21465 Reinbek  <-  SHARC 2795: Filmring on Tour Hoeck GbR, Hamburger Straße 8, Reinbek (accepted by the assistant, confirmed)
UPDATE [dbo].[Theater] SET [FFANr] = 3704
 WHERE [TheaterID] = 3384 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 3704);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 3385 OPEN - AIR, Eberhardstr. 29, 42853 Remscheid  <-  openair 1000262: Open Air Kino am Hang, Eberhardstraße 29, 42853 Remscheid (accepted by the assistant, confirmed)
UPDATE [dbo].[Theater] SET [FFANr] = 1000262
 WHERE [TheaterID] = 3385 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1000262);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 3397 Sommerfilmnächte des Kulturvereins, Pfaffenwiese 2, 98574 Schmalkalden  <-  openair 1000279: Sommerfilmnächte des Kulturvereines Villa K e.V., Pfaffenwiese 2, 98574 Schmalkalden (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1000279
 WHERE [TheaterID] = 3397 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1000279);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 3410 Filmclub Güstrow, Feldstr. 43, 18273 Güstrow  <-  FILMAGENTIN 4460: Filmclub, Feldstr. 43, 18273 Güstrow (accepted in the review)
UPDATE [dbo].[Theater] SET [FFANr] = 2887
 WHERE [TheaterID] = 3410 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 2887);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 3416 Musik- und Kulturförderverein Luckenwalde e.V., Markt 16, 14943 Luckenwalde  <-  TOBIS 2392: Alhambra, Markt 16, 14943 Luckenwalde (accepted in the review)
-- Theater 2392 has 2932 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 2932, [SelDum] = [SelDum]
 WHERE [TheaterID] = 3416 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 2932 AND [TheaterID] NOT IN (2392));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 3416;

-- 3443 Neues Kino im AWZ Schleiz, Löhmaer Weg 2, 07907 Schleiz  <-  SHARC 2281: Neues Kino im Hörsaal, Löhmaer Weg 2, Schleiz (accepted in the review)
UPDATE [dbo].[Theater] SET [FFANr] = 3806
 WHERE [TheaterID] = 3443 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 3806);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 3444 Open Air Kino, Herrenstraße 24, 76437 Rastatt  <-  FILMAGENTIN 7692: Open Air Rastatter Kinosommer, Herrenstr. 24 / Hof des Kulturforums, 76437 Rastatt (accepted in the review)
-- Theater 5295 has 1000257 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 1000257, [SelDum] = [SelDum]
 WHERE [TheaterID] = 3444 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1000257 AND [TheaterID] NOT IN (5295));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 3444;

-- 3448 Europa Park - Magic Cinema, Europa-Park-Strasse 2, 77977 Rust  <-  SHARC 630: Magic Cinema Rust, Europa-Park-Strasse 2, Rust (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 3716
 WHERE [TheaterID] = 3448 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 3716);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 3456 WiesenKinos Burg Dudeldorf, Kirchstrasse 21, 54647 Dudeldorf  <-  openair 1000067: Wiesenkino Burg Dudeldorf, Kirchstr. 21, 54647 Dudeldorf (accepted in the review)
UPDATE [dbo].[Theater] SET [FFANr] = 1000067
 WHERE [TheaterID] = 3456 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1000067);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 3463 VHS Wilhelmshaven, Virchowstr. 29, 26382 Wilhelmshaven  <-  TOBIS 3463: VHS Wilhelmshaven, Virchowstr. 29, 26382 Wilhelmshaven (accepted in the review)
-- Theater 2573 gets it in this script. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 2890, [SelDum] = [SelDum]
 WHERE [TheaterID] = 3463 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 2890 AND [TheaterID] NOT IN (2573));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 3463;

-- 3464 Fiege Kino Open-Air, Moritz-Fiege-Strasse 1, 44787 Bochum  <-  openair 1001428: Fiege Kino Open Air, Moritz-Fiege-Straße 1, 44787 Bochum (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1001428
 WHERE [TheaterID] = 3464 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1001428);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 3472 Filmrausch, Nobelstr. 10, 70569 Stuttgart  <-  SHARC 3234: Filmrausch - VS // Hochschule der Medien, Nobelstraße 10, Stuttgart (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 3908
 WHERE [TheaterID] = 3472 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 3908);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 3487 Kino Traunreut, Traunring 4, 83301 Traunreut  <-  SHARC 139: Cine Chiemgau (Kino im Petra Park), Traunring 4, Traunreut (accepted in the review)
UPDATE [dbo].[Theater] SET [FFANr] = 3844
 WHERE [TheaterID] = 3487 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 3844);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 3496 Kino P., Fraunhoferstr. 8, 82377 Penzberg  <-  SHARC 2110: Kino P. inkl Open Air, Fraunhoferstraße 8, Penzberg (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 3857
 WHERE [TheaterID] = 3496 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 3857);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 3500 Residenz für Alle-Welt-Kino, Schillerstr. 30-32, 55116 Mainz  <-  FILMAGENTIN 2209: Residenz & Prinzess, Schillerstr. 30-32, 55116 Mainz (accepted in the review)
-- Theater 943 has 1983 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 1983, [SelDum] = [SelDum]
 WHERE [TheaterID] = 3500 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1983 AND [TheaterID] NOT IN (943));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 3500;

-- 3508 Open Air Schloss Charlottenburg, Spandauer Damm 10, 14059 Berlin  <-  FILMAGENTIN 7947: Sommerkino am Schloss Charlottenburg, Spandauer Damm 10-22, 14059 Berlin (accepted in the review)
-- Theater 5039 gets it in this script. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 3831, [SelDum] = [SelDum]
 WHERE [TheaterID] = 3508 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 3831 AND [TheaterID] NOT IN (5039));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 3508;

-- 3515 Lichtblick Filmtheater, Schuhstr. 97, 23758 Oldenburg/Holstein  <-  SHARC 445: Lichtblick Filmtheater, Schuhstraße 97, Oldenburg in Holstein (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 3870
 WHERE [TheaterID] = 3515 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 3870);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 3518 Filmtheater Weltspiegel, Rudolf Breitscheidstr. 78, 03046 Cottbus  <-  3898 (typed in during the review)
UPDATE [dbo].[Theater] SET [FFANr] = 3898
 WHERE [TheaterID] = 3518 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 3898);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 3519 Gandeon, Marienstr.7, 37581 Bad Gandersheim  <-  TOBIS 3431: Gandeon, Marienstr.7, 37581 Bad Gandersheim (accepted in the review)
-- Theater 3431 has 1139 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 1139, [SelDum] = [SelDum]
 WHERE [TheaterID] = 3519 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1139 AND [TheaterID] NOT IN (3431));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 3519;

-- 3524 Filmclub Bozen, Dr. Joseph-Streiter-Gasse 8d, 39100 Bozen (IT)  <-  SHARC 881: Filmclub Bozen + Open Air, Via Dottor Streiter, 8  / Dr.-Streiter-Gasse 8/d, Bolzano  / Bozen (accepted in the review)
UPDATE [dbo].[Theater] SET [FFANr] = 9220
 WHERE [TheaterID] = 3524 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 9220);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 3526 Sommer-Nacht-Film-Festival Filmhaus, Königstr. 93, 90402 Nürnberg  <-  TOBIS 3189: Filmhaus, Königstr. 93, 90402 Nürnberg (accepted in the review)
-- Theater 3189 has 2584 already; theater 1981 gets it in this script. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 2584, [SelDum] = [SelDum]
 WHERE [TheaterID] = 3526 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 2584 AND [TheaterID] NOT IN (1981, 3189));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 3526;

-- 3528 Fürstenfelder Kinosommer, Fürstenfeld 12, Stadtsaalhof, 82256 Fürstenfeldbruck  <-  openair 1000102: Fürstenfelder Kinosommer, Fürstenfeld 12, 82256 Fürstenfeldbruck (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1000102
 WHERE [TheaterID] = 3528 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1000102);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 3533 Museum Ludwig, Bischofsgartenstr. 1, 50667 Köln  <-  SHARC 2852: Filmforum im Museum Ludwig, Bischofsgartenstr. 1, Köln (accepted in the review)
-- Theater 343 has 1575 already; theater 3777 gets it in this script. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 1575, [SelDum] = [SelDum]
 WHERE [TheaterID] = 3533 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1575 AND [TheaterID] NOT IN (343, 3777));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 3533;

-- 3538 Metro, Holtenauerstr. 162-170, 24105 Kiel  <-  SHARC 2150: metro-Kino im Schlosshof GmbH, Holtenauer Straße 162-170, Kiel (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1049
 WHERE [TheaterID] = 3538 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1049);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 3566 CinemaxX für Filmwochenende Würzburg, Kaiserstr. 27, 97070 Würzburg  <-  SHARC 120: CinemaxX Würzburg, Veitshöchheimer Straße 5a, Würzburg (accepted in the review)
-- Theater 3057 has 3428 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 3428, [SelDum] = [SelDum]
 WHERE [TheaterID] = 3566 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 3428 AND [TheaterID] NOT IN (3057));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 3566;

-- 3582 Kinopolis Freiberg für den Sächsischen Kinder- u., Chemnitzer-Str.133, 09599 Freiberg  <-  TOBIS 2503: Kinopolis, Chemnitzer-Str.133, 09599 Freiberg (accepted in the review)
-- Theater 2503 has 3108 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 3108, [SelDum] = [SelDum]
 WHERE [TheaterID] = 3582 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 3108 AND [TheaterID] NOT IN (2503));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 3582;

-- 3583 Camera für femme totale, Mallinckrodtstr. 209, 44147 Dortmund  <-  SHARC 2576: Camera Lichtspiele, Mallinckrodtstraße 209, Dortmund (accepted in the review)
-- Theater 154 has 1450 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 1450, [SelDum] = [SelDum]
 WHERE [TheaterID] = 3583 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1450 AND [TheaterID] NOT IN (154));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 3583;

-- 3585 Studio für Made in Italy, Bernstorffstr. 93, 22767 Hamburg  <-  FILMAGENTIN 6126: Studio-Kino, Bernstorffstr. 93-95, 22767 Hamburg (accepted in the review)
-- Theater 3976 has 1100 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 1100, [SelDum] = [SelDum]
 WHERE [TheaterID] = 3585 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1100 AND [TheaterID] NOT IN (3976));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 3585;

-- 3611 Open-Air am Rossmarkt, Rossmarkt 131, 86899 Landsberg  <-  TOBIS 1148: Olympia, Rossmarkt 131, 86899 Landsberg (accepted in the review)
-- Theater 1148 has 2485 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 2485, [SelDum] = [SelDum]
 WHERE [TheaterID] = 3611 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 2485 AND [TheaterID] NOT IN (1148));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 3611;

-- 3613 Cinenova - OpenAir, Herbrandstr. 11, 50825 Köln  <-  SHARC 1421: Cinenova inkl Open Air, Herbrandstraße 11, Köln (accepted in the review)
-- Theater 1443 has 1580 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 1580, [SelDum] = [SelDum]
 WHERE [TheaterID] = 3613 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1580 AND [TheaterID] NOT IN (1443));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 3613;

-- 3617 Kino im Hallenbad, Schachtweg 31, 38440 Wolfsburg  <-  FILMAGENTIN 6514: Kino im Hallenbad, Schachtweg 31, 38440 Wolfsburg (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 3934
 WHERE [TheaterID] = 3617 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 3934);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 3621 Open Air Kino, Lange Str. 4-6, 88499 Riedlingen  <-  openair 1000769: Open Air Kino Riedlingen, Lange Straße 4-6, 88499 Riedlingen (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1000769
 WHERE [TheaterID] = 3621 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1000769);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 3622 TALflimmern OpenAirKino Wuppertal, Gathe 6/ Alte Feuerwache, 42107 Wuppertal  <-  openair 1000337: Talflimmern, Gathe 6, 42107 Wuppertal (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1000337
 WHERE [TheaterID] = 3622 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1000337);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 3623 Open Air im Turm Baur, Am Brückenkopf 1, 85049 Ingolstadt  <-  TOBIS 3661: Open Air im Turm Baur, Am Brückenkopf, 85049 Ingolstadt (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1000157
 WHERE [TheaterID] = 3623 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1000157);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 3661 Spirituelles Kino (Abspielort Scala-Kino), Woerthstr. 4-6, 95028 Hof  <-  TOBIS 1018: Scala, Wörthstr. 4, 95028 Hof (accepted in the review)
-- Theater 1018 has 2459 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 2459, [SelDum] = [SelDum]
 WHERE [TheaterID] = 3661 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 2459 AND [TheaterID] NOT IN (1018));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 3661;

-- 3662 Haarer Kinos, Jagdfeldring 97, 85540 Haar  <-  TOBIS 3651: Haarer Kinos, Jagdfeldring 97, 85540 Haar (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 3923
 WHERE [TheaterID] = 3662 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 3923);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 3668 Schauburg für Flux, Brückstr. 66, 44135 Dortmund  <-  FILMAGENTIN 1380: Schauburg, Brückstr. 66, 44135 Dortmund (accepted in the review)
-- Theater 1867 has 1446 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 1446, [SelDum] = [SelDum]
 WHERE [TheaterID] = 3668 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1446 AND [TheaterID] NOT IN (1867));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 3668;

-- 3671 Filmkunstfest M-V (alt), Wismarsche Str. 126, 19053 Schwerin  <-  TOBIS 827: Capitol, Wismarsche Str. 126, 19053 Schwerin (accepted in the review)
-- Theater 827 has 3035 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 3035, [SelDum] = [SelDum]
 WHERE [TheaterID] = 3671 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 3035 AND [TheaterID] NOT IN (827));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 3671;

-- 3673 Sommerkino im Museum, Eisweiherweg 1, 91438 Bad Windsheim  <-  TOBIS 126: Sommerkino, Holzmarkt 12, 91438 Bad Windsheim (accepted in the review)
-- Theater 126 has 2365 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 2365, [SelDum] = [SelDum]
 WHERE [TheaterID] = 3673 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 2365 AND [TheaterID] NOT IN (126));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 3673;

-- 3685 Orfeos Mond & Sterne, Rödelheimer Parkweg/ Brentanobad, 60486 Frankfurt  <-  FILMAGENTIN 1557: Orfeo Kino, Hamburger Allee 45, 60486 Frankfurt/Main (accepted in the review)
-- Theater 1743 has 1806 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 1806, [SelDum] = [SelDum]
 WHERE [TheaterID] = 3685 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1806 AND [TheaterID] NOT IN (1743));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 3685;

-- 3687 Sommerkino auf der Feinkost, Bernhard-Göring-Str. 152, 04277 Leipzig  <-  SHARC 2275: Sommerkino auf der Feinkost, Bernhard-Göring-Str.152, Leipzig (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 9054
 WHERE [TheaterID] = 3687 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 9054);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 3694 Open-Air-Kino "Am Stoa", Kesselseestr, 83533 Edling  <-  openair 1000070: Freiluftkino Am Stoa & Kino in Fahrt, Kesselseestraße und andere Orte in Südostbayern, 83533 Edling (accepted in the review)
UPDATE [dbo].[Theater] SET [FFANr] = 1000070
 WHERE [TheaterID] = 3694 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1000070);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 3697 Freilichtbühne Fürth, Stadtpark Fürth, 90762 Fürth  <-  openair 1004433: Babylon Open Air Freilichtbühne Stadtpark Fürth, Engelhardtstr. 20, 90762 Fürth (accepted in the review)
UPDATE [dbo].[Theater] SET [FFANr] = 1004433
 WHERE [TheaterID] = 3697 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1004433);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 3715 Elsetaler Kinokarren, Am Winkelstück 113, 58239 Schwerte  <-  openair 1003240: Elsetaler Kinokarren, Am Winkelstück, 58239 Schwerte (accepted in the review)
UPDATE [dbo].[Theater] SET [FFANr] = 1003240
 WHERE [TheaterID] = 3715 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1003240);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 3716 Movie Star, Eutiner Ring 14, 23611 Bad Schwartau  <-  SHARC 426: Movie Star Bad Schwartau, Eutiner Ring 14, Bad Schwartau (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 4021
 WHERE [TheaterID] = 3716 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 4021);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 3727 Kino Malchin, Wagentiner Str. 23, 17139 Malchin  <-  TOBIS 874: Filmbühne, Wargentiner Str. 23, 17139 Malchin (accepted in the review)
-- Theater 874 has 2998 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 2998, [SelDum] = [SelDum]
 WHERE [TheaterID] = 3727 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 2998 AND [TheaterID] NOT IN (874));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 3727;

-- 3747 Kommunales Kino, Schleifmühlenstr. 8, 24768 Rendsburg  <-  SHARC 488: Schauburg Filmtheater, Schleifmühlenstraße 8, Rendsburg (accepted in the review)
-- Theater 1622 has 1082 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 1082, [SelDum] = [SelDum]
 WHERE [TheaterID] = 3747 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1082 AND [TheaterID] NOT IN (1622));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 3747;

-- 3760 Kino Krokodil, Greifenhagener Str. 32, 10437 Berlin  <-  SHARC 3464: Kino Krokodil, Greifenhagener Straße 32, Berlin (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 2785
 WHERE [TheaterID] = 3760 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 2785);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 3768 Freiluftkino Rehberge, Windhuker Strasse 52, 13351 Berlin  <-  openair 1003231: Freiluftkino Rehberge, Windhuker Straße, 13351 Berlin (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1003231
 WHERE [TheaterID] = 3768 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1003231);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 3769 Sommerkino Alsterdorfer Markt, Alsterdorfer Markt 5, 22297 Hamburg  <-  openair 1001276: Open-Air auf dem Alsterdorfer Markt, Alsterdorfer Markt, 22297 Hamburg (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1001276
 WHERE [TheaterID] = 3769 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1001276);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 3770 Fabrik.Kino, Sandberg 3a, 17235 Neustrelitz  <-  SHARC 1370: fabrik.kino - basiskulturfabrik, Sandberg 3a, Neustrelitz (accepted in the review)
-- Theater 3164 has 3504 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 3504, [SelDum] = [SelDum]
 WHERE [TheaterID] = 3770 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 3504 AND [TheaterID] NOT IN (3164));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 3770;

-- 3777 Filmbar - OpenAir auf der Dachterrasse, Bischofsgartenstr. 1, 50667 Köln  <-  SHARC 2852: Filmforum im Museum Ludwig, Bischofsgartenstr. 1, Köln (accepted in the review)
-- Theater 343 has 1575 already; theater 3533 gets it in this script. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 1575, [SelDum] = [SelDum]
 WHERE [TheaterID] = 3777 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1575 AND [TheaterID] NOT IN (343, 3533));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 3777;

-- 3778 Odonien Open-Air, Hornstr. 85, 50823 Köln  <-  openair 1001478: Odonien Open-Air-Kino, Hornstraße 85, 50823 Köln (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1001478
 WHERE [TheaterID] = 3778 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1001478);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 3787 UTOPOLIS, 45, avenue J.F.Kennedy, L1855 Luxemburg  <-  SHARC 1022: Kinepolis Belval (Utopolis), 7, avenue du Rock'n'Roll, Luxemburg / Esch-sur-Alzette (accepted in the review)
-- Theater 4583 gets it in this script. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 9550, [SelDum] = [SelDum]
 WHERE [TheaterID] = 3787 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 9550 AND [TheaterID] NOT IN (4583));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 3787;

-- 3836 Open-Air-Kino im Freibad, Brauweg 1, 37083 Göttingen  <-  openair 1000122: Open-Air-Kino im Freibad, Brauweg 60, 37073 Göttingen (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1000122
 WHERE [TheaterID] = 3836 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1000122);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 3864 Filmtheater Wertingen, Hindenburgstr. 6, 86637 Wertingen  <-  SHARC 1396: Filmtheater Wertingen, Mühlgasse 10, Wertingen (accepted in the review)
UPDATE [dbo].[Theater] SET [FFANr] = 2698
 WHERE [TheaterID] = 3864 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 2698);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 3883 Kur-Filmtheater, Zillenbachstr. 22, 87541 Bad Hindelang  <-  FILMAGENTIN 1885: Kur-Filmtheater (GESCHLOSSEN), Zillenbachstr. 22, 87541 Bad Hindelang (accepted in the review)
-- Theater 1044 gets it in this script. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 2457, [SelDum] = [SelDum]
 WHERE [TheaterID] = 3883 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 2457 AND [TheaterID] NOT IN (1044));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 3883;

-- 3888 CVJM, Ulrichstrasse 29, 73033 Göppingen  <-  FILMAGENTIN 8013: CVJM Göppingen, Ulrichstraße 29, 73033 Göppingen (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 4569
 WHERE [TheaterID] = 3888 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 4569);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 3897 Filmpalast, Berliner Str. 40, 16515 Oranienburg  <-  SHARC 612: Filmpalast Oranienburg, Berliner Straße 40, Oranienburg (accepted in the review)
-- Theater 2295 has 2939 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 2939, [SelDum] = [SelDum]
 WHERE [TheaterID] = 3897 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 2939 AND [TheaterID] NOT IN (2295));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 3897;

-- 3899 Soho House Berlin, Torstraße 1, 10119 Berlin  <-  SHARC 95: SOHO House Berlin, Torstraße 1, Berlin-Mitte (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 9494
 WHERE [TheaterID] = 3899 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 9494);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 3903 Stadttheater Landsberg, Schlossergasse 381, 86899 Landsberg am Lech  <-  SHARC 1357: Filmforum im Stadttheater Landsberg, Schlossergasse 381a, Landsberg am Lech (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 3947
 WHERE [TheaterID] = 3903 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 3947);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 3906 Augustinum, Stiftsbogen 74, 81375 München  <-  FILMAGENTIN 6735: Augustinum München-Neufriedenh., Stiftsbogen 74, 81375 München (accepted in the review)
-- Theater 4470 gets it in this script. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 4182, [SelDum] = [SelDum]
 WHERE [TheaterID] = 3906 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 4182 AND [TheaterID] NOT IN (4470));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 3906;

-- 3923 Filmpalast Kaufering, Viktor-Frankl-Strasse 7, 86916 Kaufering  <-  TOBIS 3766: Filmpalast, Viktor-Frankl Str. 7, 86916 Kaufering (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 4098
 WHERE [TheaterID] = 3923 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 4098);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 3940 Freiluftkino Mitte, Rosenthaler Str. 39, 10178 Berlin  <-  openair 1000431: open air Mitte, Rosenthaler Str. 39, 10178 Berlin (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1000431
 WHERE [TheaterID] = 3940 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1000431);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 3972 Filmfest Eberswalde, Eisenbahnstraße 5, 16225 Eberswalde  <-  FILMAGENTIN 7150: Filmfest Eberswalde, Eisenbahnstr. 5, 16225 Eberswalde-Finow (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 4050
 WHERE [TheaterID] = 3972 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 4050);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 3985 KDW Kulturverein "dada" e.V., Am Waschpohl 20, 24534 Neumünster  <-  FILMAGENTIN 6951: Kino im KDW, Waschpohl 20, 24534 Neumünster (accepted in the review)
-- Theater 3096 has 3499 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 3499, [SelDum] = [SelDum]
 WHERE [TheaterID] = 3985 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 3499 AND [TheaterID] NOT IN (3096));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 3985;

-- 3986 City 46, Birkenstr. 1, 28195 Bremen  <-  SHARC 2915: City 46 Kommunalkino Bremen e.V., Birkenstraße 1, Bremen (accepted in the review)
-- Theater 2025 has 1342 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 1342, [SelDum] = [SelDum]
 WHERE [TheaterID] = 3986 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1342 AND [TheaterID] NOT IN (2025));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 3986;

-- 3995 Stadtkino, Max- Eyth- Str. 1, 73230 Kirchheim  <-  TOBIS 1114: koki - Kommunales Kino Kirchheim unter Teck, Max-Eyth-Str. 1, 73230 Kirchheim/Teck (accepted in the review)
-- Theater 5459 gets it in this script. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 4915, [SelDum] = [SelDum]
 WHERE [TheaterID] = 3995 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 4915 AND [TheaterID] NOT IN (5459));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 3995;

-- 4012 STARMEXX Erlebniskino, Im Naabtalpark 48, 93133 Burglengenfeld  <-  TOBIS 3797: Starmexx, Im Naabtalpark 48, 93133 Burglengenfeld (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 4143
 WHERE [TheaterID] = 4012 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 4143);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 4024 Gerniale Kino Open Air, Theatron, Gern, 84307 Eggenfelden  <-  SHARC 3228: Gerniale Kino Open Air 2026, Pfarrkirchener Straße 12, Eggenfelden (accepted in the review)
-- Theater 5264 gets it in this script. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 9226, [SelDum] = [SelDum]
 WHERE [TheaterID] = 4024 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 9226 AND [TheaterID] NOT IN (5264));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 4024;

-- 4030 Kurlichtspiele Klinikum Bad Bramstedt, Oskar-Alexander-Str. 26, 24576 Bad Bramstedt  <-  TOBIS 89: Kino Bad Bramstedt, Oskar-Alexander Str.26, 24576 Bad Bramstedt (accepted in the review)
-- Theater 89 has 1003 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 1003, [SelDum] = [SelDum]
 WHERE [TheaterID] = 4030 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1003 AND [TheaterID] NOT IN (89));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 4030;

-- 4033 Festungsflimmern Open Air, Beethovenstrasse 5 D, 97080 Würzburg  <-  openair 1000926: Festungsflimmern, Beethovenstrasse, 5d , 2 OG, 97080 Würzburg (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1000926
 WHERE [TheaterID] = 4033 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1000926);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 4036 Open Air Kino im MAKK, An der Rechtschule, 50667 Köln  <-  openair 1000687: Open Air Kino im MAKK, An der Rechtschule, 50667 Köln (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1000687
 WHERE [TheaterID] = 4036 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1000687);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 4037 KulturKino Zwenkau, Hugo-Haase-Str. 9, 04442 Zwenkau  <-  TOBIS 3779: KulturKino Zwenkau, Hugo-Haase-Str.9, 04442 Zwenkau (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 4326
 WHERE [TheaterID] = 4037 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 4326);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 4040 Sommerkino Kulturforum Potsdamer Platz, Zufahrt über Stauffenbergstr. 43, 10785 Berlin  <-  SHARC 86: CinemaxX Berlin Potsdamer Platz, Potsdamer Str.5/ Eingang Voxstr. 2, Berlin (accepted in the review)
-- Theater 2237 has 2841 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 2841, [SelDum] = [SelDum]
 WHERE [TheaterID] = 4040 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 2841 AND [TheaterID] NOT IN (2237));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 4040;

-- 4041 Passage für Comedy Filmfest, Hainstr. 19a, 04109 Leipzig  <-  SHARC 1000: Passage Kinos, Hainstraße 19a, Leipzig (accepted in the review)
-- Theater 2259 has 3134 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 3134, [SelDum] = [SelDum]
 WHERE [TheaterID] = 4041 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 3134 AND [TheaterID] NOT IN (2259));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 4041;

-- 4047 Mercedes-Benz-Museum Open Air Kino, Mercedesstraße 100, 70372 Stuttgart  <-  openair 1000582: Mercedes Benz Open Air, Mercedesstraße 100, 70372 Stuttgart (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1000582
 WHERE [TheaterID] = 4047 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1000582);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 4059 Lichtspiele Wadern, Oberstrasse 10, 66687 Wadern  <-  FILMAGENTIN 2980: Lichtspiele Wadern, Oberstr. 10, 66687 Wadern (accepted in the review)
-- Theater 1519 has 2753 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 2753, [SelDum] = [SelDum]
 WHERE [TheaterID] = 4059 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 2753 AND [TheaterID] NOT IN (1519));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 4059;

-- 4088 Collegium Augustinum, Weierweg 10, 79111 Freiburg  <-  FILMAGENTIN 7057: Augustinum Freiburg, Weierweg 10, 79111 Freiburg i. Br. (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 4183
 WHERE [TheaterID] = 4088 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 4183);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 4089 Kino Central, Blaicherstraße 1, 72250 Freudenstadt  <-  SHARC 2233: Central Kino, Blaicherstraße 1, Freudenstadt (accepted in the review)
-- Theater 721 has 2090 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 2090, [SelDum] = [SelDum]
 WHERE [TheaterID] = 4089 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 2090 AND [TheaterID] NOT IN (721));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 4089;

-- 4093 Augustinum Detmold, Augustinum Detmold; Römerweg 9, 32760 Detmold  <-  FILMAGENTIN 6677: Augustinum Detmold, Römerweg 9, 32760 Detmold (accepted in the review)
UPDATE [dbo].[Theater] SET [FFANr] = 4181
 WHERE [TheaterID] = 4093 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 4181);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 4094 Kommunales Kino im Kinocenter vor dem Kremper Tor, Vor dem Kremper Tor 5, 23730 Neustadt/Holstein  <-  SHARC 2343: Kinocenter vor dem Kremper Tor 5 (inkl. Kommunales Kino), Vor dem Kremper Tor 5, Neustadt i. Holstein (accepted in the review)
-- Theater 2848 has 1067 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 1067, [SelDum] = [SelDum]
 WHERE [TheaterID] = 4094 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1067 AND [TheaterID] NOT IN (2848));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 4094;

-- 4107 Hochseekino, Nordostgelände 1430, 27498 Helgoland  <-  SHARC 2315: Hochseekino, Nord-Ostgelände 1430, Helgoland (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 4202
 WHERE [TheaterID] = 4107 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 4202);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 4113 naturstrom-openairkino Rheinauhafen, Harry-Blum-Platz 1, 50678 Köln  <-  FILMAGENTIN 7144: Naturstrom-Openairkino Rheinauhafen, Harry-Blum-Platz 1, 50678 Köln (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1001101
 WHERE [TheaterID] = 4113 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1001101);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 4120 Freiwillige Selbstkontrolle der Filmwirtschaft Gmb, Murnau Straße 6, 65189 Wiesbaden  <-  SHARC 891: Filmtheater Murnau (FSK GmbH - Murnau Stiftung), Murnaustraße 6, Wiesbaden (accepted in the review)
-- Theater 3814 has 4038 already; theater 5439 gets it in this script. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 4038, [SelDum] = [SelDum]
 WHERE [TheaterID] = 4120 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 4038 AND [TheaterID] NOT IN (3814, 5439));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 4120;

-- 4126 Open Air, Kaiser-Joseph-Straße 270, 79098 Freiburg  <-  TOBIS 631: Friedrichsbau-Apollo, Kaiser Josef Str. 270, 79098 Freiburg (accepted in the review)
-- Theater 631 has 2084 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 2084, [SelDum] = [SelDum]
 WHERE [TheaterID] = 4126 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 2084 AND [TheaterID] NOT IN (631));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 4126;

-- 4140 Filmwelt Lippe, Daimler Straße 15a, 32791 Lage  <-  SHARC 2742: Filmwelt Lippe, Daimlerstraße 15a, Lage (accepted in the review)
UPDATE [dbo].[Theater] SET [FFANr] = 4196
 WHERE [TheaterID] = 4140 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 4196);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 4155 CineWaasserhaus (alt), Avenue des Bains, 5610 Mondorf-les-Bains (alt)  <-  SHARC 1842: CineWaasserhaus, Avenue des Bains 12, Mondorf-les-Bains (accepted in the review)
-- Theater 4772 gets it in this script. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 9548, [SelDum] = [SelDum]
 WHERE [TheaterID] = 4155 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 9548 AND [TheaterID] NOT IN (4772));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 4155;

-- 4158 Kino Alte Brauerei Stegen, Landsberger Str. 57, 82266 Stegen  <-  FILMAGENTIN 7213: Kino Alte Brauerei Stegen, Landsberger Str. 57, 82266 Inning am Ammersee (accepted in the review)
-- Theater 612 gets it in this script. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 2249, [SelDum] = [SelDum]
 WHERE [TheaterID] = 4158 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 2249 AND [TheaterID] NOT IN (612));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 4158;

-- 4164 Ries Theater, Kohlenmarkt 4, 86720 Nördlingen  <-  TOBIS 1293: Ries, Kohlenmarkt 4, 86720 Nördlingen (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 2574
 WHERE [TheaterID] = 4164 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 2574);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 4168 Kulturhaus Lyz, St.-Johann-Str. 18, 57074 Siegen  <-  TOBIS 1557: Filmclub Kurbelkiste, St.-Johann-Str. 18, 57074 Siegen (accepted in the review)
-- Theaters 1557, 3376 have 3700 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 3700, [SelDum] = [SelDum]
 WHERE [TheaterID] = 4168 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 3700 AND [TheaterID] NOT IN (1557, 3376));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 4168;

-- 4182 Roxy Holzminden, Mühlengraben 12 / Fürstenbergerstr. 5, 37603 Holzminden  <-  TOBIS 2925: Neues Roxy, Fürstenberger Str. 5, 37603 Holzminden (accepted in the review)
-- Theater 2925 has 1236 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 1236, [SelDum] = [SelDum]
 WHERE [TheaterID] = 4182 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1236 AND [TheaterID] NOT IN (2925));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 4182;

-- 4187 Huerta & Dullroy Mobile Kino, Fanninger Str. 5, 10365 Berlin  <-  TOBIS 3986: Mobiles Kino, Fanninger Str. 5, 10365 Berlin (accepted in the review)
-- Theater 4005 has 4147 already; theaters 4257, 4887 get it in this script. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 4147, [SelDum] = [SelDum]
 WHERE [TheaterID] = 4187 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 4147 AND [TheaterID] NOT IN (4005, 4257, 4887));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 4187;

-- 4188 Ehinger City Filmfest, Weitzmannstr. 5, 89584 Ehingen  <-  FILMAGENTIN 1436: Central-Center, Weitzmannstr. 5, 89584 Ehingen/Donau (accepted in the review)
-- Theater 1992 has 2065 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 2065, [SelDum] = [SelDum]
 WHERE [TheaterID] = 4188 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 2065 AND [TheaterID] NOT IN (1992));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 4188;

-- 4189 Open-Air Filmnächte Mosbach, Großer Elzpark, 74821 Mosbach-Neckarelz  <-  openair 1000217: Open Air Filmnächte Mosbach, Im Grossen Elzpark, 74821 Mosbach (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1000217
 WHERE [TheaterID] = 4189 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1000217);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 4198 Sommerkino Offenburg, An der Reithalle, 77652 Offenburg  <-  openair 1000246: Sommerkino Offenburg, Reithalle, Moltkestraße 31, 77652 Offenburg (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1000246
 WHERE [TheaterID] = 4198 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1000246);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 4199 Kieswerk-Open-Air, Mattrain 12, 79576 Weil am Rhein  <-  FILMAGENTIN 7569: Open Air im Kieswerk, Mattrain 12, Dreiländergarten, 79576 Weil am Rhein (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1000323
 WHERE [TheaterID] = 4199 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1000323);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 4200 Palatin für Alle-Welt-Kino, Hintere Bleiche 6-8, 55116 Mainz  <-  TOBIS 3693: Palatin, Hintere Bleiche 6-8, 55116 Mainz (accepted in the review)
-- Theaters 946, 3758 have 1978 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 1978, [SelDum] = [SelDum]
 WHERE [TheaterID] = 4200 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1978 AND [TheaterID] NOT IN (946, 3758));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 4200;

-- 4209 Sommernachtskino, Brunnenstr. 3, 72074 Tübingen  <-  openair 1001719: Sommernachtskino Tübingen, Brunnenstraße 3, hinter dem Technischen Rathaus, 72074 Tübingen (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1001719
 WHERE [TheaterID] = 4209 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1001719);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 4217 Sommerkino Blinkfeuer, Ernst-Moritz-Arndt-Str.1b, 18347 Dierhagen  <-  FILMAGENTIN 4801: Sommerkino Dierhagen, Ernst-Moritz-Arndt-Str. 1b, 18347 Dierhagen (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 3006
 WHERE [TheaterID] = 4217 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 3006);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 4218 Sommerkino Wustrow, Strandstraße. 53a, 18347 Wustrow  <-  FILMAGENTIN 4353: Sommerkino Wustrow, Strandstr. 53a, 18347 Wustrow (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 3012
 WHERE [TheaterID] = 4218 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 3012);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 4219 Sommerkino Seestern, Budentannenweg 2, 18146 Markgrafenheide  <-  SHARC 3658: Kino Seestern in Markgrafenheide 2025, Budentannenweg  2, Markgrafenheide (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1718
 WHERE [TheaterID] = 4219 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1718);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 4241 Cineplex Gotha, Gartenstrasse 31, 99867 Gotha  <-  TOBIS 3916: Cineplex Gotha, Gartenstr. 31, 99867 Gotha (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 4238
 WHERE [TheaterID] = 4241 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 4238);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 4247 City Kino Wedding im Centre Français, Müllerstr. 74, 13349 Berlin  <-  TOBIS 2635: City Wedding, Müllerstr. 74, 13349 Berlin (accepted in the review)
-- Theater 2635 has 2834 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 2834, [SelDum] = [SelDum]
 WHERE [TheaterID] = 4247 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 2834 AND [TheaterID] NOT IN (2635));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 4247;

-- 4248 Lichtspiel Schneverdingen, Oststrasse 31, 29640 Schneverdingen  <-  FILMAGENTIN 7331: Lichtspiel Schneverdingen, Oststr. 31, 29640 Schneverdingen (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 4236
 WHERE [TheaterID] = 4248 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 4236);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 4252 Kamp-Theater, Severinstraße 4, 18209 Bad Doberan  <-  TOBIS 2322: Kamp-Theater, Severinstr. 4, 18209 Bad Doberan (accepted in the review)
-- Theater 2322 has 2974 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 2974, [SelDum] = [SelDum]
 WHERE [TheaterID] = 4252 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 2974 AND [TheaterID] NOT IN (2322));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 4252;

-- 4254 Il Kino, Nansenstraße 22, 12047 Berlin  <-  FILMAGENTIN 7317: iL Kino, Nansenstrasse 22, 12047 Berlin (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 4243
 WHERE [TheaterID] = 4254 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 4243);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 4257 Mobile Kino, Fanninger Str. 5, 10365 Berlin  <-  TOBIS 3986: Mobiles Kino, Fanninger Str. 5, 10365 Berlin (accepted in the review)
-- Theater 4005 has 4147 already; theaters 4187, 4887 get it in this script. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 4147, [SelDum] = [SelDum]
 WHERE [TheaterID] = 4257 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 4147 AND [TheaterID] NOT IN (4005, 4187, 4887));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 4257;

-- 4287 Zebra-Open-Air im Neuwerk, Oberlohnstraße 3, 78467 Konstanz  <-  openair 1000176: Zebra Kino Open Air 2025, Oberlohnstraße 3, 78467 Konstanz (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1000176
 WHERE [TheaterID] = 4287 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1000176);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 4319 Kamino, Ziegelweg 3, 72764 Reutlingen  <-  TOBIS 3936: Kamino, Ziegelweg 3, 72764 Reutlingen (accepted in the review)
UPDATE [dbo].[Theater] SET [FFANr] = 4268
 WHERE [TheaterID] = 4319 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 4268);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 4321 Caligari für Exground, Marktplatz 9, 65183 Wiesbaden  <-  FILMAGENTIN 3960: Caligari Filmbühne, Marktplatz 9, 65183 Wiesbaden (accepted in the review)
-- Theater 1759 has 1909 already; theaters 3291, 4329, 5085 get it in this script. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 1909, [SelDum] = [SelDum]
 WHERE [TheaterID] = 4321 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1909 AND [TheaterID] NOT IN (1759, 3291, 4329, 5085));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 4321;

-- 4329 Caligari Filmbühne für Medienzentrum e.V., Hochstättenstraße 6-10, 65183 Wiesbaden  <-  SHARC 2199: Caligari FilmBühne, Schillerplatz 1-2, Wiesbaden (accepted in the review)
-- Theater 1759 has 1909 already; theaters 3291, 4321, 5085 get it in this script. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 1909, [SelDum] = [SelDum]
 WHERE [TheaterID] = 4329 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1909 AND [TheaterID] NOT IN (1759, 3291, 4321, 5085));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 4329;

-- 4369 Cineplexx Bozen, Schlachthofstrasse 53/A, 39100 Bozen (IT)  <-  SHARC 474: Filmtreff Kaltern und Open Air 2025, Schlachthofstrasse 53/A Via Macello, Bozen (accepted in the review)
UPDATE [dbo].[Theater] SET [FFANr] = 9365
 WHERE [TheaterID] = 4369 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 9365);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 4406 Augustinum Heidelberg, Jaspersstraße 2, 69126 Heidelberg  <-  FILMAGENTIN 7045: Augustinum Heidelberg, Jasperstr. 2, 69126 Heidelberg (accepted in the review)
-- Theater 4173 has 4178 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 4178, [SelDum] = [SelDum]
 WHERE [TheaterID] = 4406 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 4178 AND [TheaterID] NOT IN (4173));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 4406;

-- 4407 StattKino Lohr im Weinhaus Mehling, Hauptstrasse 30, 97816 Lohr  <-  FILMAGENTIN 7503: stattKino (im Kulturkeller des Weinhaus Mehling), Hauptstrasse 30, 97816 Lohr/Main (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 4381
 WHERE [TheaterID] = 4407 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 4381);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 4427 Castello Kino, Am Castello 3, 01609 Gröditz  <-  TOBIS 3059: Castello, Am Castello 3, 01609 Gröditz (accepted in the review)
-- Theater 3059 has 3462 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 3462, [SelDum] = [SelDum]
 WHERE [TheaterID] = 4427 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 3462 AND [TheaterID] NOT IN (3059));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 4427;

-- 4440 Regina Filmtheater Pegnitz, Pfarrer-Dr.-Vogel-Str. 7, 91257 Pegnitz  <-  TOBIS 1247: Regina, Dr.-Pfarrer-Vogel-Str. 7, 91257 Pegnitz (accepted in the review)
-- Theater 1247 has 2612 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 2612, [SelDum] = [SelDum]
 WHERE [TheaterID] = 4440 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 2612 AND [TheaterID] NOT IN (1247));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 4440;

-- 4451 Klick Kino, Windscheidstraße 19, 10627 Berlin  <-  TOBIS 1760: Klick, Windscheidstr. 19, 10627 Berlin (accepted in the review)
-- Theater 1760 has 2882 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 2882, [SelDum] = [SelDum]
 WHERE [TheaterID] = 4451 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 2882 AND [TheaterID] NOT IN (1760));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 4451;

-- 4464 Augustinum Kassel, Im Druseltal 12, 34131 Kassel  <-  FILMAGENTIN 7564: Augustinum Kassel, im Duseltal 12, 34131 Kassel (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 4299
 WHERE [TheaterID] = 4464 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 4299);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 4470 Augustinum München-Neufriedenheim, Stiftsbogen 74, 81375 München  <-  FILMAGENTIN 6735: Augustinum München-Neufriedenh., Stiftsbogen 74, 81375 München (accepted in the review)
-- Theater 3906 gets it in this script. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 4182, [SelDum] = [SelDum]
 WHERE [TheaterID] = 4470 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 4182 AND [TheaterID] NOT IN (3906));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 4470;

-- 4485 Filmnächte Scheibenholz, Rennbahnweg 2 A, 04107 Leipzig  <-  openair 1000189: Filmnächte Leipzig Scheibenholz, Rennbahnweg 2A, 04107 Leipzig (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1000189
 WHERE [TheaterID] = 4485 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1000189);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 4495 Campus Filmnächte, Würzburger Strasse 45, 63743 Aschaffenburg  <-  openair 1000008: Campus Filmnächte, Würzburger Straße 45, 63739 Aschaffenburg (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1000008
 WHERE [TheaterID] = 4495 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1000008);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 4499 Bürgerhaus Unterföhring, Münchner Str.65, 85774 Unterföhring  <-  FILMAGENTIN 7636: Bürgerhaus Unterföhring, Münchner Str. 65, 85774 Unterföhring (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 4316
 WHERE [TheaterID] = 4499 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 4316);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 4502 Schlossflimmern - Open Air, Schloßstraße 3, 89407 Dillingen/Donau  <-  openair 1001321: Schlossflimmern Dillingen, Schlossstrasse 3, 89407 Dillingen an der Donau (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1001321
 WHERE [TheaterID] = 4502 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1001321);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 4505 Spreewälder Filmsommer, Karl-Marx-Str. 69, 03044 Cottbus  <-  SHARC 1895: FilmFestival Cottbus 2026, Karl-Marx-Str.69, Cottbus (accepted in the review)
-- Theater 3372 has 3715 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 3715, [SelDum] = [SelDum]
 WHERE [TheaterID] = 4505 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 3715 AND [TheaterID] NOT IN (3372));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 4505;

-- 4517 CineStar - Der Filmpalast Neumünster, Kuhberg 47-51, 24534 Neumünster  <-  TOBIS 3507: CineStar, Kuhberg 47-51, 24534 Neumünster (accepted in the review)
-- Theater 3507 has 3551 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 3551, [SelDum] = [SelDum]
 WHERE [TheaterID] = 4517 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 3551 AND [TheaterID] NOT IN (3507));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 4517;

-- 4521 Ostentor (für HEIMSPIEL), Adolf-Schmetzer-Straße 5, 93055 Regensburg  <-  TOBIS 1358: Ostentor, Adolf-Schmetzer-Str. 5, 93055 Regensburg (accepted in the review)
-- Theater 1358 has 2624 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 2624, [SelDum] = [SelDum]
 WHERE [TheaterID] = 4521 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 2624 AND [TheaterID] NOT IN (1358));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 4521;

-- 4522 Kinos Andreasstadel (für HEIMSPIEL), Andreasstraße 28, 93059 Regensburg  <-  TOBIS 3700: Kinos im Andreasstadel, Andreasstraße 28, 93059 Regensburg (accepted in the review)
-- Theater 3785 has 3836 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 3836, [SelDum] = [SelDum]
 WHERE [TheaterID] = 4522 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 3836 AND [TheaterID] NOT IN (3785));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 4522;

-- 4532 Capitol Kino, Kortumstraße 51, 44787 Bochum  <-  SHARC 448: Capitol Kino GmbH Bochum, Kortumstraße 51, Bochum (accepted in the review)
-- Theater 235 has 1407 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 1407, [SelDum] = [SelDum]
 WHERE [TheaterID] = 4532 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1407 AND [TheaterID] NOT IN (235));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 4532;

-- 4539 CineBaar, Friedhofstrasse, 78166 Donaueschingen  <-  TOBIS 4052: CineBaar, Friedhofstrasse, 78166 Donaueschingen (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 4246
 WHERE [TheaterID] = 4539 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 4246);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 4540 Kulturinitiative Warstein, Hohler Weg 30a, 59581 Warstein  <-  FILMAGENTIN 7949: Kulturinitiative Warstein e.V., Pietrapaola Platz 4, 59581 Warstein (accepted in the review)
UPDATE [dbo].[Theater] SET [FFANr] = 4354
 WHERE [TheaterID] = 4540 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 4354);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 4541 Kur Theater, Louisenstrasse 58, 61348 Bad Homburg  <-  TOBIS 3989: Kurtheater Bad Homburg, Louisenstrasse 58, 61348 Bad Homburg (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 4279
 WHERE [TheaterID] = 4541 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 4279);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 4567 Ostseekino Dranske, Starrvitz 15, 18556 Dranske  <-  TOBIS 4064: Ostseekino Dranske Rügen, Starrvitz 15, 18556 Dranske (accepted in the review)
UPDATE [dbo].[Theater] SET [FFANr] = 8866
 WHERE [TheaterID] = 4567 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 8866);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 4575 Filmhaus Bielefeld e.V., August-Bebel-Str. 94, 33602 Bielefeld  <-  TOBIS 636: Offkino, August-Bebel-Str. 94, 33602 Bielefeld (accepted in the review)
-- Theater 3845 has 1394 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 1394, [SelDum] = [SelDum]
 WHERE [TheaterID] = 4575 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1394 AND [TheaterID] NOT IN (3845));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 4575;

-- 4580 Ferienzentrum Schloss Dankern, 49733 Haren/Ems  <-  SHARC 2177: Ferienzentrum Schloss Dankern, Schloss Dankern, Haren an der Ems (accepted in the review)
-- Theater 1850 gets it in this script. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 1223, [SelDum] = [SelDum]
 WHERE [TheaterID] = 4580 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1223 AND [TheaterID] NOT IN (1850));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 4580;

-- 4582 Kinepolis Kirchberg, 45, avenue JF Kennedy, 1855 Luxemburg (LUX)  <-  SHARC 1023: Kinepolis Kirchberg - IMAX, 45 Av J.F Kennedy, Luxemburg (accepted in the review)
UPDATE [dbo].[Theater] SET [FFANr] = 9539
 WHERE [TheaterID] = 4582 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 9539);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 4583 Kinepolis Belval, 7, avenue du Rock'n'Roll, 4361 Esch-sur-Alzette (LUX)  <-  SHARC 1022: Kinepolis Belval (Utopolis), 7, avenue du Rock'n'Roll, Luxemburg / Esch-sur-Alzette (auto)
-- Theater 3787 gets it in this script. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 9550, [SelDum] = [SelDum]
 WHERE [TheaterID] = 4583 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 9550 AND [TheaterID] NOT IN (3787));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 4583;

-- 4592 Open Air Kino Biesdorfer Parkbühne, Nordproemenade 5, 12683 Berlin  <-  openair 1000033: OA Biesdorfer Parkbühne, Nordpromenade 5, 12683 Berlin (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1000033
 WHERE [TheaterID] = 4592 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1000033);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 4629 Ciné Utopia, avenue de la faïencerie 16, 1510 Luxemburg (LUX)  <-  SHARC 1197: Ciné Utopia, 45, av.J.F.Kennedy, Luxemburg (accepted in the review)
UPDATE [dbo].[Theater] SET [FFANr] = 9385
 WHERE [TheaterID] = 4629 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 9385);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 4649 klappstuhl-kultur, Brauerstr. 62-64, 25548 Kellinghusen  <-  TOBIS 4237: Klappstuhlkultur e.V., Brauerstraße 62-64, 25548 Kellinghusen (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 4234
 WHERE [TheaterID] = 4649 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 4234);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 4660 SommerOpen-Air-Kino im Kreml, Burgschwalbacher Str. 8, 65623 Zollhaus, Hahnstätten  <-  openair 1000841: Sommer Open Air-Kino im Kreml, Burgschwalbacher Str. 8, 65623 Hahnstätten (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1000841
 WHERE [TheaterID] = 4660 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1000841);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 4662 KulturKinoKaimt e. V., Kurtriererstraße 40, 56856 Zell-Kaimt (Mosel)  <-  FILMAGENTIN 7625: KulturKinoKaimt e.V., Kurtriererstraße 40, 56856 Zell / Mosel (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 4331
 WHERE [TheaterID] = 4662 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 4331);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 4672 Zittauer Filmnächte, Freilichtbühne Weinau, 02763 Zittau  <-  openair 1000342: Zittauer Filmnächte, Freilichtbühne Weinau, 02763 Zittau (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1000342
 WHERE [TheaterID] = 4672 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1000342);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 4673 Kino Heimat, Biergasse 5, 54497 Morbach  <-  TOBIS 4079: Kino "Heimat", Biergasse 5, 54497 Morbach (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 4392
 WHERE [TheaterID] = 4673 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 4392);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 4703 Ostseebad Göhren Kinohalle, Am Kleinbahnhof 1, 18586 Göhren  <-  TOBIS 3615: Kinohalle-Waldkino, Am Kleinbahnhof 1, 18586 Göhren (accepted in the review)
UPDATE [dbo].[Theater] SET [FFANr] = 2981
 WHERE [TheaterID] = 4703 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 2981);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 4706 Cinema, Ulmenstr. 2, 15526 Bad Saarow  <-  FILMAGENTIN 7918: Cinema Bad Saarow, Ulmenstraße 2, 15526 Bad Saarow (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 4451
 WHERE [TheaterID] = 4706 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 4451);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 4709 Roxy Kitzingen, Rosenberg 3, 97318 Kitzingen  <-  TOBIS 3379: Roxy Kino Kitzingen, Rosenberg 3, 97318 Kitzingen (accepted in the review)
-- Theaters 159, 3379 have 2477 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 2477, [SelDum] = [SelDum]
 WHERE [TheaterID] = 4709 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 2477 AND [TheaterID] NOT IN (159, 3379));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 4709;

-- 4756 Cinéstarlight, 1b, rue du Centenaire, L3475 Dudelange  <-  SHARC 1025: Starlight/Kulturhuef/Orion/Prabelli/LeParis/Kinoler, Rue du Centenaire 1B, Dudelange (accepted in the review)
UPDATE [dbo].[Theater] SET [FFANr] = 9544
 WHERE [TheaterID] = 4756 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 9544);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 4760 Kino im Rind, Mainstraße 11, 65428 Rüsselsheim  <-  FILMAGENTIN 7695: Kulturzentrum "das Rind", Mainstr. 11, 65428 Rüsselsheim (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 4027
 WHERE [TheaterID] = 4760 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 4027);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 4771 CineKursaal, 8, rue des Martyrs, L-3739 Rumelange (lux)  <-  SHARC 1292: CineKursaal, 8 Rue des Matyrs, Rumelange (accepted in the review)
-- Theater 3316 gets it in this script. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 9343, [SelDum] = [SelDum]
 WHERE [TheaterID] = 4771 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 9343 AND [TheaterID] NOT IN (3316));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 4771;

-- 4772 CineWaasserhaus, Avenue des Bains, L-5610 Mondorf-les-Bain (lux)  <-  SHARC 1842: CineWaasserhaus, Avenue des Bains 12, Mondorf-les-Bains (accepted in the review)
-- Theater 4155 gets it in this script. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 9548, [SelDum] = [SelDum]
 WHERE [TheaterID] = 4772 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 9548 AND [TheaterID] NOT IN (4155));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 4772;

-- 4783 Autokino Düsseldorf, P1 - neben der Merkur-Spiel-Arena/Messe, 40474 Düsseldorf  <-  SHARC 2379: Autokino Düsseldorf April 2020, Arenastr. 1 / P1 -Merkurarena, Düsseldorf (accepted in the review)
-- Theater 2070 gets it in this script. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 1470, [SelDum] = [SelDum]
 WHERE [TheaterID] = 4783 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1470 AND [TheaterID] NOT IN (2070));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 4783;

-- 4791 Autokino Heilbronn, Festplatz Theresienwiese, 74072 Heilbronn  <-  TOBIS 4108: Autokino Heilbronn, Festplatz Theresienwiese, 74072 Heilbronn (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 4306
 WHERE [TheaterID] = 4791 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 4306);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 4792 Autokino Zollverein, Arendahls Wiese, 45141 Essen  <-  TOBIS 778: Autokino, Sulterkamp 70, 45356 Essen (accepted in the review)
-- Theater 778 has 1505 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 1505, [SelDum] = [SelDum]
 WHERE [TheaterID] = 4792 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1505 AND [TheaterID] NOT IN (778));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 4792;

-- 4814 Messeflimmern Autokino, Am Messezentrum 5, 86159 Augsburg  <-  SHARC 3259: Autokino Messeflimmern, Obstmarkt 5, Augsburg (accepted in the review)
UPDATE [dbo].[Theater] SET [FFANr] = 3606
 WHERE [TheaterID] = 4814 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 3606);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 4859 Autokino Rostock im IGA Park, Schmarl-Dorf 40, 18106 Rostock  <-  TOBIS 4142: Autokino Rostock im IGA Park, Schmarl-Dorf 40, 18106 Rostock (accepted in the review)
UPDATE [dbo].[Theater] SET [FFANr] = 1972
 WHERE [TheaterID] = 4859 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1972);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 4860 Filmriss Autokino, An der Drehbank 18, 58285 Gevelsberg  <-  TOBIS 3417: Filmriss Kino, Rosendahlerstr. 18, 58285 Gevelsberg (accepted in the review)
-- Theater 3417 has 3771 already; theater 5374 gets it in this script. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 3771, [SelDum] = [SelDum]
 WHERE [TheaterID] = 4860 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 3771 AND [TheaterID] NOT IN (3417, 5374));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 4860;

-- 4866 Freiluftkino unter Eichen, Lindower Weg 2, 14929 Treuenbrietzen  <-  TOBIS 4199: Freiluftkino unter Eichen, Lindower Weg 2, 14929 Treuenbrietzen (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 8838
 WHERE [TheaterID] = 4866 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 8838);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 4872 Open Air Kino Parkbühne, Karl Tauchnitz Str, 04275 Leipzig  <-  TOBIS 4143: Open Air Kino Parkbühne, Karl Tauchnitz Strasse, 04275 Leipzig (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 4153
 WHERE [TheaterID] = 4872 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 4153);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 4878 Cineplex Cinespace Autokino Waterfront, AG-Weser-Straße 1, 28237 Bremen  <-  TOBIS 3409: Cineplex Cinespace, AG-Weser-Straße 1, 28237 Bremen (accepted in the review)
-- Theater 3409 has 3756 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 3756, [SelDum] = [SelDum]
 WHERE [TheaterID] = 4878 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 3756 AND [TheaterID] NOT IN (3409));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 4878;

-- 4879 filmnächte im Freibad Freisdorf, Margaretenstr. 14, 53175 Bonn  <-  openair 1001081: Filmnächte im Freibad Friesdorf, Margaretenstraße 14, 53175 Bonn (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1001081
 WHERE [TheaterID] = 4879 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1001081);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 4880 Open Air Kino im Innenhof, Fallenbrunnen 17, 88045 Friedrichshafen  <-  TOBIS 3150: Studio 17, Fallenbrunnen 17, 88045 Friedrichshafen (accepted in the review)
-- Theater 3150 has 3514 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 3514, [SelDum] = [SelDum]
 WHERE [TheaterID] = 4880 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 3514 AND [TheaterID] NOT IN (3150));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 4880;

-- 4886 Open Air Tonwerk Dorfen, Orlfing 1, 84405 Dorfen  <-  TOBIS 4169: Freiluftkino im Tonwerk Dorfen, Orlfing 1, 84405 Dorfen (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1002022
 WHERE [TheaterID] = 4886 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1002022);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 4887 Mobile Kino The Student Hotel, Alexanderstr. 40, 10179 Berlin  <-  TOBIS 3986: Mobiles Kino, Fanninger Str. 5, 10365 Berlin (accepted in the review)
-- Theater 4005 has 4147 already; theaters 4187, 4257 get it in this script. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 4147, [SelDum] = [SelDum]
 WHERE [TheaterID] = 4887 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 4147 AND [TheaterID] NOT IN (4005, 4187, 4257));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 4887;

-- 4890 Sommernachtskino, Schlossplatz, 48143 Münster  <-  SHARC 958: Sommernachtskino -  Schloß OpenAir 2026, Albersloher Weg 14, Münster (accepted in the review)
UPDATE [dbo].[Theater] SET [FFANr] = 9470
 WHERE [TheaterID] = 4890 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 9470);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 4913 IMAX 3D Kino, Museumsplatz, 74889 Sinsheim  <-  TOBIS 3952: IMAX 3D Laser 4K Kino Sinsheim, Museumsplatz, 74889 Sinsheim (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 4283
 WHERE [TheaterID] = 4913 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 4283);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 4943 Open Air Laupheim, Gustav-Stresemann-Straße 3, 66806 Ensdorf  <-  SHARC 2467: Evented GmbH, Gustav-Stresemann-Straße 3, Ensdorf (accepted in the review)
UPDATE [dbo].[Theater] SET [FFANr] = 9230
 WHERE [TheaterID] = 4943 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 9230);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 4944 Open Air Kino Regensburg, Donaustaufer Straße 258, 93055 Regensburg  <-  openair 1002615: Open Air Kino Regensburg, Donaustaufer Straße 258, 93055 Regensburg (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1002615
 WHERE [TheaterID] = 4944 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1002615);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 4953 Gersthofer Kinosommer, Schulstrasse/Donauwörther Strasse, 86368 Gersthofen  <-  FILMAGENTIN 7945: Gersthofer Kinosommer, Schulstrasse/Donauwörther Strasse, 86368 Gersthofen (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1002293
 WHERE [TheaterID] = 4953 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1002293);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 4960 Open Air Kino im Biergarten Vier Linden, Siegburger Str. 25, 40591 Düsseldorf  <-  openair 1000068: Vier Linden Open Air Kino, Siegburger Str. 25, 40591 Düsseldorf (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1000068
 WHERE [TheaterID] = 4960 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1000068);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 4961 zeise open air 2021, Platz der Republik 1, 22765 Hamburg  <-  openair 1000952: Zeise Open Air 2025, Platz der Republik 1, 22765 Hamburg (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1000952
 WHERE [TheaterID] = 4961 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1000952);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 4964 Kinosommer im Waschhaus, Schiffbauergasse 6, 14469 Potsdam  <-  TOBIS 2595: Kinosommer Waschhaus, Schiffbauergasse 6, 14467 Potsdam (accepted in the review)
UPDATE [dbo].[Theater] SET [FFANr] = 1130
 WHERE [TheaterID] = 4964 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1130);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 4969 Autokino Nürnberg, Flughafenstr. 100, 90411 Nürnberg  <-  TOBIS 783: Autokino Nürnberg, Flughafenstr. 100, 90411 Nürnberg (accepted in the review)
-- Theater 222 has 4562 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 4562, [SelDum] = [SelDum]
 WHERE [TheaterID] = 4969 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 4562 AND [TheaterID] NOT IN (222));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 4969;

-- 4972 Filmnächte Cottbus Spreeauenpark, Kiekebuscher Allee, Spreeauenpark, 03042 Cottbus  <-  TOBIS 4201: Filmnächte Cottbus Spreeauenpark, Kiekebuscehr Allee, Spreeauenpark, 03042 Cottbus (accepted in the review)
UPDATE [dbo].[Theater] SET [FFANr] = 2312
 WHERE [TheaterID] = 4972 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 2312);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 4973 Mauerflimmern Open Air, Würzburger Str.2, 90762 Fürth  <-  openair 1000816: Mauerflimmern, Würzburger Str. 2, 90762 Fürth (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1000816
 WHERE [TheaterID] = 4973 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1000816);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 4981 Bad Tabarzer Sommerkino 2021, Kurpark Winkelhof, 99891 Tabarz / Thüringer Wald  <-  openair 1000302: Bad Tabarzer Sommerkino 2025, Kurpark Winkelhof, 99891 Bad Tabarz (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1000302
 WHERE [TheaterID] = 4981 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1000302);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 4982 Mondkino OPEN AIR, Moltkestr. 3, 76530 Baden Baden  <-  openair 1000782: Mondkino, Moltkestraße 3, 76530 Baden-Baden (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1000782
 WHERE [TheaterID] = 4982 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1000782);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 4985 Sommerkino im Tierpark, Querallee 8, 06846 Dessau  <-  TOBIS 4324: OA Sommerkino im Tierpark, Querallee 8, 06846 Dessau (accepted in the review)
UPDATE [dbo].[Theater] SET [FFANr] = 1920
 WHERE [TheaterID] = 4985 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1920);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 4986 Filmnächte Krabat-Mühle Schwarzkollm, Koselbruch 22, 02977 Hoyerswerda  <-  openair 1001033: Filmnächte Krabat-Mühle Schwarzkollm, Koselbruch 22, 02977 Hoyerswerda (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1001033
 WHERE [TheaterID] = 4986 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1001033);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 4988 Filmnächte Kinoptikum unterwegs an der Rochuskapel, Orbankai 3-4, 84034 Landshut  <-  TOBIS 737: Kinoptikum, Nahensteig 189, 84028 Landshut (accepted in the review)
-- Theater 737 has 3651 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 3651, [SelDum] = [SelDum]
 WHERE [TheaterID] = 4988 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 3651 AND [TheaterID] NOT IN (737));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 4988;

-- 4999 Sommernachtskino am 5-Täler-Bad, Seitenstraße 27, 73312 Geislingen  <-  openair 1001669: Sommernachtskino Geislingen, Seitenstraße 27, 73312 Geislingen an der Steige (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1001669
 WHERE [TheaterID] = 4999 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1001669);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 5003 Zoom Open Air im Rathaus Innenhof, Uhlstr. 3, 50321 Brühl  <-  SHARC 1776: Zoom, Uhlstraße 3, Brühl (accepted in the review)
-- Theater 4118 has 1430 already; theater 1846 gets it in this script. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 1430, [SelDum] = [SelDum]
 WHERE [TheaterID] = 5003 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1430 AND [TheaterID] NOT IN (1846, 4118));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 5003;

-- 5007 Sommerkino an der Markthalle, Markranstädter Str. 8, 04229 Leipzig  <-  openair 1002020: Schaubühne Sommerkino an der Plagwitzer Markthalle, Markranstädter Str. 8, 04229 Leipzig (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1002020
 WHERE [TheaterID] = 5007 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1002020);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 5021 Open Air Kino Reutlingen, Wilhelmstraße 69/Spitalhof, 72764 Reutlingen  <-  openair 1002380: Open Air Kino Reutlingen, Wilhelmstraße 69, 72764 Reutlingen (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1002380
 WHERE [TheaterID] = 5021 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1002380);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 5029 Königsbrunner Kinosommer, Bürgermeister-Wohlfarth-Str. 81, 86343 Königsbrunn  <-  FILMAGENTIN 4939: Cineplex Königsbrunn, Bürgermeister-Wohlfarth-Str. 81, 86343 Königsbrunn (accepted in the review)
-- Theater 1757 has 2479 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 2479, [SelDum] = [SelDum]
 WHERE [TheaterID] = 5029 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 2479 AND [TheaterID] NOT IN (1757));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 5029;

-- 5032 Lichtburg Open Air Kino, Unter den Eichen 19, 49448 Lemförde  <-  SHARC 2444: Lichtburg Lemförde / Quernheim, Unter den Eichen 19, Lemförde-Quernheim (accepted in the review)
-- Theater 1165 has 1246 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 1246, [SelDum] = [SelDum]
 WHERE [TheaterID] = 5032 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1246 AND [TheaterID] NOT IN (1165));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 5032;

-- 5039 Sommerkino am Schloss Charlottenburg, Spandauer Damm 10-22, 14059 Berlin  <-  FILMAGENTIN 7947: Sommerkino am Schloss Charlottenburg, Spandauer Damm 10-22, 14059 Berlin (accepted in the review)
-- Theater 3508 gets it in this script. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 3831, [SelDum] = [SelDum]
 WHERE [TheaterID] = 5039 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 3831 AND [TheaterID] NOT IN (3508));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 5039;

-- 5041 Sommerkino im WUK, WUK Theater Quartier, Holzplatz 7a, 06110 Halle/Saale  <-  TOBIS 4160: Sommerkino - SEHR KOMISCHE ZEITEN, WUK Theater Quartier - Holzplatz 7a, 06110 Halle/Saale (accepted in the review)
UPDATE [dbo].[Theater] SET [FFANr] = 3613
 WHERE [TheaterID] = 5041 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 3613);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 5042 filmnächte Dortmund, Heinz-Nixdorf-Str., Phönix West Hochofen, 44263 Dortmund  <-  TOBIS 4222: Filmnächte Dortmund, Heinz-Nixdorf-Straße - Phönix West Hochofen, 44263 Dortmund (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 3906
 WHERE [TheaterID] = 5042 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 3906);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 5043 Open Air Kino Astoria, Sankt Marien Str. 29, 16909 Wittstock  <-  SHARC 702: Kino Astoria, Sankt Marien Str. 29, Wittstock-Dosse (accepted in the review)
-- Theater 2642 has 2967 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 2967, [SelDum] = [SelDum]
 WHERE [TheaterID] = 5043 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 2967 AND [TheaterID] NOT IN (2642));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 5043;

-- 5051 CineradoPlex Freising, Münchener Str. 32a, 85354 Freising  <-  TOBIS 4231: Cinerado Plex, Münchener Str. 32, 85354 Freising (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 4581
 WHERE [TheaterID] = 5051 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 4581);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 5058 Open Air Kino im Wildpark, Wildpark 1, 97980 Bad Mergentheim  <-  openair 1002325: Open Air im Wildpark, Wildpark 1, 97980 Bad Mergentheim (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1002325
 WHERE [TheaterID] = 5058 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1002325);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 5066 Kino ist Programm e.V. im Kunst- und Kulturhaus NE, Gerberplatz 1, 95445 Bayreuth  <-  FILMAGENTIN 7332: Kino ist Programm e.V., Gerberplatz 1, 95445 Bayreuth (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 4572
 WHERE [TheaterID] = 5066 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 4572);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 5069 Kino im Kastanienhof, Wilhelmstr. 38, 64646 Heppenheim  <-  SHARC 1544: Saalbau-Filmtheater (inkl. OA Kastanienhof), Wilhelmstraße 38, Heppenheim (accepted in the review)
-- Theater 1029 has 1844 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 1844, [SelDum] = [SelDum]
 WHERE [TheaterID] = 5069 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1844 AND [TheaterID] NOT IN (1029));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 5069;

-- 5071 Kino Casablanca Art House, Zum Quellenpark 2, 65812 Bad Soden  <-  FILMAGENTIN 7942: CasaBlanca Art House, Am Quellenpark 2, 65812 Bad Soden am Taunus (accepted in the review)
-- Theater 4132 has 1774 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 1774, [SelDum] = [SelDum]
 WHERE [TheaterID] = 5071 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1774 AND [TheaterID] NOT IN (4132));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 5071;

-- 5074 Capitol Hann. München, Lange Str. 47, 34346 Hann.-Münden  <-  TOBIS 4235: Capitol Hann. Münden, Lange Str. 47, 34346 Hann.-Münden (accepted in the review)
-- Theater 148 gets it in this script. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 1209, [SelDum] = [SelDum]
 WHERE [TheaterID] = 5074 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1209 AND [TheaterID] NOT IN (148));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 5074;

-- 5080 Filmwerk Gütersloh, Kaiserstrasse 15, 33330 Gütersloh  <-  TOBIS 3122: Filmwerk Gütersloh, Kaiserstr. 15, 33330 Gütersloh (accepted in the review)
-- Theater 3122 has 3510 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 3510, [SelDum] = [SelDum]
 WHERE [TheaterID] = 5080 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 3510 AND [TheaterID] NOT IN (3122));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 5080;

-- 5082 PRISMA Cinema Halle-Neustadt, Neustädter Passage 17, 06122 Halle/Saale  <-  SHARC 128: Prisma Cinema  Halle, Neustädter Passage 17d, Halle (accepted in the review)
-- Theater 3775 has 3566 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 3566, [SelDum] = [SelDum]
 WHERE [TheaterID] = 5082 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 3566 AND [TheaterID] NOT IN (3775));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 5082;

-- 5085 Caligari für Internationales Trickfilmfestival, Marktplatz 9, 65183 Wiesbaden  <-  FILMAGENTIN 3960: Caligari Filmbühne, Marktplatz 9, 65183 Wiesbaden (accepted in the review)
-- Theater 1759 has 1909 already; theaters 3291, 4321, 4329 get it in this script. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 1909, [SelDum] = [SelDum]
 WHERE [TheaterID] = 5085 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1909 AND [TheaterID] NOT IN (1759, 3291, 4321, 4329));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 5085;

-- 5088 Maingau Open Air Kino, Offenthaler Str. 85, 63128 Dietzenbach  <-  openair 1000059: Maingau Open-Air-Kino 2025, Offenthaler Str. 85, 63128 Dietzenbach (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1000059
 WHERE [TheaterID] = 5088 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1000059);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 5094 Freiluftkino im Schillerhaus, Schillerstr. 25, 07407 Rudolstadt  <-  openair 1002563: Freiluftkino im Schillerhaus, Schillerstraße 25, 07407 Rudolstadt (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1002563
 WHERE [TheaterID] = 5094 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1002563);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 5098 Mobiles Kino Uckermark, Prenzlauer Allee 6, 17268 Templin  <-  SHARC 1173: Kino im Multikulturellen Centrum Templin // Mobiles Kino Uckermark, Prenzlauer Allee 6, Templin (accepted in the review)
-- Theater 2495 gets it in this script. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 2963, [SelDum] = [SelDum]
 WHERE [TheaterID] = 5098 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 2963 AND [TheaterID] NOT IN (2495));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 5098;

-- 5100 Open Air Kino Jülich, Rosengarten im Brückenkopf-Park, 52428 Jülich  <-  openair 1000683: Open Air Kino Jülich, Rosengarten im Brückenkopf-Park, 52428 Jülich (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1000683
 WHERE [TheaterID] = 5100 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1000683);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 5103 Freiluftkino INSEL@ATELIER GARDENS, Oberlandstr. 26-35, 12099 Berlin  <-  openair 1003050: Freiluftkino INSEL @ ATELIER GARDENS, Oberlandstraße, 12099 Berlin (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1003050
 WHERE [TheaterID] = 5103 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1003050);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 5105 Kino Open Air im Krönbacken, Michaelisstr. 10, 99084 Erfurt  <-  openair 1000081: Kinoklub Open Air im Krönbacken, Michaelisstraße 10, 99084 Erfurt (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1000081
 WHERE [TheaterID] = 5105 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1000081);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 5111 Freiluftkino am Spreebogen, Spreegasse 10, 02625 Bautzen  <-  openair 1001495: FreiluftKino am Spreebogen, Spreegasse 10, 02625 Bautzen (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1001495
 WHERE [TheaterID] = 5111 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1001495);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 5115 Lichtburg Open Air am Dom, Domplatz / Kettwiger Straße, 45127 Essen  <-  openair 1002023: Lichtburg Open Air am Dom, Domplatz / Kettwiger Straße, 45127 Essen (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1002023
 WHERE [TheaterID] = 5115 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1002023);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 5127 Kino Schömberg, Schwarzwaldstr. 6, 75328 Schömberg  <-  FILMAGENTIN 2742: Kurtheater, Schwarzwaldstr. 6, 75328 Schömberg/Schw. (accepted in the review)
-- Theater 1430 has 2222 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 2222, [SelDum] = [SelDum]
 WHERE [TheaterID] = 5127 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 2222 AND [TheaterID] NOT IN (1430));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 5127;

-- 5139 Freiluft-Kinowoche im Bornheimer Ratskeller, Kettelerallee 72, 60385 Frankfurt  <-  openair 1003109: Freiluft-Kinowoche Bornheimer Ratskeller, Kettelerallee 72, 60385 Frankfurt am Main (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1003109
 WHERE [TheaterID] = 5139 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1003109);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 5141 Sommer im Schloss, Schloßgartenstr. 2, 64331 Weiterstadt  <-  openair 1002917: Sommerkino Weiterstadt, Schloßgartenstraße 2, 64331 Weiterstadt (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1002917
 WHERE [TheaterID] = 5141 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1002917);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 5180 Casablanca für Langenwasser, Brosamerstr. 12, 90459 Nürnberg  <-  TOBIS 229: Casablanca, Brosamerstraße 12, 90459 Nürnberg (accepted in the review)
-- Theater 229 has 2585 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 2585, [SelDum] = [SelDum]
 WHERE [TheaterID] = 5180 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 2585 AND [TheaterID] NOT IN (229));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 5180;

-- 5218 SubaLi Wanderkino, Wahlershäuser Str. 27, 34117 Kassel  <-  FILMAGENTIN 7971: SubaLi Wanderkino, Wahlershäuser Str. 27, 34130 Kassel (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1002850
 WHERE [TheaterID] = 5218 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1002850);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 5226 Filmtheater Colosseum, Schönhauser Allee 123, 10437 Berlin  <-  SHARC 225: Filmtheater Colosseum GmbH (Saal 1-3), Schönhauser Allee 123, Berlin-Prenzlauer Berg (accepted in the review)
-- Theater 2895 has 2857 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 2857, [SelDum] = [SelDum]
 WHERE [TheaterID] = 5226 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 2857 AND [TheaterID] NOT IN (2895));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 5226;

-- 5241 Das neue CAPITOL, Im Herrengarten 8, 57319 Bad Berleburg  <-  FILMAGENTIN 939: Das neue Capitol, Im Herrengarten 8, 57319 Bad Berleburg (accepted in the review)
-- Theater 92 has 1379 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 1379, [SelDum] = [SelDum]
 WHERE [TheaterID] = 5241 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1379 AND [TheaterID] NOT IN (92));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 5241;

-- 5245 Programmkino KÖNIGSBURG 2.0, Hochstr. 13, 41749 Viersen  <-  TOBIS 4294: Programmkino Königsburg 2.0 e.V., Hochstr. 13, 41749 Viersen (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 3826
 WHERE [TheaterID] = 5245 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 3826);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 5249 CINEO, Alte Mühlenstraße 6, 26169 Friesoythe  <-  FILMAGENTIN 8091: CINEO, Alte Mühlenstraße 6, 26169 Friesoythe (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 4630
 WHERE [TheaterID] = 5249 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 4630);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 5252 Cinepalast, Kinoweg 10, 94209 Regen  <-  SHARC 621: Cinepalast Regen, Kinoweg 10, Regen (accepted in the review)
-- Theater 545 has 2623 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 2623, [SelDum] = [SelDum]
 WHERE [TheaterID] = 5252 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 2623 AND [TheaterID] NOT IN (545));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 5252;

-- 5255 Neues Lichtspielhaus, Clara-Zetkin-Straße 194, 14547 Beelitz  <-  FILMAGENTIN 8126: Neues Lichtspielhaus, Clara-Zetkin-Str. 194, 14547 Beelitz (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 4686
 WHERE [TheaterID] = 5255 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 4686);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 5256 Regina Kino St. Ingbert, Rickertstr. 12, 66386 Sankt Ingbert  <-  TOBIS 4286: Regina Kino St. Ingbert, Rickertstraße 12, 66386 Sankt Ingbert (accepted in the review)
-- Theater 1190 has 2745 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 2745, [SelDum] = [SelDum]
 WHERE [TheaterID] = 5256 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 2745 AND [TheaterID] NOT IN (1190));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 5256;

-- 5262 Kommunales Kino für Sommeruni des Frankreichzentru, Urachstr. 40, 79102 Freiburg  <-  TOBIS 1783: Kommunales Kino, Urachstrasse 40, 79102 Freiburg (accepted in the review)
-- Theater 1783 has 2089 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 2089, [SelDum] = [SelDum]
 WHERE [TheaterID] = 5262 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 2089 AND [TheaterID] NOT IN (1783));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 5262;

-- 5263 Freiluftkino Neue Zukunft, Alt-Stralau 68, 10245 Berlin  <-  openair 1003236: Freiluftkino Neue Zukunft, Alt-Stralau 68, 10245 Berlin (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1003236
 WHERE [TheaterID] = 5263 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1003236);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 5264 Gerniale Kino Open Air, Pfarrkirchener Straße 12, 84307 Eggenfelden  <-  SHARC 3228: Gerniale Kino Open Air 2026, Pfarrkirchener Straße 12, Eggenfelden (accepted in the review)
-- Theater 4024 gets it in this script. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 9226, [SelDum] = [SelDum]
 WHERE [TheaterID] = 5264 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 9226 AND [TheaterID] NOT IN (4024));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 5264;

-- 5266 Filmtheater Edenkoben, Weinstr. 66, 67480 Edenkoben  <-  FILMAGENTIN 8159: Filmtheater Edenkoben e. V., Weinstr. 66, 67480 Edenkoben (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 4723
 WHERE [TheaterID] = 5266 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 4723);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 5274 Freilichtkino im Tuffner Hof, Am Walkgraben 13, 09119 Chemnitz  <-  openair 1002036: Freilichtkino im Tuffner Hof, Am Walkgraben 13, 09119 Chemnitz (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1002036
 WHERE [TheaterID] = 5274 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1002036);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 5280 Open Air Lindau, Eichwaldstr. 16-20, 88131 Lindau  <-  openair 1000374: Open Air Lindau, Eichwaldstraße 16-20, 88131 Lindau (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1000374
 WHERE [TheaterID] = 5280 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1000374);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 5290 Kino Center Kehl, Hauptstr. 57, 77694 Kehl  <-  SHARC 233: KC - Kino Center Kehl, Hauptstraße 57, Kehl am Rhein (accepted in the review)
-- Theater 1093 has 2136 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 2136, [SelDum] = [SelDum]
 WHERE [TheaterID] = 5290 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 2136 AND [TheaterID] NOT IN (1093));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 5290;

-- 5292 Filmstudio, Rathausplatz 2, 85521 Ottobrunn  <-  SHARC 1324: Kino-Center Ottobrunn & Filmstudio im Ferrari-Haus, Ottostraße 72, Ottobrunn (accepted in the review)
UPDATE [dbo].[Theater] SET [FFANr] = 2604
 WHERE [TheaterID] = 5292 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 2604);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 5296 Sommerkino am Aufseesianum, Aufseßstr. 2, 96047 Bamberg  <-  openair 1002105: SOMMERKINO IM AUFSEESIANUM, Aufseßstraße 2, 96049 Bamberg (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1002105
 WHERE [TheaterID] = 5296 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1002105);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 5299 Brothaus Open Air Kino, Kapellenberg, 91593 Burgbernheim  <-  openair 1000052: Brothaus Open Air Kino Kapellenberg Burgbernheim, Kapellenberg, 91593 Burgbernheim (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1000052
 WHERE [TheaterID] = 5299 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1000052);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 5300 Open Air Kinonächte in der Zimmerei, Rudolzhofen, 97215 Uffenheim  <-  openair 1000310: Open Air Kinonächte in der Zimmerei Steinmetz, Rudolzhofen, 97215 Uffenheim (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1000310
 WHERE [TheaterID] = 5300 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1000310);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 5301 Open Air Kino am Sportplatz, Sportplatz, 74575 Schrozberg  <-  openair 1000283: Open Air Kino am Sportplatz, Sportplatz, 74575 Schrozberg (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1000283
 WHERE [TheaterID] = 5301 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1000283);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 5306 Filmnächte auf dem Museumsdach der Bundeskunsthall, Helmut-Kohl-Allee 4, 53113 Bonn  <-  openair 1001179: Filmnächte auf dem Museumsdach der Bundeskunsthalle, Helmut-Kohl-Allee 4, 53113 Bonn (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1001179
 WHERE [TheaterID] = 5306 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1001179);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 5309 FK Filmhaus Köln GmbH, Maybachstr. 111, 50670 Köln  <-  FILMAGENTIN 7996: Filmhaus Kino Köln, Maybachstraße 111, 50670 Köln (accepted in the review)
-- Theater 641 has 1590 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 1590, [SelDum] = [SelDum]
 WHERE [TheaterID] = 5309 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1590 AND [TheaterID] NOT IN (641));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 5309;

-- 5318 Carl´s Kino im Schloss, Claus-Graf-Stauffenberg Str. 15, 88471 Laupheim  <-  FILMAGENTIN 8155: Carl's Kino im Schloss, 88471 Laupheim (accepted in the review)
UPDATE [dbo].[Theater] SET [FFANr] = 4398
 WHERE [TheaterID] = 5318 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 4398);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 5357 Freilichtmuseum Amerang, Hopfgarten 2, 83123 Amerang  <-  openair 1001424: Open-Air-Kino im Freilichtmuseum Amerang, Hopfgarten 2, 83123 Amerang (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1001424
 WHERE [TheaterID] = 5357 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1001424);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 5366 MovieCenterMoers, Haagstr. 60, 47441 Moers  <-  FILMAGENTIN 8240: Moviecenter, Haagstraße 60, 47441 Moers (accepted in the review)
-- Theater 1818 has 1636 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 1636, [SelDum] = [SelDum]
 WHERE [TheaterID] = 5366 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1636 AND [TheaterID] NOT IN (1818));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 5366;

-- 5367 Kino Seeblick, Am Gondelteich, 99361 Weißensee  <-  FILMAGENTIN 8243: SEEBLICK - Kino Weißensee, Weinberg 1, 99631 Weißensee (accepted in the review)
UPDATE [dbo].[Theater] SET [FFANr] = 4771
 WHERE [TheaterID] = 5367 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 4771);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 5370 Kulturbühne Versmold, Schulstr. 14, 33775 Versmold  <-  FILMAGENTIN 8207: Kulturbühne Versmold, Schulstraße 14, 33775 Versmold (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 4763
 WHERE [TheaterID] = 5370 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 4763);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 5372 Kino im Kleinod, 98693 Ilmenau  <-  FILMAGENTIN 8081: Kleinod, Karl-Zink-Str. 6, 98693 Ilmenau (accepted in the review)
UPDATE [dbo].[Theater] SET [FFANr] = 4651
 WHERE [TheaterID] = 5372 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 4651);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 5374 Open Air Kino, Rosendahlerstr. 18, 58285 Gevelsberg  <-  TOBIS 3417: Filmriss Kino, Rosendahlerstr. 18, 58285 Gevelsberg (accepted in the review)
-- Theater 3417 has 3771 already; theater 4860 gets it in this script. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 3771, [SelDum] = [SelDum]
 WHERE [TheaterID] = 5374 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 3771 AND [TheaterID] NOT IN (3417, 4860));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 5374;

-- 5379 Grünes Sommer Open Air, Heidelberger Str. 34, 69256 Mauer  <-  openair 1001622: Grünes Sommer Open Air, Heidelberger Str. 34, 69256 Mauer (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1001622
 WHERE [TheaterID] = 5379 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1001622);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 5380 ARTrium Schönhagen Sommerkino, Schönhagener Dorfstr. 22a, 16866 Gumtow  <-  openair 1003164: ARTrium Schönhagen Sommerkino, Schönhagener Dorfstr. 22a, 16866 Gumtow (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1003164
 WHERE [TheaterID] = 5380 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1003164);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 5387 Filmnächte im Schlossgarten, Am Stadtgraben 11, 56626 Andernach  <-  openair 1003184: Filmnächte im Schlossgarten, Am Stadtgraben 11, 56626 Andernach (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1003184
 WHERE [TheaterID] = 5387 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1003184);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 5389 Koblenzer Uferkino, Schartwiesenweg, 56070 Koblenz  <-  TOBIS 4326: Koblenzer Uferkino, Schartwiesenweg, 56070 Koblenz (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 3205
 WHERE [TheaterID] = 5389 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 3205);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 5394 Open Air Kino und Vino, Dorfplatz hinter der Kirche, 34466 Wolfhagen  <-  openair 1001073: Open Air Kino und Vino, Dorfplatz hinter der Kirche, 34466 Wolfhagen Istha (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1001073
 WHERE [TheaterID] = 5394 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1001073);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 5397 Steinheimer Open Air Kino, Klosterparkplatz, 71711 Steinheim  <-  openair 1001530: Steinheimer Open Air Kino, Klosterparkplatz, 71711 Steinheim an der Murr (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1001530
 WHERE [TheaterID] = 5397 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1001530);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 5398 Kornwestheimer Open Air, Am oberen Klingbrunnen, 70806 Kornwestheim  <-  openair 1000179: Kornwestheimer Open Air Kino, Am oberen Klingenbrunnen, 70806 Kornwestheim (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1000179
 WHERE [TheaterID] = 5398 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1000179);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 5406 Open-Air-Kino im Kennedypark, Kennedypark, 52066 Aachen  <-  openair 1000344: Open-Air-Kino im Kennedypark, Kennedypark, 52066 Aachen (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1000344
 WHERE [TheaterID] = 5406 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1000344);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 5409 Filmnächte Elsterwerda, Furtbrückwiese 1, 04910 Elsterwerda  <-  openair 1003356: Filmnächte Elsterwerda, Furtbrückwiese 1, 04910 Elsterwerda (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1003356
 WHERE [TheaterID] = 5409 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1003356);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 5410 Open-Air-Kino im Kurpark, Kurpark, 63619 Bad Orb  <-  openair 1001459: Open-Air-Kino im Kurpark, Kurpark, 63619 Bad Orb (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1001459
 WHERE [TheaterID] = 5410 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1001459);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 5411 Open-Air-Kino Hochheim, Hummelpark, 65239 Hochheim  <-  openair 1002839: Open-Air-Kino Hochheim, Hummelpark, 65239 Hochheim am Main (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1002839
 WHERE [TheaterID] = 5411 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1002839);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 5412 Open Air Kino Saulgau, Schutzenstr. 28/1, 88348 Bad Saulgau  <-  openair 1001763: Open Air Kino Saulgau, Schützenstraße 28/1, 88348 Bad Saulgau (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1001763
 WHERE [TheaterID] = 5412 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1001763);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 5415 Freiluftkino am Kurpark, Schlossplatz 2, 79410 Badenweiler  <-  openair 1002107: Freiluftkino am Kurpark, Schlossplatz 2, 79410 Badenweiler (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1002107
 WHERE [TheaterID] = 5415 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1002107);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 5416 Open Air Sankt Vincenzstift, Vincenzstr. 60, 65385 Rüdesheim am Rhein  <-  openair 1001333: Open Air Sankt Vincenzstift, Vincenzstraße 60, 65385 Rüdesheim am Rhein (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1001333
 WHERE [TheaterID] = 5416 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1001333);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 5424 Open Air im Barockhafen, Weserstr. 19, 34385 Bad Karlshafen  <-  openair 1002093: Open-Air-Kino im Barockhafen, Weserstraße 19, 34385 Bad Karlshafen (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1002093
 WHERE [TheaterID] = 5424 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1002093);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 5439 Murnau Filmtheater für Exground, Murnaustr 6, 65189 Wiesbaden  <-  TOBIS 3705: Murnau Filmtheater, Murnaustr. 6, 65189 Wiesbaden (accepted in the review)
-- Theater 3814 has 4038 already; theater 4120 gets it in this script. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 4038, [SelDum] = [SelDum]
 WHERE [TheaterID] = 5439 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 4038 AND [TheaterID] NOT IN (3814, 4120));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 5439;

-- 5452 Arkaden Lichtspiele, Wilhelm-Leuschner-Str. 20, 67547 Worms  <-  SHARC 929: Arkaden Worms ehemals Kinowelt, Wilhelm-Leuschner-Straße 20, Worms (accepted in the review)
-- Theater 957 has 2020 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 2020, [SelDum] = [SelDum]
 WHERE [TheaterID] = 5452 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 2020 AND [TheaterID] NOT IN (957));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 5452;

-- 5459 Kommunales Kino Kirchheim, May-Eyth-Straße 1, 73230 Kirchheim  <-  TOBIS 1114: koki - Kommunales Kino Kirchheim unter Teck, Max-Eyth-Str. 1, 73230 Kirchheim/Teck (auto)
-- Theater 3995 gets it in this script. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 4915, [SelDum] = [SelDum]
 WHERE [TheaterID] = 5459 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 4915 AND [TheaterID] NOT IN (3995));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 5459;

-- 5461 Freiluftkino Zülpich, Andreas-Broicher-Platz 1, 53909 Zülpich  <-  openair 1003196: Freiluftkino Zülpich, Andreas-Broicher-Platz 1, 53909 Zülpich (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1003196
 WHERE [TheaterID] = 5461 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1003196);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 5471 Odeon Kino Center Merzig, Trierer Str. 30, 66663 Merzig  <-  TOBIS 1205: Odeon-Kinocenter, Trierer Str. 30, 66663 Merzig (accepted in the review)
-- Theater 1205 has 2724 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 2724, [SelDum] = [SelDum]
 WHERE [TheaterID] = 5471 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 2724 AND [TheaterID] NOT IN (1205));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 5471;

-- 5475 Theater am Wall, Wilhelmsplatz 9, 48231 Warendorf  <-  TOBIS 3357: Theater am Wall, Wilhelmsplatz 9, 48231 Warendorf (accepted in the review)
-- Theater 3357 has 3365 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 3365, [SelDum] = [SelDum]
 WHERE [TheaterID] = 5475 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 3365 AND [TheaterID] NOT IN (3357));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 5475;

-- 5482 Universum City Kinos Karlsruhe, Kaiserstr. 152-154, 76133 Karlsruhe  <-  SHARC 61: Universum-City, Kaiserstraße 152-154, Karlsruhe (accepted in the review)
-- Theater 57 has 2130 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 2130, [SelDum] = [SelDum]
 WHERE [TheaterID] = 5482 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 2130 AND [TheaterID] NOT IN (57));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 5482;

-- 5489 Freiluftkino im Freizeitpark Langenfeld, Zum Stadion 93, 40764 Langenfeld  <-  openair 1000372: Freiluftkino im Freizeitpark Langenfeld, Zum Stadion 93, 40764 Langenfeld (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 1000372
 WHERE [TheaterID] = 5489 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 1000372);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 5503 Forsthoflichtspiele, Forsthofstr. 3a, 66687 Wadrill  <-  TOBIS 4363: Forsthoflichtspiele, Forsthofstraße 3a, 66687 Wadern (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 4889
 WHERE [TheaterID] = 5503 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 4889);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 5504 Kinderkino im Kino Toni, 13086 Berlin  <-  SHARC 1991: Kino Toni, Antonplatz 1, Berlin (accepted in the review)
-- Theater 2522 has 2832 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 2832, [SelDum] = [SelDum]
 WHERE [TheaterID] = 5504 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 2832 AND [TheaterID] NOT IN (2522));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 5504;

-- 5512 Lux am Dom - Lichtspielhaus Wetzlar, Brodschirm 1, 35578 Wetzlar  <-  TOBIS 4366: Lux am Dom – Lichtspielhaus Wetzlar, Brodschirm 1, 35578 Wetzlar (auto)
UPDATE [dbo].[Theater] SET [FFANr] = 4918
 WHERE [TheaterID] = 5512 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 4918);
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;

-- 5523 Gröbenlichtspiele, Puchheimer Strasse 2, 82194 Gröbenzell  <-  SHARC 41: Gröben Lichtspiele, Puchheimer Straße 2, Gröbenzell (accepted in the review)
-- Theater 761 has 2446 already. Same cinema on several records, accepted in the review: SelDum skips TRG_Theater_Update, the second UPDATE runs it for the bookkeeping.
UPDATE [dbo].[Theater] SET [FFANr] = 2446, [SelDum] = [SelDum]
 WHERE [TheaterID] = 5523 AND ([FFANr] = 0 OR [FFANr] IS NULL)
   AND NOT EXISTS (SELECT 1 FROM [dbo].[Theater] WHERE [FFANr] = 2446 AND [TheaterID] NOT IN (761));
SET @rows = @@ROWCOUNT;
IF @rows = 1 SET @filled = @filled + 1 ELSE SET @skipped = @skipped + 1;
IF @rows = 1 UPDATE [dbo].[Theater] SET [FFANr] = [FFANr] WHERE [TheaterID] = 5523;

SELECT @filled AS filled, @skipped AS skipped, 370 AS expected;
COMMIT TRANSACTION;

-- Differences between this database and the reference. Nothing was changed.
-- 14 Kommunales Kino TIVOLI-Filmtheater Achern e.V., Ratskellerstr. 2 b, 77855 Achern: SHARC has 3880 for Kommunales Kino \Tivoli Filmtheater\" Achern e.V.", Ratskellerstraße 2b, Achern, which looks like the same cinema; the customer has 2027.
-- 84 Karlstorkino Südstadt, Marlene-Dietrich-Platz 3, 69126 Heidelberg: TOBIS has 4644 for Karlstorkino Südstadt, Marlene-Dietrich-Platz 3, 69126 Heidelberg, which looks like the same cinema; the customer has 2105.
-- 89 Kur-Lichtspiele, Schlüsskamp 20, 24576 Bad Bramstedt: The customer has 1003, but the reference has it only for other cinemas: TOBIS has it for Kino Bad Bramstedt, Oskar-Alexander Str.26, 24576 Bad Bramstedt; FILMAGENTIN has it for Filmtheater in der Kulturfabrik, Hainewalder Str. 35, 02763 Mittelherwigsdorf.
-- 126 Fränkisches Freilandmuseum, Holzmarkt 14, 91438 Bad Windsheim: The customer has 2365, but the reference has it only for other cinemas: TOBIS has it for Sommerkino, Holzmarkt 12, 91438 Bad Windsheim.
-- 153 Roxy, Münsterstr. 95, 44145 Dortmund: TOBIS has 1452 for Roxy, Münsterstr. 95, 44145 Dortmund, which looks like the same cinema; the customer has 3470.
-- 187 Cinecitta, Gewerbemuseumsplatz 3, 90403 Nürnberg: openair has 1003208 for Cinecitta Open Air, Gewerbemuseumspl. 3, 90403 Nürnberg, which looks like the same cinema; the customer has 2579.
-- 222 Bali, Teltower Damm 33, 14169 Berlin: SHARC has 2866 for Bali Kino Berlin, Teltower Damm 33, Berlin-Zehlendorf, which looks like the same cinema; the customer has 4562.
-- 274 Universum  Kinopalast, Geschwister Scholl Platz 2, 97688 Bad Kissingen: FILMAGENTIN has 2360 for Universum Kino Palast, Geschwister-Scholl-Platz 2, 97688 Bad Kissingen, which looks like the same cinema; the customer has 2358.
-- 325 Filmclub Im Olympiazentrum, Helene-Mayer-Ring 9, 80809 München: FILMAGENTIN has 3495 for Filmclub im Olympiazentrum (GESCHLOSSEN), Helene-Mayer-Ring 9, 80809 München, which looks like the same cinema; the customer has 2544.
-- 351 Gloria, Hauptstr. 146, 69117 Heidelberg: SHARC has 2106 for Gloria & Gloriette, Hauptstraße 146, Heidelberg, which looks like the same cinema; the customer has 2108.
-- 431 Niebüller Filmtheater, Hauptstr. 37 a, 25899 Niebüll: TOBIS has 1840 for Niebüller Filmtheater, Hauptstr. 37 a, 25899 Niebüll, which looks like the same cinema; the customer has 1068.
-- 482 Cinecity, Worthingtonstr. 10 - 12, 74564 Crailsheim: FILMAGENTIN has 2486 for Cine-City, Worthington Str. 10-12, 74564 Crailsheim, which looks like the same cinema; the customer has 3555.
-- 516 Lichtburg Kinos, Bahnstr. 73b, 63225 Langen: TOBIS has 3109 for Lichtburg Cinema, Bahnstr. 73b, 63225 Langen, which looks like the same cinema; the customer has 1865.
-- 572 Filmhaus, Mainzer Str. 8, 66111 Saarbrücken: openair has 1000910 for Filmhaus Saarbrücken, Mainzer Straße 8, 66111 Saarbrücken, which looks like the same cinema; the customer has 2739.
-- 646 Sommernachtskino Herrenberg, Schloßberg, 71083 Herrenberg: FILMAGENTIN has 3631 for Open Air Sommernachtskino Herrenberg, Schlossberg, 71083 Herrenberg, which looks like the same cinema; the customer has 3914.
-- 680 Xenon, Kolonnenstr. 5-6, 10827 Berlin: SHARC has 2811 for Xenon Kino Berlin, Kolonnenstraße 5-6, Berlin-Schöneberg, which looks like the same cinema; the customer has 2954.
-- 758 Roxy, Bismarckstr. 17, 97877 Wertheim: TOBIS has 4566 for Roxy Kino Wertheim, Bismarckstraße 17, 97877 Wertheim, which looks like the same cinema; the customer has 2317.
-- 770 Traumpalast, Türlensteg 29, 73525 Schwäbisch-Gmünd: SHARC has 3290 for Traumpalast Schwäbisch Gmünd, Türlensteg 29, Schwäbisch Gmünd, which looks like the same cinema; the customer has 2230.
-- 777 Autokino Aschheim, Münchener Strasse 60, 85609 Aschheim: openair has 1003222 for Drive In Autokino Aschheim, Münchner Str. 60, 85609 Aschheim, which looks like the same cinema; the customer has 2337.
-- 778 Autokino Essen, Sulterkamp 70, 45356 Essen: openair has 1001773 for Drive In Autokino Essen, Sulterkamp 70, 45356 Essen, which looks like the same cinema; the customer has 1505.
-- 781 Autokino Kornwestheim, Im Tambour, 70806 Kornwestheim: openair has 1001906 for Drive In Autokino Kornwestheim, Tambourstraße 1, 70806 Kornwestheim, which looks like the same cinema; the customer has 2147.
-- 1062 Hansa-Studio, Alte Holstenstr. 15, 21031 Hamburg: The customer has 1099, but the reference has it only for other cinemas: TOBIS has it for Hansa-Filmstudio, Alte Holstenstr. 17-19, 21031 Hamburg.
-- 1087 Cinema, Bahnhofstr. 56, 27239 Twistringen: TOBIS has 1313 for Cinema, Bahnhofstr. 56, 27239 Twistringen, which looks like the same cinema; the customer has 4444.
-- 1088 Melodrom, Sudetenstr. 12a, 87600 Kaufbeuren: TOBIS has 4309 for Melodrom, Sudetenstr. 12 a, 87600 Kaufbeuren, which looks like the same cinema; the customer has 2473.
-- 1331 Kurtheater, Kirchenstr. 1 a, 82327 Tutzing: The customer has 2798, but the reference has it only for other cinemas: SHARC has it for Freiluftkino - Friedrichshain, Leuschnerdamm 31, Berlin; FILMAGENTIN has it for Open Air FLK Friedrichshain, Boxhagener Str. 18, 10245 Berlin.
-- 1400 Kino in der Gems, Mühlenstr. 13, 78224 Singen: openair has 1000295 for GEMS OPEN AIR KINO, Mühlenstr. 13, 78224 Singen (Hohentwiel), which looks like the same cinema; the customer has 2243.
-- 1500 Filmhaus-Huber, Maximilianstr. 15, 86842 Türkheim: SHARC has 2366 for Filmhaus-Huber (Kronen - Lichtspiele), Maximilian-Philipp Str.15, Türkheim (für Bad Wörishofen), which looks like the same cinema; the customer has 2678.
-- 1505 Scala, Klosterstr. 5, 48231 Warendorf: SHARC has 3872 for Scala-Studio Filmtheater, Klosterstraße 5, Warendorf, which looks like the same cinema; the customer has 1735.
-- 1525 Capitol-Theater, Lange-Str. 46, 29664 Walsrode: openair has 1002280 for Capitol Theater Open-Air-Kino, Lange Str., 46, 29664 Walsrode, which looks like the same cinema; the customer has 1323.
-- 1557 Kurbelkiste Bühne Der Stadt Siegen, Spandauer Str. 51, 57072 Siegen: The customer has 3700, but the reference has it only for other cinemas: TOBIS has it for Filmclub Kurbelkiste, St.-Johann-Str. 18, 57074 Siegen.
-- 1600 Saalburg Lichtspiele, Schubertstr. 1, 61267 Neu-Anspach: FILMAGENTIN has 1822 for Saalburg-Lichtspiele, Schubertstr. 1, 61267 Neu-Anspach, which looks like the same cinema; the customer has 3328.
-- 1643 Cineplex Galleria Euskirchen, Berliner Str. 23, 53879 Euskirchen: FILMAGENTIN has 1510 for Cineplex Galleria Euskirchen, Berliner Str. 23, 53879 Euskirchen, which looks like the same cinema; the customer has 1509.
-- 1659 Corso, Wredestr. 18, 67059 Ludwigshafen: The customer has 1975, but the reference has it only for other cinemas: FILMAGENTIN has it for Cinema Sperlich, Bischwind 39, 96145 Seßlach.
-- 1692 Lux Kino Hilden, Benrather Str. 20, 40721 Hilden: SHARC has 4491 for Lux Kino Hilden, Benrather Straße 20, Hilden, which looks like the same cinema; the customer has 1556.
-- 1745 Broadway, Merkurstraße 9, 66877 Ramstein/Landstuhl: SHARC has 1972 for Broadway Kino, Merkurstraße 9, Ramstein-Miesenbach-Landstuhl, which looks like the same cinema; the customer has 1971.
-- 1843 Kleines Theater Bargteheide e.V, Hamburger Str. 3, 22941 Bargteheide: FILMAGENTIN has 3918 for Kino im Kleinen Theater Bargteheide, Hamburger Straße 3, 22941 Bargteheide, which looks like the same cinema; the customer has 1007.
-- 1924 Murrlichtspiele, Klosterhof 2, 71540 Murrhardt: TOBIS has 1816 for Murrlichtspiele, Klosterhof 2, 71540 Murrhardt, which looks like the same cinema; the customer has 2186.
-- 1932 VHS Bottrop, Böckenhoffstrasse 30, 46236 Bottrop: The customer has 3692, but the reference has it only for other cinemas: SHARC has it for Lichtspiele e.V. Schneverdingen, Hornsfeld 5, Schneverdingen.
-- 1946 Kaiserhof-Lichtspiele, Hermannstr.1, 32756 Detmold: SHARC has 4587 for KAISERHOF + - Kino und Kultur Detmold e. V., Hermannstraße 1, Detmold, which looks like the same cinema; the customer has 1436.
-- 1968 Lichtblick Kommunales Kino, Lübbecker Str. 69, 32278 Kirchlengern: openair has 1002816 for Lichtblick Open Air Kino 2025, Lübbecker Str. 69, 32278 Kirchlengern, which looks like the same cinema; the customer has 3599.
-- 2063 Cinema, Kleiner Hirschgraben 4, 60311 Frankfurt: The customer has 1811, but the reference has it only for other cinemas: SHARC has it for Cinema Filmtheater Frankfurt, Am Rossmarkt 7, Frankfurt a. Main; TOBIS has it for Cinema-Kinos, Rossmarkt 7, 60313 Frankfurt; FILMAGENTIN has it for Cinema-Kinos, Roßmarkt 7, 60313 Frankfurt/Main.
-- 2109 Helia Kinos, Wilhelminenstr. 9, 64283 Darmstadt: SHARC has 1789 for Festival/Citydome Darmstadt in Helia Darmstadt integriert, Wilhelminenstraße 9, Darmstadt, which looks like the same cinema; the customer has 1790.
-- 2118 schauburg2go, Bahnhofstrasse 14, 98544 Zella-Mehlis: TOBIS has 4305 for Schauburg 2 Go, Bahnhofstr. 14, 98544 Zella-Mehlis, which looks like the same cinema; the customer has 3318.
-- 2143 Kino Schauburg, Antonienstr. 21, 04229 Leipzig: TOBIS has 3219 for Schauburg, Antonienstr. 21, 04229 Leipzig, which looks like the same cinema; the customer has 3128.
-- 2154 Weltspiegel, Karl-Marx-Str. 8, 03238 Finsterwalde: FILMAGENTIN has 1363 for Weltspiegel-Kino, Karl-Marx-Str. 8, 03238 Finsterwalde, which looks like the same cinema; the customer has 2910.
-- 2291 Cinema Brühl, Domherrenstr. 5, 06712 Zeitz: TOBIS has 3593 for Brühl Cinema Zeitz, Domherrenstr. 5, 06712 Zeitz, which looks like the same cinema; the customer has 3251.
-- 2295 Movie Town Wust, An der B1, 14776 Wust: FILMAGENTIN has 2968 for Movietown Wust, An der B 1, 14776 Brandenburg, which looks like the same cinema; the customer has 2939.
-- 2299 Kino-Cafe, Rothenburger Str. 2, 02956 Rietschen: TOBIS has 4394 for Kino-Cafe, Rothenburger Str. 2, 02956 Rietschen, which looks like the same cinema; the customer has 3166.
-- 2318 Neue Kammerspiele, Karl-Marx-Str. 18, 14532 Kleinmachnow: FILMAGENTIN has 3588 for Neue Kammerspiele, Karl-Marx-Str. 18, 14532 Kleinmachnow, which looks like the same cinema; the customer has 2926.
-- 2344 Schauburg, Königsbrücker Str. 55, 01099 Dresden: FILMAGENTIN has 3709 for Schulkino Dresden in der Schauburg, Königsbrücker Str. 55, 01099 Dresden, which looks like the same cinema; the customer has 3087.
-- 2398 Zeltkino Hiddensee (alt), Norderende 150, 18565 Vitte/Hiddensee: TOBIS has 3046 for Zeltkino Hiddensee (alt), Norderende 150, 18565 Vitte/Hiddensee, which looks like the same cinema; the customer has 2731.
-- 2597 Lichtspieltheater Wundervoll, Barnstorfer Weg 4, 18057 Rostock: SHARC has 3020 for Lichtspieltheater Wundervoll / Ro-cine e.V / LiWu \Frieda\" / Metropol", Barnstorfer Weg 4, Rostock, which looks like the same cinema; the customer has 3028.
-- 2814 Linden Theater f.Film E.V., Lindenstr. 16, 50226 Frechen: TOBIS has 15130 for Linden-Theater, Lindenstr. 16, 50226 Frechen, which looks like the same cinema; the customer has 1513.
-- 2916 Filmpalast, 32805 Horn-Bad Meinberg: The customer has 1557, but the reference has it only for other cinemas: FILMAGENTIN has it for Filmpalast Bad Meinberg (GESCHLOSSEN), Kleppergarten 1, 32805 Horn-Bad Meinberg.
-- 2920 Filmfabrik (alt), Sachsenring 29, 37115 Duderstadt: The customer has 1183, but the reference has it only for other cinemas: TOBIS has it for Filmcenter Feilenfabrik, Sachsenring 3, 37115 Duderstadt.
-- 2946 Club Passage JKS Dresden, Leutewitzer Ring 5, 01169 Dresden: SHARC has 1307 for Club Passage, Leutewitzer Ring 5, Dresden, which looks like the same cinema; the customer has 3088.
-- 2971 CineStar Original im Sony Center, Potsdamer Platz 4, 10785 Berlin: FILMAGENTIN has 3740 for CineStar - IMAX im Sony Center, Potsdamer Str. 4, 10785 Berlin, which looks like the same cinema; the customer has 3447.
-- 3005 Spree-Kino, Am Markt 5, 03130 Spremberg: TOBIS has 3959 for Spree-Kino, Am Markt 5, 03130 Spremberg, which looks like the same cinema; the customer has 3401.
-- 3011 Cineplex, Albert-Lindner-Str. 6, 07407 Rudolstadt: SHARC has 3300 for Cineplex Saalfeld / Capitol, Albert-Lindner-Straße 6, Rudolstadt, which looks like the same cinema; the customer has 3417.
-- 3129 Metropol, Bolzstr. 10, 70173 Stuttgart: FILMAGENTIN has 2256 for Metropol, Bolzstr. 10, 70173 Stuttgart, which looks like the same cinema; the customer has 2961.
-- 3271 Festival, Wilhelminenstr. 9, 64283 Darmstadt: SHARC has 1790 for Helia/Festival/Citydome Darmstadt (Kinopolis), Wilhelminenstraße 9, Darmstadt, which looks like the same cinema; the customer has 1789.
-- 3325 Capitol Kinocenter, Werkstr. 3, 56410 Montabaur: SHARC has 3206 for Capitol, Werkstraße 1, Montabaur, which looks like the same cinema; the customer has 3689.
-- 3334 Gloria für Filmfestival, Hauptstr. 146, 69117 Heidelberg: TOBIS has 4 for Gloria für Filmfestival, Hauptstr. 146, 69117 Heidelberg, which looks like the same cinema; the customer has 2108.
-- 3338 Subiaco Schramberg, Schiltachtstr. 32, 78713 Schramberg: SHARC has 3774 for Subiaco Kino im Kurhaus ( Freudenstadt ), Schiltachstr. 32, Schramberg, which looks like the same cinema; the customer has 3686.
-- 3349 KiWi, König-Karl-Straße 1, 75323 Bad Wildbad/Calmbach: TOBIS has 3731 for KiWi - Kino in Wildbad, König-Karl-Str. 5, 75323 Bad Wildbad, which looks like the same cinema; the customer has 2040.
-- 3351 Joki-Kino, Bahnhofstr. 3b, 79189 Bad Krozingen: openair has 1000997 for Open Air am Joki Kino, Bahnhofstr. 3B, 79189 Bad Krozingen, which looks like the same cinema; the customer has 3688.
-- 3363 Metropolis -Das Kultkino-, Lennestrasse 40, 48599 Gronau: The customer has 3743, but the reference has it only for other cinemas: SHARC has it for Luxor-Filmpalast Heidelberg, Eppelheimer Strasse 6, Heidelberg.
-- 3426 Union Filmtheater, Bölschestr. 69, 12587 Berlin: SHARC has 9446 for Union Filmtheater & OA Kino, Bölschestraße 69, Berlin-Friedrichshagen, which looks like the same cinema; the customer has 2765.
-- 3466 Cineplex Aachen, Borngasse 30, 52064 Aachen: SHARC has 1361 for Eden Palast (Cineplex), Borngasse 30, Aachen, which looks like the same cinema; the customer has 3623.
-- 3474 Thalia Dresden, Görlitzer Str. 6, 01099 Dresden: SHARC has 3833 for Thalia, Görlitzer Str. 6, Dresden, which looks like the same cinema; the customer has 294.
-- 3486 Kino im Kulturhaus Spandau, Mauerstr. 6, 13597 Berlin: FILMAGENTIN has 2831 for Kino im Kulturhaus Spandau, Mauerstr. 6, 13597 Berlin, which looks like the same cinema; the customer has 1146.
-- 3514 Kino Brakel, Lütkerlinde 6, 33034 Brakel: TOBIS has 4516 for Kino Brakel, Lütkerlinde 6, 33034 Brakel, which looks like the same cinema; the customer has 3905.
-- 3516 Kinopalast Vulkaneifel, Leopoldstr. 31, 54550 Daun/Eifel: TOBIS has 2295 for Kinopalast Vulkaneifel, Leopoldstraße 31, 54550 Daun, which looks like the same cinema; the customer has 3897.
-- 3591 FoolsKino, Marktplatz 18a, 83607 Holzkirchen: TOBIS has 4069 for FoolsKino, Marktplatz 18 a, 83607 Holzkirchen, which looks like the same cinema; the customer has 3162.
-- 3599 Atelier, Sonnenstr. 12, 80331 München: SHARC has 2557 for City / Atelier, Sonnenstraße 12, München Innenstadt, which looks like the same cinema; the customer has 2556.
-- 3605 Kino Weltecho, Annabergerstr. 24, 09111 Chemnitz: openair has 1001961 for Weltecho Kino, Annaberger Str. 24, 09111 Chemnitz, which looks like the same cinema; the customer has 2384.
-- 3714 Zinema City, Kardinal-Galen-Ring 42, 48431 Rheine: SHARC has 3774 for Zinema Kino, Kardinal-Galen-Ring 42, Rheine, which looks like the same cinema; the customer has 3638.
-- 3730 Forum, Hauptstr. 111, 77652 Offenburg: SHARC has 9510 for Sommerkinonächte (FORUM) Offenburg /Lahr/Rastatt 2026, Hauptstraße 111, Offenburg, which looks like the same cinema; the customer has 4019.
-- 3749 TUFA Trier, Wechselstr. 4-6, 54290 Trier: openair has 1000308 for TUFA Open Air Kino, Wechselstr. 4-6, 54290 Trier, which looks like the same cinema; the customer has 4031.
-- 3759 Capitol Kino, Neubrunnenstr. 9, 55116 Mainz: TOBIS has 4575 for Capitol, Neubrunnenstr. 9, 55116 Mainz, which looks like the same cinema; the customer has 1980.
-- 3779 ASTOR FILM LOUNGE, Kurfürstendamm 225, 10179 Berlin: SHARC has 2821 for Astor Film Lounge Berlin (schliesst zum 01.06.2026 für 1,5 Jahre), Kurfürstendamm 225, Berlin-Charlottenburg, which looks like the same cinema; the customer has 3280.
-- 3870 Central im Bürgerbräu, Frankfurter Straße 87, 97082 Würzburg: SHARC has 3459 for Central im Bürgerbräu inkl Open air, Frankfurter Str. 87, Würzburg, which looks like the same cinema; the customer has 4302.
-- 3880 Corso Film Casino, Grenzwaldstr. 15a, 41334 Nettetal: FILMAGENTIN has 3942 for Corso Film Casino, Grenzwaldstr. 15a, 41334 Nettetal, which looks like the same cinema; the customer has 1660.
-- 3886 DAS KINO, Hauptstr. 32, 21629 Neu Wulmstorf: TOBIS has 3164 for DAS KINO, Hauptstr. 32, 21629 Neu Wulmstorf, which looks like the same cinema; the customer has 1262.
-- 3922 SWK Open Air Kino, An der Rennbahn 4, 47800 Krefeld: openair has 1003207 for SWK Open Air Kino, An der Rennbahn 4, 47800 Krefeld, which looks like the same cinema; the customer has 4217.
-- 3953 s'Kino im Jakobmayer, Unterer Markt 34, 84405 Dorfen: TOBIS has 4142 for s`KINO im Jakobmayer, Unterer Markt 34, 84405 Dorfen, which looks like the same cinema; the customer has 3501.
-- 4008 Filmcenter Feilenfabrik, Sachsenring 3, 37115 Duderstadt: TOBIS has 1183 for Filmcenter Feilenfabrik, Sachsenring 3, 37115 Duderstadt, which looks like the same cinema; the customer has 4057.
-- 4014 Lichtspiele Losheim, Saarbrücker Strasse 16, 66679 Losheim: The customer has 2722, but the reference has it only for other cinemas: FILMAGENTIN has it for Filmwerk Orange Kino (LIEFERSPERRE), Saarbrücker Str. 18, 66679 Losheim/Saar.
-- 4017 Autokino, Humboldtring / P4, 45472 Mülheim/Ruhr: The customer has 4162, but the reference has it only for other cinemas: SHARC has it for Open Air Cinema Events / Open Air Drive Arbon Schweiz, Am Stadtmuseum 3, Arbon / Damme.
-- 4029 CineMaja, Steinstrasse 2/2, 79312 Emmendingen: TOBIS has 2068 for CineMaja, Steinstr. 2/2, 79312 Emmendingen, which looks like the same cinema; the customer has 4123.
-- 4034 Ludwigsburger Sommernachts-Open-Air-Kino, Hindenburgstr. 29/1, 71638 Ludwigsburg: openair has 1000092 for 33.Ludwigsburger Sommernachts-Open-Air-Kino, Hindenburgstraße, 71638 Ludwigsburg, which looks like the same cinema; the customer has 3766.
-- 4043 Sommernachtskino Kirchheim, Martinskirchplatz, 73230 Kirchheim: openair has 1003206 for Sommernachtskino Kirchheim unter Teck, Martinskirchplatz, 73230 Kirchheim unter Teck, which looks like the same cinema; the customer has 4160.
-- 4056 autokino Berlin *Das Original*, Hans-Grade Allee 54, 12529 Berlin: The customer has 3571, but the reference has it only for other cinemas: SHARC has it for Bärliner Autokino, Johanniterstrasse 15, Berlin.
-- 4084 Cinetech das Erlebniskino, Wüllener Str. 42, 48691 Vreden: FILMAGENTIN has 1792 for Cinetech Erlebniskino Vreden, Wüllenerstrasse 40, 48691 Vreden, which looks like the same cinema; the customer has 1732.
-- 4102 Kino Digital im Hohenstaufensaal, Landauer Str. 1, 76855 Annweiler: FILMAGENTIN has 4195 for Kino im Hohenstaufensaal, Landauer Str. 1, 76855 Annweiler, which looks like the same cinema; the customer has 419501.
-- 4144 ASTOR Film Lounge MyZeil, Zeil 106, 60313 Frankfurt: SHARC has 3946 for Astor Film Lounge MyZeil, Zeil 106, Frankfurt, which looks like the same cinema; the customer has 4427.
-- 4186 Subiaco - Kino unterm Sternenhimmel, Klosterplatz 2, 72275 Alpirsbach: SHARC has 2030 for Subiaco Kino im Kloster / Galerie / Kino unterm Sternenhimmel / OA Dornstetten, Klosterplatz 2, Alpirsbach, which looks like the same cinema; the customer has 3856.
-- 4255 Kino ist Programm e.V., Gerberplatz 1, 95445 Bayreuth: FILMAGENTIN has 4572 for Kino ist Programm e.V., Gerberplatz 1, 95445 Bayreuth, which looks like the same cinema; the customer has 4244.
-- 4267 arteschock e.V. Wanderkino, Rebhunstraße 22, 91207 Lauf: The customer has 4201, but the reference has it only for other cinemas: TOBIS has it for arteschock Sommerkino, Spitalstr. 5, 91207 Lauf.
-- 4273 Cineplex Baden-Baden, Ortenaustraße 14, 76532 Baden Baden: SHARC has 2042 for Cineplex Baden - Baden, Ortenaustraße 14, Baden-Baden, which looks like the same cinema; the customer has 4237.
-- 4291 Filmwelt, Von Ketteler Ring 14, 67269 Grünstadt: SHARC has 1944 for Filmwelt Grünstadt, Von-Ketteler-Ring 14, Grünstadt, which looks like the same cinema; the customer has 4264.
-- 4311 FORUM Rastatt, Ettlinger Str. 5, 76437 Rastatt: TOBIS has 4274 for Forum Rastatt, Ettlingerstr. 5, 76437 Rastatt, which looks like the same cinema; the customer has 3749.
-- 4366 Haus Zoar, Kapuzinerplatz 12, 41061 Mönchengladbach: TOBIS has 4232 for Haus Zoar, Kapuzinerplatz 12, 41061 Mönchengladbach, which looks like the same cinema; the customer has 4373.
-- 4420 Cineplex Filmpalast Köln, Hohenzollernring 22, 50672 Köln: TOBIS has 1582 for Cineplex Filmpalast Köln, Hohenzollernring 22, 50672 Köln, which looks like the same cinema; the customer has 15820.
-- 4519 Luxor-Filmpalast Heidelberg, Eppelheimer Strasse 6, 69115 Heidelberg: SHARC has 3743 for Luxor-Filmpalast Heidelberg, Eppelheimer Strasse 6, Heidelberg, which looks like the same cinema; the customer has 4340.
-- 4542 Lichtspiele Kalk, Kalk-Mülheimer-Straße 130-132, 51103 Köln: TOBIS has 4640 for Lichtspiele Kalk, Kalk-Mülheimer-Str. 130 - 132, 51103 Köln, which looks like the same cinema; the customer has 4350.
-- 4561 Freiberger Sommernächte, Schlosshof Schloss Freudenstein, 09599 Freiberg: openair has 1000530 for Freiberger Sommernächte 2025, Schlosshof Schloss Freudenstein, 09599 Freiberg, which looks like the same cinema; the customer has 11.
-- 4566 Kino auf Scholle 34, Geschwister-Scholl-Str. 51, 14471 Potsdam: The customer has 1001697, but the reference has it only for other cinemas: openair has it for Open Air Kino Lottenhof, Geschwister-Scholl-Straße 34, 14471 Potsdam.
-- 4576 MSK Kino im Kreuzgang, Abtei Liesborn, 59329 Wadersloh-Liesborn: openair has 1000808 for Kino im Kreuzgang, Abtei Liesborn, 59329 Liesborn, which looks like the same cinema; the customer has 8.
-- 4586 Lodderbast, Berliner Allee 56, 30175 Hannover: TOBIS has 435301 for Lodderbast, Berliner Allee 56, 30175 Hannover, which looks like the same cinema; the customer has 4353.
-- 4628 Kinolounge, Burgstr. 12, 63755 Alzenau: TOBIS has 4372 for Kinolounge, Burgstraße 12, 63755 Alzenau, which looks like the same cinema; the customer has 4604.
-- 4637 HALL OF FAME, Ringstraße 140, 47475 Kamp-Lintfort: TOBIS has 3894 for Hall of Fame, Ringstr. 140, 47475 Kamp-Lintfort, which looks like the same cinema; the customer has 4397.
-- 4670 JAC Kino Attendorn, Am Zollstcok 8, 57439 Attendorn: FILMAGENTIN has 4402 for JAC Kino Attendorn, Am Zollstock 8, 57439 Attendorn, which looks like the same cinema; the customer has 3901.
-- 4759 Kino Pellworm im Bürgerhaus Pellworm, Kaydeich 15a, 25849 Pellworm: FILMAGENTIN has 3952 for Kino Pellworm im Bürgerhaus, Kaydeich 15a, 25849 Pellworm, which looks like the same cinema; the customer has 1075.
-- 4762 FilmPalast am Hafen, Brückenstr. 10, 31582 Nienburg: SHARC has 1266 for FilmPalast am Hafen, Brückenstraße 10, Nienburg, which looks like the same cinema; the customer has 4452.
-- 4786 Autokino Offenburg 2020, Schutterwälder Straße 3, 77656 Offenburg: TOBIS has 3292 for Autokino Offenburg, Schutterwälderstraße 3, 77656 Offenburg, which looks like the same cinema; the customer has 1002143.
-- 4787 Autokino Lohne, Schützenplatz Lohne - Steinfelder Strasse 451, 49393 Lohne: The customer has 1001171, but the reference has it only for other cinemas: openair has it for Open-Air-Kino in der Freilichtbühne, Zur Freilichtbühne 20, 49393 Lohne (Oldenburg).
-- 4885 Kinopalast Eifel/Mosel, Brautweg 3, 54516 Wittlich: openair has 1000345 for Kinopalast Wittlich Open Air, Brautweg 3, 54516 Wittlich, which looks like the same cinema; the customer has 4489.
-- 4889 Open Air Kino Schloßparkbühne, Gisonenweg 1, Schloßparkbühne, 35037 Marburg: openair has 1003246 for Open Air Kino Schloßparkbühne, Gisonenweg 1, 35037 Marburg, which looks like the same cinema; the customer has 187201.
-- 4959 Open Air Kino Kassel, Untere Karlsstr. 4 /Dock 4, 34119 Kassel: openair has 1001667 for Open-Air-Kino Kassel, Untere Karlsstraße 4, 34117 Kassel, which looks like the same cinema; the customer has 378501.
-- 4965 HEIMAT EUROPA Filmfestspiele 2021, Am Fruchtmarkt, 55469 Simmern: The customer has 1000714, but the reference has it only for other cinemas: openair has it for Freilichtkino im Freilichtmuseum, Nachtigallental, 55566 Bad Sobernheim.
-- 5008 Open Air Kino im Stadion, Neustückweg 8, 67105 Schifferstadt: openair has 1001403 for Open-Air-Kino im Stadion, Neustückweg 8, 67105 Schifferstadt, which looks like the same cinema; the customer has 14.
-- 5023 Donau, Mond & Sterne, Stadionstraße 15, 89073 Ulm: openair has 1002901 for Donau Film und Sterne, Stadionstraße 15, 89073 Ulm, which looks like the same cinema; the customer has 29.
-- 5063 Central Open-Air-Kino auf dem Bürgerbräu, Frankfurter Str. 87, 97082 Würzburg: SHARC has 3459 for Central im Bürgerbräu inkl Open air, Frankfurter Str. 87, Würzburg, which looks like the same cinema; the customer has 18.
-- 5116 Waiblinger Sommernachtskino, Elsbeth & Hermann Zeller Platz, 71332 Waiblingen: openair has 1000405 for Waiblinger Sommernachtskino, Elsbeth & Hermann Zeller Platz, 71332 Waiblingen, which looks like the same cinema; the customer has 100405.
-- 5122 Kino am Campus, Maille 4-9, 73728 Esslingen: SHARC has 2072 for Kommunales Kino Esslingen + OA am Campus + Kino an der Burg, Maille 4-9, Esslingen, which looks like the same cinema; the customer has 1000857.
-- 5132 Norddeutsches Freiluftkino, Theaterplatz 1, 23909 Ratzeburg: SHARC has 1080 for Burgtheater Ratzeburg inkl. Norddeutsches Freiluftkino, Theaterplatz 1, Ratzeburg, which looks like the same cinema; the customer has 1000313.
-- 5177 Open Air Kino im Hallenbad Biergarten, Schachtweg 31, 38440 Wolfsburg: FILMAGENTIN has 3934 for Kino im Hallenbad, Schachtweg 31, 38440 Wolfsburg, which looks like the same cinema; the customer has 1000787.
-- 5206 Open Air Kino, Cabeler Straße 20, 03229 Luckaitztal: The customer has 1002074, but the reference has it only for other cinemas: openair has it for Sommerkino in den Plinsdörfern, Sportplatz, Mühlenstraße, 03229 Luckaitztal.
-- 5217 Kinocenter Weißenburg, Nördliche Ringstr. 18, 91781 Weißenburg: TOBIS has 2696 for Kinocenter, Nördliche Ringstr. 18, 91781 Weissenburg, which looks like the same cinema; the customer has 3040.
-- 5312 Stadtkino Alfeld, Holzer Str. 28-29, 31061 Alfeld: SHARC has 1133 for Stadtkino Alfeld, Holzer Straße  28/29, Alfeld (Leine), which looks like the same cinema; the customer has 4532.
-- 5319 KINO42, Steinfelder Str. 8, 53947 Nettersheim: TOBIS has 4758 for KINO42, Steinfelder Str. 8, 53947 Nettersheim, which looks like the same cinema; the customer has 8616.
-- 5401 MEGA Mondscheinkino, Freichlichtbühne an der Kapellenstraße 2a, 40789 Monheim am Rhein: The customer has 1000379, but the reference has it only for other cinemas: openair has it for Open Air Kino Mettmann, Historischer Markplatz Mettmann, 40822 Mettmann.
-- 5414 Open Air an den Steinbachwiesen, Steinbachwiesen, 64658 Fürth: The customer has 1000398, but the reference has it only for other cinemas: openair has it for Open Air am Backhaus, Hauptstraße 108, 69518 Abtsteinach.
-- 5487 Filmhaus Langerringen, Am Römergut 2, 86854 Langerringen: TOBIS has 4266 for Filmhaus Langerringen, Am Römergut 2, 86854 Langerringen, which looks like the same cinema; the customer has 4754.

