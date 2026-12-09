
atomic_operators_two_threads.aarch64:	file format elf64-littleaarch64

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

<worker>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0xb0
               	str	x20, [sp, #0x40]
               	and	x0, x0, #0xff
               	strb	w0, [sp, #0x70]
               	strb	w0, [sp, #0x71]
               	strb	w0, [sp, #0x72]
               	mov	x20, #0x0               // =0
               	b	<addr>
               	add	x20, x20, #0x1
               	mov	x17, #0x4e20            // =20000
               	cmp	w20, w17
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
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	fmov	d0, #0.25000000
               	ldr	x1, [x2]
               	ldr	x3, [x2, #0x8]
               	add	x0, sp, #0x88
               	str	x1, [sp, #0x88]
               	str	x3, [sp, #0x90]
               	add	x1, sp, #0x50
               	add	x16, sp, #0x88
               	bl	<addr>
               	fmov	d1, x16
               	fadd	d1, d1, d0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	add	x16, sp, #0x50
               	fmov	x17, d1
               	bl	<addr>
               	stp	x9, x10, [sp, #-0x40]!
               	stp	x11, x12, [sp, #0x10]
               	stp	x13, x14, [sp, #0x20]
               	str	x15, [sp, #0x30]
               	mov	x9, x2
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
               	mov	x3, x16
               	cbz	x3, <addr>
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	ldr	x1, [x4]
               	ldr	x2, [x4, #0x8]
               	add	x0, sp, #0x98
               	str	x1, [sp, #0x98]
               	str	x2, [sp, #0xa0]
               	add	x1, sp, #0x60
               	ldr	x2, [sp, #0x98]
               	ldr	x5, [sp, #0xa0]
               	add	x3, x2, #0x1
               	cmp	x3, x2
               	cset	x2, lo
               	add	x5, x5, #0x1
               	add	x2, x5, x2
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	str	x3, [sp, #0x60]
               	str	x2, [sp, #0x68]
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
               	ldr	x20, [sp, #0x40]
               	add	sp, sp, #0xb0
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

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0xb0
               	stp	x20, x21, [sp, #0x40]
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
               	ldp	x20, x21, [sp, #0x40]
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, sp, #0x58
               	mov	x1, #0x0                // =0
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	mov	x3, #0x1                // =1
               	blr	x21
               	cbnz	w0, <addr>
               	add	x0, sp, #0x58
               	add	x0, x0, #0x8
               	mov	x1, #0x0                // =0
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	mov	x3, #0x2                // =2
               	blr	x21
               	cbnz	w0, <addr>
               	ldr	x0, [sp, #0x58]
               	mov	x1, #0x0                // =0
               	blr	x20
               	ldr	x0, [sp, #0x60]
               	mov	x1, #0x0                // =0
               	blr	x20
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldar	w0, [x0]
               	mov	x17, #0x9c40            // =40000
               	cmp	w0, w17
               	b.eq	<addr>
               	mov	x0, #0x71               // =113
               	ldp	x20, x21, [sp, #0x40]
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldar	x0, [x0]
               	cbz	x0, <addr>
               	mov	x0, #0x72               // =114
               	ldp	x20, x21, [sp, #0x40]
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldarb	w0, [x0]
               	cmp	w0, #0x40
               	b.eq	<addr>
               	mov	x0, #0x73               // =115
               	ldp	x20, x21, [sp, #0x40]
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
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
               	ldp	x20, x21, [sp, #0x40]
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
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
               	ldp	x20, x21, [sp, #0x40]
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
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
               	ldp	x20, x21, [sp, #0x40]
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x0, #0x0                // =0
               	add	x2, sp, #0x70
               	str	x0, [sp, #0x70]
               	str	x0, [sp, #0x78]
               	add	x3, sp, #0x80
               	str	x0, [sp, #0x80]
               	str	x0, [sp, #0x88]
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
               	add	x16, sp, #0x70
               	bl	<addr>
               	fmov	d0, x16
               	adrp	x16, <page>
               	ldr	d1, [x16, #0x28]
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0x79               // =121
               	ldp	x20, x21, [sp, #0x40]
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	add	x2, sp, #0x90
               	str	x0, [sp, #0x90]
               	str	x0, [sp, #0x98]
               	add	x3, sp, #0xa0
               	str	x0, [sp, #0xa0]
               	str	x0, [sp, #0xa8]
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
               	ldr	x1, [sp, #0x90]
               	ldr	x2, [sp, #0x98]
               	mov	x17, #0x9c40            // =40000
               	eor	x1, x1, x17
               	mov	x17, #0x9c40            // =40000
               	eor	x2, x2, x17
               	orr	x1, x1, x2
               	cbz	x1, <addr>
               	mov	x0, #0x7b               // =123
               	ldp	x20, x21, [sp, #0x40]
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	ldarb	w1, [x1]
               	sxtb	x1, w1
               	cbz	w1, <addr>
               	mov	x0, #0x7d               // =125
               	ldp	x20, x21, [sp, #0x40]
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	ldar	w1, [x1]
               	cbz	w1, <addr>
               	mov	x0, #0x7e               // =126
               	ldp	x20, x21, [sp, #0x40]
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldp	x20, x21, [sp, #0x40]
               	add	sp, sp, #0xb0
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
