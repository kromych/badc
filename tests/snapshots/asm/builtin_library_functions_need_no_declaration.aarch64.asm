
builtin_library_functions_need_no_declaration.aarch64:	file format elf64-littleaarch64

Disassembly of section .text:

<_start>:
               	mov	x29, #0x0               // =0
               	mov	x0, sp
               	mov	x1, <entry_off>
               	movk	x1, #0x0, lsl #16
               	b	<addr>
               	brk	#0x1
               	brk	#0x1
               	brk	#0x1

<format>:
               	sub	sp, sp, #0xc0
               	str	x0, [sp]
               	str	x1, [sp, #0x8]
               	str	x2, [sp, #0x10]
               	str	x3, [sp, #0x18]
               	str	x4, [sp, #0x20]
               	str	x5, [sp, #0x28]
               	str	x6, [sp, #0x30]
               	str	x7, [sp, #0x38]
               	str	q0, [sp, #0x40]
               	str	q1, [sp, #0x50]
               	str	q2, [sp, #0x60]
               	str	q3, [sp, #0x70]
               	str	q4, [sp, #0x80]
               	str	q5, [sp, #0x90]
               	str	q6, [sp, #0xa0]
               	str	q7, [sp, #0xb0]
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x20
               	mov	x0, sp
               	add	x1, x29, #0x20
               	mov	x16, x0
               	add	x17, x29, #0xd0
               	str	x17, [x16]
               	add	x17, x29, #0x50
               	str	x17, [x16, #0x8]
               	add	x17, x29, #0xd0
               	str	x17, [x16, #0x10]
               	mov	x17, #-0x28             // =-40
               	str	w17, [x16, #0x18]
               	mov	x17, #-0x80             // =-128
               	str	w17, [x16, #0x1c]
               	ldr	x0, [x29, #0x10]
               	ldr	x1, [x29, #0x18]
               	ldr	x2, [x29, #0x20]
               	mov	x3, sp
               	bl	<addr>
               	mov	x1, sp
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	add	sp, sp, #0xc0
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0xc0
               	mov	x0, #-0x7               // =-7
               	str	w0, [sp, #0x88]
               	mov	x0, #-0x8               // =-8
               	str	x0, [sp, #0x90]
               	mov	x0, #-0x9               // =-9
               	str	x0, [sp, #0x98]
               	fmov	d0, #-2.50000000
               	str	d0, [sp, #0xa0]
               	fmov	s0, #-1.50000000
               	str	s0, [sp, #0xa8]
               	fmov	d0, #-3.25000000
               	add	x16, sp, #0x40
               	fmov	x17, d0
               	bl	<addr>
               	ldrsw	x0, [sp, #0x88]
               	asr	x1, x0, #31
               	eor	x0, x0, x1
               	sub	x0, x0, x1
               	cmp	w0, #0x7
               	b.ne	<addr>
               	ldr	x0, [sp, #0x90]
               	asr	x1, x0, #63
               	eor	x0, x0, x1
               	sub	x0, x0, x1
               	cmp	x0, #0x8
               	b.ne	<addr>
               	ldr	x0, [sp, #0x98]
               	asr	x1, x0, #63
               	eor	x0, x0, x1
               	sub	x0, x0, x1
               	cmp	x0, #0x9
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0xc0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	x0, [sp, #0x98]
               	asr	x1, x0, #63
               	eor	x0, x0, x1
               	sub	x0, x0, x1
               	cmp	x0, #0x9
               	b.ne	<addr>
               	ldrsw	x0, [sp, #0x88]
               	neg	x0, x0
               	sxtw	x0, w0
               	asr	x1, x0, #31
               	eor	x0, x0, x1
               	sub	x0, x0, x1
               	cmp	w0, #0x7
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0xc0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	d0, [sp, #0xa0]
               	fabs	d0, d0
               	fmov	d1, #2.50000000
               	fcmp	d0, d1
               	b.ne	<addr>
               	ldr	s0, [sp, #0xa8]
               	fabs	s0, s0
               	fmov	s1, #1.50000000
               	fcmp	s0, s1
               	b.ne	<addr>
               	add	x16, sp, #0x40
               	bl	<addr>
               	fmov	d0, x16
               	fabs	d0, d0
               	fmov	d1, #3.25000000
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0xc0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	d0, [sp, #0xa0]
               	ldr	d1, [sp, #0xa0]
               	fmul	d0, d0, d1
               	fsqrt	d0, d0
               	fmov	d1, #2.50000000
               	fcmp	d0, d1
               	b.ne	<addr>
               	ldr	d0, [sp, #0xa0]
               	frintm	d0, d0
               	fmov	d1, #-3.00000000
               	fcmp	d0, d1
               	b.ne	<addr>
               	ldr	s0, [sp, #0xa8]
               	frintp	s0, s0
               	fmov	s1, #-1.00000000
               	fcmp	s0, s1
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0xc0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x6                // =6
               	str	x0, [sp, #0xb0]
               	mov	x0, #0x3                // =3
               	str	w0, [sp, #0xb8]
               	ldr	x2, [sp, #0xb0]
               	add	x0, sp, #0x68
               	mov	x1, #0x78               // =120
               	bl	<addr>
               	ldr	x2, [sp, #0xb0]
               	add	x0, sp, #0x68
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	add	x0, sp, #0x68
               	bl	<addr>
               	cmp	x0, #0x5
               	b.ne	<addr>
               	add	x0, sp, #0x68
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x6                // =6
               	add	sp, sp, #0xc0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	w2, [sp, #0xb8]
               	add	x0, sp, #0x68
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	add	x0, sp, #0x68
               	mov	x1, #0x6c               // =108
               	bl	<addr>
               	add	x1, sp, #0x68
               	add	x1, x1, #0x2
               	cmp	x0, x1
               	b.eq	<addr>
               	mov	x0, #0x7                // =7
               	add	sp, sp, #0xc0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	w2, [sp, #0xb8]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	ldr	w2, [sp, #0xb8]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	mov	x0, #0x8                // =8
               	add	sp, sp, #0xc0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	fmov	d0, #0.50000000
               	add	x0, sp, #0x68
               	mov	x1, #0x20               // =32
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	mov	x3, #0x2a               // =42
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	bl	<addr>
               	cmp	w0, #0x9
               	b.eq	<addr>
               	mov	x0, #0x9                // =9
               	add	sp, sp, #0xc0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, sp, #0x68
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0xa                // =10
               	add	sp, sp, #0xc0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	x0, [sp, #0xb0]
               	bl	<addr>
               	mov	x1, x0
               	cbnz	x1, <addr>
               	mov	x0, #0xb                // =11
               	add	sp, sp, #0xc0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	x2, [sp, #0xb0]
               	str	x1, [sp, #0x50]
               	mov	x0, x1
               	add	x1, sp, #0x68
               	bl	<addr>
               	ldr	x1, [sp, #0x50]
               	ldr	x2, [sp, #0xb0]
               	str	x1, [sp, #0x50]
               	mov	x0, x1
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	str	x0, [sp, #0x58]
               	ldr	x1, [sp, #0x50]
               	mov	x0, x1
               	bl	<addr>
               	ldr	x16, [sp, #0x58]
               	cmp	x16, #0x0
               	mov	x16, #0xc               // =12
               	csel	x0, x16, xzr, ne
               	add	sp, sp, #0xc0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	stp	x9, x10, [sp]
               	stp	x11, x12, [sp, #0x10]
               	stp	x13, x14, [sp, #0x20]
               	str	x15, [sp, #0x30]
               	ldp	x9, x10, [x16]
               	lsr	x11, x10, #63
               	lsl	x11, x11, #63
               	lsl	x12, x10, #1
               	lsr	x12, x12, #49
               	and	x10, x10, #0xffffffffffff
               	mov	x13, #0x7fff            // =32767
               	cmp	x12, x13
               	b.ne	<addr>
               	orr	x13, x10, x9
               	cbz	x13, <addr>
               	lsl	x13, x10, #4
               	orr	x13, x13, x9, lsr #60
               	orr	x13, x13, #0x7ff8000000000000
               	orr	x14, x11, x13
               	b	<addr>
               	lsl	x10, x10, #15
               	orr	x10, x10, x9, lsr #49
               	cmp	x12, #0x0
               	cset	x13, ne
               	orr	x10, x10, x13, lsl #63
               	and	x9, x9, #0x1ffffffffffff
               	cmp	x9, #0x0
               	cset	x9, ne
               	cmp	x12, #0x0
               	cset	x13, eq
               	add	x12, x12, x13
               	cbz	x10, <addr>
               	clz	x13, x10
               	lsl	x10, x10, x13
               	sub	x12, x12, x13
               	sub	x12, x12, #0x3, lsl #12 // =0x3000
               	sub	x12, x12, #0xc00
               	mov	x13, #0x7ff             // =2047
               	cmp	x12, x13
               	b.ge	<addr>
               	mov	x13, #0x1               // =1
               	sub	x13, x13, x12
               	bic	x13, x13, x13, asr #63
               	add	x13, x13, #0xa
               	mov	x15, #0x3f              // =63
               	cmp	x13, x15
               	b.gt	<addr>
               	lsr	x14, x10, #1
               	lsr	x14, x14, x13
               	lsr	x15, x10, x13
               	neg	x13, x13
               	lsl	x10, x10, x13
               	cmp	x10, #0x0
               	cset	x10, ne
               	orr	x9, x9, x10
               	and	x10, x14, #0x1
               	orr	x9, x9, x10
               	and	x15, x15, #0x1
               	and	x9, x9, x15
               	sub	x10, x12, #0x1
               	bic	x12, x10, x10, asr #63
               	add	x14, x14, x12, lsl #52
               	add	x14, x14, x9
               	add	x14, x14, x11
               	b	<addr>
               	orr	x14, x11, #0x7ff0000000000000
               	b	<addr>
               	mov	x14, x11
               	mov	x16, x14
               	ldp	x9, x10, [sp]
               	ldp	x11, x12, [sp, #0x10]
               	ldp	x13, x14, [sp, #0x20]
               	ldr	x15, [sp, #0x30]
               	ret
               	stp	x9, x10, [sp]
               	stp	x11, x12, [sp, #0x10]
               	str	x13, [sp, #0x20]
               	mov	x9, x17
               	lsr	x10, x9, #63
               	lsl	x10, x10, #63
               	lsl	x11, x9, #1
               	lsr	x11, x11, #53
               	and	x12, x9, #0xfffffffffffff
               	mov	x13, #0x7ff             // =2047
               	cmp	x11, x13
               	b.eq	<addr>
               	cbz	x11, <addr>
               	add	x11, x11, #0x3, lsl #12 // =0x3000
               	add	x11, x11, #0xc00
               	lsl	x9, x12, #60
               	orr	x10, x10, x12, lsr #4
               	orr	x10, x10, x11, lsl #48
               	b	<addr>
               	lsl	x9, x12, #60
               	orr	x10, x10, x12, lsr #4
               	orr	x10, x10, #0x7fff000000000000
               	cbz	x12, <addr>
               	orr	x10, x10, #0x800000000000
               	b	<addr>
               	cbnz	x12, <addr>
               	mov	x9, xzr
               	b	<addr>
               	clz	x13, x12
               	sub	x13, x13, #0xb
               	lsl	x12, x12, x13
               	and	x12, x12, #0xfffffffffffff
               	mov	x11, #0x3c01            // =15361
               	sub	x11, x11, x13
               	b	<addr>
               	stp	x9, x10, [x16]
               	ldp	x9, x10, [sp]
               	ldp	x11, x12, [sp, #0x10]
               	ldr	x13, [sp, #0x20]
               	ret
