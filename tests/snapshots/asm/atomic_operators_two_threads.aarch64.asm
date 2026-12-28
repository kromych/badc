
atomic_operators_two_threads.aarch64:	file format elf64-littleaarch64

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

<worker>:
               	str	d8, [sp, #-0xc0]!
               	stp	x20, x21, [sp, #0x10]
               	stp	x22, x23, [sp, #0x20]
               	stp	x29, x30, [sp, #0xb0]
               	add	x29, sp, #0xb0
               	and	x0, x0, #0xff
               	strb	w0, [sp, #0x70]
               	strb	w0, [sp, #0x71]
               	strb	w0, [sp, #0x72]
               	mov	x23, #0x0               // =0
               	b	<addr>
               	add	x23, x23, #0x1
               	mov	x17, #0x4e20            // =20000
               	cmp	w23, w17
               	b.ge	<addr>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x0, #0x1                // =1
               	ldaddal	w0, w16, [x1]
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	neg	x16, x0
               	ldaddal	x16, x17, [x1]
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldaddalb	w0, w16, [x1]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x8                // =8
               	ldaddal	x1, x16, [x0]
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	ldar	w0, [x2]
               	b	<addr>
               	mov	x0, x1
               	add	x3, x0, x0, lsl #1
               	mov	x1, x0
               	casal	w1, w3, [x2]
               	cmp	w1, w0
               	b.ne	<addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	fmov	d0, #0.50000000
               	ldar	x0, [x2]
               	b	<addr>
               	mov	x0, x1
               	fmov	d1, x0
               	fadd	d1, d1, d0
               	fmov	x3, d1
               	mov	x1, x0
               	casal	x1, x3, [x2]
               	cmp	x1, x0
               	b.ne	<addr>
               	adrp	x22, <addr>
               	add	x22, x22, <lo12>
               	fmov	d8, #0.25000000
               	ldp	x0, x1, [x22]
               	add	x20, sp, #0x88
               	stp	x0, x1, [sp, #0x88]
               	add	x21, sp, #0x30
               	fmov	d0, d8
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	add	x7, sp, #0x40
               	ldr	q0, [x20]
               	ldr	q1, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x50]
               	add	x0, sp, #0x50
               	ldp	x16, x17, [x20]
               	stp	x16, x17, [x21]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x21]
               	stp	x9, x10, [sp, #-0x40]!
               	stp	x11, x12, [sp, #0x10]
               	stp	x13, x14, [sp, #0x20]
               	str	x15, [sp, #0x30]
               	mov	x9, x22
               	mov	x14, x20
               	mov	x15, x21
               	ldp	x10, x11, [x14]
               	ldp	x12, x13, [x15]
               	caspal	x10, x11, x12, x13, [x9]
               	ldp	x12, x13, [x14]
               	cmp	x10, x12
               	ccmp	x11, x13, #0x0, eq
               	cset	x16, eq
               	b.eq	<addr>
               	stp	x10, x11, [x14]
               	ldr	x15, [sp, #0x30]
               	ldp	x13, x14, [sp, #0x20]
               	ldp	x11, x12, [sp, #0x10]
               	ldp	x9, x10, [sp], #0x40
               	mov	x0, x16
               	cbz	x0, <addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	ldp	x1, x2, [x4]
               	add	x0, sp, #0x98
               	stp	x1, x2, [sp, #0x98]
               	add	x1, sp, #0x60
               	ldp	x2, x5, [sp, #0x98]
               	add	x3, x2, #0x1
               	cmp	x3, x2
               	cset	x2, lo
               	add	x5, x5, #0x1
               	add	x2, x5, x2
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	stp	x3, x2, [sp, #0x60]
               	stp	x9, x10, [sp, #-0x40]!
               	stp	x11, x12, [sp, #0x10]
               	stp	x13, x14, [sp, #0x20]
               	str	x15, [sp, #0x30]
               	mov	x9, x4
               	mov	x14, x0
               	mov	x15, x1
               	ldp	x10, x11, [x14]
               	ldp	x12, x13, [x15]
               	caspal	x10, x11, x12, x13, [x9]
               	ldp	x12, x13, [x14]
               	cmp	x10, x12
               	ccmp	x11, x13, #0x0, eq
               	cset	x16, eq
               	b.eq	<addr>
               	stp	x10, x11, [x14]
               	ldr	x15, [sp, #0x30]
               	ldp	x13, x14, [sp, #0x20]
               	ldp	x11, x12, [sp, #0x10]
               	ldp	x9, x10, [sp], #0x40
               	mov	x2, x16
               	cbz	x2, <addr>
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	ldarb	w0, [x2]
               	b	<addr>
               	mov	x0, x1
               	sxtb	x1, w0
               	cmp	w1, #0x1
               	cset	x3, ne
               	mov	x1, x0
               	casalb	w1, w3, [x2]
               	cmp	w1, w0
               	b.ne	<addr>
               	mov	x0, #0x3                // =3
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	add	x2, sp, #0x70
               	mov	x3, #0x5                // =5
               	bl	<addr>
               	mov	x0, #0x3                // =3
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	add	x2, sp, #0xa8
               	mov	x3, #0x5                // =5
               	bl	<addr>
               	ldrb	w1, [sp, #0xa8]
               	ldrb	w0, [sp, #0xa9]
               	ldrb	w2, [sp, #0xaa]
               	cmp	w1, w0
               	b.ne	<addr>
               	cmp	w0, w2
               	b.eq	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	mov	x1, #0x1                // =1
               	ldaddal	w1, w16, [x0]
               	b	<addr>
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0xb0]
               	ldp	x22, x23, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp], #0xc0
               	ret

<main>:
               	stp	x20, x21, [sp, #-0x90]!
               	stp	x29, x30, [sp, #0x80]
               	add	x29, sp, #0x80
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	stlr	x1, [x0]
               	mov	x0, #0x0                // =0
               	mov	x1, #0x2                // =2
               	bl	<addr>
               	mov	x20, x0
               	mov	x0, x20
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	mov	x21, x0
               	mov	x0, x20
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	mov	x20, x0
               	cbz	x21, <addr>
               	cbnz	x20, <addr>
               	mov	x0, #0x70               // =112
               	ldp	x29, x30, [sp, #0x80]
               	ldp	x20, x21, [sp], #0x90
               	ret
               	add	x0, sp, #0x28
               	mov	x1, #0x0                // =0
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	mov	x3, #0x1                // =1
               	blr	x21
               	cbnz	w0, <addr>
               	add	x0, sp, #0x28
               	add	x0, x0, #0x8
               	mov	x1, #0x0                // =0
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	mov	x3, #0x2                // =2
               	blr	x21
               	cbnz	w0, <addr>
               	ldr	x0, [sp, #0x28]
               	mov	x1, #0x0                // =0
               	blr	x20
               	ldr	x0, [sp, #0x30]
               	mov	x1, #0x0                // =0
               	blr	x20
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldar	w0, [x0]
               	mov	x17, #0x9c40            // =40000
               	cmp	w0, w17
               	b.eq	<addr>
               	mov	x0, #0x71               // =113
               	ldp	x29, x30, [sp, #0x80]
               	ldp	x20, x21, [sp], #0x90
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldar	x0, [x0]
               	cbz	x0, <addr>
               	mov	x0, #0x72               // =114
               	ldp	x29, x30, [sp, #0x80]
               	ldp	x20, x21, [sp], #0x90
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldarb	w0, [x0]
               	cmp	w0, #0x40
               	b.eq	<addr>
               	mov	x0, #0x73               // =115
               	ldp	x29, x30, [sp, #0x80]
               	ldp	x20, x21, [sp], #0x90
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldar	x0, [x0]
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x17, #0xe200            // =57856
               	movk	x17, #0x4, lsl #16
               	add	x1, x1, x17
               	cmp	x0, x1
               	b.eq	<addr>
               	mov	x0, #0x74               // =116
               	ldp	x29, x30, [sp, #0x80]
               	ldp	x20, x21, [sp], #0x90
               	ret
               	mov	x0, #0x0                // =0
               	mov	x2, #0x9c40             // =40000
               	mov	x1, #0x1                // =1
               	add	x1, x1, x1, lsl #1
               	add	x1, x1, x1, lsl #1
               	add	x1, x1, x1, lsl #1
               	add	x1, x1, x1, lsl #1
               	add	x0, x0, #0x4
               	cmp	w0, w2
               	b.lt	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldar	w0, [x0]
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x77               // =119
               	ldp	x29, x30, [sp, #0x80]
               	ldp	x20, x21, [sp], #0x90
               	ret
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldar	x0, [x0]
               	fmov	d0, x0
               	adrp	x16, <page>
               	ldr	d1, [x16, #0x20]
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0x78               // =120
               	ldp	x29, x30, [sp, #0x80]
               	ldp	x20, x21, [sp], #0x90
               	ret
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	add	x7, sp, #0x40
               	stp	xzr, xzr, [sp, #0x40]
               	add	x1, sp, #0x50
               	stp	xzr, xzr, [sp, #0x50]
               	stp	x9, x10, [sp, #-0x40]!
               	stp	x11, x12, [sp, #0x10]
               	stp	x13, x14, [sp, #0x20]
               	str	x15, [sp, #0x30]
               	mov	x9, x0
               	mov	x14, x7
               	mov	x15, x1
               	ldp	x10, x11, [x14]
               	ldp	x12, x13, [x15]
               	caspal	x10, x11, x12, x13, [x9]
               	ldp	x12, x13, [x14]
               	cmp	x10, x12
               	ccmp	x11, x13, #0x0, eq
               	cset	x16, eq
               	b.eq	<addr>
               	stp	x10, x11, [x14]
               	ldr	x15, [sp, #0x30]
               	ldp	x13, x14, [sp, #0x20]
               	ldp	x11, x12, [sp, #0x10]
               	ldp	x9, x10, [sp], #0x40
               	add	x0, sp, #0x10
               	mov	x1, #0x388000000000     // =62122406969344
               	movk	x1, #0x400c, lsl #48
               	stp	xzr, x1, [sp, #0x10]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x79               // =121
               	ldp	x29, x30, [sp, #0x80]
               	ldp	x20, x21, [sp], #0x90
               	ret
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x0, #0x0                // =0
               	add	x2, sp, #0x60
               	stp	x0, x0, [sp, #0x60]
               	add	x3, sp, #0x70
               	stp	x0, x0, [sp, #0x70]
               	stp	x9, x10, [sp, #-0x40]!
               	stp	x11, x12, [sp, #0x10]
               	stp	x13, x14, [sp, #0x20]
               	str	x15, [sp, #0x30]
               	mov	x9, x1
               	mov	x14, x2
               	mov	x15, x3
               	ldp	x10, x11, [x14]
               	ldp	x12, x13, [x15]
               	caspal	x10, x11, x12, x13, [x9]
               	ldp	x12, x13, [x14]
               	cmp	x10, x12
               	ccmp	x11, x13, #0x0, eq
               	cset	x16, eq
               	b.eq	<addr>
               	stp	x10, x11, [x14]
               	ldr	x15, [sp, #0x30]
               	ldp	x13, x14, [sp, #0x20]
               	ldp	x11, x12, [sp, #0x10]
               	ldp	x9, x10, [sp], #0x40
               	ldp	x1, x2, [sp, #0x60]
               	mov	x17, #0x9c40            // =40000
               	eor	x1, x1, x17
               	mov	x17, #0x9c40            // =40000
               	eor	x2, x2, x17
               	orr	x1, x1, x2
               	cbz	x1, <addr>
               	mov	x0, #0x7b               // =123
               	ldp	x29, x30, [sp, #0x80]
               	ldp	x20, x21, [sp], #0x90
               	ret
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	ldarb	w1, [x1]
               	sxtb	x1, w1
               	cbz	w1, <addr>
               	mov	x0, #0x7d               // =125
               	ldp	x29, x30, [sp, #0x80]
               	ldp	x20, x21, [sp], #0x90
               	ret
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	ldar	w1, [x1]
               	cbz	w1, <addr>
               	mov	x0, #0x7e               // =126
               	ldp	x29, x30, [sp, #0x80]
               	ldp	x20, x21, [sp], #0x90
               	ret
               	ldp	x29, x30, [sp, #0x80]
               	ldp	x20, x21, [sp], #0x90
               	ret
