-- A table of free play as the programs built at 395a055 wrote it, before each player got only
-- their own character's perspective (#205): the scene played to its end.
-- It holds a question asked for everyone and one asked alone, private words, a pass, a withdrawal
-- after a clarification, a check with its roll, an outcome, and beat 2, open as the owner stopped.
-- table/tests/from_before.rs says how it was made. Only the seats' credentials are replaced.
BEGIN TRANSACTION;
CREATE TABLE beat (
             id INTEGER PRIMARY KEY CHECK (id = 1),
             revision INTEGER NOT NULL,
             number INTEGER NOT NULL,
             stage TEXT NOT NULL,
             opened INTEGER NOT NULL
         );
INSERT INTO "beat" VALUES(1,13,2,'ended',12);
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
INSERT INTO "events" VALUES(3,NULL,'gm,ilse,garrow,maren','Keep out of the race.','speech',1,'Odile Fenn',NULL,NULL,NULL);
INSERT INTO "events" VALUES(4,'garrow','gm,ilse,garrow,maren','Is the door barred?','question',1,NULL,NULL,1,NULL);
INSERT INTO "events" VALUES(5,NULL,'gm,ilse,garrow,maren','From inside, by the sound of it.','answer',1,NULL,NULL,1,'can_tell');
INSERT INTO "events" VALUES(6,'maren','maren,gm','Do I know that mark?','question',1,NULL,NULL,2,NULL);
INSERT INTO "events" VALUES(7,NULL,'maren,gm','Only from close by.','answer',1,NULL,NULL,2,'would_have_to_try');
INSERT INTO "events" VALUES(8,'maren','maren,garrow,gm','Trust none of them.','words',1,NULL,NULL,NULL,NULL);
INSERT INTO "events" VALUES(9,'maren','gm,ilse,garrow,maren','','pass',1,NULL,NULL,NULL,NULL);
INSERT INTO "events" VALUES(10,'garrow','gm,ilse,garrow,maren','Stand back.','words',1,NULL,NULL,NULL,NULL);
INSERT INTO "events" VALUES(11,'garrow','gm,ilse,garrow,maren','Shoulder the barred door.','attempt',1,NULL,NULL,NULL,NULL);
INSERT INTO "events" VALUES(12,'ilse','gm,ilse,garrow,maren','I''ll take the loft.','words',1,NULL,NULL,NULL,NULL);
INSERT INTO "events" VALUES(13,'ilse','gm,ilse,garrow,maren','Climb the mill wheel.','attempt',1,NULL,NULL,NULL,NULL);
INSERT INTO "events" VALUES(14,NULL,'gm,ilse,garrow,maren','To break it, or to test it?','clarification',1,NULL,'garrow',NULL,NULL);
INSERT INTO "events" VALUES(15,'garrow','gm,ilse,garrow,maren','Shoulder the barred door.','withdrawal',1,NULL,NULL,NULL,NULL);
INSERT INTO "events" VALUES(16,NULL,'gm,ilse,garrow,maren','Which side of the wheel?','clarification',1,NULL,'ilse',NULL,NULL);
INSERT INTO "events" VALUES(17,'ilse','gm,ilse,garrow,maren','The dry side.','clarified',1,NULL,NULL,NULL,NULL);
INSERT INTO "events" VALUES(18,NULL,'gm,ilse,garrow,maren','The wheel turns.','check',1,NULL,'ilse',NULL,NULL);
INSERT INTO "events" VALUES(19,'ilse','gm,ilse,garrow,maren','','roll',1,NULL,'ilse',NULL,NULL);
INSERT INTO "events" VALUES(20,NULL,'gm,ilse,garrow,maren','','outcome',1,NULL,'ilse',NULL,NULL);
INSERT INTO "events" VALUES(21,NULL,'gm,ilse,garrow,maren','The wheel groans under her.','narration',1,NULL,'ilse',NULL,NULL);
INSERT INTO "events" VALUES(22,NULL,'gm,ilse,garrow,maren','Mind the men up there!','speech',1,'Odile Fenn','ilse',NULL,NULL);
INSERT INTO "events" VALUES(23,NULL,'gm,ilse,garrow,maren','','opening',2,NULL,NULL,NULL,NULL);
INSERT INTO "events" VALUES(24,NULL,'gm,ilse,garrow,maren','A shutter bangs open above the wheel.','narration',2,NULL,NULL,NULL,NULL);
INSERT INTO "events" VALUES(25,NULL,'gm,ilse,garrow,maren','The party stops here.',NULL,NULL,NULL,NULL,NULL,NULL);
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
INSERT INTO "questions" VALUES(1,1,'garrow',0,'Is the door barred?',2,'can_tell');
INSERT INTO "questions" VALUES(2,1,'maren',1,'Do I know that mark?',3,'would_have_to_try');
CREATE TABLE requests (
                 seat TEXT NOT NULL,
                 key TEXT NOT NULL,
                 answer TEXT NOT NULL,
                 PRIMARY KEY (seat, key)
             );
