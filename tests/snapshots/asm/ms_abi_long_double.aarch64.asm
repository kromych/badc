
ms_abi_long_double.aarch64:	file format elf64-littleaarch64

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

<first>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	q0, [sp]
               	mov	x7, sp
               	ldr	q0, [x7]
               	bl	<addr>
               	fmov	d1, #10.00000000
               	fmov	d2, #2.00000000
               	fmadd	d0, d0, d1, d2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<fourth>:
               	str	d8, [sp, #-0x40]!
               	stp	x20, x21, [sp, #0x10]
               	stp	x29, x30, [sp, #0x30]
               	add	x29, sp, #0x30
               	str	q1, [sp, #0x20]
               	mov	x20, x0
               	sxtw	x21, w1
               	fmov	d8, d0
               	add	x7, sp, #0x20
               	ldr	q0, [x7]
               	bl	<addr>
               	adrp	x16, <page>
               	ldr	d1, [x16]
               	mov	x17, #0x64              // =100
               	mul	x0, x20, x17
               	sxtw	x0, w0
               	scvtf	d2, x0
               	fmadd	d0, d0, d1, d2
               	fmov	d1, #10.00000000
               	fmadd	d0, d8, d1, d0
               	scvtf	d1, x21
               	fadd	d0, d0, d1
               	ldp	x29, x30, [sp, #0x30]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp], #0x40
               	ret

<on_stack>:
               	stp	d8, d9, [sp, #-0x50]!
               	stp	d10, d11, [sp, #0x10]
               	stp	x29, x30, [sp, #0x40]
               	add	x29, sp, #0x40
               	str	q2, [sp, #0x20]
               	str	q4, [sp, #0x30]
               	fmov	d8, d0
               	fmov	d10, d3
               	fmov	d9, d1
               	add	x7, sp, #0x20
               	ldr	q0, [x7]
               	bl	<addr>
               	fmov	d11, d0
               	add	x7, sp, #0x30
               	ldr	q0, [x7]
               	bl	<addr>
               	fmov	d1, #10.00000000
               	fmul	d0, d0, d1
               	mov	x16, #0x4059000000000000 // =4636737291354636288
               	fmov	d1, x16
               	fmadd	d0, d11, d1, d0
               	fcvt	d1, s10
               	fadd	d0, d0, d1
               	fmov	d1, #1.00000000
               	fadd	d1, d1, d8
               	fmov	d2, #3.00000000
               	fadd	d1, d1, d2
               	fadd	d1, d1, d9
               	adrp	x16, <page>
               	ldr	d2, [x16]
               	fmadd	d0, d1, d2, d0
               	ldp	x29, x30, [sp, #0x40]
               	ldp	d10, d11, [sp, #0x10]
               	ldp	d8, d9, [sp], #0x50
               	ret

<fine>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x20
               	str	q0, [sp]
               	mov	x0, #0x1                // =1
               	mov	x7, sp
               	add	x1, sp, #0x10
               	mov	x2, #0x3fff000000000000 // =4611404543450677248
               	stp	x0, x2, [sp, #0x10]
               	ldr	q0, [x7]
               	ldr	q1, [x1]
               	bl	<addr>
               	cmp	w0, #0x0
               	cset	x0, eq
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret

<half>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x30
               	str	q0, [sp]
               	mov	x7, sp
               	add	x0, sp, #0x10
               	mov	x1, #0x4000000000000000 // =4611686018427387904
               	stp	xzr, x1, [sp, #0x10]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	str	q0, [sp, #0x20]
               	add	x0, sp, #0x20
               	mov	x16, x0
               	ldr	q0, [x16]
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret

<pick>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x20
               	str	q0, [sp]
               	str	q1, [sp, #0x10]
               	cbz	w0, <addr>
               	mov	x0, sp
               	mov	x16, x0
               	ldr	q0, [x16]
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, sp, #0x10
               	b	<addr>

<down>:
               	str	x20, [sp, #-0x60]!
               	stp	x29, x30, [sp, #0x50]
               	add	x29, sp, #0x50
               	str	q0, [sp, #0x10]
               	cbz	w0, <addr>
               	sub	x20, x0, #0x1
               	add	x7, sp, #0x10
               	add	x0, sp, #0x20
               	mov	x1, #0x3fff000000000000 // =4611404543450677248
               	stp	xzr, x1, [sp, #0x20]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	str	q0, [sp, #0x30]
               	add	x7, sp, #0x30
               	ldr	q0, [x7]
               	mov	x0, x20
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	add	x0, sp, #0x40
               	mov	x16, x0
               	ldr	q0, [x16]
               	ldp	x29, x30, [sp, #0x50]
               	ldr	x20, [sp], #0x60
               	ret
               	add	x0, sp, #0x10
               	mov	x16, x0
               	ldr	q0, [x16]
               	ldp	x29, x30, [sp, #0x50]
               	ldr	x20, [sp], #0x60
               	ret

<changed>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x30
               	str	q0, [sp]
               	mov	x7, sp
               	add	x0, sp, #0x10
               	mov	x1, #0x3fff000000000000 // =4611404543450677248
               	stp	xzr, x1, [sp, #0x10]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	str	q0, [sp, #0x20]
               	ldr	x0, [sp, #0x20]
               	str	x0, [sp]
               	ldr	x0, [sp, #0x28]
               	str	x0, [sp, #0x8]
               	mov	x7, sp
               	ldr	q0, [x7]
               	bl	<addr>
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret

<misaligned>:
               	str	x20, [sp, #-0x40]!
               	stp	x29, x30, [sp, #0x30]
               	add	x29, sp, #0x30
               	str	q0, [sp, #0x10]
               	add	x7, sp, #0x10
               	and	x20, x7, #0xf
               	add	x0, sp, #0x20
               	mov	x1, #0x800000000000     // =140737488355328
               	movk	x1, #0x4000, lsl #48
               	stp	xzr, x1, [sp, #0x20]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cmp	w0, #0x0
               	cinc	x0, x20, ne
               	ldp	x29, x30, [sp, #0x30]
               	ldr	x20, [sp], #0x40
               	ret

<outer>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x40
               	str	q0, [sp]
               	mov	x7, sp
               	ldr	q0, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x10]
               	add	x7, sp, #0x10
               	add	x0, sp, #0x20
               	mov	x1, #0x3fff000000000000 // =4611404543450677248
               	stp	xzr, x1, [sp, #0x20]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	str	q0, [sp, #0x30]
               	add	x0, sp, #0x30
               	mov	x16, x0
               	ldr	q0, [x16]
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret

<inner>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x40
               	str	q0, [sp]
               	mov	x7, sp
               	ldr	q0, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x10]
               	add	x7, sp, #0x10
               	add	x0, sp, #0x20
               	mov	x1, #0x4000000000000000 // =4611686018427387904
               	stp	xzr, x1, [sp, #0x20]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	str	q0, [sp, #0x30]
               	add	x0, sp, #0x30
               	mov	x16, x0
               	ldr	q0, [x16]
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x60
               	add	x7, sp, #0x10
               	mov	x0, #0x4001000000000000 // =4611967493404098560
               	stp	xzr, x0, [sp, #0x10]
               	ldr	q0, [x7]
               	mov	x0, #0x2                // =2
               	bl	<addr>
               	mov	x16, #0x4045000000000000 // =4631107791820423168
               	fmov	d1, x16
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x60
               	ldp	x29, x30, [sp], #0x10
               	ret
               	fmov	d0, #3.00000000
               	add	x7, sp, #0x10
               	mov	x0, #0x3fff000000000000 // =4611404543450677248
               	stp	xzr, x0, [sp, #0x10]
               	ldr	q1, [x7]
               	mov	x0, #0x2                // =2
               	mov	x1, #0x4                // =4
               	bl	<addr>
               	adrp	x16, <page>
               	ldr	d1, [x16, #0x8]
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x60
               	ldp	x29, x30, [sp], #0x10
               	ret
               	fmov	d0, #2.00000000
               	fmov	d1, #4.00000000
               	mov	x7, sp
               	mov	x0, #0x400000000000     // =70368744177664
               	movk	x0, #0x4001, lsl #48
               	stp	xzr, x0, [sp]
               	fmov	s3, #6.00000000
               	add	x0, sp, #0x10
               	mov	x1, #0xc00000000000     // =211106232532992
               	movk	x1, #0x4001, lsl #48
               	stp	xzr, x1, [sp, #0x10]
               	ldr	q2, [x7]
               	ldr	q4, [x0]
               	mov	x0, #0x1                // =1
               	mov	x1, #0x3                // =3
               	bl	<addr>
               	adrp	x16, <page>
               	ldr	d1, [x16, #0x10]
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x60
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	add	x7, sp, #0x10
               	mov	x1, #0x3fff000000000000 // =4611404543450677248
               	stp	x0, x1, [sp, #0x10]
               	ldr	q0, [x7]
               	bl	<addr>
               	cmp	w0, #0x1
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0x60
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x7, sp
               	mov	x0, #0x400000000000     // =70368744177664
               	movk	x0, #0x4001, lsl #48
               	stp	xzr, x0, [sp]
               	ldr	q0, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x10]
               	mov	x7, sp
               	ldr	x0, [sp, #0x10]
               	str	x0, [sp]
               	ldr	x0, [sp, #0x18]
               	str	x0, [sp, #0x8]
               	add	x0, sp, #0x10
               	mov	x1, #0x400000000000     // =70368744177664
               	movk	x1, #0x4000, lsl #48
               	stp	xzr, x1, [sp, #0x10]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0x60
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x7, sp
               	mov	x0, #0x400000000000     // =70368744177664
               	movk	x0, #0x4003, lsl #48
               	stp	xzr, x0, [sp]
               	ldr	q0, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x10]
               	add	x7, sp, #0x10
               	ldr	q0, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x20]
               	add	x7, sp, #0x20
               	mov	x0, sp
               	mov	x1, #0x3fff000000000000 // =4611404543450677248
               	stp	xzr, x1, [sp]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	str	q0, [sp, #0x10]
               	add	x7, sp, #0x10
               	ldr	q0, [x7]
               	bl	<addr>
               	str	q0, [sp]
               	mov	x7, sp
               	add	x0, sp, #0x10
               	mov	x1, #0x800000000000     // =140737488355328
               	movk	x1, #0x4000, lsl #48
               	stp	xzr, x1, [sp, #0x10]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x6                // =6
               	add	sp, sp, #0x60
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	add	x7, sp, #0x20
               	mov	x1, #0x3fff000000000000 // =4611404543450677248
               	stp	x0, x1, [sp, #0x20]
               	add	x1, sp, #0x10
               	mov	x2, #0x4000000000000000 // =4611686018427387904
               	stp	xzr, x2, [sp, #0x10]
               	ldr	q0, [x7]
               	ldr	q1, [x1]
               	bl	<addr>
               	str	q0, [sp]
               	mov	x7, sp
               	add	x0, sp, #0x10
               	mov	x1, #0x1                // =1
               	str	x1, [sp, #0x10]
               	mov	x1, #0x3fff000000000000 // =4611404543450677248
               	str	x1, [sp, #0x18]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x0, #0x0                // =0
               	add	x7, sp, #0x20
               	mov	x1, #0x3fff000000000000 // =4611404543450677248
               	stp	x0, x1, [sp, #0x20]
               	add	x2, sp, #0x10
               	mov	x3, #0x1                // =1
               	stp	x3, x1, [sp, #0x10]
               	ldr	q0, [x7]
               	ldr	q1, [x2]
               	bl	<addr>
               	str	q0, [sp]
               	mov	x7, sp
               	add	x0, sp, #0x10
               	mov	x1, #0x1                // =1
               	str	x1, [sp, #0x10]
               	mov	x1, #0x3fff000000000000 // =4611404543450677248
               	str	x1, [sp, #0x18]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x7                // =7
               	add	sp, sp, #0x60
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x7, sp, #0x10
               	mov	x0, #0x1                // =1
               	str	x0, [sp, #0x10]
               	mov	x0, #0x3fff000000000000 // =4611404543450677248
               	str	x0, [sp, #0x18]
               	ldr	q0, [x7]
               	mov	x0, #0x14               // =20
               	bl	<addr>
               	str	q0, [sp]
               	mov	x7, sp
               	add	x0, sp, #0x10
               	mov	x1, #0x500000000000     // =87960930222080
               	movk	x1, #0x4003, lsl #48
               	stp	xzr, x1, [sp, #0x10]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x8                // =8
               	add	sp, sp, #0x60
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x4002000000000000 // =4612248968380809216
               	mov	x7, sp
               	stp	xzr, x0, [sp]
               	ldr	q0, [x7]
               	bl	<addr>
               	fmov	d1, #9.00000000
               	fcmp	d0, d1
               	b.ne	<addr>
               	mov	x7, sp
               	ldr	q0, [x7]
               	bl	<addr>
               	fmov	d1, #9.00000000
               	fcmp	d0, d1
               	b.ne	<addr>
               	mov	x7, sp
               	add	x0, sp, #0x10
               	mov	x1, #0x4002000000000000 // =4612248968380809216
               	stp	xzr, x1, [sp, #0x10]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x9                // =9
               	add	sp, sp, #0x60
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x7, sp, #0x10
               	mov	x0, #0x800000000000     // =140737488355328
               	movk	x0, #0x4000, lsl #48
               	stp	xzr, x0, [sp, #0x10]
               	ldr	q0, [x7]
               	mov	x0, #0x1                // =1
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0xa                // =10
               	add	sp, sp, #0x60
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x7, sp, #0x10
               	mov	x0, #0x800000000000     // =140737488355328
               	movk	x0, #0x4001, lsl #48
               	stp	xzr, x0, [sp, #0x10]
               	ldr	q0, [x7]
               	bl	<addr>
               	str	q0, [sp]
               	mov	x7, sp
               	add	x0, sp, #0x10
               	mov	x1, #0x4002000000000000 // =4612248968380809216
               	stp	xzr, x1, [sp, #0x10]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbnz	w0, <addr>
               	add	x7, sp, #0x10
               	mov	x0, #0x800000000000     // =140737488355328
               	movk	x0, #0x4001, lsl #48
               	stp	xzr, x0, [sp, #0x10]
               	ldr	q0, [x7]
               	bl	<addr>
               	str	q0, [sp]
               	mov	x7, sp
               	add	x0, sp, #0x10
               	mov	x1, #0x4001000000000000 // =4611967493404098560
               	stp	xzr, x1, [sp, #0x10]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0xb                // =11
               	add	sp, sp, #0x60
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x1, sp, #0x48
               	str	x0, [sp, #0x48]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	str	x0, [sp, #0x50]
               	str	x1, [sp, #0x58]
               	ldr	x0, [sp, #0x58]
               	ldr	x17, [x0]
               	str	x17, [sp, #0x38]
               	ldr	x0, [sp, #0x58]
               	ldr	x0, [x0]
               	add	x7, sp, #0x10
               	mov	x1, #0x800000000000     // =140737488355328
               	movk	x1, #0x4002, lsl #48
               	stp	xzr, x1, [sp, #0x10]
               	ldr	q0, [x7]
               	blr	x0
               	str	q0, [sp]
               	mov	x7, sp
               	ldr	x16, [sp, #0x38]
               	mov	x9, x16
               	ldr	q0, [x7]
               	blr	x9
               	str	q0, [sp, #0x10]
               	mov	x7, sp
               	ldr	x0, [sp, #0x10]
               	str	x0, [sp]
               	ldr	x0, [sp, #0x18]
               	str	x0, [sp, #0x8]
               	add	x0, sp, #0x10
               	mov	x1, #0x800000000000     // =140737488355328
               	movk	x1, #0x4000, lsl #48
               	stp	xzr, x1, [sp, #0x10]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbnz	w0, <addr>
               	ldr	x0, [sp, #0x58]
               	ldr	x2, [x0, #0x8]
               	fmov	d0, #3.00000000
               	mov	x7, sp
               	ldr	q1, [x7]
               	mov	x0, #0x2                // =2
               	mov	x1, #0x4                // =4
               	blr	x2
               	adrp	x16, <page>
               	ldr	d1, [x16, #0x18]
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0xc                // =12
               	add	sp, sp, #0x60
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x60
               	ldp	x29, x30, [sp], #0x10
               	ret
