
classification_builtins_raise_no_exception.aarch64:	file format elf64-littleaarch64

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
               	sub	sp, sp, #0x60
               	mov	x0, #0x7fa00000         // =2141192192
               	str	w0, [sp]
               	ldr	s0, [sp]
               	str	s0, [sp, #0x18]
               	mov	x16, #0x7ff4000000000000 // =9219994337134247936
               	fmov	d0, x16
               	str	d0, [sp, #0x20]
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	ldr	s0, [sp, #0x18]
               	str	s0, [sp, #0x10]
               	ldr	w0, [sp, #0x10]
               	and	x0, x0, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w0, w17
               	cset	x0, hi
               	ldr	s0, [sp, #0x18]
               	str	s0, [sp, #0x10]
               	ldr	w1, [sp, #0x10]
               	and	x1, x1, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w1, w17
               	cset	x1, eq
               	add	x0, x0, x1
               	ldr	s0, [sp, #0x18]
               	str	s0, [sp, #0x10]
               	ldr	w1, [sp, #0x10]
               	and	x1, x1, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w1, w17
               	cset	x1, lo
               	add	x0, x0, x1
               	ldr	s0, [sp, #0x18]
               	str	s0, [sp, #0x10]
               	ldr	w1, [sp, #0x10]
               	and	x1, x1, #0x7fffffff
               	sub	x1, x1, #0x800, lsl #12 // =0x800000
               	mov	x17, #0x7f000000        // =2130706432
               	cmp	x1, x17
               	cset	x1, lo
               	add	x2, x0, x1
               	ldr	s0, [sp, #0x18]
               	str	s0, [sp, #0x10]
               	ldr	w1, [sp, #0x10]
               	and	x0, x1, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w0, w17
               	cset	x3, eq
               	mov	x0, #0x1                // =1
               	lsr	x1, x1, #31
               	sub	x1, x0, x1, lsl #1
               	madd	x1, x3, x1, x2
               	ldr	s0, [sp, #0x18]
               	str	s0, [sp, #0x10]
               	ldr	w2, [sp, #0x10]
               	lsr	x2, x2, #31
               	cmp	w2, #0x0
               	cset	x2, ne
               	add	x2, x1, x2
               	ldr	s0, [sp, #0x18]
               	str	s0, [sp, #0x10]
               	ldr	w1, [sp, #0x10]
               	and	x1, x1, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w1, w17
               	b.ls	<addr>
               	mov	x1, x0
               	cmp	w1, #0x1
               	cset	x1, eq
               	add	x1, x2, x1
               	cmp	w1, #0x2
               	b.ne	<addr>
               	ldr	d0, [sp, #0x20]
               	fmov	x1, d0
               	and	x1, x1, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x1, x17
               	cset	x1, hi
               	ldr	d0, [sp, #0x20]
               	fmov	x2, d0
               	and	x2, x2, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x2, x17
               	cset	x2, eq
               	add	x1, x1, x2
               	ldr	d0, [sp, #0x20]
               	fmov	x2, d0
               	and	x2, x2, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x2, x17
               	cset	x2, lo
               	add	x1, x1, x2
               	ldr	d0, [sp, #0x20]
               	fmov	x2, d0
               	and	x2, x2, #0x7fffffffffffffff
               	mov	x17, #0x10000000000000  // =4503599627370496
               	sub	x2, x2, x17
               	mov	x17, #0x7fe0000000000000 // =9214364837600034816
               	cmp	x2, x17
               	cset	x2, lo
               	add	x2, x1, x2
               	ldr	d0, [sp, #0x20]
               	fmov	x1, d0
               	and	x3, x1, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x3, x17
               	cset	x3, eq
               	lsr	x1, x1, #63
               	sub	x1, x0, x1, lsl #1
               	madd	x1, x3, x1, x2
               	ldr	d0, [sp, #0x20]
               	fmov	x2, d0
               	lsr	x2, x2, #63
               	cmp	w2, #0x0
               	cset	x2, ne
               	add	x2, x1, x2
               	ldr	d0, [sp, #0x20]
               	fmov	x1, d0
               	and	x1, x1, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x1, x17
               	b.ls	<addr>
               	cmp	w0, #0x1
               	cset	x0, eq
               	add	x0, x2, x0
               	cmp	w0, #0x2
               	b.ne	<addr>
               	mov	x0, #0x1                // =1
               	bl	<addr>
               	sxtw	x0, w0
               	cmp	x0, #0x0
               	mov	x16, #0x2               // =2
               	csel	x0, x16, xzr, ne
               	add	sp, sp, #0x60
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x60
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x1, x17
               	b.ne	<addr>
               	mov	x0, #0x2                // =2
               	b	<addr>
               	mov	x17, #0x10000000000000  // =4503599627370496
               	cmp	x1, x17
               	b.lo	<addr>
               	mov	x0, #0x3                // =3
               	b	<addr>
               	cmp	x1, #0x0
               	mov	x16, #0x4               // =4
               	mov	x17, #0x5               // =5
               	csel	x0, x16, x17, ne
               	b	<addr>
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w1, w17
               	b.ne	<addr>
               	mov	x1, #0x2                // =2
               	b	<addr>
               	mov	x17, #0x800000          // =8388608
               	cmp	w1, w17
               	b.lo	<addr>
               	mov	x1, #0x3                // =3
               	b	<addr>
               	cmp	w1, #0x0
               	mov	x16, #0x4               // =4
               	mov	x17, #0x5               // =5
               	csel	x1, x16, x17, ne
               	b	<addr>
