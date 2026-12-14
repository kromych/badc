(* Interactive 2D flocking boids in Modula-2. *)
MODULE Boids;

FROM RealMath IMPORT sqrt, sin, cos, arctan;
FROM Playground IMPORT
  pg_init, pg_frame, pg_dt, pg_clear, pg_rect, pg_tri, pg_text,
  pg_slider_f, pg_button;

CONST
  N = 75;

VAR
  bx, by, bvx, bvy: ARRAY [0..N-1] OF REAL;
  seed: CARDINAL;
  i, j, cnt: INTEGER;
  sepW, cohW, maxSpd, dt: REAL;
  sx, sy, ax, ay, cx, cy, dx, dy, d2, inv, invc, spd, ca, sa: REAL;

PROCEDURE FRand(): REAL;
BEGIN
  seed := (seed * 25173 + 13849) MOD 65536;
  RETURN FLOAT(seed) / 65536.0;
END FRand;

PROCEDURE Scatter;
VAR k: INTEGER; a: REAL;
BEGIN
  FOR k := 0 TO N - 1 DO
    bx[k] := 40.0 + FRand() * 560.0;
    by[k] := 40.0 + FRand() * 400.0;
    a := FRand() * 6.283185;
    bvx[k] := cos(a) * 110.0;
    bvy[k] := sin(a) * 110.0;
  END;
END Scatter;

BEGIN
  IF pg_init(640, 480, "2D Flocking Boids (Modula-2)") = 0 THEN RETURN END;
  seed := 4242;
  Scatter;

  WHILE pg_frame() # 0 DO
    sepW := pg_slider_f("sep", "Separation", 0.0, 3.0, 1.4, 0.1);
    cohW := pg_slider_f("coh", "Cohesion", 0.0, 3.0, 1.0, 0.1);
    maxSpd := pg_slider_f("spd", "Max Speed", 60.0, 260.0, 155.0, 5.0);
    IF pg_button("scatter", "Scatter") # 0 THEN Scatter END;

    dt := pg_dt();
    IF (dt <= 0.0) OR (dt > 0.05) THEN dt := 0.01667 END;

    FOR i := 0 TO N - 1 DO
      sx := 0.0; sy := 0.0; ax := 0.0; ay := 0.0; cx := 0.0; cy := 0.0;
      cnt := 0;
      FOR j := 0 TO N - 1 DO
        IF i # j THEN
          dx := bx[j] - bx[i];
          dy := by[j] - by[i];
          d2 := dx * dx + dy * dy;
          IF (d2 < 2600.0) AND (d2 > 1.0) THEN
            IF d2 < 480.0 THEN
              inv := 1.0 / sqrt(d2);
              sx := sx - dx * inv;
              sy := sy - dy * inv;
            END;
            ax := ax + bvx[j]; ay := ay + bvy[j];
            cx := cx + bx[j]; cy := cy + by[j];
            INC(cnt);
          END;
        END;
      END;
      IF cnt > 0 THEN
        invc := 1.0 / FLOAT(cnt);
        bvx[i] := bvx[i] + ((ax * invc - bvx[i]) * 1.4 + (cx * invc - bx[i]) * (0.9 * cohW) + sx * (55.0 * sepW)) * dt;
        bvy[i] := bvy[i] + ((ay * invc - bvy[i]) * 1.4 + (cy * invc - by[i]) * (0.9 * cohW) + sy * (55.0 * sepW)) * dt;
      END;
      spd := sqrt(bvx[i] * bvx[i] + bvy[i] * bvy[i]);
      IF spd > maxSpd THEN
        bvx[i] := bvx[i] * (maxSpd / spd);
        bvy[i] := bvy[i] * (maxSpd / spd);
      END;
    END;

    pg_clear(0B0F18FFH);
    FOR i := 0 TO N - 1 DO
      bx[i] := bx[i] + bvx[i] * dt;
      by[i] := by[i] + bvy[i] * dt;
      IF bx[i] < 0.0 THEN bx[i] := bx[i] + 640.0 ELSIF bx[i] >= 640.0 THEN bx[i] := bx[i] - 640.0 END;
      IF by[i] < 0.0 THEN by[i] := by[i] + 480.0 ELSIF by[i] >= 480.0 THEN by[i] := by[i] - 480.0 END;
      spd := sqrt(bvx[i] * bvx[i] + bvy[i] * bvy[i]) + 0.001;
      ca := bvx[i] / spd;
      sa := bvy[i] / spd;
      pg_tri(
        bx[i] + ca * 9.0, by[i] + sa * 9.0,
        bx[i] - ca * 6.0 - sa * 4.5, by[i] - sa * 6.0 + ca * 4.5,
        bx[i] - ca * 6.0 + sa * 4.5, by[i] - sa * 6.0 - ca * 4.5,
        5CD6FFFFH
      );
    END;
    pg_rect(10.0, 10.0, 360.0, 24.0, 0A0E16C0H);
    pg_text(18.0, 15.0, 13.0, 0EBF0FAFFH, "2D Boids (Modula-2) | tune sliders below");
  END;
END Boids.
