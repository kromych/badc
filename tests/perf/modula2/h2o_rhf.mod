IMPLEMENTATION MODULE Kernel;

FROM MathC IMPORT sqrt, pow, exp, sin, cos, erf;

CONST
  Pi = 3.1415926535897932384626433832795;
  AngToBohr = 1.8897261254578281;
  HaToEv = 27.211386245988;
  NAO = 13;
  NOcc = 5;
  NVirt = NAO - NOcc;
  NCIS = NOcc * NVirt;

TYPE
  Primitives = ARRAY [0..5] OF REAL;
  CGTO = RECORD
    x, y, z: REAL;
    lx, ly, lz, count: INTEGER;
    alpha, coef: Primitives
  END;
  BoysValues = ARRAY [0..4] OF REAL;
  Triple = ARRAY [0..2] OF REAL;
  Matrix = ARRAY [0..NAO*NAO-1] OF REAL;
  Vector = ARRAY [0..NAO-1] OF REAL;
  Tensor = ARRAY [0..NAO-1], [0..NAO-1], [0..NAO-1], [0..NAO-1] OF REAL;

VAR
  basis: ARRAY [0..NAO-1] OF CGTO;
  nucPos: ARRAY [0..2] OF Triple;
  nucQ: Triple;
  eriAO, eriMO, tmp1, tmp2: Tensor;
  cisMat, cisVec: ARRAY [0..NCIS*NCIS-1] OF REAL;
  cisEval: ARRAY [0..NCIS-1] OF REAL;

PROCEDURE DoubleFact(n: INTEGER): REAL;
VAR r: REAL;
BEGIN
  r := 1.0;
  WHILE n > 1 DO r := r*FLOAT(n); DEC(n, 2) END;
  RETURN r
END DoubleFact;

PROCEDURE PrimNorm(a: REAL; lx, ly, lz: INTEGER): REAL;
VAR p, num, den: REAL;
BEGIN
  p := pow(2.0*a/Pi, 0.75);
  num := pow(4.0*a, 0.5*FLOAT(lx+ly+lz));
  den := sqrt(DoubleFact(2*lx-1)*DoubleFact(2*ly-1)*DoubleFact(2*lz-1));
  RETURN p*num/den
END PrimNorm;

PROCEDURE InitCGTO(VAR g: CGTO; y, z: REAL; lx, ly, lz, count: INTEGER;
                   VAR alpha, coef: Primitives);
VAR i: INTEGER;
BEGIN
  g.x := 0.0; g.y := y; g.z := z;
  g.lx := lx; g.ly := ly; g.lz := lz;
  g.count := count;
  FOR i := 0 TO count-1 DO
    g.alpha[i] := alpha[i];
    g.coef[i] := coef[i]*PrimNorm(alpha[i], lx, ly, lz)
  END
END InitCGTO;

(* Oxygen and hydrogen 6-31G basis in the yz plane. *)
PROCEDURE BuildBasis(r, theta: REAL);
VAR o1a, o1c, o2a, o2s, o2p, o3a, unit, h1a, h1c, h2a: Primitives;
    hy, hz: REAL;
