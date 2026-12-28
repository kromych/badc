/// Integers for the exact conversions between floating-point numbers and decimal ones.
mod __big {
    /// An unsigned integer of at most `32 * N` bits.
    #[derive(Copy, Clone)]
    pub struct Big<const N: usize> {
        limbs: [u32; N],
        /// How many of the limbs are in use; the others are zero.
        len: usize,
    }

    impl<const N: usize> Big<N> {
        pub fn new(n: u64) -> Self {
            let mut limbs = [0; N];
            limbs[0] = n as u32;
            limbs[1] = (n >> 32) as u32;
            Big { limbs, len: 2 }
        }
        pub fn mul(&mut self, factor: u32) {
            self.mul_add(factor, 0);
        }
        pub fn mul_add(&mut self, factor: u32, more: u32) {
            let mut carry = more as u64;
            for limb in &mut self.limbs[..self.len] {
                carry += *limb as u64 * factor as u64;
                *limb = carry as u32;
                carry >>= 32;
            }
            if carry > 0 {
                self.limbs[self.len] = carry as u32;
                self.len += 1;
            }
        }
        pub fn shl(&mut self, bits: usize) {
            let limbs = bits / 32;
            self.limbs.copy_within(..self.len, limbs);
            self.limbs[..limbs].fill(0);
            self.len += limbs;
            self.mul(1 << (bits % 32));
        }
        pub fn mul_pow10(&mut self, n: usize) {
            self.mul_pow5(n);
            self.shl(n);
        }
        pub fn mul_pow5(&mut self, n: usize) {
            // The largest power of five in 32 bits.
            const STEP: usize = 13;
            for _ in 0..n / STEP {
                self.mul(5u32.pow(STEP as u32));
            }
            self.mul(5u32.pow((n % STEP) as u32));
        }
        pub fn plus(&self, other: &Self) -> Self {
            let mut out = *self;
            out.len = self.len.max(other.len);
            let mut carry = 0;
            for i in 0..out.len {
                carry += self.limbs[i] as u64 + other.limbs[i] as u64;
                out.limbs[i] = carry as u32;
                carry >>= 32;
            }
            if carry > 0 {
                out.limbs[out.len] = carry as u32;
                out.len += 1;
            }
            out
        }
        /// Subtracts a number that is not larger.
        pub fn sub(&mut self, other: &Self) {
            let mut borrow = false;
            for i in 0..self.len {
                let (a, under) = self.limbs[i].overflowing_sub(other.limbs[i]);
                let (b, under_again) = a.overflowing_sub(borrow as u32);
                self.limbs[i] = b;
                borrow = under || under_again;
            }
            while self.len > 0 && self.limbs[self.len - 1] == 0 {
                self.len -= 1;
            }
        }
        pub fn cmp(&self, other: &Self) -> crate::cmp::Ordering {
            let len = self.len.max(other.len);
            self.limbs[..len].iter().rev().cmp(other.limbs[..len].iter().rev())
        }
        pub fn is_zero(&self) -> bool {
            self.limbs[..self.len].iter().all(|limb| *limb == 0)
        }
    }
}