INSERT INTO "requests" VALUES('gm','open_beat/{"beat":1,"parts":[{"words":"Rain drums on the yard of Sallow Mill."},{"speaker":"Odile Fenn","words":"Keep out of the race."}]}','Beat 1 is open. The table waits for the say of Ilse Varrow, Garrow Teague and Maren Esk.');
INSERT INTO "requests" VALUES('garrow','ask_gm/{"beat":1,"words":"Is the door barred?"}','Asked the GM. Everyone present sees the question and its answer. You have asked 1 of your 3 questions in beat 1.');
INSERT INTO "requests" VALUES('gm','answer_question/{"kind":"can_tell","question":1,"words":"From inside, by the sound of it."}','Answered question 1, from Garrow Teague. Everyone present sees the answer.');
INSERT INTO "requests" VALUES('maren','ask_gm/{"alone":true,"beat":1,"words":"Do I know that mark?"}','Asked the GM alone. Only you and the GM see the question and its answer. You have asked 1 of your 3 questions in beat 1.');
INSERT INTO "requests" VALUES('gm','answer_question/{"kind":"would_have_to_try","question":2,"words":"Only from close by."}','Answered question 2, from Maren Esk. Only Maren Esk and you see the answer.');
INSERT INTO "requests" VALUES('maren','say/{"beat":1,"pass":true,"to":"Garrow","words":"Trust none of them."}','Said in beat 1. Your words were heard privately by Garrow Teague and the GM. Everyone present sees that you pass.');
INSERT INTO "requests" VALUES('garrow','say/{"attempt":"Shoulder the barred door.","beat":1,"words":"Stand back."}','Said in beat 1. Your words were heard by Ilse Varrow, Maren Esk and the GM. Everyone present sees your attempt.');
INSERT INTO "requests" VALUES('ilse','1273dc4b1e27f9b9ed8b54cf58c57b0d','Said in beat 1. Your words were heard by Garrow Teague, Maren Esk and the GM. Everyone present sees your attempt.');
INSERT INTO "requests" VALUES('gm','ask_about_attempt/{"beat":1,"pc":"Garrow","words":"To break it, or to test it?"}','You asked Garrow Teague about the attempt. The table waits for Garrow Teague to answer, or to withdraw it.');
INSERT INTO "requests" VALUES('garrow','withdraw_attempt/{"beat":1}','You withdrew your attempt in beat 1. It is not made, and your words stand.');
INSERT INTO "requests" VALUES('gm','ask_about_attempt/{"beat":1,"pc":"Ilse","words":"Which side of the wheel?"}','You asked Ilse Varrow about the attempt. The table waits for Ilse Varrow to answer, or to withdraw it.');
INSERT INTO "requests" VALUES('ilse','e480e50f1db323471729f1108e77ad3b','Your answer is recorded with your attempt in beat 1. Everyone present sees it, and the GM resolves the attempt.');
INSERT INTO "requests" VALUES('gm','call_check/{"beat":1,"difficulty":"likely","pc":"Ilse","risk":"The wheel turns."}','You called a check on Ilse Varrow''s attempt: likely, 6 or more on two dice. The table waits for Ilse Varrow to roll or to withdraw the attempt.');
INSERT INTO "requests" VALUES('ilse','74e28d32e55aa3edef9c63fcdb02ecfc','You rolled 4 and 4, 8 against 6 or more: a success. Everyone present sees the roll, and the GM tells what follows.');
INSERT INTO "requests" VALUES('gm','narrate_outcome/{"beat":1,"parts":[{"words":"The wheel groans under her."},{"speaker":"Odile Fenn","words":"Mind the men up there!"}],"pc":"Ilse"}','Ilse Varrow''s attempt is resolved, and no attempt of beat 1 is left to resolve. Open beat 2 next.');
INSERT INTO "requests" VALUES('gm','open_beat/{"beat":2,"parts":[{"words":"A shutter bangs open above the wheel."}]}','Beat 2 is open. The table waits for the say of Ilse Varrow, Garrow Teague and Maren Esk.');
INSERT INTO "requests" VALUES('ilse','940b91cfb147b6f72fc5b6baf6c9e153','The party stops here.');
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
INSERT INTO "says" VALUES(1,'garrow',2,'Shoulder the barred door.','withdrawn','To break it, or to test it?',NULL,NULL,NULL,NULL,NULL);
INSERT INTO "says" VALUES(1,'ilse',3,'Climb the mill wheel.','resolved','Which side of the wheel?','The dry side.','likely','The wheel turns.',4,4);
COMMIT;
