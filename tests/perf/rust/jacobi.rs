//! Cyclic Jacobi diagonalization of a real symmetric matrix.

pub type Square<const N: usize> = [[f64; N]; N];

/// Returns the eigenvalues of `a` in increasing order and leaves the eigenvectors in the
/// columns of `vectors`. Stops when the squares above the diagonal add up to less than
/// `tolerance`, and leaves elements below `skip` alone.
pub fn solve<const N: usize>(
    a: &mut Square<N>,
    vectors: &mut Square<N>,
    tolerance: f64,
    skip: f64,
) -> [f64; N] {
    for (i, row) in vectors.iter_mut().enumerate() {
        row.fill(0.0);
        row[i] = 1.0;
    }
    for _ in 0..60 {
        let mut off = 0.0;
        for (p, row) in a.iter().enumerate() {
            for apq in &row[p + 1..] {
                off += apq * apq;
            }
        }
        if off < tolerance {
            break;
        }
        for p in 0..N {
            for q in p + 1..N {
                if a[p][q].abs() >= skip {
                    rotate(a, vectors, p, q);
                }
            }
        }
    }
    let mut values = [0.0; N];
    for (i, value) in values.iter_mut().enumerate() {
        *value = a[i][i];
    }
    for i in 0..N {
        let mut best = i;
        for j in i + 1..N {
            if values[j] < values[best] {
                best = j;
            }
        }
        if best != i {
            values.swap(i, best);
            for row in vectors.iter_mut() {
                row.swap(i, best);
            }
        }
    }
    values
}

/// Rotates the axes `p` and `q` so that the element between them vanishes.
fn rotate<const N: usize>(a: &mut Square<N>, vectors: &mut Square<N>, p: usize, q: usize) {
    let (app, aqq, apq) = (a[p][p], a[q][q], a[p][q]);
    let tau = (aqq - app) / (2.0 * apq);
    let root = (1.0 + tau * tau).sqrt();
    let t = if tau >= 0.0 {
        1.0 / (tau + root)
    } else {
        -1.0 / (-tau + root)
    };
    let c = 1.0 / (1.0 + t * t).sqrt();
    let s = t * c;
    a[p][p] = app - t * apq;
    a[q][q] = aqq + t * apq;
    a[p][q] = 0.0;
    a[q][p] = 0.0;
    for r in 0..N {
        if r != p && r != q {
            let (arp, arq) = (a[r][p], a[r][q]);
            a[r][p] = c * arp - s * arq;
            a[p][r] = a[r][p];
            a[r][q] = s * arp + c * arq;
            a[q][r] = a[r][q];
        }
        let (vrp, vrq) = (vectors[r][p], vectors[r][q]);
        vectors[r][p] = c * vrp - s * vrq;
        vectors[r][q] = s * vrp + c * vrq;
    }
}