BEGIN
  o1a[0] := 5484.671660; o1a[1] := 825.2349460; o1a[2] := 188.0469580;
  o1a[3] := 52.96450000; o1a[4] := 16.89757040; o1a[5] := 5.799635340;
  o1c[0] := 0.001831074430; o1c[1] := 0.01395017220; o1c[2] := 0.06844507810;
  o1c[3] := 0.2327143360; o1c[4] := 0.4701928980; o1c[5] := 0.3585208530;
  o2a[0] := 15.53961625; o2a[1] := 3.599933586; o2a[2] := 1.013761750;
  o2s[0] := -0.1107775495; o2s[1] := -0.1480262627; o2s[2] := 1.130767015;
  o2p[0] := 0.07087426823; o2p[1] := 0.3397528391; o2p[2] := 0.7271585773;
  o3a[0] := 0.2700058226; unit[0] := 1.0;
  h1a[0] := 18.73113696; h1a[1] := 2.825394365; h1a[2] := 0.6401216923;
  h1c[0] := 0.03349460434; h1c[1] := 0.2347269535; h1c[2] := 0.8137573261;
  h2a[0] := 0.1612777588;

  hy := r*sin(0.5*theta); hz := r*cos(0.5*theta);
  nucPos[0,0] := 0.0; nucPos[0,1] := 0.0; nucPos[0,2] := 0.0; nucQ[0] := 8.0;
  nucPos[1,0] := 0.0; nucPos[1,1] := hy; nucPos[1,2] := hz; nucQ[1] := 1.0;
  nucPos[2,0] := 0.0; nucPos[2,1] := -hy; nucPos[2,2] := hz; nucQ[2] := 1.0;

  InitCGTO(basis[0], 0.0, 0.0, 0, 0, 0, 6, o1a, o1c);
  InitCGTO(basis[1], 0.0, 0.0, 0, 0, 0, 3, o2a, o2s);
  InitCGTO(basis[2], 0.0, 0.0, 1, 0, 0, 3, o2a, o2p);
  InitCGTO(basis[3], 0.0, 0.0, 0, 1, 0, 3, o2a, o2p);
  InitCGTO(basis[4], 0.0, 0.0, 0, 0, 1, 3, o2a, o2p);
  InitCGTO(basis[5], 0.0, 0.0, 0, 0, 0, 1, o3a, unit);
  InitCGTO(basis[6], 0.0, 0.0, 1, 0, 0, 1, o3a, unit);
  InitCGTO(basis[7], 0.0, 0.0, 0, 1, 0, 1, o3a, unit);
  InitCGTO(basis[8], 0.0, 0.0, 0, 0, 1, 1, o3a, unit);
  InitCGTO(basis[9], hy, hz, 0, 0, 0, 3, h1a, h1c);
  InitCGTO(basis[10], hy, hz, 0, 0, 0, 1, h2a, unit);
  InitCGTO(basis[11], -hy, hz, 0, 0, 0, 3, h1a, h1c);
  InitCGTO(basis[12], -hy, hz, 0, 0, 0, 1, h2a, unit)
END BuildBasis;

PROCEDURE BoysEval(mMax: INTEGER; t: REAL; VAR f: BoysValues);
VAR m, mTop, k: INTEGER; expNeg, inv, term, sum, fm: REAL;
BEGIN
  IF t < 1.0E-7 THEN
    FOR m := 0 TO mMax DO
      f[m] := 1.0/FLOAT(2*m+1) - t/FLOAT(2*m+3) + 0.5*t*t/FLOAT(2*m+5)
    END;
    RETURN
  END;
  expNeg := exp(-t);
  IF t > 25.0 THEN
    inv := 0.5/t;
    f[0] := 0.5*sqrt(Pi/t)*erf(sqrt(t));
    FOR m := 0 TO mMax-1 DO f[m+1] := (FLOAT(2*m+1)*f[m] - expNeg)*inv END;
    RETURN
  END;

  mTop := mMax+12;
  term := 1.0/FLOAT(2*mTop+1);
  sum := term;
  k := 1;
  LOOP
    term := term*((2.0*t)/FLOAT(2*mTop+2*k+1));
    sum := sum+term;
    INC(k);
    IF (k = 40) OR (term < 1.0E-16*sum) THEN EXIT END
  END;
  fm := expNeg*sum;
  FOR m := mTop TO 1 BY -1 DO
    IF m <= mMax THEN f[m] := fm END;
    fm := (2.0*t*fm + expNeg)/FLOAT(2*m-1)
  END;
  f[0] := fm
END BoysEval;

PROCEDURE HermiteE(i, j, t: INTEGER; x, a, b: REAL): REAL;
VAR p, q: REAL;
BEGIN
  IF (t < 0) OR (t > i+j) THEN RETURN 0.0 END;
  p := a+b; q := a*b/p;
  IF (i = 0) AND (j = 0) THEN RETURN exp(-q*x*x) END;
  IF j = 0 THEN
    RETURN (1.0/(2.0*p))*HermiteE(i-1,0,t-1,x,a,b)
         - (q*x/a)*HermiteE(i-1,0,t,x,a,b)
         + FLOAT(t+1)*HermiteE(i-1,0,t+1,x,a,b)
  END;
  RETURN (1.0/(2.0*p))*HermiteE(i,j-1,t-1,x,a,b)
       + (q*x/b)*HermiteE(i,j-1,t,x,a,b)
       + FLOAT(t+1)*HermiteE(i,j-1,t+1,x,a,b)
END HermiteE;

