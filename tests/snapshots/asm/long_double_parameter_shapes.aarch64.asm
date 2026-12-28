
long_double_parameter_shapes.aarch64:	file format elf64-littleaarch64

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

<ident>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	q0, [sp]
               	mov	x7, sp
               	ldr	q0, [x7]
               	bl	<addr>
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<twice>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x20
               	str	q0, [sp]
               	mov	x7, sp
               	ldr	q0, [x7]
               	ldr	q1, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x10]
               	add	x0, sp, #0x10
               	mov	x16, x0
               	ldr	q0, [x16]
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret

<magnitude>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x30
               	str	q0, [sp]
               	mov	x7, sp
               	add	x0, sp, #0x10
               	stp	xzr, xzr, [sp, #0x10]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	tbz	w0, #0x1f, <addr>
               	add	x0, sp, #0x20
               	ldr	x1, [sp]
               	str	x1, [sp, #0x20]
               	ldr	x1, [sp, #0x8]
               	eor	x1, x1, #0x8000000000000000
               	str	x1, [sp, #0x28]
               	mov	x16, x0
               	ldr	q0, [x16]
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, sp
               	b	<addr>

<ninth>:
               	stp	d8, d9, [sp, #-0x60]!
               	stp	d10, d11, [sp, #0x10]
               	stp	d12, d13, [sp, #0x20]
               	stp	d14, d15, [sp, #0x30]
               	stp	x29, x30, [sp, #0x50]
               	add	x29, sp, #0x50
               	add	x16, sp, #0x40
               	ldr	x17, [x29, #0x10]
               	str	x17, [x16]
               	ldr	x17, [x29, #0x18]
               	str	x17, [x16, #0x8]
               	fmov	d8, d0
               	fmov	d15, d7
               	fmov	d14, d6
               	fmov	d13, d5
               	fmov	d12, d4
               	fmov	d11, d3
               	fmov	d10, d2
               	fmov	d9, d1
               	add	x7, sp, #0x40
               	ldr	q0, [x7]
               	bl	<addr>
               	fadd	d0, d0, d8
               	fadd	d0, d0, d9
               	fadd	d0, d0, d10
               	fadd	d0, d0, d11
               	fadd	d0, d0, d12
               	fadd	d0, d0, d13
               	fadd	d0, d0, d14
               	fadd	d0, d0, d15
               	ldp	x29, x30, [sp, #0x50]
               	ldp	d14, d15, [sp, #0x30]
               	ldp	d12, d13, [sp, #0x20]
               	ldp	d10, d11, [sp, #0x10]
               	ldp	d8, d9, [sp], #0x60
               	ret

<mixed>:
               	str	d8, [sp, #-0x40]!
               	stp	x29, x30, [sp, #0x30]
               	add	x29, sp, #0x30
               	str	q0, [sp, #0x10]
               	str	q2, [sp, #0x20]
               	fmov	d8, d1
               	add	x7, sp, #0x10
               	ldr	q0, [x7]
               	bl	<addr>
               	fmov	d1, #1.00000000
               	fadd	d0, d1, d0
               	fadd	d8, d0, d8
               	add	x7, sp, #0x20
               	ldr	q0, [x7]
               	bl	<addr>
               	fadd	d0, d8, d0
               	ldp	x29, x30, [sp, #0x30]
               	ldr	d8, [sp], #0x40
               	ret

<through_address>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	q0, [sp]
               	mov	x7, sp
               	ldr	q0, [x7]
               	bl	<addr>
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<vsum>:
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
               	str	d8, [sp, #-0x50]!
               	stp	x20, x21, [sp, #0x10]
               	stp	x29, x30, [sp, #0x40]
               	add	x29, sp, #0x40
               	add	x21, sp, #0x20
               	add	x0, x29, #0x10
               	mov	x16, x21
               	add	x17, x29, #0xd0
               	str	x17, [x16]
               	add	x17, x29, #0x50
               	str	x17, [x16, #0x8]
               	add	x17, x29, #0xd0
               	str	x17, [x16, #0x10]
               	mov	x17, #-0x38             // =-56
               	str	w17, [x16, #0x18]
               	mov	x17, #-0x80             // =-128
               	str	w17, [x16, #0x1c]
               	mov	x20, #0x0               // =0
               	movi	d8, #0000000000000000
               	ldrsw	x0, [x29, #0x10]
               	cmp	w20, w0
               	b.ge	<addr>
               	mov	x17, x21
               	str	x9, [sp, #-0x10]!
               	ldrsw	x16, [x17, #0x1c]
               	cmp	x16, #0x0
               	b.ge	<addr>
               	ldr	x9, [x17, #0x10]
               	add	x9, x9, x16
               	add	x16, x16, #0x10
               	str	w16, [x17, #0x1c]
               	cmp	x16, #0x0
               	b.gt	<addr>
               	mov	x16, x9
               	b	<addr>
               	ldr	x16, [x17]
               	add	x16, x16, #0xf
               	and	x16, x16, #0xfffffffffffffff0
               	add	x9, x16, #0x10
               	str	x9, [x17]
               	ldr	x9, [sp], #0x10
               	mov	x7, x16
               	ldr	q0, [x7]
               	bl	<addr>
               	fadd	d8, d8, d0
               	add	x20, x20, #0x1
               	ldrsw	x0, [x29, #0x10]
               	cmp	w20, w0
               	b.lt	<addr>
               	add	x0, sp, #0x20
               	fmov	d0, d8
               	ldp	x29, x30, [sp, #0x40]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp], #0x50
               	add	sp, sp, #0xc0
               	ret

<vmixed>:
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
               	str	d8, [sp, #-0x70]!
               	str	x20, [sp, #0x10]
               	stp	x29, x30, [sp, #0x60]
               	add	x29, sp, #0x60
               	add	x0, sp, #0x40
               	add	x1, x29, #0x10
               	mov	x16, x0
               	add	x17, x29, #0xd0
               	str	x17, [x16]
               	add	x17, x29, #0x50
               	str	x17, [x16, #0x8]
               	add	x17, x29, #0xd0
               	str	x17, [x16, #0x10]
               	mov	x17, #-0x38             // =-56
               	str	w17, [x16, #0x18]
               	mov	x17, #-0x80             // =-128
               	str	w17, [x16, #0x1c]
               	add	x0, sp, #0x40
               	mov	x17, x0
               	str	x9, [sp, #-0x10]!
               	ldrsw	x16, [x17, #0x1c]
               	cmp	x16, #0x0
               	b.ge	<addr>
               	ldr	x9, [x17, #0x10]
               	add	x9, x9, x16
               	add	x16, x16, #0x10
               	str	w16, [x17, #0x1c]
               	cmp	x16, #0x0
               	b.gt	<addr>
               	mov	x16, x9
               	b	<addr>
               	ldr	x16, [x17]
               	add	x9, x16, #0x8
               	str	x9, [x17]
               	ldr	x9, [sp], #0x10
               	mov	x0, x16
               	ldr	d8, [x0]
               	add	x0, sp, #0x40
               	mov	x17, x0
               	str	x9, [sp, #-0x10]!
               	ldrsw	x16, [x17, #0x1c]
               	cmp	x16, #0x0
               	b.ge	<addr>
               	ldr	x9, [x17, #0x10]
               	add	x9, x9, x16
               	add	x16, x16, #0x10
               	str	w16, [x17, #0x1c]
               	cmp	x16, #0x0
               	b.gt	<addr>
               	mov	x16, x9
               	b	<addr>
               	ldr	x16, [x17]
               	add	x16, x16, #0xf
               	and	x16, x16, #0xfffffffffffffff0
               	add	x9, x16, #0x10
               	str	x9, [x17]
               	ldr	x9, [sp], #0x10
               	mov	x0, x16
               	ldr	x1, [x0]
               	str	x1, [sp, #0x20]
               	ldr	x0, [x0, #0x8]
               	str	x0, [sp, #0x28]
               	add	x0, sp, #0x40
               	mov	x17, x0
               	str	x9, [sp, #-0x10]!
               	ldrsw	x16, [x17, #0x18]
               	cmp	x16, #0x0
               	b.ge	<addr>
               	ldr	x9, [x17, #0x8]
               	add	x9, x9, x16
               	add	x16, x16, #0x8
               	str	w16, [x17, #0x18]
               	cmp	x16, #0x0
               	b.gt	<addr>
               	mov	x16, x9
               	b	<addr>
               	ldr	x16, [x17]
               	add	x9, x16, #0x8
               	str	x9, [x17]
               	ldr	x9, [sp], #0x10
               	mov	x0, x16
               	ldrsw	x20, [x0]
               	add	x0, sp, #0x40
               	mov	x17, x0
               	str	x9, [sp, #-0x10]!
               	ldrsw	x16, [x17, #0x1c]
               	cmp	x16, #0x0
               	b.ge	<addr>
               	ldr	x9, [x17, #0x10]
               	add	x9, x9, x16
               	add	x16, x16, #0x10
               	str	w16, [x17, #0x1c]
               	cmp	x16, #0x0
               	b.gt	<addr>
               	mov	x16, x9
               	b	<addr>
               	ldr	x16, [x17]
               	add	x16, x16, #0xf
               	and	x16, x16, #0xfffffffffffffff0
               	add	x9, x16, #0x10
               	str	x9, [x17]
               	ldr	x9, [sp], #0x10
               	mov	x0, x16
               	ldr	x1, [x0]
               	str	x1, [sp, #0x30]
               	ldr	x0, [x0, #0x8]
               	str	x0, [sp, #0x38]
               	add	x0, sp, #0x40
               	add	x7, sp, #0x20
               	ldr	q0, [x7]
               	bl	<addr>
               	fadd	d0, d8, d0
               	scvtf	d1, x20
               	fadd	d8, d0, d1
               	add	x7, sp, #0x30
               	ldr	q0, [x7]
               	bl	<addr>
               	fadd	d0, d8, d0
               	ldrsw	x0, [x29, #0x10]
               	scvtf	d1, x0
               	fadd	d0, d0, d1
               	ldp	x29, x30, [sp, #0x60]
               	ldr	x20, [sp, #0x10]
               	ldr	d8, [sp], #0x70
               	add	sp, sp, #0xc0
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0xc0
               	mov	x0, #0x800000000000     // =140737488355328
               	movk	x0, #0x4000, lsl #48
               	add	x7, sp, #0x20
               	stp	xzr, x0, [sp, #0x20]
               	mov	x0, #0x400000000000     // =70368744177664
               	movk	x0, #0xc000, lsl #48
               	stp	xzr, x0, [sp, #0x30]
               	ldr	q0, [x7]
               	bl	<addr>
               	fmov	d1, #3.00000000
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0xc0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x7, sp, #0x20
               	ldr	q0, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	add	x7, sp, #0x40
               	ldr	q0, [x7]
               	bl	<addr>
               	fmov	d5, #6.00000000
               	fcmp	d0, d5
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0xc0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	fmov	d0, #1.00000000
               	fmov	d1, #2.00000000
               	fmov	d2, #3.00000000
               	fmov	d3, #4.00000000
               	fmov	d4, #5.00000000
               	fmov	d6, #7.00000000
               	fmov	d7, #8.00000000
               	add	x7, sp, #0x40
               	mov	x0, #0x3ffe000000000000 // =4611123068473966592
               	stp	xzr, x0, [sp, #0x40]
               	mov	x16, x7
               	ldr	x17, [x16]
               	str	x17, [sp]
               	ldr	x17, [x16, #0x8]
               	str	x17, [sp, #0x8]
               	bl	<addr>
               	adrp	x16, <page>
               	ldr	d1, [x16]
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0xc0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x7, sp, #0x50
               	mov	x0, #0x4000000000000000 // =4611686018427387904
               	stp	xzr, x0, [sp, #0x50]
               	fmov	d1, #3.00000000
               	add	x0, sp, #0x40
               	mov	x1, #0x4001000000000000 // =4611967493404098560
               	stp	xzr, x1, [sp, #0x40]
               	ldr	q0, [x7]
               	ldr	q2, [x0]
               	mov	x0, #0x1                // =1
               	bl	<addr>
               	fmov	d1, #10.00000000
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0xc0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x7, sp, #0x20
               	ldr	q0, [x7]
               	bl	<addr>
               	fmov	d1, #3.00000000
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0xc0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x7, sp, #0x30
               	ldr	q0, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	add	x7, sp, #0x40
               	ldr	q0, [x7]
               	bl	<addr>
               	fmov	d1, #2.50000000
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0x6                // =6
               	add	sp, sp, #0xc0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x7, sp, #0x30
               	mov	x0, #0x3fff000000000000 // =4611404543450677248
               	stp	xzr, x0, [sp, #0x30]
               	add	x0, sp, #0x50
               	mov	x1, #0x400000000000     // =70368744177664
               	movk	x1, #0x4000, lsl #48
               	stp	xzr, x1, [sp, #0x50]
               	add	x1, sp, #0x40
               	mov	x2, #0x4001000000000000 // =4611967493404098560
               	stp	xzr, x2, [sp, #0x40]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	ldr	q2, [x1]
               	mov	x0, #0x3                // =3
               	bl	<addr>
               	fmov	d1, #7.50000000
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0x7                // =7
               	add	sp, sp, #0xc0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	fmov	d0, #0.50000000
               	add	x7, sp, #0x50
               	mov	x0, #0x4000000000000000 // =4611686018427387904
               	stp	xzr, x0, [sp, #0x50]
               	add	x0, sp, #0x40
               	mov	x1, #0x4001000000000000 // =4611967493404098560
               	stp	xzr, x1, [sp, #0x40]
               	ldr	q1, [x7]
               	ldr	q2, [x0]
               	mov	x0, #0x1                // =1
               	mov	x1, #0x3                // =3
               	bl	<addr>
               	fmov	d1, #10.50000000
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0x8                // =8
               	add	sp, sp, #0xc0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x7, sp, #0x60
               	mov	x0, #0x3fff000000000000 // =4611404543450677248
               	stp	xzr, x0, [sp, #0x60]
               	add	x0, sp, #0x70
               	mov	x1, #0x4000000000000000 // =4611686018427387904
               	stp	xzr, x1, [sp, #0x70]
               	add	x1, sp, #0x80
               	mov	x2, #0x800000000000     // =140737488355328
               	movk	x2, #0x4000, lsl #48
               	stp	xzr, x2, [sp, #0x80]
               	add	x2, sp, #0x90
               	mov	x3, #0x4001000000000000 // =4611967493404098560
               	stp	xzr, x3, [sp, #0x90]
               	add	x3, sp, #0xa0
               	mov	x4, #0x400000000000     // =70368744177664
               	movk	x4, #0x4001, lsl #48
               	stp	xzr, x4, [sp, #0xa0]
               	add	x4, sp, #0xb0
               	mov	x5, #0x800000000000     // =140737488355328
               	movk	x5, #0x4001, lsl #48
               	stp	xzr, x5, [sp, #0xb0]
               	add	x5, sp, #0x20
               	mov	x6, #0xc00000000000     // =211106232532992
               	movk	x6, #0x4001, lsl #48
               	stp	xzr, x6, [sp, #0x20]
               	add	x6, sp, #0x30
               	mov	x8, #0x4002000000000000 // =4612248968380809216
               	stp	xzr, x8, [sp, #0x30]
               	add	x8, sp, #0x50
               	mov	x9, #0x200000000000     // =35184372088832
               	movk	x9, #0x4002, lsl #48
               	stp	xzr, x9, [sp, #0x50]
               	add	x9, sp, #0x40
               	mov	x10, #0x400000000000    // =70368744177664
               	movk	x10, #0x4002, lsl #48
               	stp	xzr, x10, [sp, #0x40]
               	mov	x16, x8
               	ldr	x17, [x16]
               	str	x17, [sp]
               	ldr	x17, [x16, #0x8]
               	str	x17, [sp, #0x8]
               	mov	x16, x9
               	ldr	x17, [x16]
               	str	x17, [sp, #0x10]
               	ldr	x17, [x16, #0x8]
               	str	x17, [sp, #0x18]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	ldr	q2, [x1]
               	ldr	q3, [x2]
               	ldr	q4, [x3]
               	ldr	q5, [x4]
               	ldr	q6, [x5]
               	ldr	q7, [x6]
               	mov	x0, #0xa                // =10
               	bl	<addr>
               	adrp	x16, <page>
               	ldr	d1, [x16, #0x8]
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0x9                // =9
               	add	sp, sp, #0xc0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0xc0
               	ldp	x29, x30, [sp], #0x10
               	ret
