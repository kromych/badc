
gcc_classification_builtins_read_the_encoding.aarch64:	file format elf64-littleaarch64

Disassembly of section .text:

<_start>:
               	mov	x29, #0x0               // =0
               	add	x2, x0, #0x0
               	mov	x0, sp
               	mov	x1, <entry_off>
               	movk	x1, #0x0, lsl #16
               	b	<addr>
               	brk	#0x1
               	brk	#0x1

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x2d0
               	str	wzr, [sp, #0x20]
               	adrp	x16, <page>
               	ldr	s0, [x16]
               	str	s0, [sp, #0x28]
               	mov	x16, #0x800000          // =8388608
               	fmov	s0, w16
               	str	s0, [sp, #0x30]
               	adrp	x16, <page>
               	ldr	s0, [x16, #0x4]
               	str	s0, [sp, #0x38]
               	mov	x16, #0x7f800000        // =2139095040
               	fmov	s0, w16
               	str	s0, [sp, #0x40]
               	mov	x16, #0x7fc00000        // =2143289344
               	fmov	s0, w16
               	str	s0, [sp, #0x48]
               	ldr	s0, [sp, #0x20]
               	str	s0, [sp, #0x18]
               	ldr	w0, [sp, #0x18]
               	and	x0, x0, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w0, w17
               	cset	x0, hi
               	ldr	s0, [sp, #0x20]
               	str	s0, [sp, #0x18]
               	ldr	w1, [sp, #0x18]
               	and	x1, x1, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w1, w17
               	cset	x1, eq
               	orr	x6, x0, x1, lsl #32
               	ldr	s0, [sp, #0x20]
               	str	s0, [sp, #0x18]
               	ldr	w0, [sp, #0x18]
               	and	x1, x0, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w1, w17
               	cset	x1, eq
               	mov	x2, #0x1                // =1
               	lsr	x0, x0, #31
               	sub	x0, x2, x0, lsl #1
               	mul	w0, w1, w0
               	ldr	s0, [sp, #0x20]
               	str	s0, [sp, #0x18]
               	ldr	w1, [sp, #0x18]
               	and	x1, x1, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w1, w17
               	cset	x1, lo
               	orr	x7, x0, x1, lsl #32
               	ldr	s0, [sp, #0x20]
               	str	s0, [sp, #0x18]
               	ldr	w0, [sp, #0x18]
               	and	x0, x0, #0x7fffffff
               	sub	x0, x0, #0x800, lsl #12 // =0x800000
               	mov	x17, #0x7f000000        // =2130706432
               	cmp	x0, x17
               	cset	x0, lo
               	ldr	s0, [sp, #0x20]
               	str	s0, [sp, #0x18]
               	ldr	w1, [sp, #0x18]
               	lsr	x1, x1, #31
               	cmp	w1, #0x0
               	cset	x1, ne
               	orr	x8, x0, x1, lsl #32
               	ldr	s0, [sp, #0x20]
               	str	s0, [sp, #0x18]
               	ldr	w0, [sp, #0x18]
               	and	x0, x0, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w0, w17
               	b.ls	<addr>
               	mov	x3, #0xa                // =10
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x4, x1, #0x1
               	str	w4, [x0, #0x20]
               	adrp	x1, <page>
               	ldrsw	x5, [x1, #0x24]
               	cbnz	w5, <addr>
               	eor	x5, x7, #0x100000000
               	orr	x5, x6, x5
               	orr	x5, x5, x8
               	eor	x3, x3, #0xe
               	orr	x3, x5, x3
               	cbz	x3, <addr>
               	str	w4, [x1, #0x24]
               	ldr	s0, [sp, #0x20]
               	fneg	s0, s0
               	str	s0, [sp, #0x18]
               	ldr	w3, [sp, #0x18]
               	and	x3, x3, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w3, w17
               	cset	x3, hi
               	ldr	s0, [sp, #0x20]
               	fneg	s0, s0
               	str	s0, [sp, #0x18]
               	ldr	w4, [sp, #0x18]
               	and	x4, x4, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w4, w17
               	cset	x4, eq
               	orr	x6, x3, x4, lsl #32
               	ldr	s0, [sp, #0x20]
               	fneg	s0, s0
               	str	s0, [sp, #0x18]
               	ldr	w3, [sp, #0x18]
               	and	x4, x3, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w4, w17
               	cset	x4, eq
               	lsr	x3, x3, #31
               	sub	x3, x2, x3, lsl #1
               	mul	w3, w4, w3
               	ldr	s0, [sp, #0x20]
               	fneg	s0, s0
               	str	s0, [sp, #0x18]
               	ldr	w4, [sp, #0x18]
               	and	x4, x4, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w4, w17
               	cset	x4, lo
               	orr	x7, x3, x4, lsl #32
               	ldr	s0, [sp, #0x20]
               	fneg	s0, s0
               	str	s0, [sp, #0x18]
               	ldr	w3, [sp, #0x18]
               	and	x3, x3, #0x7fffffff
               	sub	x3, x3, #0x800, lsl #12 // =0x800000
               	mov	x17, #0x7f000000        // =2130706432
               	cmp	x3, x17
               	cset	x3, lo
               	ldr	s0, [sp, #0x20]
               	fneg	s0, s0
               	str	s0, [sp, #0x18]
               	ldr	w4, [sp, #0x18]
               	lsr	x4, x4, #31
               	cmp	w4, #0x0
               	cset	x4, ne
               	orr	x8, x3, x4, lsl #32
               	ldr	s0, [sp, #0x20]
               	fneg	s0, s0
               	str	s0, [sp, #0x18]
               	ldr	w3, [sp, #0x18]
               	and	x3, x3, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w3, w17
               	b.ls	<addr>
               	mov	x3, #0xa                // =10
               	ldrsw	x4, [x0, #0x20]
               	add	x4, x4, #0x1
               	str	w4, [x0, #0x20]
               	ldrsw	x5, [x1, #0x24]
               	cbnz	w5, <addr>
               	eor	x5, x7, #0x100000000
               	orr	x5, x6, x5
               	eor	x6, x8, #0x100000000
               	orr	x5, x5, x6
               	eor	x3, x3, #0xe
               	orr	x3, x5, x3
               	cbz	x3, <addr>
               	str	w4, [x1, #0x24]
               	ldr	s0, [sp, #0x28]
               	str	s0, [sp, #0x18]
               	ldr	w3, [sp, #0x18]
               	and	x3, x3, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w3, w17
               	cset	x3, hi
               	ldr	s0, [sp, #0x28]
               	str	s0, [sp, #0x18]
               	ldr	w4, [sp, #0x18]
               	and	x4, x4, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w4, w17
               	cset	x4, eq
               	orr	x6, x3, x4, lsl #32
               	ldr	s0, [sp, #0x28]
               	str	s0, [sp, #0x18]
               	ldr	w3, [sp, #0x18]
               	and	x4, x3, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w4, w17
               	cset	x4, eq
               	lsr	x3, x3, #31
               	sub	x3, x2, x3, lsl #1
               	mul	w3, w4, w3
               	ldr	s0, [sp, #0x28]
               	str	s0, [sp, #0x18]
               	ldr	w4, [sp, #0x18]
               	and	x4, x4, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w4, w17
               	cset	x4, lo
               	orr	x7, x3, x4, lsl #32
               	ldr	s0, [sp, #0x28]
               	str	s0, [sp, #0x18]
               	ldr	w3, [sp, #0x18]
               	and	x3, x3, #0x7fffffff
               	sub	x3, x3, #0x800, lsl #12 // =0x800000
               	mov	x17, #0x7f000000        // =2130706432
               	cmp	x3, x17
               	cset	x3, lo
               	ldr	s0, [sp, #0x28]
               	str	s0, [sp, #0x18]
               	ldr	w4, [sp, #0x18]
               	lsr	x4, x4, #31
               	cmp	w4, #0x0
               	cset	x4, ne
               	orr	x8, x3, x4, lsl #32
               	ldr	s0, [sp, #0x28]
               	str	s0, [sp, #0x18]
               	ldr	w3, [sp, #0x18]
               	and	x3, x3, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w3, w17
               	b.ls	<addr>
               	mov	x3, #0xa                // =10
               	ldrsw	x4, [x0, #0x20]
               	add	x4, x4, #0x1
               	str	w4, [x0, #0x20]
               	ldrsw	x5, [x1, #0x24]
               	cbnz	w5, <addr>
               	eor	x5, x7, #0x100000000
               	orr	x5, x6, x5
               	orr	x5, x5, x8
               	mov	x17, #0xd               // =13
               	eor	x3, x3, x17
               	orr	x3, x5, x3
               	cbz	x3, <addr>
               	str	w4, [x1, #0x24]
               	ldr	s0, [sp, #0x28]
               	fcvt	d0, s0
               	fmov	x3, d0
               	and	x3, x3, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x3, x17
               	cset	x3, hi
               	ldr	s0, [sp, #0x28]
               	fcvt	d0, s0
               	fmov	x4, d0
               	and	x4, x4, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x4, x17
               	cset	x4, eq
               	orr	x6, x3, x4, lsl #32
               	ldr	s0, [sp, #0x28]
               	fcvt	d0, s0
               	fmov	x3, d0
               	and	x4, x3, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x4, x17
               	cset	x4, eq
               	lsr	x3, x3, #63
               	sub	x3, x2, x3, lsl #1
               	mul	w3, w4, w3
               	ldr	s0, [sp, #0x28]
               	fcvt	d0, s0
               	fmov	x4, d0
               	and	x4, x4, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x4, x17
               	cset	x4, lo
               	orr	x7, x3, x4, lsl #32
               	ldr	s0, [sp, #0x28]
               	fcvt	d0, s0
               	fmov	x3, d0
               	and	x3, x3, #0x7fffffffffffffff
               	mov	x17, #0x10000000000000  // =4503599627370496
               	sub	x3, x3, x17
               	mov	x17, #0x7fe0000000000000 // =9214364837600034816
               	cmp	x3, x17
               	cset	x3, lo
               	ldr	s0, [sp, #0x28]
               	fcvt	d0, s0
               	fmov	x4, d0
               	lsr	x4, x4, #63
               	cmp	w4, #0x0
               	cset	x4, ne
               	orr	x8, x3, x4, lsl #32
               	ldr	s0, [sp, #0x28]
               	fcvt	d0, s0
               	fmov	x3, d0
               	and	x3, x3, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x3, x17
               	b.ls	<addr>
               	mov	x3, #0xa                // =10
               	ldrsw	x4, [x0, #0x20]
               	add	x4, x4, #0x1
               	str	w4, [x0, #0x20]
               	ldrsw	x5, [x1, #0x24]
               	cbnz	w5, <addr>
               	eor	x5, x7, #0x100000000
               	orr	x5, x6, x5
               	eor	x6, x8, #0x1
               	orr	x5, x5, x6
               	eor	x3, x3, #0xc
               	orr	x3, x5, x3
               	cbz	x3, <addr>
               	str	w4, [x1, #0x24]
               	ldr	s0, [sp, #0x30]
               	fneg	s0, s0
               	str	s0, [sp, #0x18]
               	ldr	w3, [sp, #0x18]
               	and	x3, x3, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w3, w17
               	cset	x3, hi
               	ldr	s0, [sp, #0x30]
               	fneg	s0, s0
               	str	s0, [sp, #0x18]
               	ldr	w4, [sp, #0x18]
               	and	x4, x4, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w4, w17
               	cset	x4, eq
               	orr	x6, x3, x4, lsl #32
               	ldr	s0, [sp, #0x30]
               	fneg	s0, s0
               	str	s0, [sp, #0x18]
               	ldr	w3, [sp, #0x18]
               	and	x4, x3, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w4, w17
               	cset	x4, eq
               	lsr	x3, x3, #31
               	sub	x3, x2, x3, lsl #1
               	mul	w3, w4, w3
               	ldr	s0, [sp, #0x30]
               	fneg	s0, s0
               	str	s0, [sp, #0x18]
               	ldr	w4, [sp, #0x18]
               	and	x4, x4, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w4, w17
               	cset	x4, lo
               	orr	x7, x3, x4, lsl #32
               	ldr	s0, [sp, #0x30]
               	fneg	s0, s0
               	str	s0, [sp, #0x18]
               	ldr	w3, [sp, #0x18]
               	and	x3, x3, #0x7fffffff
               	sub	x3, x3, #0x800, lsl #12 // =0x800000
               	mov	x17, #0x7f000000        // =2130706432
               	cmp	x3, x17
               	cset	x3, lo
               	ldr	s0, [sp, #0x30]
               	fneg	s0, s0
               	str	s0, [sp, #0x18]
               	ldr	w4, [sp, #0x18]
               	lsr	x4, x4, #31
               	cmp	w4, #0x0
               	cset	x4, ne
               	orr	x8, x3, x4, lsl #32
               	ldr	s0, [sp, #0x30]
               	fneg	s0, s0
               	str	s0, [sp, #0x18]
               	ldr	w3, [sp, #0x18]
               	and	x3, x3, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w3, w17
               	b.ls	<addr>
               	mov	x3, #0xa                // =10
               	ldrsw	x4, [x0, #0x20]
               	add	x4, x4, #0x1
               	str	w4, [x0, #0x20]
               	ldrsw	x5, [x1, #0x24]
               	cbnz	w5, <addr>
               	eor	x5, x7, #0x100000000
               	orr	x5, x6, x5
               	eor	x6, x8, #0x100000001
               	orr	x5, x5, x6
               	eor	x3, x3, #0xc
               	orr	x3, x5, x3
               	cbz	x3, <addr>
               	str	w4, [x1, #0x24]
               	ldr	s0, [sp, #0x38]
               	str	s0, [sp, #0x18]
               	ldr	w3, [sp, #0x18]
               	and	x3, x3, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w3, w17
               	cset	x3, hi
               	ldr	s0, [sp, #0x38]
               	str	s0, [sp, #0x18]
               	ldr	w4, [sp, #0x18]
               	and	x4, x4, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w4, w17
               	cset	x4, eq
               	orr	x6, x3, x4, lsl #32
               	ldr	s0, [sp, #0x38]
               	str	s0, [sp, #0x18]
               	ldr	w3, [sp, #0x18]
               	and	x4, x3, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w4, w17
               	cset	x4, eq
               	lsr	x3, x3, #31
               	sub	x3, x2, x3, lsl #1
               	mul	w3, w4, w3
               	ldr	s0, [sp, #0x38]
               	str	s0, [sp, #0x18]
               	ldr	w4, [sp, #0x18]
               	and	x4, x4, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w4, w17
               	cset	x4, lo
               	orr	x7, x3, x4, lsl #32
               	ldr	s0, [sp, #0x38]
               	str	s0, [sp, #0x18]
               	ldr	w3, [sp, #0x18]
               	and	x3, x3, #0x7fffffff
               	sub	x3, x3, #0x800, lsl #12 // =0x800000
               	mov	x17, #0x7f000000        // =2130706432
               	cmp	x3, x17
               	cset	x3, lo
               	ldr	s0, [sp, #0x38]
               	str	s0, [sp, #0x18]
               	ldr	w4, [sp, #0x18]
               	lsr	x4, x4, #31
               	cmp	w4, #0x0
               	cset	x4, ne
               	orr	x8, x3, x4, lsl #32
               	ldr	s0, [sp, #0x38]
               	str	s0, [sp, #0x18]
               	ldr	w3, [sp, #0x18]
               	and	x3, x3, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w3, w17
               	b.ls	<addr>
               	mov	x3, #0xa                // =10
               	ldrsw	x4, [x0, #0x20]
               	add	x4, x4, #0x1
               	str	w4, [x0, #0x20]
               	ldrsw	x5, [x1, #0x24]
               	cbnz	w5, <addr>
               	eor	x5, x7, #0x100000000
               	orr	x5, x6, x5
               	eor	x6, x8, #0x1
               	orr	x5, x5, x6
               	eor	x3, x3, #0xc
               	orr	x3, x5, x3
               	cbz	x3, <addr>
               	str	w4, [x1, #0x24]
               	ldr	s0, [sp, #0x40]
               	str	s0, [sp, #0x18]
               	ldr	w3, [sp, #0x18]
               	and	x3, x3, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w3, w17
               	cset	x3, hi
               	ldr	s0, [sp, #0x40]
               	str	s0, [sp, #0x18]
               	ldr	w4, [sp, #0x18]
               	and	x4, x4, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w4, w17
               	cset	x4, eq
               	orr	x6, x3, x4, lsl #32
               	ldr	s0, [sp, #0x40]
               	str	s0, [sp, #0x18]
               	ldr	w3, [sp, #0x18]
               	and	x4, x3, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w4, w17
               	cset	x4, eq
               	lsr	x3, x3, #31
               	sub	x3, x2, x3, lsl #1
               	mul	w3, w4, w3
               	ldr	s0, [sp, #0x40]
               	str	s0, [sp, #0x18]
               	ldr	w4, [sp, #0x18]
               	and	x4, x4, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w4, w17
               	cset	x4, lo
               	orr	x7, x3, x4, lsl #32
               	ldr	s0, [sp, #0x40]
               	str	s0, [sp, #0x18]
               	ldr	w3, [sp, #0x18]
               	and	x3, x3, #0x7fffffff
               	sub	x3, x3, #0x800, lsl #12 // =0x800000
               	mov	x17, #0x7f000000        // =2130706432
               	cmp	x3, x17
               	cset	x3, lo
               	ldr	s0, [sp, #0x40]
               	str	s0, [sp, #0x18]
               	ldr	w4, [sp, #0x18]
               	lsr	x4, x4, #31
               	cmp	w4, #0x0
               	cset	x4, ne
               	orr	x8, x3, x4, lsl #32
               	ldr	s0, [sp, #0x40]
               	str	s0, [sp, #0x18]
               	ldr	w3, [sp, #0x18]
               	and	x3, x3, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w3, w17
               	b.ls	<addr>
               	mov	x3, #0xa                // =10
               	ldrsw	x4, [x0, #0x20]
               	add	x4, x4, #0x1
               	str	w4, [x0, #0x20]
               	ldrsw	x5, [x1, #0x24]
               	cbnz	w5, <addr>
               	eor	x5, x6, #0x100000000
               	eor	x6, x7, #0x1
               	orr	x5, x5, x6
               	orr	x5, x5, x8
               	mov	x17, #0xb               // =11
               	eor	x3, x3, x17
               	orr	x3, x5, x3
               	cbz	x3, <addr>
               	str	w4, [x1, #0x24]
               	ldr	s0, [sp, #0x40]
               	fneg	s0, s0
               	str	s0, [sp, #0x18]
               	ldr	w3, [sp, #0x18]
               	and	x3, x3, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w3, w17
               	cset	x3, hi
               	ldr	s0, [sp, #0x40]
               	fneg	s0, s0
               	str	s0, [sp, #0x18]
               	ldr	w4, [sp, #0x18]
               	and	x4, x4, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w4, w17
               	cset	x4, eq
               	orr	x6, x3, x4, lsl #32
               	ldr	s0, [sp, #0x40]
               	fneg	s0, s0
               	str	s0, [sp, #0x18]
               	ldr	w3, [sp, #0x18]
               	and	x4, x3, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w4, w17
               	cset	x4, eq
               	lsr	x3, x3, #31
               	sub	x3, x2, x3, lsl #1
               	mul	w3, w4, w3
               	ldr	s0, [sp, #0x40]
               	fneg	s0, s0
               	str	s0, [sp, #0x18]
               	ldr	w4, [sp, #0x18]
               	and	x4, x4, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w4, w17
               	cset	x4, lo
               	orr	x7, x3, x4, lsl #32
               	ldr	s0, [sp, #0x40]
               	fneg	s0, s0
               	str	s0, [sp, #0x18]
               	ldr	w3, [sp, #0x18]
               	and	x3, x3, #0x7fffffff
               	sub	x3, x3, #0x800, lsl #12 // =0x800000
               	mov	x17, #0x7f000000        // =2130706432
               	cmp	x3, x17
               	cset	x3, lo
               	ldr	s0, [sp, #0x40]
               	fneg	s0, s0
               	str	s0, [sp, #0x18]
               	ldr	w4, [sp, #0x18]
               	lsr	x4, x4, #31
               	cmp	w4, #0x0
               	cset	x4, ne
               	orr	x8, x3, x4, lsl #32
               	ldr	s0, [sp, #0x40]
               	fneg	s0, s0
               	str	s0, [sp, #0x18]
               	ldr	w3, [sp, #0x18]
               	and	x3, x3, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w3, w17
               	b.ls	<addr>
               	mov	x3, #0xa                // =10
               	ldrsw	x4, [x0, #0x20]
               	add	x4, x4, #0x1
               	str	w4, [x0, #0x20]
               	ldrsw	x5, [x1, #0x24]
               	cbnz	w5, <addr>
               	eor	x5, x6, #0x100000000
               	eor	x6, x7, #0xffffffff
               	orr	x5, x5, x6
               	eor	x6, x8, #0x100000000
               	orr	x5, x5, x6
               	mov	x17, #0xb               // =11
               	eor	x3, x3, x17
               	orr	x3, x5, x3
               	cbz	x3, <addr>
               	str	w4, [x1, #0x24]
               	ldr	s0, [sp, #0x48]
               	str	s0, [sp, #0x18]
               	ldr	w3, [sp, #0x18]
               	and	x3, x3, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w3, w17
               	cset	x3, hi
               	ldr	s0, [sp, #0x48]
               	str	s0, [sp, #0x18]
               	ldr	w4, [sp, #0x18]
               	and	x4, x4, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w4, w17
               	cset	x4, eq
               	orr	x6, x3, x4, lsl #32
               	ldr	s0, [sp, #0x48]
               	str	s0, [sp, #0x18]
               	ldr	w3, [sp, #0x18]
               	and	x4, x3, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w4, w17
               	cset	x4, eq
               	lsr	x3, x3, #31
               	sub	x3, x2, x3, lsl #1
               	mul	w3, w4, w3
               	ldr	s0, [sp, #0x48]
               	str	s0, [sp, #0x18]
               	ldr	w4, [sp, #0x18]
               	and	x4, x4, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w4, w17
               	cset	x4, lo
               	orr	x7, x3, x4, lsl #32
               	ldr	s0, [sp, #0x48]
               	str	s0, [sp, #0x18]
               	ldr	w3, [sp, #0x18]
               	and	x3, x3, #0x7fffffff
               	sub	x3, x3, #0x800, lsl #12 // =0x800000
               	mov	x17, #0x7f000000        // =2130706432
               	cmp	x3, x17
               	cset	x3, lo
               	ldr	s0, [sp, #0x48]
               	str	s0, [sp, #0x18]
               	ldr	w4, [sp, #0x18]
               	lsr	x4, x4, #31
               	cmp	w4, #0x0
               	cset	x4, ne
               	orr	x8, x3, x4, lsl #32
               	ldr	s0, [sp, #0x48]
               	str	s0, [sp, #0x18]
               	ldr	w3, [sp, #0x18]
               	and	x3, x3, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w3, w17
               	b.ls	<addr>
               	mov	x3, #0xa                // =10
               	ldrsw	x4, [x0, #0x20]
               	add	x4, x4, #0x1
               	str	w4, [x0, #0x20]
               	ldrsw	x5, [x1, #0x24]
               	cbnz	w5, <addr>
               	eor	x5, x6, #0x1
               	orr	x5, x5, x7
               	orr	x5, x5, x8
               	mov	x17, #0xa               // =10
               	eor	x3, x3, x17
               	orr	x3, x5, x3
               	cbz	x3, <addr>
               	str	w4, [x1, #0x24]
               	ldr	s0, [sp, #0x48]
               	fneg	s0, s0
               	str	s0, [sp, #0x18]
               	ldr	w3, [sp, #0x18]
               	and	x3, x3, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w3, w17
               	cset	x3, hi
               	ldr	s0, [sp, #0x48]
               	fneg	s0, s0
               	str	s0, [sp, #0x18]
               	ldr	w4, [sp, #0x18]
               	and	x4, x4, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w4, w17
               	cset	x4, eq
               	orr	x6, x3, x4, lsl #32
               	ldr	s0, [sp, #0x48]
               	fneg	s0, s0
               	str	s0, [sp, #0x18]
               	ldr	w3, [sp, #0x18]
               	and	x4, x3, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w4, w17
               	cset	x4, eq
               	lsr	x3, x3, #31
               	sub	x3, x2, x3, lsl #1
               	mul	w3, w4, w3
               	ldr	s0, [sp, #0x48]
               	fneg	s0, s0
               	str	s0, [sp, #0x18]
               	ldr	w4, [sp, #0x18]
               	and	x4, x4, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w4, w17
               	cset	x4, lo
               	orr	x7, x3, x4, lsl #32
               	ldr	s0, [sp, #0x48]
               	fneg	s0, s0
               	str	s0, [sp, #0x18]
               	ldr	w3, [sp, #0x18]
               	and	x3, x3, #0x7fffffff
               	sub	x3, x3, #0x800, lsl #12 // =0x800000
               	mov	x17, #0x7f000000        // =2130706432
               	cmp	x3, x17
               	cset	x3, lo
               	ldr	s0, [sp, #0x48]
               	fneg	s0, s0
               	str	s0, [sp, #0x18]
               	ldr	w4, [sp, #0x18]
               	lsr	x4, x4, #31
               	cmp	w4, #0x0
               	cset	x4, ne
               	orr	x8, x3, x4, lsl #32
               	ldr	s0, [sp, #0x48]
               	fneg	s0, s0
               	str	s0, [sp, #0x18]
               	ldr	w3, [sp, #0x18]
               	and	x3, x3, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w3, w17
               	b.ls	<addr>
               	mov	x3, #0xa                // =10
               	ldrsw	x4, [x0, #0x20]
               	add	x4, x4, #0x1
               	str	w4, [x0, #0x20]
               	ldrsw	x5, [x1, #0x24]
               	cbnz	w5, <addr>
               	eor	x5, x6, #0x1
               	orr	x5, x5, x7
               	eor	x6, x8, #0x100000000
               	orr	x5, x5, x6
               	mov	x17, #0xa               // =10
               	eor	x3, x3, x17
               	orr	x3, x5, x3
               	cbz	x3, <addr>
               	str	w4, [x1, #0x24]
               	str	xzr, [sp, #0x50]
               	mov	x16, #0x10000000000000  // =4503599627370496
               	fmov	d0, x16
               	mov	x16, #0x4000000000000   // =1125899906842624
               	fmov	d1, x16
               	str	d1, [sp, #0x58]
               	str	d0, [sp, #0x60]
               	mov	x16, #0x7fefffffffffffff // =9218868437227405311
               	fmov	d0, x16
               	str	d0, [sp, #0x68]
               	mov	x16, #0x7ff0000000000000 // =9218868437227405312
               	fmov	d0, x16
               	str	d0, [sp, #0x70]
               	mov	x16, #0x7ff8000000000000 // =9221120237041090560
               	fmov	d0, x16
               	str	d0, [sp, #0x78]
               	ldr	d0, [sp, #0x50]
               	fneg	d0, d0
               	fmov	x3, d0
               	and	x3, x3, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x3, x17
               	cset	x3, hi
               	ldr	d0, [sp, #0x50]
               	fneg	d0, d0
               	fmov	x4, d0
               	and	x4, x4, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x4, x17
               	cset	x4, eq
               	orr	x6, x3, x4, lsl #32
               	ldr	d0, [sp, #0x50]
               	fneg	d0, d0
               	fmov	x3, d0
               	and	x4, x3, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x4, x17
               	cset	x4, eq
               	lsr	x3, x3, #63
               	sub	x3, x2, x3, lsl #1
               	mul	w3, w4, w3
               	ldr	d0, [sp, #0x50]
               	fneg	d0, d0
               	fmov	x4, d0
               	and	x4, x4, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x4, x17
               	cset	x4, lo
               	orr	x7, x3, x4, lsl #32
               	ldr	d0, [sp, #0x50]
               	fneg	d0, d0
               	fmov	x3, d0
               	and	x3, x3, #0x7fffffffffffffff
               	mov	x17, #0x10000000000000  // =4503599627370496
               	sub	x3, x3, x17
               	mov	x17, #0x7fe0000000000000 // =9214364837600034816
               	cmp	x3, x17
               	cset	x3, lo
               	ldr	d0, [sp, #0x50]
               	fneg	d0, d0
               	fmov	x4, d0
               	lsr	x4, x4, #63
               	cmp	w4, #0x0
               	cset	x4, ne
               	orr	x8, x3, x4, lsl #32
               	ldr	d0, [sp, #0x50]
               	fneg	d0, d0
               	fmov	x3, d0
               	and	x3, x3, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x3, x17
               	b.ls	<addr>
               	mov	x3, #0xa                // =10
               	ldrsw	x4, [x0, #0x20]
               	add	x4, x4, #0x1
               	str	w4, [x0, #0x20]
               	ldrsw	x5, [x1, #0x24]
               	cbnz	w5, <addr>
               	eor	x5, x7, #0x100000000
               	orr	x5, x6, x5
               	eor	x6, x8, #0x100000000
               	orr	x5, x5, x6
               	eor	x3, x3, #0xe
               	orr	x3, x5, x3
               	cbz	x3, <addr>
               	str	w4, [x1, #0x24]
               	ldr	d0, [sp, #0x58]
               	fmov	x3, d0
               	and	x3, x3, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x3, x17
               	cset	x3, hi
               	ldr	d0, [sp, #0x58]
               	fmov	x4, d0
               	and	x4, x4, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x4, x17
               	cset	x4, eq
               	orr	x6, x3, x4, lsl #32
               	ldr	d0, [sp, #0x58]
               	fmov	x3, d0
               	and	x4, x3, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x4, x17
               	cset	x4, eq
               	lsr	x3, x3, #63
               	sub	x3, x2, x3, lsl #1
               	mul	w3, w4, w3
               	ldr	d0, [sp, #0x58]
               	fmov	x4, d0
               	and	x4, x4, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x4, x17
               	cset	x4, lo
               	orr	x7, x3, x4, lsl #32
               	ldr	d0, [sp, #0x58]
               	fmov	x3, d0
               	and	x3, x3, #0x7fffffffffffffff
               	mov	x17, #0x10000000000000  // =4503599627370496
               	sub	x3, x3, x17
               	mov	x17, #0x7fe0000000000000 // =9214364837600034816
               	cmp	x3, x17
               	cset	x3, lo
               	ldr	d0, [sp, #0x58]
               	fmov	x4, d0
               	lsr	x4, x4, #63
               	cmp	w4, #0x0
               	cset	x4, ne
               	orr	x8, x3, x4, lsl #32
               	ldr	d0, [sp, #0x58]
               	fmov	x3, d0
               	and	x3, x3, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x3, x17
               	b.ls	<addr>
               	mov	x3, #0xa                // =10
               	ldrsw	x4, [x0, #0x20]
               	add	x4, x4, #0x1
               	str	w4, [x0, #0x20]
               	ldrsw	x5, [x1, #0x24]
               	cbnz	w5, <addr>
               	eor	x5, x7, #0x100000000
               	orr	x5, x6, x5
               	orr	x5, x5, x8
               	mov	x17, #0xd               // =13
               	eor	x3, x3, x17
               	orr	x3, x5, x3
               	cbz	x3, <addr>
               	str	w4, [x1, #0x24]
               	ldr	d0, [sp, #0x58]
               	fneg	d0, d0
               	fmov	x3, d0
               	and	x3, x3, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x3, x17
               	cset	x3, hi
               	ldr	d0, [sp, #0x58]
               	fneg	d0, d0
               	fmov	x4, d0
               	and	x4, x4, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x4, x17
               	cset	x4, eq
               	orr	x6, x3, x4, lsl #32
               	ldr	d0, [sp, #0x58]
               	fneg	d0, d0
               	fmov	x3, d0
               	and	x4, x3, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x4, x17
               	cset	x4, eq
               	lsr	x3, x3, #63
               	sub	x3, x2, x3, lsl #1
               	mul	w3, w4, w3
               	ldr	d0, [sp, #0x58]
               	fneg	d0, d0
               	fmov	x4, d0
               	and	x4, x4, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x4, x17
               	cset	x4, lo
               	orr	x7, x3, x4, lsl #32
               	ldr	d0, [sp, #0x58]
               	fneg	d0, d0
               	fmov	x3, d0
               	and	x3, x3, #0x7fffffffffffffff
               	mov	x17, #0x10000000000000  // =4503599627370496
               	sub	x3, x3, x17
               	mov	x17, #0x7fe0000000000000 // =9214364837600034816
               	cmp	x3, x17
               	cset	x3, lo
               	ldr	d0, [sp, #0x58]
               	fneg	d0, d0
               	fmov	x4, d0
               	lsr	x4, x4, #63
               	cmp	w4, #0x0
               	cset	x4, ne
               	orr	x8, x3, x4, lsl #32
               	ldr	d0, [sp, #0x58]
               	fneg	d0, d0
               	fmov	x3, d0
               	and	x3, x3, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x3, x17
               	b.ls	<addr>
               	mov	x3, #0xa                // =10
               	ldrsw	x4, [x0, #0x20]
               	add	x4, x4, #0x1
               	str	w4, [x0, #0x20]
               	ldrsw	x5, [x1, #0x24]
               	cbnz	w5, <addr>
               	eor	x5, x7, #0x100000000
               	orr	x5, x6, x5
               	eor	x6, x8, #0x100000000
               	orr	x5, x5, x6
               	mov	x17, #0xd               // =13
               	eor	x3, x3, x17
               	orr	x3, x5, x3
               	cbz	x3, <addr>
               	str	w4, [x1, #0x24]
               	ldr	d0, [sp, #0x60]
               	fmov	x3, d0
               	and	x3, x3, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x3, x17
               	cset	x3, hi
               	ldr	d0, [sp, #0x60]
               	fmov	x4, d0
               	and	x4, x4, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x4, x17
               	cset	x4, eq
               	orr	x6, x3, x4, lsl #32
               	ldr	d0, [sp, #0x60]
               	fmov	x3, d0
               	and	x4, x3, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x4, x17
               	cset	x4, eq
               	lsr	x3, x3, #63
               	sub	x3, x2, x3, lsl #1
               	mul	w3, w4, w3
               	ldr	d0, [sp, #0x60]
               	fmov	x4, d0
               	and	x4, x4, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x4, x17
               	cset	x4, lo
               	orr	x7, x3, x4, lsl #32
               	ldr	d0, [sp, #0x60]
               	fmov	x3, d0
               	and	x3, x3, #0x7fffffffffffffff
               	mov	x17, #0x10000000000000  // =4503599627370496
               	sub	x3, x3, x17
               	mov	x17, #0x7fe0000000000000 // =9214364837600034816
               	cmp	x3, x17
               	cset	x3, lo
               	ldr	d0, [sp, #0x60]
               	fmov	x4, d0
               	lsr	x4, x4, #63
               	cmp	w4, #0x0
               	cset	x4, ne
               	orr	x8, x3, x4, lsl #32
               	ldr	d0, [sp, #0x60]
               	fmov	x3, d0
               	and	x3, x3, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x3, x17
               	b.ls	<addr>
               	mov	x3, #0xa                // =10
               	ldrsw	x4, [x0, #0x20]
               	add	x4, x4, #0x1
               	str	w4, [x0, #0x20]
               	ldrsw	x5, [x1, #0x24]
               	cbnz	w5, <addr>
               	eor	x5, x7, #0x100000000
               	orr	x5, x6, x5
               	eor	x6, x8, #0x1
               	orr	x5, x5, x6
               	eor	x3, x3, #0xc
               	orr	x3, x5, x3
               	cbz	x3, <addr>
               	str	w4, [x1, #0x24]
               	ldr	d0, [sp, #0x68]
               	fneg	d0, d0
               	fmov	x3, d0
               	and	x3, x3, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x3, x17
               	cset	x3, hi
               	ldr	d0, [sp, #0x68]
               	fneg	d0, d0
               	fmov	x4, d0
               	and	x4, x4, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x4, x17
               	cset	x4, eq
               	orr	x6, x3, x4, lsl #32
               	ldr	d0, [sp, #0x68]
               	fneg	d0, d0
               	fmov	x3, d0
               	and	x4, x3, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x4, x17
               	cset	x4, eq
               	lsr	x3, x3, #63
               	sub	x3, x2, x3, lsl #1
               	mul	w3, w4, w3
               	ldr	d0, [sp, #0x68]
               	fneg	d0, d0
               	fmov	x4, d0
               	and	x4, x4, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x4, x17
               	cset	x4, lo
               	orr	x7, x3, x4, lsl #32
               	ldr	d0, [sp, #0x68]
               	fneg	d0, d0
               	fmov	x3, d0
               	and	x3, x3, #0x7fffffffffffffff
               	mov	x17, #0x10000000000000  // =4503599627370496
               	sub	x3, x3, x17
               	mov	x17, #0x7fe0000000000000 // =9214364837600034816
               	cmp	x3, x17
               	cset	x3, lo
               	ldr	d0, [sp, #0x68]
               	fneg	d0, d0
               	fmov	x4, d0
               	lsr	x4, x4, #63
               	cmp	w4, #0x0
               	cset	x4, ne
               	orr	x8, x3, x4, lsl #32
               	ldr	d0, [sp, #0x68]
               	fneg	d0, d0
               	fmov	x3, d0
               	and	x3, x3, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x3, x17
               	b.ls	<addr>
               	mov	x3, #0xa                // =10
               	ldrsw	x4, [x0, #0x20]
               	add	x4, x4, #0x1
               	str	w4, [x0, #0x20]
               	ldrsw	x5, [x1, #0x24]
               	cbnz	w5, <addr>
               	eor	x5, x7, #0x100000000
               	orr	x5, x6, x5
               	eor	x6, x8, #0x100000001
               	orr	x5, x5, x6
               	eor	x3, x3, #0xc
               	orr	x3, x5, x3
               	cbz	x3, <addr>
               	str	w4, [x1, #0x24]
               	ldr	d0, [sp, #0x70]
               	fmov	x3, d0
               	and	x3, x3, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x3, x17
               	cset	x3, hi
               	ldr	d0, [sp, #0x70]
               	fmov	x4, d0
               	and	x4, x4, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x4, x17
               	cset	x4, eq
               	orr	x6, x3, x4, lsl #32
               	ldr	d0, [sp, #0x70]
               	fmov	x3, d0
               	and	x4, x3, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x4, x17
               	cset	x4, eq
               	lsr	x3, x3, #63
               	sub	x3, x2, x3, lsl #1
               	mul	w3, w4, w3
               	ldr	d0, [sp, #0x70]
               	fmov	x4, d0
               	and	x4, x4, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x4, x17
               	cset	x4, lo
               	orr	x7, x3, x4, lsl #32
               	ldr	d0, [sp, #0x70]
               	fmov	x3, d0
               	and	x3, x3, #0x7fffffffffffffff
               	mov	x17, #0x10000000000000  // =4503599627370496
               	sub	x3, x3, x17
               	mov	x17, #0x7fe0000000000000 // =9214364837600034816
               	cmp	x3, x17
               	cset	x3, lo
               	ldr	d0, [sp, #0x70]
               	fmov	x4, d0
               	lsr	x4, x4, #63
               	cmp	w4, #0x0
               	cset	x4, ne
               	orr	x8, x3, x4, lsl #32
               	ldr	d0, [sp, #0x70]
               	fmov	x3, d0
               	and	x3, x3, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x3, x17
               	b.ls	<addr>
               	mov	x3, #0xa                // =10
               	ldrsw	x4, [x0, #0x20]
               	add	x4, x4, #0x1
               	str	w4, [x0, #0x20]
               	ldrsw	x5, [x1, #0x24]
               	cbnz	w5, <addr>
               	eor	x5, x6, #0x100000000
               	eor	x6, x7, #0x1
               	orr	x5, x5, x6
               	orr	x5, x5, x8
               	mov	x17, #0xb               // =11
               	eor	x3, x3, x17
               	orr	x3, x5, x3
               	cbz	x3, <addr>
               	str	w4, [x1, #0x24]
               	ldr	d0, [sp, #0x70]
               	fneg	d0, d0
               	fmov	x3, d0
               	and	x3, x3, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x3, x17
               	cset	x3, hi
               	ldr	d0, [sp, #0x70]
               	fneg	d0, d0
               	fmov	x4, d0
               	and	x4, x4, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x4, x17
               	cset	x4, eq
               	orr	x6, x3, x4, lsl #32
               	ldr	d0, [sp, #0x70]
               	fneg	d0, d0
               	fmov	x3, d0
               	and	x4, x3, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x4, x17
               	cset	x4, eq
               	lsr	x3, x3, #63
               	sub	x3, x2, x3, lsl #1
               	mul	w3, w4, w3
               	ldr	d0, [sp, #0x70]
               	fneg	d0, d0
               	fmov	x4, d0
               	and	x4, x4, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x4, x17
               	cset	x4, lo
               	orr	x7, x3, x4, lsl #32
               	ldr	d0, [sp, #0x70]
               	fneg	d0, d0
               	fmov	x3, d0
               	and	x3, x3, #0x7fffffffffffffff
               	mov	x17, #0x10000000000000  // =4503599627370496
               	sub	x3, x3, x17
               	mov	x17, #0x7fe0000000000000 // =9214364837600034816
               	cmp	x3, x17
               	cset	x3, lo
               	ldr	d0, [sp, #0x70]
               	fneg	d0, d0
               	fmov	x4, d0
               	lsr	x4, x4, #63
               	cmp	w4, #0x0
               	cset	x4, ne
               	orr	x8, x3, x4, lsl #32
               	ldr	d0, [sp, #0x70]
               	fneg	d0, d0
               	fmov	x3, d0
               	and	x3, x3, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x3, x17
               	b.ls	<addr>
               	mov	x3, #0xa                // =10
               	ldrsw	x4, [x0, #0x20]
               	add	x4, x4, #0x1
               	str	w4, [x0, #0x20]
               	ldrsw	x5, [x1, #0x24]
               	cbnz	w5, <addr>
               	eor	x5, x6, #0x100000000
               	eor	x6, x7, #0xffffffff
               	orr	x5, x5, x6
               	eor	x6, x8, #0x100000000
               	orr	x5, x5, x6
               	mov	x17, #0xb               // =11
               	eor	x3, x3, x17
               	orr	x3, x5, x3
               	cbz	x3, <addr>
               	str	w4, [x1, #0x24]
               	ldr	d0, [sp, #0x78]
               	fneg	d0, d0
               	fmov	x3, d0
               	and	x3, x3, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x3, x17
               	cset	x3, hi
               	ldr	d0, [sp, #0x78]
               	fneg	d0, d0
               	fmov	x4, d0
               	and	x4, x4, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x4, x17
               	cset	x4, eq
               	orr	x5, x3, x4, lsl #32
               	ldr	d0, [sp, #0x78]
               	fneg	d0, d0
               	fmov	x3, d0
               	and	x4, x3, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x4, x17
               	cset	x4, eq
               	lsr	x3, x3, #63
               	sub	x3, x2, x3, lsl #1
               	mul	w3, w4, w3
               	ldr	d0, [sp, #0x78]
               	fneg	d0, d0
               	fmov	x4, d0
               	and	x4, x4, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x4, x17
               	cset	x4, lo
               	orr	x6, x3, x4, lsl #32
               	ldr	d0, [sp, #0x78]
               	fneg	d0, d0
               	fmov	x3, d0
               	and	x3, x3, #0x7fffffffffffffff
               	mov	x17, #0x10000000000000  // =4503599627370496
               	sub	x3, x3, x17
               	mov	x17, #0x7fe0000000000000 // =9214364837600034816
               	cmp	x3, x17
               	cset	x3, lo
               	ldr	d0, [sp, #0x78]
               	fneg	d0, d0
               	fmov	x4, d0
               	lsr	x4, x4, #63
               	cmp	w4, #0x0
               	cset	x4, ne
               	orr	x7, x3, x4, lsl #32
               	ldr	d0, [sp, #0x78]
               	fneg	d0, d0
               	fmov	x3, d0
               	and	x3, x3, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x3, x17
               	b.ls	<addr>
               	mov	x3, #0xa                // =10
               	ldrsw	x4, [x0, #0x20]
               	add	x4, x4, #0x1
               	str	w4, [x0, #0x20]
               	ldrsw	x0, [x1, #0x24]
               	cbnz	w0, <addr>
               	eor	x0, x5, #0x1
               	orr	x0, x0, x6
               	eor	x5, x7, #0x100000000
               	orr	x0, x0, x5
               	mov	x17, #0xa               // =10
               	eor	x3, x3, x17
               	orr	x0, x0, x3
               	cbz	x0, <addr>
               	str	w4, [x1, #0x24]
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	add	x1, x1, #0x1
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	adrp	x1, <page>
               	ldrsw	x3, [x1, #0x24]
               	cbz	x3, <addr>
               	ldrsw	x0, [x1, #0x24]
               	add	sp, sp, #0x2d0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x3, #0x7fa00000         // =2141192192
               	str	w3, [sp, #0x8]
               	ldr	s0, [sp, #0x8]
               	str	s0, [sp, #0x18]
               	ldr	w3, [sp, #0x18]
               	and	x3, x3, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w3, w17
               	cset	x3, hi
               	str	s0, [sp, #0x18]
               	ldr	w4, [sp, #0x18]
               	and	x4, x4, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w4, w17
               	cset	x4, eq
               	orr	x5, x3, x4, lsl #32
               	str	s0, [sp, #0x18]
               	ldr	w3, [sp, #0x18]
               	and	x4, x3, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w4, w17
               	cset	x4, eq
               	lsr	x3, x3, #31
               	sub	x2, x2, x3, lsl #1
               	mul	w2, w4, w2
               	str	s0, [sp, #0x18]
               	ldr	w3, [sp, #0x18]
               	and	x3, x3, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w3, w17
               	cset	x3, lo
               	orr	x6, x2, x3, lsl #32
               	str	s0, [sp, #0x18]
               	ldr	w2, [sp, #0x18]
               	and	x2, x2, #0x7fffffff
               	sub	x2, x2, #0x800, lsl #12 // =0x800000
               	mov	x17, #0x7f000000        // =2130706432
               	cmp	x2, x17
               	cset	x2, lo
               	str	s0, [sp, #0x18]
               	ldr	w3, [sp, #0x18]
               	lsr	x3, x3, #31
               	cmp	w3, #0x0
               	cset	x3, ne
               	orr	x7, x2, x3, lsl #32
               	str	s0, [sp, #0x18]
               	ldr	w2, [sp, #0x18]
               	and	x2, x2, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w2, w17
               	b.ls	<addr>
               	mov	x2, #0xa                // =10
               	ldrsw	x3, [x0, #0x20]
               	add	x3, x3, #0x1
               	str	w3, [x0, #0x20]
               	ldrsw	x4, [x1, #0x24]
               	cbnz	w4, <addr>
               	eor	x4, x5, #0x1
               	orr	x4, x4, x6
               	orr	x4, x4, x7
               	mov	x17, #0xa               // =10
               	eor	x2, x2, x17
               	orr	x2, x4, x2
               	cbz	x2, <addr>
               	str	w3, [x1, #0x24]
               	ldrsw	x2, [x0, #0x20]
               	add	x2, x2, #0x1
               	str	w2, [x0, #0x20]
               	ldrsw	x0, [x1, #0x24]
               	cbz	x0, <addr>
               	ldrsw	x0, [x1, #0x24]
               	add	x0, x0, #0x64
               	add	sp, sp, #0x2d0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x1, <page>
               	mov	x0, #0x0                // =0
               	mov	x2, #0x4                // =4
               	str	w2, [x1, #0x28]
               	add	sp, sp, #0x2d0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w2, w17
               	b.ne	<addr>
               	mov	x2, #0xb                // =11
               	b	<addr>
               	cmp	w2, #0x800, lsl #12     // =0x800000
               	b.lo	<addr>
               	mov	x2, #0xc                // =12
               	b	<addr>
               	cmp	w2, #0x0
               	mov	x16, #0xd               // =13
               	mov	x17, #0xe               // =14
               	csel	x2, x16, x17, ne
               	b	<addr>
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x3, x17
               	b.ne	<addr>
               	mov	x3, #0xb                // =11
               	b	<addr>
               	mov	x17, #0x10000000000000  // =4503599627370496
               	cmp	x3, x17
               	b.lo	<addr>
               	mov	x3, #0xc                // =12
               	b	<addr>
               	cmp	x3, #0x0
               	mov	x16, #0xd               // =13
               	mov	x17, #0xe               // =14
               	csel	x3, x16, x17, ne
               	b	<addr>
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x3, x17
               	b.ne	<addr>
               	mov	x3, #0xb                // =11
               	b	<addr>
               	mov	x17, #0x10000000000000  // =4503599627370496
               	cmp	x3, x17
               	b.lo	<addr>
               	mov	x3, #0xc                // =12
               	b	<addr>
               	cmp	x3, #0x0
               	mov	x16, #0xd               // =13
               	mov	x17, #0xe               // =14
               	csel	x3, x16, x17, ne
               	b	<addr>
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x3, x17
               	b.ne	<addr>
               	mov	x3, #0xb                // =11
               	b	<addr>
               	mov	x17, #0x10000000000000  // =4503599627370496
               	cmp	x3, x17
               	b.lo	<addr>
               	mov	x3, #0xc                // =12
               	b	<addr>
               	cmp	x3, #0x0
               	mov	x16, #0xd               // =13
               	mov	x17, #0xe               // =14
               	csel	x3, x16, x17, ne
               	b	<addr>
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x3, x17
               	b.ne	<addr>
               	mov	x3, #0xb                // =11
               	b	<addr>
               	mov	x17, #0x10000000000000  // =4503599627370496
               	cmp	x3, x17
               	b.lo	<addr>
               	mov	x3, #0xc                // =12
               	b	<addr>
               	cmp	x3, #0x0
               	mov	x16, #0xd               // =13
               	mov	x17, #0xe               // =14
               	csel	x3, x16, x17, ne
               	b	<addr>
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x3, x17
               	b.ne	<addr>
               	mov	x3, #0xb                // =11
               	b	<addr>
               	mov	x17, #0x10000000000000  // =4503599627370496
               	cmp	x3, x17
               	b.lo	<addr>
               	mov	x3, #0xc                // =12
               	b	<addr>
               	cmp	x3, #0x0
               	mov	x16, #0xd               // =13
               	mov	x17, #0xe               // =14
               	csel	x3, x16, x17, ne
               	b	<addr>
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x3, x17
               	b.ne	<addr>
               	mov	x3, #0xb                // =11
               	b	<addr>
               	mov	x17, #0x10000000000000  // =4503599627370496
               	cmp	x3, x17
               	b.lo	<addr>
               	mov	x3, #0xc                // =12
               	b	<addr>
               	cmp	x3, #0x0
               	mov	x16, #0xd               // =13
               	mov	x17, #0xe               // =14
               	csel	x3, x16, x17, ne
               	b	<addr>
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x3, x17
               	b.ne	<addr>
               	mov	x3, #0xb                // =11
               	b	<addr>
               	mov	x17, #0x10000000000000  // =4503599627370496
               	cmp	x3, x17
               	b.lo	<addr>
               	mov	x3, #0xc                // =12
               	b	<addr>
               	cmp	x3, #0x0
               	mov	x16, #0xd               // =13
               	mov	x17, #0xe               // =14
               	csel	x3, x16, x17, ne
               	b	<addr>
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x3, x17
               	b.ne	<addr>
               	mov	x3, #0xb                // =11
               	b	<addr>
               	mov	x17, #0x10000000000000  // =4503599627370496
               	cmp	x3, x17
               	b.lo	<addr>
               	mov	x3, #0xc                // =12
               	b	<addr>
               	cmp	x3, #0x0
               	mov	x16, #0xd               // =13
               	mov	x17, #0xe               // =14
               	csel	x3, x16, x17, ne
               	b	<addr>
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w3, w17
               	b.ne	<addr>
               	mov	x3, #0xb                // =11
               	b	<addr>
               	cmp	w3, #0x800, lsl #12     // =0x800000
               	b.lo	<addr>
               	mov	x3, #0xc                // =12
               	b	<addr>
               	cmp	w3, #0x0
               	mov	x16, #0xd               // =13
               	mov	x17, #0xe               // =14
               	csel	x3, x16, x17, ne
               	b	<addr>
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w3, w17
               	b.ne	<addr>
               	mov	x3, #0xb                // =11
               	b	<addr>
               	cmp	w3, #0x800, lsl #12     // =0x800000
               	b.lo	<addr>
               	mov	x3, #0xc                // =12
               	b	<addr>
               	cmp	w3, #0x0
               	mov	x16, #0xd               // =13
               	mov	x17, #0xe               // =14
               	csel	x3, x16, x17, ne
               	b	<addr>
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w3, w17
               	b.ne	<addr>
               	mov	x3, #0xb                // =11
               	b	<addr>
               	cmp	w3, #0x800, lsl #12     // =0x800000
               	b.lo	<addr>
               	mov	x3, #0xc                // =12
               	b	<addr>
               	cmp	w3, #0x0
               	mov	x16, #0xd               // =13
               	mov	x17, #0xe               // =14
               	csel	x3, x16, x17, ne
               	b	<addr>
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w3, w17
               	b.ne	<addr>
               	mov	x3, #0xb                // =11
               	b	<addr>
               	cmp	w3, #0x800, lsl #12     // =0x800000
               	b.lo	<addr>
               	mov	x3, #0xc                // =12
               	b	<addr>
               	cmp	w3, #0x0
               	mov	x16, #0xd               // =13
               	mov	x17, #0xe               // =14
               	csel	x3, x16, x17, ne
               	b	<addr>
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w3, w17
               	b.ne	<addr>
               	mov	x3, #0xb                // =11
               	b	<addr>
               	cmp	w3, #0x800, lsl #12     // =0x800000
               	b.lo	<addr>
               	mov	x3, #0xc                // =12
               	b	<addr>
               	cmp	w3, #0x0
               	mov	x16, #0xd               // =13
               	mov	x17, #0xe               // =14
               	csel	x3, x16, x17, ne
               	b	<addr>
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w3, w17
               	b.ne	<addr>
               	mov	x3, #0xb                // =11
               	b	<addr>
               	cmp	w3, #0x800, lsl #12     // =0x800000
               	b.lo	<addr>
               	mov	x3, #0xc                // =12
               	b	<addr>
               	cmp	w3, #0x0
               	mov	x16, #0xd               // =13
               	mov	x17, #0xe               // =14
               	csel	x3, x16, x17, ne
               	b	<addr>
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x3, x17
               	b.ne	<addr>
               	mov	x3, #0xb                // =11
               	b	<addr>
               	mov	x17, #0x10000000000000  // =4503599627370496
               	cmp	x3, x17
               	b.lo	<addr>
               	mov	x3, #0xc                // =12
               	b	<addr>
               	cmp	x3, #0x0
               	mov	x16, #0xd               // =13
               	mov	x17, #0xe               // =14
               	csel	x3, x16, x17, ne
               	b	<addr>
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w3, w17
               	b.ne	<addr>
               	mov	x3, #0xb                // =11
               	b	<addr>
               	cmp	w3, #0x800, lsl #12     // =0x800000
               	b.lo	<addr>
               	mov	x3, #0xc                // =12
               	b	<addr>
               	cmp	w3, #0x0
               	mov	x16, #0xd               // =13
               	mov	x17, #0xe               // =14
               	csel	x3, x16, x17, ne
               	b	<addr>
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w3, w17
               	b.ne	<addr>
               	mov	x3, #0xb                // =11
               	b	<addr>
               	cmp	w3, #0x800, lsl #12     // =0x800000
               	b.lo	<addr>
               	mov	x3, #0xc                // =12
               	b	<addr>
               	cmp	w3, #0x0
               	mov	x16, #0xd               // =13
               	mov	x17, #0xe               // =14
               	csel	x3, x16, x17, ne
               	b	<addr>
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w0, w17
               	b.ne	<addr>
               	mov	x3, #0xb                // =11
               	b	<addr>
               	cmp	w0, #0x800, lsl #12     // =0x800000
               	b.lo	<addr>
               	mov	x3, #0xc                // =12
               	b	<addr>
               	cmp	w0, #0x0
               	mov	x16, #0xd               // =13
               	mov	x17, #0xe               // =14
               	csel	x3, x16, x17, ne
               	b	<addr>