PROCEDURE HermiteR(t, u, v, n: INTEGER; p, x, y, z: REAL; VAR f: BoysValues): REAL;
VAR r: REAL; k: INTEGER;
BEGIN
  IF (t = 0) AND (u = 0) AND (v = 0) THEN
    r := 1.0;
    FOR k := 1 TO n DO r := r*(-2.0*p) END;
    RETURN r*f[n]
  END;
  IF t > 0 THEN
    r := x*HermiteR(t-1,u,v,n+1,p,x,y,z,f);
    IF t > 1 THEN r := r + FLOAT(t-1)*HermiteR(t-2,u,v,n+1,p,x,y,z,f) END
  ELSIF u > 0 THEN
    r := y*HermiteR(0,u-1,v,n+1,p,x,y,z,f);
    IF u > 1 THEN r := r + FLOAT(u-1)*HermiteR(0,u-2,v,n+1,p,x,y,z,f) END
  ELSE
    r := z*HermiteR(0,0,v-1,n+1,p,x,y,z,f);
    IF v > 1 THEN r := r + FLOAT(v-1)*HermiteR(0,0,v-2,n+1,p,x,y,z,f) END
  END;
  RETURN r
END HermiteR;

PROCEDURE Overlap(a: REAL; VAR ga: CGTO; b: REAL; VAR gb: CGTO;
                  lx, ly, lz: INTEGER): REAL;
VAR sx, sy, sz: REAL;
BEGIN
  sx := HermiteE(ga.lx,lx,0,ga.x-gb.x,a,b);
  sy := HermiteE(ga.ly,ly,0,ga.y-gb.y,a,b);
  sz := HermiteE(ga.lz,lz,0,ga.z-gb.z,a,b);
  RETURN pow(Pi/(a+b),1.5)*sx*sy*sz
END Overlap;

PROCEDURE Kinetic(a: REAL; VAR ga: CGTO; b: REAL; VAR gb: CGTO): REAL;
VAR x, y, z: INTEGER; t0, t1, t2: REAL;
BEGIN
  x := gb.lx; y := gb.ly; z := gb.lz;
  t0 := b*FLOAT(2*(x+y+z)+3)*Overlap(a,ga,b,gb,x,y,z);
  t1 := -2.0*b*b*(Overlap(a,ga,b,gb,x+2,y,z) + Overlap(a,ga,b,gb,x,y+2,z)
                   + Overlap(a,ga,b,gb,x,y,z+2));
  t2 := 0.0;
  IF x >= 2 THEN t2 := t2 + FLOAT(x*(x-1))*Overlap(a,ga,b,gb,x-2,y,z) END;
  IF y >= 2 THEN t2 := t2 + FLOAT(y*(y-1))*Overlap(a,ga,b,gb,x,y-2,z) END;
  IF z >= 2 THEN t2 := t2 + FLOAT(z*(z-1))*Overlap(a,ga,b,gb,x,y,z-2) END;
  RETURN t0 + t1 - 0.5*t2
END Kinetic;

PROCEDURE Expansion(a: REAL; VAR ga: CGTO; b: REAL; VAR gb: CGTO;
                    VAR ex, ey, ez: Triple);
VAR k: INTEGER;
BEGIN
  FOR k := 0 TO ga.lx+gb.lx DO ex[k] := HermiteE(ga.lx,gb.lx,k,ga.x-gb.x,a,b) END;
  FOR k := 0 TO ga.ly+gb.ly DO ey[k] := HermiteE(ga.ly,gb.ly,k,ga.y-gb.y,a,b) END;
  FOR k := 0 TO ga.lz+gb.lz DO ez[k] := HermiteE(ga.lz,gb.lz,k,ga.z-gb.z,a,b) END
END Expansion;

PROCEDURE Nuclear(a: REAL; VAR ga: CGTO; b: REAL; VAR gb: CGTO; VAR center: Triple): REAL;
VAR p, x, y, z, sum: REAL;
    t, u, v, tx, uy, vz: INTEGER;
    f: BoysValues; ex, ey, ez: Triple;
BEGIN
  p := a+b;
  x := (a*ga.x + b*gb.x)/p - center[0];
  y := (a*ga.y + b*gb.y)/p - center[1];
  z := (a*ga.z + b*gb.z)/p - center[2];
  tx := ga.lx+gb.lx; uy := ga.ly+gb.ly; vz := ga.lz+gb.lz;
  BoysEval(tx+uy+vz, p*(x*x+y*y+z*z), f);
  Expansion(a, ga, b, gb, ex, ey, ez);
  sum := 0.0;
  FOR t := 0 TO tx DO
    FOR u := 0 TO uy DO
      FOR v := 0 TO vz DO
        sum := sum + ex[t]*ey[u]*ez[v]*HermiteR(t,u,v,0,p,x,y,z,f)
      END
    END
  END;
  RETURN (2.0*Pi/p)*sum
