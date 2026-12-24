MODULE KeepMain;
IMPORT Keep, cio;

PROCEDURE Hook;
BEGIN
  cio.say("hook")
END Hook;

CONST hook = Hook;
VAR h: PROC; n: INTEGER;
BEGIN
  Keep.shared := 2; n := cio.bump(); h := hook; h;
  IF (Keep.shared = 2) AND (n = 40) THEN cio.say("main") END
END KeepMain.
