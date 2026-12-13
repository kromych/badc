
long_double_usual_conversions.aarch64:	file format elf64-littleaarch64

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

<pick>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x20
               	str	q0, [sp]
               	fmov	d0, d1
               	cbz	w0, <addr>
               	mov	x0, sp
               	mov	x16, x0
               	ldr	q0, [x16]
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	bl	<addr>
               	str	q0, [sp, #0x10]
               	add	x0, sp, #0x10
               	b	<addr>

<as_double>:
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

<main>:
               	str	x20, [sp, #-0xc0]!
               	stp	x29, x30, [sp, #0xb0]
               	add	x29, sp, #0xb0
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x38]
               	cmp	w0, #0x2
               	cset	x20, gt
               	adrp	x7, <page>
               	add	x7, x7, <lo12>
               	add	x0, sp, #0x30
               	mov	x1, #0x4000000000000000 // =4611686018427387904
               	stp	xzr, x1, [sp, #0x30]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	str	q0, [sp, #0x70]
               	adrp	x0, <page>
               	ldr	d0, [x0, #0x30]
               	bl	<addr>
               	str	q0, [sp, #0x10]
               	add	x7, sp, #0x10
               	add	x0, sp, #0x70
               	ldr	q0, [x0]
               	ldr	q1, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x30]
               	add	x7, sp, #0x10
               	ldr	x0, [sp, #0x30]
               	str	x0, [sp, #0x10]
               	ldr	x0, [sp, #0x38]
               	str	x0, [sp, #0x18]
               	add	x0, sp, #0x30
               	mov	x1, #0xa00000000000     // =175921860444160
               	movk	x1, #0x4001, lsl #48
               	stp	xzr, x1, [sp, #0x30]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x10               // =16
               	ldp	x29, x30, [sp, #0xb0]
               	ldr	x20, [sp], #0xc0
               	ret
               	add	x7, sp, #0x30
               	mov	x0, #0xa00000000000     // =175921860444160
               	movk	x0, #0x4000, lsl #48
               	stp	xzr, x0, [sp, #0x30]
               	fmov	d1, #1.00000000
               	ldr	q0, [x7]
               	mov	x0, #0x1                // =1
               	bl	<addr>
               	str	q0, [sp, #0x10]
               	add	x7, sp, #0x10
               	add	x0, sp, #0x30
               	mov	x1, #0xa00000000000     // =175921860444160
               	movk	x1, #0x4000, lsl #48
               	stp	xzr, x1, [sp, #0x30]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x0, #0x0                // =0
               	add	x7, sp, #0x30
               	mov	x1, #0xa00000000000     // =175921860444160
               	movk	x1, #0x4000, lsl #48
               	stp	x0, x1, [sp, #0x30]
               	fmov	d1, #1.00000000
               	ldr	q0, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x10]
               	add	x7, sp, #0x10
               	add	x0, sp, #0x30
               	mov	x1, #0x3fff000000000000 // =4611404543450677248
               	stp	xzr, x1, [sp, #0x30]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x11               // =17
               	ldp	x29, x30, [sp, #0xb0]
               	ldr	x20, [sp], #0xc0
               	ret
               	cbz	x20, <addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x7, sp, #0x10
               	ldr	x1, [x0]
               	str	x1, [sp, #0x10]
               	ldr	x0, [x0, #0x8]
               	str	x0, [sp, #0x18]
               	add	x0, sp, #0x30
               	mov	x1, #0x400000000000     // =70368744177664
               	movk	x1, #0x4000, lsl #48
               	stp	xzr, x1, [sp, #0x30]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x12               // =18
               	ldp	x29, x30, [sp, #0xb0]
               	ldr	x20, [sp], #0xc0
               	ret
               	cbz	x20, <addr>
               	mov	x0, #0x2                // =2
               	bl	<addr>
               	str	q0, [sp, #0x30]
               	add	x7, sp, #0x30
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	q0, [x0]
               	ldr	q1, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x60]
               	add	x1, sp, #0x60
               	cbz	x20, <addr>
               	adrp	x0, <page>
               	ldr	d0, [x0, #0x30]
               	str	x1, [sp, #0xa8]
               	bl	<addr>
               	str	q0, [sp, #0x10]
               	ldr	x1, [sp, #0xa8]
               	add	x7, sp, #0x10
               	ldr	q0, [x1]
               	ldr	q1, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x30]
               	add	x7, sp, #0x20
               	ldr	x0, [sp, #0x30]
               	str	x0, [sp, #0x20]
               	ldr	x0, [sp, #0x38]
               	str	x0, [sp, #0x28]
               	add	x0, sp, #0x30
               	mov	x1, #0xa00000000000     // =175921860444160
               	movk	x1, #0x4001, lsl #48
               	stp	xzr, x1, [sp, #0x30]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x13               // =19
               	ldp	x29, x30, [sp, #0xb0]
               	ldr	x20, [sp], #0xc0
               	ret
               	adrp	x7, <page>
               	add	x7, x7, <lo12>
               	add	x0, sp, #0x30
               	mov	x1, #0x800000000000     // =140737488355328
               	movk	x1, #0x4000, lsl #48
               	stp	xzr, x1, [sp, #0x30]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbnz	w0, <addr>
               	adrp	x7, <page>
               	add	x7, x7, <lo12>
               	add	x0, sp, #0x30
               	mov	x1, #0x3ffd000000000000 // =4610841593497255936
               	stp	xzr, x1, [sp, #0x30]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x14               // =20
               	ldp	x29, x30, [sp, #0xb0]
               	ldr	x20, [sp], #0xc0
               	ret
               	adrp	x7, <page>
               	add	x7, x7, <lo12>
               	add	x0, sp, #0x10
               	mov	x1, #0x4001000000000000 // =4611967493404098560
               	stp	xzr, x1, [sp, #0x10]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	str	q0, [sp, #0x30]
               	add	x7, sp, #0x30
               	ldr	q0, [x7]
               	bl	<addr>
               	fmov	d1, #10.00000000
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0x15               // =21
               	ldp	x29, x30, [sp, #0xb0]
               	ldr	x20, [sp], #0xc0
               	ret
               	adrp	x7, <page>
               	add	x7, x7, <lo12>
               	add	x0, sp, #0x10
               	mov	x1, #0x3ffd000000000000 // =4610841593497255936
               	stp	xzr, x1, [sp, #0x10]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	str	q0, [sp, #0x30]
               	add	x7, sp, #0x30
               	ldr	q0, [x7]
               	bl	<addr>
               	fmov	d1, #2.75000000
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0x16               // =22
               	ldp	x29, x30, [sp, #0xb0]
               	ldr	x20, [sp], #0xc0
               	ret
               	add	x0, sp, #0x30
               	stp	xzr, xzr, [x0]
               	stp	xzr, xzr, [x0, #0x10]
               	stp	xzr, xzr, [x0, #0x20]
               	mov	x0, #0x3fff000000000000 // =4611404543450677248
               	stp	xzr, x0, [sp, #0x30]
               	mov	x0, #0x2                // =2
               	bl	<addr>
               	str	q0, [sp, #0x70]
               	add	x7, sp, #0x70
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	q0, [x0]
               	ldr	q1, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x10]
               	ldr	x0, [sp, #0x10]
               	str	x0, [sp, #0x40]
               	ldr	x0, [sp, #0x18]
               	str	x0, [sp, #0x48]
               	adrp	x0, <page>
               	ldr	d0, [x0, #0x30]
               	bl	<addr>
               	str	q0, [sp, #0x60]
               	add	x7, sp, #0x60
               	add	x0, sp, #0x70
               	mov	x1, #0x800000000000     // =140737488355328
               	movk	x1, #0x4000, lsl #48
               	stp	xzr, x1, [sp, #0x70]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	str	q0, [sp, #0x10]
               	add	x7, sp, #0x30
               	ldr	x0, [sp, #0x10]
               	str	x0, [sp, #0x50]
               	ldr	x0, [sp, #0x18]
               	str	x0, [sp, #0x58]
               	add	x0, sp, #0x10
               	mov	x1, #0x3fff000000000000 // =4611404543450677248
               	stp	xzr, x1, [sp, #0x10]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbnz	w0, <addr>
               	add	x0, sp, #0x30
               	add	x7, x0, #0x10
               	add	x0, sp, #0x10
               	mov	x1, #0x400000000000     // =70368744177664
               	movk	x1, #0x4001, lsl #48
               	stp	xzr, x1, [sp, #0x10]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbnz	w0, <addr>
               	add	x0, sp, #0x30
               	add	x7, x0, #0x20
               	add	x0, sp, #0x10
               	mov	x1, #0x3ffe000000000000 // =4611123068473966592
               	stp	xzr, x1, [sp, #0x10]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x17               // =23
               	ldp	x29, x30, [sp, #0xb0]
               	ldr	x20, [sp], #0xc0
               	ret
               	adrp	x7, <page>
               	add	x7, x7, <lo12>
               	add	x0, sp, #0x10
               	mov	x1, #0x3fff000000000000 // =4611404543450677248
               	stp	xzr, x1, [sp, #0x10]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	str	q0, [sp, #0x30]
               	ldr	x0, [sp, #0x30]
               	str	x0, [sp, #0x70]
               	ldr	x1, [sp, #0x38]
               	str	x1, [sp, #0x78]
               	str	x0, [sp, #0x60]
               	ldr	x0, [sp, #0x78]
               	str	x0, [sp, #0x68]
               	add	x7, sp, #0x60
               	add	x0, sp, #0x30
               	mov	x1, #0xc00000000000     // =211106232532992
               	movk	x1, #0x4000, lsl #48
               	stp	xzr, x1, [sp, #0x30]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbnz	w0, <addr>
               	add	x7, sp, #0x70
               	add	x0, sp, #0x30
               	mov	x1, #0xc00000000000     // =211106232532992
               	movk	x1, #0x4000, lsl #48
               	stp	xzr, x1, [sp, #0x30]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x18               // =24
               	ldp	x29, x30, [sp, #0xb0]
               	ldr	x20, [sp], #0xc0
               	ret
               	mov	x0, #0x0                // =0
               	bl	<addr>
               	str	q0, [sp, #0x30]
               	ldr	x0, [sp, #0x30]
               	str	x0, [sp, #0x20]
               	ldr	x0, [sp, #0x38]
               	str	x0, [sp, #0x28]
               	mov	x0, #0x0                // =0
               	bl	<addr>
               	str	q0, [sp, #0x60]
               	add	x7, sp, #0x60
               	add	x0, sp, #0x70
               	mov	x1, #0x3ffe000000000000 // =4611123068473966592
               	stp	xzr, x1, [sp, #0x70]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	str	q0, [sp, #0x10]
               	add	x7, sp, #0x10
               	add	x0, sp, #0x20
               	ldr	q0, [x0]
               	ldr	q1, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x30]
               	ldr	x0, [sp, #0x30]
               	str	x0, [sp, #0x20]
               	ldr	x0, [sp, #0x38]
               	str	x0, [sp, #0x28]
               	mov	x0, #0x1                // =1
               	bl	<addr>
               	str	q0, [sp, #0x60]
               	add	x7, sp, #0x60
               	add	x0, sp, #0x70
               	mov	x1, #0x3ffe000000000000 // =4611123068473966592
               	stp	xzr, x1, [sp, #0x70]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	str	q0, [sp, #0x10]
               	add	x7, sp, #0x10
               	add	x0, sp, #0x20
               	ldr	q0, [x0]
               	ldr	q1, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x30]
               	ldr	x0, [sp, #0x30]
               	str	x0, [sp, #0x20]
               	ldr	x0, [sp, #0x38]
               	str	x0, [sp, #0x28]
               	mov	x0, #0x2                // =2
               	bl	<addr>
               	str	q0, [sp, #0x60]
               	add	x7, sp, #0x60
               	add	x0, sp, #0x70
               	mov	x1, #0x3ffe000000000000 // =4611123068473966592
               	stp	xzr, x1, [sp, #0x70]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	str	q0, [sp, #0x10]
               	add	x7, sp, #0x10
               	add	x0, sp, #0x20
               	ldr	q0, [x0]
               	ldr	q1, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x30]
               	ldr	x0, [sp, #0x30]
               	str	x0, [sp, #0x20]
               	ldr	x0, [sp, #0x38]
               	str	x0, [sp, #0x28]
               	mov	x0, #0x3                // =3
               	bl	<addr>
               	str	q0, [sp, #0x60]
               	add	x7, sp, #0x60
               	add	x0, sp, #0x70
               	mov	x1, #0x3ffe000000000000 // =4611123068473966592
               	stp	xzr, x1, [sp, #0x70]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	str	q0, [sp, #0x10]
               	add	x7, sp, #0x10
               	add	x0, sp, #0x20
               	ldr	q0, [x0]
               	ldr	q1, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x30]
               	ldr	x0, [sp, #0x30]
               	str	x0, [sp, #0x20]
               	ldr	x0, [sp, #0x38]
               	str	x0, [sp, #0x28]
               	add	x7, sp, #0x20
               	add	x0, sp, #0x30
               	mov	x1, #0x800000000000     // =140737488355328
               	movk	x1, #0x4000, lsl #48
               	stp	xzr, x1, [sp, #0x30]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x19               // =25
               	ldp	x29, x30, [sp, #0xb0]
               	ldr	x20, [sp], #0xc0
               	ret
               	adrp	x0, <page>
               	ldr	d0, [x0, #0x60]
               	fmov	d1, #0.12500000
               	fcmp	d0, d1
               	b.ne	<addr>
               	adrp	x0, <page>
               	ldr	s0, [x0, #0x68]
               	fmov	s1, #6.00000000
               	fcmp	s0, s1
               	b.ne	<addr>
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x6c]
               	cmp	w0, #0x2
               	b.eq	<addr>
               	mov	x0, #0x1a               // =26
               	ldp	x29, x30, [sp, #0xb0]
               	ldr	x20, [sp], #0xc0
               	ret
               	adrp	x7, <page>
               	add	x7, x7, <lo12>
               	add	x0, sp, #0x30
               	mov	x1, #0x3ffd000000000000 // =4610841593497255936
               	stp	xzr, x1, [sp, #0x30]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbnz	w0, <addr>
               	adrp	x7, <page>
               	add	x7, x7, <lo12>
               	add	x0, sp, #0x30
               	mov	x1, #0x800000000000     // =140737488355328
               	movk	x1, #0x3ffe, lsl #48
               	stp	xzr, x1, [sp, #0x30]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbnz	w0, <addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x7, x0, #0x10
               	add	x0, sp, #0x30
               	mov	x1, #0x3fff800000000000 // =4611545280939032576
               	stp	xzr, x1, [sp, #0x30]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x1b               // =27
               	ldp	x29, x30, [sp, #0xb0]
               	ldr	x20, [sp], #0xc0
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x38]
               	cmp	w0, #0x3
               	b.eq	<addr>
               	mov	x0, #0x1d               // =29
               	ldp	x29, x30, [sp, #0xb0]
               	ldr	x20, [sp], #0xc0
               	ret
               	cbz	x20, <addr>
               	add	x0, sp, #0x80
               	mov	x1, #0x3fff000000000000 // =4611404543450677248
               	stp	xzr, x1, [sp, #0x80]
               	ldr	x1, [x0]
               	str	x1, [sp, #0x70]
               	ldr	x0, [x0, #0x8]
               	str	x0, [sp, #0x78]
               	cbnz	w20, <addr>
               	add	x0, sp, #0x90
               	mov	x1, #0x3fff000000000000 // =4611404543450677248
               	stp	xzr, x1, [sp, #0x90]
               	ldr	x1, [x0]
               	str	x1, [sp, #0x10]
               	ldr	x0, [x0, #0x8]
               	str	x0, [sp, #0x18]
               	add	x7, sp, #0x70
               	add	x0, sp, #0x30
               	mov	x1, #0x3fff000000000000 // =4611404543450677248
               	stp	xzr, x1, [sp, #0x30]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbnz	w0, <addr>
               	add	x7, sp, #0x10
               	add	x0, sp, #0x30
               	mov	x1, #0x4000000000000000 // =4611686018427387904
               	stp	xzr, x1, [sp, #0x30]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x1e               // =30
               	ldp	x29, x30, [sp, #0xb0]
               	ldr	x20, [sp], #0xc0
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x7, sp, #0x70
               	ldr	x1, [x0]
               	str	x1, [sp, #0x70]
               	ldr	x0, [x0, #0x8]
               	str	x0, [sp, #0x78]
               	add	x0, sp, #0x10
               	mov	x1, #0x3ffe000000000000 // =4611123068473966592
               	stp	xzr, x1, [sp, #0x10]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	str	q0, [sp, #0x30]
               	ldr	x0, [sp, #0x30]
               	str	x0, [sp, #0x70]
               	ldr	x0, [sp, #0x38]
               	str	x0, [sp, #0x78]
               	mov	x0, #0x2                // =2
               	bl	<addr>
               	str	q0, [sp, #0x10]
               	add	x7, sp, #0x10
               	add	x0, sp, #0x70
               	ldr	q0, [x0]
               	ldr	q1, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x30]
               	ldr	x0, [sp, #0x30]
               	str	x0, [sp, #0x70]
               	ldr	x0, [sp, #0x38]
               	str	x0, [sp, #0x78]
               	add	x7, sp, #0x70
               	add	x0, sp, #0x30
               	mov	x1, #0x800000000000     // =140737488355328
               	movk	x1, #0x4001, lsl #48
               	stp	xzr, x1, [sp, #0x30]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x20               // =32
               	ldp	x29, x30, [sp, #0xb0]
               	ldr	x20, [sp], #0xc0
               	ret
               	fmov	d0, #2.00000000
               	bl	<addr>
               	str	q0, [sp, #0x70]
               	add	x7, sp, #0x70
               	add	x0, sp, #0x10
               	mov	x1, #0x3fff800000000000 // =4611545280939032576
               	stp	xzr, x1, [sp, #0x10]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	str	q0, [sp, #0x30]
               	add	x7, sp, #0x30
               	ldr	q0, [x7]
               	bl	<addr>
               	fmov	d1, #3.00000000
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0x21               // =33
               	ldp	x29, x30, [sp, #0xb0]
               	ldr	x20, [sp], #0xc0
               	ret
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0xb0]
               	ldr	x20, [sp], #0xc0
               	ret
               	mov	x0, #0x2                // =2
               	bl	<addr>
               	str	q0, [sp, #0x30]
               	add	x0, sp, #0x30
               	b	<addr>
               	mov	x0, #0x2                // =2
               	bl	<addr>
               	str	q0, [sp, #0x30]
               	add	x0, sp, #0x30
               	b	<addr>
               	adrp	x7, <page>
               	add	x7, x7, <lo12>
               	b	<addr>
               	adrp	x0, <page>
               	ldr	d0, [x0, #0x30]
               	bl	<addr>
               	str	q0, [sp, #0x70]
               	add	x1, sp, #0x70
               	b	<addr>
               	adrp	x0, <page>
               	ldr	d0, [x0, #0x30]
               	bl	<addr>
               	str	q0, [sp, #0x30]
               	add	x0, sp, #0x30
               	b	<addr>