END Nuclear;

(* Electron repulsion integral for four primitive Gaussians. *)
PROCEDURE PrimitiveERI(VAR ga, gb, gc, gd: CGTO; ia, ib, ic, id: INTEGER): REAL;
VAR a, b, c, d, p, q, alpha, x, y, z, sign, e1, e2, sum: REAL;
    t, u, v, tau, nu, phi, tx, uy, vz, tx2, uy2, vz2: INTEGER;
    f: BoysValues; ex1, ey1, ez1, ex2, ey2, ez2: Triple;
BEGIN
  a := ga.alpha[ia]; b := gb.alpha[ib]; c := gc.alpha[ic]; d := gd.alpha[id];
  p := a+b; q := c+d;
  alpha := p*q/(p+q);
  x := (a*ga.x + b*gb.x)/p - (c*gc.x + d*gd.x)/q;
  y := (a*ga.y + b*gb.y)/p - (c*gc.y + d*gd.y)/q;
  z := (a*ga.z + b*gb.z)/p - (c*gc.z + d*gd.z)/q;
  tx := ga.lx+gb.lx; uy := ga.ly+gb.ly; vz := ga.lz+gb.lz;
  tx2 := gc.lx+gd.lx; uy2 := gc.ly+gd.ly; vz2 := gc.lz+gd.lz;
  BoysEval(tx+uy+vz+tx2+uy2+vz2, alpha*(x*x+y*y+z*z), f);
  Expansion(a, ga, b, gb, ex1, ey1, ez1);
  Expansion(c, gc, d, gd, ex2, ey2, ez2);
  sum := 0.0;
  FOR t := 0 TO tx DO
    FOR u := 0 TO uy DO
      FOR v := 0 TO vz DO
        e1 := ex1[t]*ey1[u]*ez1[v];
        IF e1 # 0.0 THEN
          FOR tau := 0 TO tx2 DO
            FOR nu := 0 TO uy2 DO
              FOR phi := 0 TO vz2 DO
                e2 := ex2[tau]*ey2[nu]*ez2[phi];
                IF e2 # 0.0 THEN
                  IF ODD(tau+nu+phi) THEN sign := -1.0 ELSE sign := 1.0 END;
                  sum := sum + sign*e1*e2*HermiteR(t+tau,u+nu,v+phi,0,alpha,x,y,z,f)
                END
              END
            END
          END
        END
      END
    END
  END;
  RETURN (2.0*pow(Pi,2.5)/(p*q*sqrt(p+q)))*sum
END PrimitiveERI;

PROCEDURE ContractedERI(VAR a, b, c, d: CGTO): REAL;
VAR ia, ib, ic, id: INTEGER; ca, cab, cabc, sum: REAL;
BEGIN
  sum := 0.0;
  FOR ia := 0 TO a.count-1 DO
    ca := a.coef[ia];
    FOR ib := 0 TO b.count-1 DO
      cab := ca*b.coef[ib];
      FOR ic := 0 TO c.count-1 DO
        cabc := cab*c.coef[ic];
        FOR id := 0 TO d.count-1 DO
          sum := sum + cabc*d.coef[id]*PrimitiveERI(a,b,c,d,ia,ib,ic,id)
        END
      END
    END
  END;
  RETURN sum
END ContractedERI;

(* Cyclic Jacobi rotations with eigenpairs sorted in ascending order. *)
PROCEDURE Jacobi(n: INTEGER; VAR a, values, vectors: ARRAY OF REAL);
VAR i, j, p, q, r, sweep, best: INTEGER;
    off, apq, app, aqq, tau, t, c, s, arp, arq, vrp, vrq, tmp: REAL;
