-- A table of free play as the programs built at 395a055 wrote it, before each player got only
-- their own character's perspective (#205): the scene left in beat 2.
-- Garrow's question waits, Maren has had her say, and Garrow and Ilse owe theirs.
-- table/tests/from_before.rs says how it was made. Only the seats' credentials are replaced.
BEGIN TRANSACTION;
CREATE TABLE beat (
             id INTEGER PRIMARY KEY CHECK (id = 1),
             revision INTEGER NOT NULL,
             number INTEGER NOT NULL,
             stage TEXT NOT NULL,
             opened INTEGER NOT NULL
         );
INSERT INTO "beat" VALUES(1,7,2,'open',6);
CREATE TABLE controls (
             seat TEXT PRIMARY KEY,
             role TEXT NOT NULL,
             epoch INTEGER NOT NULL,
             credential TEXT,
             client TEXT
         );
INSERT INTO "controls" VALUES('gm','gm',1,'kept-for-gm',NULL);
INSERT INTO "controls" VALUES('ilse','pc',0,NULL,NULL);
INSERT INTO "controls" VALUES('garrow','pc',1,'kept-for-garrow',NULL);
INSERT INTO "controls" VALUES('maren','pc',1,'kept-for-maren',NULL);
CREATE TABLE decision (
             id INTEGER PRIMARY KEY CHECK (id = 1),
             revision INTEGER NOT NULL,
             step TEXT,
             phase TEXT NOT NULL,
             question TEXT,
             chosen INTEGER
         );
CREATE TABLE events (
                 seq INTEGER PRIMARY KEY,
                 speaker TEXT,
                 audience TEXT NOT NULL,
                 text TEXT NOT NULL,
                 kind TEXT,
                 beat INTEGER,
                 npc TEXT,
                 resolves TEXT,
                 question INTEGER,
                 reply TEXT
             );
INSERT INTO "events" VALUES(1,NULL,'gm,ilse,garrow,maren','','opening',1,NULL,NULL,NULL,NULL);
INSERT INTO "events" VALUES(2,NULL,'gm,ilse,garrow,maren','Rain drums on the yard of Sallow Mill.','narration',1,NULL,NULL,NULL,NULL);
INSERT INTO "events" VALUES(3,'maren','maren,garrow,gm','Trust none of them.','words',1,NULL,NULL,NULL,NULL);
INSERT INTO "events" VALUES(4,'maren','gm,ilse,garrow,maren','','pass',1,NULL,NULL,NULL,NULL);
INSERT INTO "events" VALUES(5,'garrow','gm,ilse,garrow,maren','','pass',1,NULL,NULL,NULL,NULL);
INSERT INTO "events" VALUES(6,'ilse','gm,ilse,garrow,maren','We are here to help.','words',1,NULL,NULL,NULL,NULL);
INSERT INTO "events" VALUES(7,'ilse','gm,ilse,garrow,maren','Knock at the barred door.','attempt',1,NULL,NULL,NULL,NULL);
INSERT INTO "events" VALUES(8,NULL,'gm,ilse,garrow,maren','','outcome',1,NULL,'ilse',NULL,NULL);
INSERT INTO "events" VALUES(9,NULL,'gm,ilse,garrow,maren','Nobody answers her knock.','narration',1,NULL,'ilse',NULL,NULL);
INSERT INTO "events" VALUES(10,NULL,'gm,ilse,garrow,maren','','opening',2,NULL,NULL,NULL,NULL);
INSERT INTO "events" VALUES(11,NULL,'gm,ilse,garrow,maren','A shutter bangs open above the wheel.','narration',2,NULL,NULL,NULL,NULL);
INSERT INTO "events" VALUES(12,'garrow','gm,ilse,garrow,maren','Who opened it?','question',2,NULL,NULL,1,NULL);
INSERT INTO "events" VALUES(13,'maren','gm,ilse,garrow,maren','Up there!','words',2,NULL,NULL,NULL,NULL);
INSERT INTO "events" VALUES(14,'maren','gm,ilse,garrow,maren','Free the stuck wheel.','attempt',2,NULL,NULL,NULL,NULL);
CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
INSERT INTO "meta" VALUES('schema','5');
INSERT INTO "meta" VALUES('scene','sallow-mill/1');
CREATE TABLE questions (
             number INTEGER PRIMARY KEY,
             beat INTEGER NOT NULL,
             seat TEXT NOT NULL,
             alone INTEGER NOT NULL,
             words TEXT NOT NULL,
             told INTEGER NOT NULL,
             reply TEXT
         );
