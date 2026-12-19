(* Interactive 2D acoustic wave equation PDE solver in Modula-2. *)
MODULE WavePde;

FROM SYSTEM IMPORT ADR;
FROM RealMath IMPORT exp;
FROM Playground IMPORT
  pg_init, pg_frame, pg_clear, pg_blit_ex, pg_rect, pg_text,
  pg_slider_f, pg_button, pg_mouse,
  PG_PIXFMT_RGBA8, PG_FILTER_LINEAR, PG_MOUSE_LEFT;

CONST
  GW = 128;
  GH = 96;

VAR
  uPrev, uCurr, uNext: ARRAY [0..GH-1], [0..GW-1] OF REAL;
  pixels: ARRAY [0..GH*GW-1] OF CARDINAL;
  frame, step, x, y: INTEGER;
  c, c2, damp, lap, mx, my: REAL;
  mb: CARDINAL;

PROCEDURE PackRgb(r, g, b: INTEGER): CARDINAL;
BEGIN
  IF r < 0 THEN r := 0 ELSIF r > 255 THEN r := 255 END;
  IF g < 0 THEN g := 0 ELSIF g > 255 THEN g := 255 END;
  IF b < 0 THEN b := 0 ELSIF b > 255 THEN b := 255 END;
  RETURN 0FF000000H + CARDINAL(b) * 65536 + CARDINAL(g) * 256 + CARDINAL(r);
END PackRgb;

PROCEDURE CoolwarmPx(t: REAL): CARDINAL;
VAR f: REAL;
BEGIN
  IF t < 0.0 THEN t := 0.0 ELSIF t > 1.0 THEN t := 1.0 END;
  IF t < 0.5 THEN
    f := t * 2.0;
    RETURN PackRgb(TRUNC(59.0 + 162.0 * f), TRUNC(76.0 + 145.0 * f), TRUNC(192.0 + 29.0 * f));
  ELSE
    f := (t - 0.5) * 2.0;
    RETURN PackRgb(TRUNC(221.0 - 41.0 * f), TRUNC(221.0 - 217.0 * f), TRUNC(221.0 - 183.0 * f));
  END;
END CoolwarmPx;

PROCEDURE DropRipple(cx, cy: INTEGER; amp: REAL);
VAR ix, iy: INTEGER; dx, dy, g: REAL;
BEGIN
  FOR iy := cy - 6 TO cy + 6 DO
    IF (iy > 1) AND (iy < GH - 2) THEN
      FOR ix := cx - 6 TO cx + 6 DO
        IF (ix > 1) AND (ix < GW - 2) THEN
          dx := FLOAT(ix - cx);
          dy := FLOAT(iy - cy);
          g := amp * exp(-(dx * dx + dy * dy) / 7.5);
          uCurr[iy, ix] := uCurr[iy, ix] + g;
          uPrev[iy, ix] := uPrev[iy, ix] + g * 0.92;
        END;
      END;
    END;
  END;
END DropRipple;

PROCEDURE ResetField;
VAR ix, iy: INTEGER;
BEGIN
  FOR iy := 0 TO GH - 1 DO
    FOR ix := 0 TO GW - 1 DO
      uPrev[iy, ix] := 0.0;
      uCurr[iy, ix] := 0.0;
      uNext[iy, ix] := 0.0;
    END;
  END;
  DropRipple(GW DIV 3, GH DIV 2, 1.35);
  DropRipple(2 * GW DIV 3, GH DIV 2, -1.35);
END ResetField;

BEGIN
  IF pg_init(640, 480, "2D Wave Equation PDE (Modula-2)") = 0 THEN RETURN END;
  ResetField;
  frame := 0;
  WHILE pg_frame() # 0 DO
    c := pg_slider_f("speed", "Wave c", 0.10, 0.65, 0.44, 0.01);
    damp := pg_slider_f("damp", "Damping", 0.960, 0.999, 0.992, 0.001);
    IF pg_button("drop", "Drop Wave") # 0 THEN
      DropRipple(20 + ((frame * 37) MOD (GW - 40)), 18 + ((frame * 53) MOD (GH - 36)), 1.4);
    END;
    IF pg_button("reset", "Reset") # 0 THEN ResetField END;

    pg_mouse(mx, my, mb);
    IF (mb MOD 2) = PG_MOUSE_LEFT THEN
      DropRipple(TRUNC(mx * FLOAT(GW) / 640.0), TRUNC(my * FLOAT(GH) / 480.0), 0.85);
    END;

    c2 := c * c;
    FOR step := 1 TO 2 DO
      FOR y := 1 TO GH - 2 DO
        FOR x := 1 TO GW - 2 DO
          lap := uCurr[y, x - 1] + uCurr[y, x + 1] + uCurr[y - 1, x] + uCurr[y + 1, x] - 4.0 * uCurr[y, x];
          uNext[y, x] := (2.0 * uCurr[y, x] - uPrev[y, x] + c2 * lap) * damp;
        END;
      END;
      FOR y := 0 TO GH - 1 DO
        FOR x := 0 TO GW - 1 DO
          uPrev[y, x] := uCurr[y, x];
          uCurr[y, x] := uNext[y, x];
        END;
      END;
    END;

    FOR y := 0 TO GH - 1 DO
      FOR x := 0 TO GW - 1 DO
        pixels[y * GW + x] := CoolwarmPx(0.5 + uCurr[y, x] * 0.75);
      END;
    END;

    pg_clear(0C1018FFH);
    pg_blit_ex(ADR(pixels), GW, GH, 0, PG_PIXFMT_RGBA8, 0.0, 0.0, 640.0, 480.0, PG_FILTER_LINEAR);
    pg_rect(10.0, 10.0, 400.0, 24.0, 0A0E16BEH);
    pg_text(18.0, 15.0, 13.0, 0EBF0FAFFH, "2D Wave PDE (Modula-2) | click to inject ripples");
    INC(frame);
  END;
END WavePde.
