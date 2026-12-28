
builtin_library_functions_need_no_declaration.aarch64:	file format elf64-littleaarch64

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
               	sub	sp, sp, #0x40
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
               	ldp	x0, x1, [x29, #0x10]
               	ldr	x2, [x29, #0x20]
               	mov	x4, sp
               	add	x3, sp, #0x20
               	ldp	x16, x17, [x4]
               	stp	x16, x17, [x3]
               	ldp	x16, x17, [x4, #0x10]
               	stp	x16, x17, [x3, #0x10]
               	bl	<addr>
               	mov	x1, sp
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	add	sp, sp, #0xc0
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x90
               	mov	x0, #-0x7               // =-7
               	str	w0, [sp, #0x58]
               	mov	x0, #-0x8               // =-8
               	str	x0, [sp, #0x60]
               	mov	x0, #-0x9               // =-9
               	str	x0, [sp, #0x68]
               	fmov	d0, #-2.50000000
               	str	d0, [sp, #0x70]
               	fmov	s0, #-1.50000000
               	str	s0, [sp, #0x78]
               	ldrsw	x0, [sp, #0x58]
               	asr	x1, x0, #31
               	eor	x0, x0, x1
               	sub	x0, x0, x1
               	cmp	w0, #0x7
               	b.ne	<addr>
               	ldr	x0, [sp, #0x60]
               	asr	x1, x0, #63
               	eor	x0, x0, x1
               	sub	x0, x0, x1
               	cmp	x0, #0x8
               	b.ne	<addr>
               	ldr	x0, [sp, #0x68]
               	asr	x1, x0, #63
               	eor	x0, x0, x1
               	sub	x0, x0, x1
               	cmp	x0, #0x9
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	x0, [sp, #0x68]
               	asr	x1, x0, #63
               	eor	x0, x0, x1
               	sub	x0, x0, x1
               	cmp	x0, #0x9
               	b.ne	<addr>
               	ldrsw	x0, [sp, #0x58]
               	neg	x0, x0
               	sxtw	x0, w0
               	asr	x1, x0, #31
               	eor	x0, x0, x1
               	sub	x0, x0, x1
               	cmp	w0, #0x7
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	d0, [sp, #0x70]
               	fabs	d0, d0
               	fmov	d1, #2.50000000
               	fcmp	d0, d1
               	b.ne	<addr>
               	ldr	s0, [sp, #0x78]
               	fabs	s0, s0
               	fmov	s1, #1.50000000
               	fcmp	s0, s1
               	b.ne	<addr>
               	mov	x7, sp
               	str	xzr, [sp]
               	mov	x0, #0xa00000000000     // =175921860444160
               	movk	x0, #0x4000, lsl #48
               	add	x1, sp, #0x10
               	stp	x0, xzr, [sp, #0x8]
               	str	x0, [sp, #0x18]
               	ldr	q0, [x7]
               	ldr	q1, [x1]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	d0, [sp, #0x70]
               	ldr	d1, [sp, #0x70]
               	fmul	d0, d0, d1
               	fsqrt	d0, d0
               	fmov	d1, #2.50000000
               	fcmp	d0, d1
               	b.ne	<addr>
               	ldr	d0, [sp, #0x70]
               	frintm	d0, d0
               	fmov	d1, #-3.00000000
               	fcmp	d0, d1
               	b.ne	<addr>
               	ldr	s0, [sp, #0x78]
               	frintp	s0, s0
               	fmov	s1, #-1.00000000
               	fcmp	s0, s1
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x6                // =6
               	str	x0, [sp, #0x80]
               	mov	x0, #0x3                // =3
               	str	w0, [sp, #0x88]
               	ldr	x2, [sp, #0x80]
               	add	x0, sp, #0x38
               	mov	x1, #0x78               // =120
               	bl	<addr>
               	ldr	x2, [sp, #0x80]
               	add	x0, sp, #0x38
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	add	x0, sp, #0x38
               	bl	<addr>
               	cmp	x0, #0x5
               	b.ne	<addr>
               	add	x0, sp, #0x38
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x6                // =6
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	w2, [sp, #0x88]
               	add	x0, sp, #0x38
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	add	x0, sp, #0x38
               	mov	x1, #0x6c               // =108
               	bl	<addr>
               	add	x1, sp, #0x38
               	add	x1, x1, #0x2
               	cmp	x0, x1
               	b.eq	<addr>
               	mov	x0, #0x7                // =7
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	w2, [sp, #0x88]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	ldr	w2, [sp, #0x88]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	mov	x0, #0x8                // =8
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	fmov	d0, #0.50000000
               	add	x0, sp, #0x38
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
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, sp, #0x38
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0xa                // =10
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	x0, [sp, #0x80]
               	bl	<addr>
               	mov	x1, x0
               	cbnz	x1, <addr>
               	mov	x0, #0xb                // =11
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	x2, [sp, #0x80]
               	str	x1, [sp, #0x20]
               	mov	x0, x1
               	add	x1, sp, #0x38
               	bl	<addr>
               	ldr	x1, [sp, #0x20]
               	ldr	x2, [sp, #0x80]
               	str	x1, [sp, #0x20]
               	mov	x0, x1
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	str	x0, [sp, #0x28]
               	ldr	x1, [sp, #0x20]
               	mov	x0, x1
               	bl	<addr>
               	ldr	x16, [sp, #0x28]
               	cmp	x16, #0x0
               	mov	x16, #0xc               // =12
               	csel	x0, x16, xzr, ne
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
