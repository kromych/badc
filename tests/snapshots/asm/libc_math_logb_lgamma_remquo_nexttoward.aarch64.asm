
libc_math_logb_lgamma_remquo_nexttoward.aarch64:	file format elf64-littleaarch64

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

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x50
               	str	wzr, [sp, #0x48]
               	fmov	d0, #8.00000000
               	bl	<addr>
               	fmov	d1, #3.00000000
               	fcmp	d0, d1
               	b.ne	<addr>
               	fmov	d0, #0.37500000
               	bl	<addr>
               	fmov	d1, #-2.00000000
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	fmov	s0, #8.00000000
               	bl	<addr>
               	fmov	s1, #3.00000000
               	fcmp	s0, s1
               	b.ne	<addr>
               	mov	x7, sp
               	mov	x0, #0x4002000000000000 // =4612248968380809216
               	stp	xzr, x0, [sp]
               	ldr	q0, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x10]
               	add	x7, sp, #0x10
               	mov	x0, sp
               	mov	x1, #0x800000000000     // =140737488355328
               	movk	x1, #0x4000, lsl #48
               	stp	xzr, x1, [sp]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	fmov	d0, #4.00000000
               	bl	<addr>
               	str	d0, [sp, #0x38]
               	fmov	d0, #6.00000000
               	bl	<addr>
               	ldr	d16, [sp, #0x38]
               	fsub	d0, d16, d0
               	fabs	d0, d0
               	adrp	x16, <page>
               	ldr	d1, [x16]
               	fcmpe	d0, d1
               	b.le	<addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	fmov	s0, #4.00000000
               	bl	<addr>
               	str	d0, [sp, #0x38]
               	fmov	s0, #6.00000000
               	bl	<addr>
               	ldr	d16, [sp, #0x38]
               	fsub	s0, s16, s0
               	fabs	s0, s0
               	adrp	x16, <page>
               	ldr	s1, [x16, #0x18]
               	fcmpe	s0, s1
               	b.le	<addr>
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x7, sp
               	mov	x0, #0x4001000000000000 // =4611967493404098560
               	stp	xzr, x0, [sp]
               	ldr	q0, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x20]
               	mov	x7, sp
               	mov	x0, #0x800000000000     // =140737488355328
               	movk	x0, #0x4001, lsl #48
               	stp	xzr, x0, [sp]
               	ldr	q0, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x10]
               	add	x7, sp, #0x10
               	add	x0, sp, #0x20
               	ldr	q0, [x0]
               	ldr	q1, [x7]
               	bl	<addr>
               	str	q0, [sp]
               	mov	x7, sp
               	ldr	q0, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x10]
               	add	x7, sp, #0x10
               	mov	x0, sp
               	mov	x1, #0x885d             // =34909
               	movk	x1, #0xf6e, lsl #16
               	movk	x1, #0xf27f, lsl #32
               	movk	x1, #0x1197, lsl #48
               	str	x1, [sp]
               	mov	x1, #0xdea1             // =56993
               	movk	x1, #0x9812, lsl #16
               	movk	x1, #0x1979, lsl #32
               	movk	x1, #0x3fd7, lsl #48
               	str	x1, [sp, #0x8]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cmp	w0, #0x0
               	b.le	<addr>
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	fmov	d0, #7.00000000
               	fmov	d1, #2.00000000
               	add	x0, sp, #0x48
               	bl	<addr>
               	fmov	d1, #-1.00000000
               	fcmp	d0, d1
               	b.ne	<addr>
               	ldrsw	x0, [sp, #0x48]
               	lsr	x1, x0, #61
               	add	x0, x0, x1
               	and	x0, x0, #0x7
               	sub	x0, x0, x1
               	cmp	w0, #0x4
               	b.eq	<addr>
               	mov	x0, #0x6                // =6
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	fmov	s0, #-7.00000000
               	fmov	s1, #2.00000000
               	add	x0, sp, #0x48
               	bl	<addr>
               	fmov	s1, #1.00000000
               	fcmp	s0, s1
               	b.ne	<addr>
               	ldrsw	x0, [sp, #0x48]
               	lsr	x1, x0, #61
               	add	x0, x0, x1
               	and	x0, x0, #0x7
               	sub	x0, x0, x1
               	cmn	w0, #0x4
               	b.eq	<addr>
               	mov	x0, #0x7                // =7
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x7, sp, #0x20
               	mov	x0, #0xc00000000000     // =211106232532992
               	movk	x0, #0x4001, lsl #48
               	stp	xzr, x0, [sp, #0x20]
               	mov	x0, sp
               	mov	x1, #0x4000000000000000 // =4611686018427387904
               	stp	xzr, x1, [sp]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	add	x0, sp, #0x48
               	bl	<addr>
               	str	q0, [sp, #0x10]
               	add	x7, sp, #0x10
               	mov	x0, sp
               	mov	x1, #-0x4001000000000000 // =-4611967493404098560
               	stp	xzr, x1, [sp]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbnz	w0, <addr>
               	ldrsw	x0, [sp, #0x48]
               	lsr	x1, x0, #61
               	add	x0, x0, x1
               	and	x0, x0, #0x7
               	sub	x0, x0, x1
               	cmp	w0, #0x4
               	b.eq	<addr>
               	mov	x0, #0x8                // =8
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	fmov	d0, #1.00000000
               	mov	x7, sp
               	mov	x0, #0x4000000000000000 // =4611686018427387904
               	stp	xzr, x0, [sp]
               	ldr	q1, [x7]
               	bl	<addr>
               	adrp	x16, <page>
               	ldr	d1, [x16, #0x8]
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0x9                // =9
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	fmov	d0, #1.00000000
               	mov	x7, sp
               	stp	xzr, xzr, [sp]
               	ldr	q1, [x7]
               	bl	<addr>
               	mov	x16, #0x3fefffffffffffff // =4607182418800017407
               	fmov	d1, x16
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0xa                // =10
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	fmov	s0, #1.00000000
               	mov	x7, sp
               	mov	x0, #0x4000000000000000 // =4611686018427387904
               	stp	xzr, x0, [sp]
               	ldr	q1, [x7]
               	bl	<addr>
               	adrp	x16, <page>
               	ldr	s1, [x16, #0x1c]
               	fcmp	s0, s1
               	b.eq	<addr>
               	mov	x0, #0xb                // =11
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	fmov	s0, #1.00000000
               	mov	x7, sp
               	mov	x0, #-0x4000000000000000 // =-4611686018427387904
               	stp	xzr, x0, [sp]
               	ldr	q1, [x7]
               	bl	<addr>
               	adrp	x16, <page>
               	ldr	s1, [x16, #0x20]
               	fcmp	s0, s1
               	b.eq	<addr>
               	mov	x0, #0xc                // =12
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x7, sp, #0x20
               	mov	x0, #0x3fff000000000000 // =4611404543450677248
               	stp	xzr, x0, [sp, #0x20]
               	mov	x0, sp
               	mov	x1, #0x4000000000000000 // =4611686018427387904
               	stp	xzr, x1, [sp]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	str	q0, [sp, #0x10]
               	add	x7, sp, #0x10
               	mov	x0, sp
               	mov	x1, #0x3fff000000000000 // =4611404543450677248
               	stp	xzr, x1, [sp]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	tbnz	w0, #0x1f, <addr>
               	add	x7, sp, #0x20
               	mov	x0, #0x4000000000000000 // =4611686018427387904
               	stp	xzr, x0, [sp, #0x20]
               	mov	x1, sp
               	stp	xzr, x0, [sp]
               	ldr	q0, [x7]
               	ldr	q1, [x1]
               	bl	<addr>
               	str	q0, [sp, #0x10]
               	add	x7, sp, #0x10
               	mov	x0, sp
               	mov	x1, #0x4000000000000000 // =4611686018427387904
               	stp	xzr, x1, [sp]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0xd                // =13
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	fmov	d0, #16.00000000
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	blr	x0
               	fmov	d1, #4.00000000
               	fcmp	d0, d1
               	b.ne	<addr>
               	fmov	s0, #3.00000000
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	blr	x0
               	str	d0, [sp, #0x38]
               	fmov	s0, #2.00000000
               	bl	<addr>
               	ldr	d16, [sp, #0x38]
               	fsub	s0, s16, s0
               	fabs	s0, s0
               	adrp	x16, <page>
               	ldr	s1, [x16, #0x18]
               	fcmpe	s0, s1
               	b.le	<addr>
               	mov	x0, #0xe                // =14
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x7, sp, #0x20
               	mov	x0, #0x200000000000     // =35184372088832
               	movk	x0, #0x4002, lsl #48
               	stp	xzr, x0, [sp, #0x20]
               	mov	x0, sp
               	mov	x1, #0x4001000000000000 // =4611967493404098560
               	stp	xzr, x1, [sp]
               	adrp	x1, <page>
               	ldr	x1, [x1, <lo12>]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	add	x0, sp, #0x48
               	blr	x1
               	str	q0, [sp, #0x10]
               	add	x7, sp, #0x10
               	mov	x0, sp
               	mov	x1, #0x3fff000000000000 // =4611404543450677248
               	stp	xzr, x1, [sp]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbnz	w0, <addr>
               	ldrsw	x0, [sp, #0x48]
               	lsr	x1, x0, #61
               	add	x0, x0, x1
               	and	x0, x0, #0x7
               	sub	x0, x0, x1
               	cmp	w0, #0x2
               	b.eq	<addr>
               	mov	x0, #0xf                // =15
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	fmov	d0, #4.00000000
               	mov	x7, sp
               	mov	x0, #0x4002000000000000 // =4612248968380809216
               	stp	xzr, x0, [sp]
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldr	q1, [x7]
               	blr	x0
               	adrp	x16, <page>
               	ldr	d1, [x16, #0x10]
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0x10               // =16
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