BEGIN
  FOR i := 0 TO n-1 DO
    FOR j := 0 TO n-1 DO
      IF i = j THEN vectors[i*n+j] := 1.0 ELSE vectors[i*n+j] := 0.0 END
    END
  END;
  sweep := 0;
  LOOP
    IF sweep = 60 THEN EXIT END;
    INC(sweep);
    off := 0.0;
    FOR p := 0 TO n-1 DO
      FOR q := p+1 TO n-1 DO
        apq := a[p*n+q];
        off := off + apq*apq
      END
    END;
    IF off < 1.0E-28 THEN EXIT END;
    FOR p := 0 TO n-1 DO
      FOR q := p+1 TO n-1 DO
        apq := a[p*n+q];
        IF ABS(apq) >= 1.0E-16 THEN
          app := a[p*n+p];
          aqq := a[q*n+q];
          tau := (aqq - app) / (2.0 * apq);
          IF tau >= 0.0 THEN
            t := 1.0 / (tau + sqrt(1.0 + tau*tau))
          ELSE
            t := -1.0 / (-tau + sqrt(1.0 + tau*tau))
          END;
          c := 1.0 / sqrt(1.0 + t*t);
          s := t*c;
          a[p*n+p] := app - t*apq;
          a[q*n+q] := aqq + t*apq;
          a[p*n+q] := 0.0;
          a[q*n+p] := 0.0;
          FOR r := 0 TO n-1 DO
            IF (r # p) AND (r # q) THEN
              arp := a[r*n+p]; arq := a[r*n+q];
              a[r*n+p] := c*arp - s*arq;
              a[p*n+r] := a[r*n+p];
              a[r*n+q] := s*arp + c*arq;
              a[q*n+r] := a[r*n+q]
            END;
            vrp := vectors[r*n+p]; vrq := vectors[r*n+q];
            vectors[r*n+p] := c*vrp - s*vrq;
            vectors[r*n+q] := s*vrp + c*vrq
          END
        END
      END
    END
  END;
  FOR i := 0 TO n-1 DO values[i] := a[i*n+i] END;
  FOR i := 0 TO n-1 DO
    best := i;
    FOR j := i+1 TO n-1 DO
      IF values[j] < values[best] THEN best := j END
    END;
    IF best # i THEN
      tmp := values[i]; values[i] := values[best]; values[best] := tmp;
      FOR r := 0 TO n-1 DO
        tmp := vectors[r*n+i];
        vectors[r*n+i] := vectors[r*n+best];
        vectors[r*n+best] := tmp
      END
    END
  END
END Jacobi;

PROCEDURE NuclearEnergy(): REAL;
VAR a, b: INTEGER; dx, dy, dz, sum: REAL;
BEGIN
  sum := 0.0;
  FOR a := 0 TO 2 DO
    FOR b := a+1 TO 2 DO
      dx := nucPos[a,0]-nucPos[b,0];
      dy := nucPos[a,1]-nucPos[b,1];
      dz := nucPos[a,2]-nucPos[b,2];
      sum := sum + nucQ[a]*nucQ[b]/sqrt(dx*dx+dy*dy+dz*dz)
    END
  END;
  RETURN sum
END NuclearEnergy;

PROCEDURE Integrals(VAR s, core: Matrix);
VAR i, j, k, l, ia, ib, nucleus, ij, kl: INTEGER;
    a, b, cc, sij, tij, vij, v: REAL;
BEGIN
  FOR i := 0 TO NAO-1 DO
    FOR j := i TO NAO-1 DO
      sij := 0.0; tij := 0.0; vij := 0.0;
      FOR ia := 0 TO basis[i].count-1 DO
        FOR ib := 0 TO basis[j].count-1 DO
          cc := basis[i].coef[ia]*basis[j].coef[ib];
          a := basis[i].alpha[ia]; b := basis[j].alpha[ib];
          sij := sij + cc*Overlap(a,basis[i],b,basis[j],
                                 basis[j].lx,basis[j].ly,basis[j].lz);
          tij := tij + cc*Kinetic(a,basis[i],b,basis[j]);
          FOR nucleus := 0 TO 2 DO
            vij := vij - nucQ[nucleus]*cc*Nuclear(a,basis[i],b,basis[j],nucPos[nucleus])
          END
        END
      END;
      s[i*NAO+j] := sij; s[j*NAO+i] := sij;
      core[i*NAO+j] := tij+vij; core[j*NAO+i] := tij+vij
    END
  END;

  FOR i := 0 TO NAO-1 DO
    FOR j := 0 TO i DO
      ij := i*(i+1) DIV 2 + j;
      FOR k := 0 TO NAO-1 DO
        FOR l := 0 TO k DO
          kl := k*(k+1) DIV 2 + l;
          IF ij >= kl THEN
            v := ContractedERI(basis[i],basis[j],basis[k],basis[l]);
            eriAO[i,j,k,l] := v; eriAO[j,i,k,l] := v;
            eriAO[i,j,l,k] := v; eriAO[j,i,l,k] := v;
            eriAO[k,l,i,j] := v; eriAO[l,k,i,j] := v;
            eriAO[k,l,j,i] := v; eriAO[l,k,j,i] := v
          END
        END
      END
    END
  END
END Integrals;

(* Symmetric orthogonalization followed by the restricted Hartree-Fock iterations. *)
PROCEDURE SCF(VAR overlap, core, c: Matrix; VAR eps: Vector): REAL;
VAR d, f, fp, tmp, cp, x, svec: Matrix;
    seval: Vector; i, j, k, l, m, iter: INTEGER;
    s, g, elec, prev, maxDiff, dnew, diff: REAL;
BEGIN
  Jacobi(NAO, overlap, seval, svec);
  FOR i := 0 TO NAO-1 DO
    FOR j := 0 TO NAO-1 DO
      s := 0.0;
      FOR k := 0 TO NAO-1 DO
        s := s + svec[i*NAO+k]*(1.0/sqrt(seval[k]))*svec[j*NAO+k]
      END;
      x[i*NAO+j] := s;
      d[i*NAO+j] := 0.0
    END
  END;
  prev := 0.0; iter := 0;
  LOOP
    FOR i := 0 TO NAO-1 DO
      FOR j := 0 TO NAO-1 DO
        g := 0.0;
        FOR k := 0 TO NAO-1 DO
          FOR l := 0 TO NAO-1 DO
            g := g + d[k*NAO+l]*(2.0*eriAO[i,j,k,l] - eriAO[i,k,j,l])
          END
        END;
        f[i*NAO+j] := core[i*NAO+j]+g
      END
    END;
    elec := 0.0;
    FOR i := 0 TO NAO-1 DO
      FOR j := 0 TO NAO-1 DO
        elec := elec + d[i*NAO+j]*(core[i*NAO+j]+f[i*NAO+j])
      END
    END;
    FOR i := 0 TO NAO-1 DO
      FOR j := 0 TO NAO-1 DO
        s := 0.0;
        FOR k := 0 TO NAO-1 DO s := s + f[i*NAO+k]*x[k*NAO+j] END;
        tmp[i*NAO+j] := s
      END
    END;
    FOR i := 0 TO NAO-1 DO
      FOR j := 0 TO NAO-1 DO
        s := 0.0;
        FOR k := 0 TO NAO-1 DO s := s + x[k*NAO+i]*tmp[k*NAO+j] END;
        fp[i*NAO+j] := s
      END
    END;
    Jacobi(NAO, fp, eps, cp);
    FOR i := 0 TO NAO-1 DO
      FOR j := 0 TO NAO-1 DO
        s := 0.0;
        FOR k := 0 TO NAO-1 DO s := s + x[i*NAO+k]*cp[k*NAO+j] END;
        c[i*NAO+j] := s
      END
    END;
    maxDiff := 0.0;
    FOR i := 0 TO NAO-1 DO
      FOR j := 0 TO NAO-1 DO
        dnew := 0.0;
        FOR m := 0 TO NOcc-1 DO dnew := dnew + c[i*NAO+m]*c[j*NAO+m] END;
        diff := ABS(dnew-d[i*NAO+j]);
        IF diff > maxDiff THEN maxDiff := diff END;
        d[i*NAO+j] := dnew
      END
    END;
    IF (iter > 0) AND (ABS(elec-prev) < 1.0E-12) AND (maxDiff < 1.0E-10) THEN EXIT END;
    prev := elec;
    INC(iter);
    IF iter = 80 THEN EXIT END
  END;
  RETURN elec
END SCF;

(* Transform one index at a time from atomic to molecular orbitals. *)
PROCEDURE Transform(VAR c: Matrix);
VAR i, j, k, l, p, q, r, s: INTEGER; sum: REAL;
BEGIN
  FOR p := 0 TO NAO-1 DO
    FOR j := 0 TO NAO-1 DO
      FOR k := 0 TO NAO-1 DO
        FOR l := 0 TO NAO-1 DO
          sum := 0.0;
          FOR i := 0 TO NAO-1 DO sum := sum + c[i*NAO+p]*eriAO[i,j,k,l] END;
          tmp1[p,j,k,l] := sum
        END
      END
    END
  END;
  FOR p := 0 TO NAO-1 DO
    FOR q := 0 TO NAO-1 DO
      FOR k := 0 TO NAO-1 DO
        FOR l := 0 TO NAO-1 DO
          sum := 0.0;
          FOR j := 0 TO NAO-1 DO sum := sum + c[j*NAO+q]*tmp1[p,j,k,l] END;
          tmp2[p,q,k,l] := sum
        END
      END
    END
  END;
  FOR p := 0 TO NAO-1 DO
    FOR q := 0 TO NAO-1 DO
      FOR r := 0 TO NAO-1 DO
        FOR l := 0 TO NAO-1 DO
          sum := 0.0;
          FOR k := 0 TO NAO-1 DO sum := sum + c[k*NAO+r]*tmp2[p,q,k,l] END;
          tmp1[p,q,r,l] := sum
        END
      END
    END
  END;
  FOR p := 0 TO NAO-1 DO
    FOR q := 0 TO NAO-1 DO
      FOR r := 0 TO NAO-1 DO
        FOR s := 0 TO NAO-1 DO
          sum := 0.0;
          FOR l := 0 TO NAO-1 DO sum := sum + c[l*NAO+s]*tmp1[p,q,r,l] END;
          eriMO[p,q,r,s] := sum
        END
      END
    END
  END
END Transform;

PROCEDURE MP2(VAR eps: Vector): REAL;
VAR i, j, a, b: INTEGER; iajb, ibja, sum: REAL;
BEGIN
  sum := 0.0;
  FOR i := 0 TO NOcc-1 DO
    FOR j := 0 TO NOcc-1 DO
      FOR a := NOcc TO NAO-1 DO
        FOR b := NOcc TO NAO-1 DO
          iajb := eriMO[i,a,j,b];
          ibja := eriMO[i,b,j,a];
          sum := sum + iajb*(2.0*iajb - ibja)/(eps[i]+eps[j]-eps[a]-eps[b])
        END
      END
    END
  END;
  RETURN sum
END MP2;

PROCEDURE SingletCIS(VAR eps: Vector);
VAR i, j, a, b, row, col: INTEGER; v: REAL;
BEGIN
  FOR i := 0 TO NOcc-1 DO
    FOR a := 0 TO NVirt-1 DO
      row := i*NVirt+a;
      FOR j := 0 TO NOcc-1 DO
        FOR b := 0 TO NVirt-1 DO
          col := j*NVirt+b;
          v := 2.0*eriMO[i,a+NOcc,j,b+NOcc] - eriMO[i,j,a+NOcc,b+NOcc];
          IF (i = j) AND (a = b) THEN v := v + (eps[a+NOcc] - eps[i]) END;
          cisMat[row*NCIS+col] := v
        END
      END
    END
  END;
  Jacobi(NCIS, cisMat, cisEval, cisVec)
END SingletCIS;

PROCEDURE bench(n: INTEGER): REAL;
VAR s: INTEGER; overlap, core, c: Matrix; eps: Vector;
    rEq, theta, nuclear, rhf, mp2, eqRHF, eqMP2, cis1, cis2, scan: REAL;
BEGIN
  IF n <= 0 THEN RETURN -1.0 END;
  rEq := 0.9572*AngToBohr;
  theta := 104.52*(Pi/180.0);
  scan := 0.0;
  FOR s := 0 TO n-1 DO
    BuildBasis(rEq+0.02*FLOAT(s), theta);
    nuclear := NuclearEnergy();
    Integrals(overlap, core);
    rhf := SCF(overlap, core, c, eps) + nuclear;
    Transform(c);
    mp2 := MP2(eps);
    SingletCIS(eps);
    IF s = 0 THEN
      eqRHF := rhf; eqMP2 := mp2;
      cis1 := cisEval[0]*HaToEv; cis2 := cisEval[1]*HaToEv
    END;
    scan := scan + (rhf + mp2)
  END;
  IF (ABS(eqRHF + 75.9839) > 0.005) OR (ABS(eqMP2 + 0.134) > 0.015)
     OR (cis1 < 7.0) OR (cis1 > 11.5) OR (cis2 <= cis1) OR (scan >= 0.0)
  THEN RETURN -1.0 END;
  RETURN eqRHF + eqMP2 + cis1 + cis2
END bench;

END Kernel.