INSERT INTO "questions" VALUES(1,2,'garrow',0,'Who opened it?',7,NULL);
CREATE TABLE requests (
                 seat TEXT NOT NULL,
                 key TEXT NOT NULL,
                 answer TEXT NOT NULL,
                 PRIMARY KEY (seat, key)
             );
INSERT INTO "requests" VALUES('gm','open_beat/{"beat":1,"parts":[{"words":"Rain drums on the yard of Sallow Mill."}]}','Beat 1 is open. The table waits for the say of Ilse Varrow, Garrow Teague and Maren Esk.');
INSERT INTO "requests" VALUES('maren','say/{"beat":1,"pass":true,"to":"Garrow","words":"Trust none of them."}','Said in beat 1. Your words were heard privately by Garrow Teague and the GM. Everyone present sees that you pass.');
INSERT INTO "requests" VALUES('garrow','say/{"beat":1,"pass":true}','Said in beat 1. Everyone present sees that you pass.');
INSERT INTO "requests" VALUES('ilse','7caa9874f6c86969edf7f10f9c12d25b','Said in beat 1. Your words were heard by Garrow Teague, Maren Esk and the GM. Everyone present sees your attempt.');
INSERT INTO "requests" VALUES('gm','narrate_outcome/{"beat":1,"parts":[{"words":"Nobody answers her knock."}],"pc":"Ilse"}','Ilse Varrow''s attempt is resolved, and no attempt of beat 1 is left to resolve. Open beat 2 next.');
INSERT INTO "requests" VALUES('gm','open_beat/{"beat":2,"parts":[{"words":"A shutter bangs open above the wheel."}]}','Beat 2 is open. The table waits for the say of Ilse Varrow, Garrow Teague and Maren Esk.');
INSERT INTO "requests" VALUES('garrow','ask_gm/{"beat":2,"words":"Who opened it?"}','Asked the GM. Everyone present sees the question and its answer. You have asked 1 of your 3 questions in beat 2.');
INSERT INTO "requests" VALUES('maren','say/{"attempt":"Free the stuck wheel.","beat":2,"words":"Up there!"}','Said in beat 2. Your words were heard by Ilse Varrow, Garrow Teague and the GM. Everyone present sees your attempt.');
CREATE TABLE says (
             beat INTEGER NOT NULL,
             seat TEXT NOT NULL,
             declared INTEGER NOT NULL,
             attempt TEXT,
             state TEXT NOT NULL,
             asked TEXT,
             answer TEXT,
             difficulty TEXT,
             risk TEXT,
             first_die INTEGER,
             second_die INTEGER,
             PRIMARY KEY (beat, seat)
         );
INSERT INTO "says" VALUES(1,'maren',1,NULL,'passed',NULL,NULL,NULL,NULL,NULL,NULL);
INSERT INTO "says" VALUES(1,'garrow',2,NULL,'passed',NULL,NULL,NULL,NULL,NULL,NULL);
INSERT INTO "says" VALUES(1,'ilse',3,'Knock at the barred door.','resolved',NULL,NULL,NULL,NULL,NULL,NULL);
INSERT INTO "says" VALUES(2,'maren',1,'Free the stuck wheel.','declared',NULL,NULL,NULL,NULL,NULL,NULL);
COMMIT;
