
loops_that_read_a_scalar_through_a_pointer.aarch64:	file format elf64-littleaarch64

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

<scaled>:
               	mov	x3, #0x0                // =0
               	mov	x6, #0x18               // =24
               	add	x4, x0, #0xc0
               	add	x5, x1, #0xc0
               	cmp	x4, x1
               	cset	x4, ls
               	cmp	x5, x0
               	cset	x5, ls
               	orr	x4, x4, x5
               	add	x5, x0, #0xc0
               	add	x7, x2, #0x8
               	cmp	x5, x2
               	cset	x5, ls
               	cmp	x7, x0
               	cset	x7, ls
               	orr	x5, x5, x7
               	and	x4, x4, x5
               	cbz	x4, <addr>
               	mov	x3, #0x0                // =0
               	ldr	d0, [x2]
               	add	x4, x0, x3
               	ldp	q1, q2, [x4]
               	add	x5, x1, x3
               	ldp	q3, q4, [x5]
               	fmla	v1.2d, v3.2d, v0.d[0]
               	fmla	v2.2d, v4.2d, v0.d[0]
               	stp	q1, q2, [x4]
               	add	x3, x3, #0x20
               	cmp	x3, #0xc0
               	b.ne	<addr>
               	mov	x3, x6
               	b	<addr>
               	ldr	d0, [x0, x3, lsl #3]
               	ldr	d1, [x1, x3, lsl #3]
               	ldr	d2, [x2]
               	fmadd	d0, d1, d2, d0
               	str	d0, [x0, x3, lsl #3]
               	add	x3, x3, #0x1
               	cmp	w3, #0x18
               	b.lo	<addr>
               	ret

<raised>:
               	mov	x3, #0x0                // =0
               	mov	x5, #0x1c               // =28
               	add	x4, x0, #0x70
               	add	x6, x1, #0x4
               	cmp	x4, x1
               	cset	x4, ls
               	cmp	x6, x0
               	cset	x6, ls
               	orr	x4, x4, x6
               	add	x6, x0, #0x70
               	add	x7, x2, #0x4
               	cmp	x6, x2
               	cset	x6, ls
               	cmp	x7, x0
               	cset	x7, ls
               	orr	x6, x6, x7
               	and	x4, x4, x6
               	cbz	x4, <addr>
               	mov	x3, #0x0                // =0
               	movi	v0.4s, #0x3
               	ldrsw	x4, [x1]
               	dup	v1.4s, w4
               	ldrsw	x4, [x2]
               	dup	v2.4s, w4
               	add	x4, x0, x3
               	ldr	q3, [x4]
               	mul	v3.4s, v3.4s, v0.4s
               	add	v3.4s, v3.4s, v1.4s
               	sub	v3.4s, v3.4s, v2.4s
               	str	q3, [x4]
               	add	x3, x3, #0x10
               	cmp	x3, #0x70
               	b.ne	<addr>
               	mov	x3, x5
               	ldrsw	x4, [x0, x3, lsl #2]
               	add	x4, x4, x4, lsl #1
               	ldrsw	x5, [x1]
               	add	x4, x4, x5
               	ldrsw	x5, [x2]
               	sub	x4, x4, x5
               	str	w4, [x0, x3, lsl #2]
               	add	x3, x3, #0x1
               	cmp	w3, #0x1e
               	b.lo	<addr>
               	ret

<stepped>:
               	mov	x1, #0x0                // =0
               	mov	x3, #0x14               // =20
               	ldr	x4, [x0, #0x8]
               	add	x2, x4, #0x50
               	add	x5, x0, #0x8
               	add	x6, x0, #0x10
               	cmp	x2, x5
               	cset	x2, ls
               	cmp	x6, x4
               	cset	x5, ls
               	orr	x2, x2, x5
               	add	x5, x4, #0x50
               	add	x6, x0, #0x10
               	add	x7, x0, #0x14
               	cmp	x5, x6
               	cset	x5, ls
               	cmp	x7, x4
               	cset	x6, ls
               	orr	x5, x5, x6
               	and	x2, x2, x5
               	cbz	x2, <addr>
               	mov	x1, #0x0                // =0
               	ldrsw	x2, [x0, #0x10]
               	dup	v0.4s, w2
               	add	x2, x4, x1
               	ldr	q1, [x2]
               	add	v1.4s, v1.4s, v0.4s
               	str	q1, [x2]
               	add	x1, x1, #0x10
               	cmp	x1, #0x50
               	b.ne	<addr>
               	mov	x1, x3
               	b	<addr>
               	ldr	x2, [x0, #0x8]
               	ldrsw	x3, [x2, x1, lsl #2]
               	ldrsw	x4, [x0, #0x10]
               	add	x3, x3, x4
               	str	w3, [x2, x1, lsl #2]
               	add	x1, x1, #0x1
               	cmp	w1, #0x14
               	b.lo	<addr>
               	ret

<own_element>:
               	mov	x1, #0x0                // =0
               	ldrsw	x2, [x0, x1, lsl #2]
               	ldrsw	x3, [x0, #0x14]
               	add	x2, x2, x3
               	str	w2, [x0, x1, lsl #2]
               	add	x2, x1, #0x1
               	ldrsw	x3, [x0, x2, lsl #2]
               	ldrsw	x4, [x0, #0x14]
               	add	x3, x3, x4
               	str	w3, [x0, x2, lsl #2]
               	add	x2, x1, #0x2
               	ldrsw	x3, [x0, x2, lsl #2]
               	ldrsw	x4, [x0, #0x14]
               	add	x3, x3, x4
               	str	w3, [x0, x2, lsl #2]
               	add	x2, x1, #0x3
               	ldrsw	x3, [x0, x2, lsl #2]
               	ldrsw	x4, [x0, #0x14]
               	add	x3, x3, x4
               	str	w3, [x0, x2, lsl #2]
               	add	x1, x1, #0x4
               	cmp	w1, #0x28
               	b.lo	<addr>
               	ret

<keep>:
               	mov	x1, #0x0                // =0
               	adrp	x16, <page>
               	ldr	q0, [x16, #0x60]
               	movi	v1.4s, #0x4
               	movi	v2.4s, #0x3
               	movi	v3.4s, #0x1
               	mul	v4.4s, v0.4s, v2.4s
               	add	v4.4s, v4.4s, v3.4s
               	str	q4, [x0, x1]
               	add	v0.4s, v0.4s, v1.4s
               	add	x1, x1, #0x10
               	cmp	x1, #0xa0
               	b.ne	<addr>
               	adrp	x1, <page>
               	str	x0, [x1, #0x20]
               	ret

<own_array>:
               	stp	x20, x21, [sp, #-0xe0]!
               	stp	x22, x23, [sp, #0x10]
               	stp	x29, x30, [sp, #0xd0]
               	add	x29, sp, #0xd0
               	mov	x21, x0
               	mov	x23, x3
               	mov	x20, x2
               	sxtw	x22, w1
               	add	x0, sp, #0x28
               	bl	<addr>
               	ldr	x0, [x21]
               	add	x1, x0, x22, lsl #2
               	cbz	w23, <addr>
               	str	xzr, [sp, #0xc8]
               	b	<addr>
               	ldr	x0, [sp, #0xc8]
               	ldrsw	x2, [x1, x0, lsl #2]
               	ldrsw	x3, [sp, #0x3c]
               	lsl	x3, x3, #1
               	ldrsw	x4, [sp, #0x4c]
               	sub	x3, x3, x4
               	add	x2, x2, x3
               	str	w2, [x1, x0, lsl #2]
               	ldr	x0, [sp, #0xc8]
               	add	x0, x0, #0x1
               	str	x0, [sp, #0xc8]
               	ldr	x0, [sp, #0xc8]
               	cmp	x0, x20
               	b.lo	<addr>
               	mov	x0, #0x0                // =0
               	mov	x1, #0x1f               // =31
               	add	x2, sp, #0x28
               	mov	x3, #0x0                // =0
               	ldrsw	x4, [x2, x0, lsl #2]
               	madd	x3, x3, x1, x4
               	add	x4, x0, #0x1
               	ldrsw	x4, [x2, x4, lsl #2]
               	madd	x3, x3, x1, x4
               	add	x4, x0, #0x2
               	ldrsw	x4, [x2, x4, lsl #2]
               	madd	x3, x3, x1, x4
               	add	x4, x0, #0x3
               	ldrsw	x4, [x2, x4, lsl #2]
               	madd	x3, x3, x1, x4
               	add	x0, x0, #0x4
               	cmp	w0, #0x28
               	b.lt	<addr>
               	mov	x0, x3
               	ldp	x29, x30, [sp, #0xd0]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0xe0
               	ret
               	mov	x0, #0x0                // =0
               	cmp	x20, #0x8
               	b.lo	<addr>
               	and	x2, x20, #0xfffffffffffffffc
               	lsl	x4, x2, #2
               	add	x5, x1, x4
               	add	x3, sp, #0x28
               	add	x6, x3, #0x14
               	add	x3, x3, #0x18
               	cmp	x5, x6
               	cset	x5, ls
               	cmp	x3, x1
               	cset	x3, ls
               	orr	x5, x5, x3
               	add	x6, x1, x4
               	add	x3, sp, #0x28
               	add	x7, x3, #0x24
               	add	x3, x3, #0x28
               	cmp	x6, x7
               	cset	x6, ls
               	cmp	x3, x1
               	cset	x3, ls
               	orr	x3, x6, x3
               	and	x3, x5, x3
               	cbz	x3, <addr>
               	mov	x0, #0x0                // =0
               	ldrsw	x3, [sp, #0x3c]
               	lsl	x3, x3, #1
               	ldrsw	x5, [sp, #0x4c]
               	sub	x3, x3, x5
               	dup	v0.4s, w3
               	add	x3, x1, x0
               	ldr	q1, [x3]
               	add	v1.4s, v1.4s, v0.4s
               	str	q1, [x3]
               	add	x0, x0, #0x10
               	cmp	x0, x4
               	b.ne	<addr>
               	mov	x0, x2
               	cmp	x0, x20
               	b.hs	<addr>
               	ldrsw	x2, [x1, x0, lsl #2]
               	ldrsw	x3, [sp, #0x3c]
               	lsl	x3, x3, #1
               	ldrsw	x4, [sp, #0x4c]
               	sub	x3, x3, x4
               	add	x2, x2, x3
               	str	w2, [x1, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	x0, x20
               	b.lo	<addr>
               	b	<addr>

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x400
               	stp	x20, x21, [sp]
               	stp	x22, x23, [sp, #0x10]
               	mov	x21, #0x0               // =0
               	add	x0, sp, #0x30
               	add	x23, x0, #0x40
               	add	x0, sp, #0x170
               	add	x20, x0, #0x40
               	b	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0x28
               	b.ge	<addr>
               	mov	x0, #0x0                // =0
               	add	x1, sp, #0x30
               	add	x2, sp, #0x170
               	fmov	d0, #1.00000000
               	scvtf	d1, x0
               	fmov	d2, #0.25000000
               	fmadd	d0, d1, d2, d0
               	str	d0, [x2, x0, lsl #3]
               	str	d0, [x1, x0, lsl #3]
               	add	x1, sp, #0x2b0
               	mov	x17, #0x4925            // =18725
               	movk	x17, #0x2492, lsl #16
               	mul	x2, x0, x17
               	lsr	x2, x2, #32
               	mov	x3, #0x7                // =7
               	msub	x2, x2, x3, x0
               	sub	x2, x2, #0x3
               	scvtf	d0, x2
               	str	d0, [x1, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x28
               	b.lt	<addr>
               	add	x0, sp, #0x30
               	add	x22, sp, #0x2b0
               	add	x2, x0, x21, lsl #3
               	mov	x0, x23
               	mov	x1, x22
               	mov	x3, #0x18               // =24
               	bl	<addr>
               	add	x1, sp, #0x170
               	str	xzr, [sp, #0x3f8]
               	b	<addr>
               	ldr	d0, [x1, x21, lsl #3]
               	ldr	x0, [sp, #0x3f8]
               	ldr	d1, [x20, x0, lsl #3]
               	ldr	x2, [sp, #0x3f8]
               	ldr	d2, [x22, x2, lsl #3]
               	fmadd	d0, d2, d0, d1
               	str	d0, [x20, x0, lsl #3]
               	ldr	x0, [sp, #0x3f8]
               	add	x0, x0, #0x1
               	str	x0, [sp, #0x3f8]
               	ldr	x0, [sp, #0x3f8]
               	cmp	x0, #0x18
               	b.lo	<addr>
               	add	x0, sp, #0x30
               	add	x1, sp, #0x170
               	mov	x2, #0x140              // =320
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x2, x21
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x28]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x28]
               	b	<addr>
               	mov	x20, #0x0               // =0
               	add	x0, sp, #0x210
               	add	x22, x0, #0x10
               	b	<addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0x28
               	b.ge	<addr>
               	add	x1, sp, #0x350
               	add	x2, sp, #0x210
               	mov	x0, #0x0                // =0
               	adrp	x16, <page>
               	ldr	q0, [x16, #0x60]
               	movi	v2.4s, #0x4
               	movi	v3.4s, #0x5
               	mul	v1.4s, v0.4s, v3.4s
               	str	q1, [x1, x0]
               	str	q1, [x2, x0]
               	add	v0.4s, v0.4s, v2.4s
               	add	x0, x0, #0x10
               	cmp	x0, #0xa0
               	b.ne	<addr>
               	add	x0, sp, #0x210
               	add	x1, x0, x20, lsl #2
               	lsl	x17, x20, #3
               	sub	x2, x17, x20
               	mov	x17, #0x6667            // =26215
               	movk	x17, #0x666, lsl #16
               	mul	x3, x2, x17
               	lsr	x3, x3, #32
               	mov	x4, #0x28               // =40
               	msub	x21, x3, x4, x2
               	add	x2, x0, x21, lsl #2
               	mov	x0, x22
               	mov	x3, #0x1e               // =30
               	bl	<addr>
               	str	wzr, [sp, #0x3f0]
               	b	<addr>
               	add	x0, sp, #0x350
               	ldrsw	x1, [sp, #0x3f0]
               	add	x1, x1, #0x4
               	ldrsw	x2, [sp, #0x3f0]
               	add	x2, x2, #0x4
               	ldrsw	x2, [x0, w2, sxtw #2]
               	add	x2, x2, x2, lsl #1
               	ldrsw	x3, [x0, x20, lsl #2]
               	add	x2, x2, x3
               	ldrsw	x3, [x0, x21, lsl #2]
               	sub	x2, x2, x3
               	str	w2, [x0, w1, sxtw #2]
               	ldrsw	x0, [sp, #0x3f0]
               	add	x0, x0, #0x1
               	str	w0, [sp, #0x3f0]
               	ldrsw	x0, [sp, #0x3f0]
               	cmp	w0, #0x1e
               	b.lt	<addr>
               	add	x0, sp, #0x210
               	add	x1, sp, #0x350
               	mov	x2, #0xa0               // =160
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x2, x20
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x28]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x28]
               	b	<addr>
               	mov	x20, #0x0               // =0
               	adrp	x22, <page>
               	add	x22, x22, <lo12>
               	add	x0, sp, #0xd0
               	add	x21, x0, #0x10
               	add	x0, sp, #0xd0
               	add	x23, x0, #0x10
               	b	<addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0x2
               	b.ge	<addr>
               	stp	xzr, xzr, [sp, #0xd0]
               	stp	xzr, xzr, [sp, #0xe0]
               	stp	xzr, xzr, [sp, #0xf0]
               	stp	xzr, xzr, [sp, #0x100]
               	stp	xzr, xzr, [sp, #0x110]
               	stp	xzr, xzr, [sp, #0x120]
               	stp	xzr, xzr, [sp, #0x130]
               	stp	xzr, xzr, [sp, #0x140]
               	stp	xzr, xzr, [sp, #0x150]
               	stp	xzr, xzr, [sp, #0x160]
               	add	x1, sp, #0x210
               	mov	x0, #0x0                // =0
               	adrp	x16, <page>
               	ldr	q0, [x16, #0x60]
               	movi	v1.4s, #0x4
               	str	q0, [x1, x0]
               	add	v0.4s, v0.4s, v1.4s
               	add	x0, x0, #0x10
               	cmp	x0, #0xa0
               	b.ne	<addr>
               	mov	x0, #0x3                // =3
               	str	w0, [sp, #0xe0]
               	cbz	x20, <addr>
               	mov	x0, x21
               	str	x0, [sp, #0xd8]
               	add	x0, sp, #0xd0
               	mov	x1, #0x14               // =20
               	bl	<addr>
               	cbz	x20, <addr>
               	add	x1, sp, #0x350
               	mov	x0, #0x0                // =0
               	movi	v0.4s, #0x6
               	str	q0, [x1, x0]
               	add	x0, x0, #0x10
               	cmp	x0, #0x50
               	b.ne	<addr>
               	mov	x0, x23
               	add	x1, sp, #0x350
               	mov	x2, #0x50               // =80
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, x22
               	mov	x2, x20
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x28]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x28]
               	b	<addr>
               	add	x1, sp, #0x350
               	mov	x0, #0x0                // =0
               	adrp	x16, <page>
               	ldr	q0, [x16, #0x60]
               	movi	v2.4s, #0x4
               	movi	v3.4s, #0x14
               	movi	v4.4s, #0x3
               	movi	v5.2d, #0000000000000000
               	cmgt	v1.4s, v3.4s, v0.4s
               	bsl	v1.16b, v4.16b, v5.16b
               	add	v1.4s, v0.4s, v1.4s
               	str	q1, [x1, x0]
               	add	v0.4s, v0.4s, v2.4s
               	add	x0, x0, #0x10
               	cmp	x0, #0xa0
               	b.ne	<addr>
               	add	x0, sp, #0x210
               	add	x1, sp, #0x350
               	mov	x2, #0xa0               // =160
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, x22
               	mov	x2, x20
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x28]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x28]
               	b	<addr>
               	add	x0, sp, #0x210
               	b	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x0                // =0
               	mov	x2, #0x18               // =24
               	mov	x3, #0x0                // =0
               	bl	<addr>
               	str	w0, [sp, #0x2a8]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x0                // =0
               	mov	x2, #0x18               // =24
               	mov	x3, #0x1                // =1
               	bl	<addr>
               	str	w0, [sp, #0x3e8]
               	add	x0, sp, #0x2a8
               	add	x1, sp, #0x3e8
               	mov	x2, #0x4                // =4
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x0                // =0
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x28]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x28]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x1                // =1
               	mov	x2, #0x18               // =24
               	mov	x3, #0x0                // =0
               	bl	<addr>
               	str	w0, [sp, #0x2a8]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x1                // =1
               	mov	x2, #0x18               // =24
               	mov	x3, #0x1                // =1
               	bl	<addr>
               	str	w0, [sp, #0x3e8]
               	add	x0, sp, #0x2a8
               	add	x1, sp, #0x3e8
               	mov	x2, #0x4                // =4
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x1                // =1
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x28]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x28]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x2                // =2
               	mov	x2, #0x18               // =24
               	mov	x3, #0x0                // =0
               	bl	<addr>
               	str	w0, [sp, #0x2a8]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x2                // =2
               	mov	x2, #0x18               // =24
               	mov	x3, #0x1                // =1
               	bl	<addr>
               	str	w0, [sp, #0x3e8]
               	add	x0, sp, #0x2a8
               	add	x1, sp, #0x3e8
               	mov	x2, #0x4                // =4
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x2                // =2
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x28]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x28]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x3                // =3
               	mov	x2, #0x18               // =24
               	mov	x3, #0x0                // =0
               	bl	<addr>
               	str	w0, [sp, #0x2a8]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x3                // =3
               	mov	x2, #0x18               // =24
               	mov	x3, #0x1                // =1
               	bl	<addr>
               	str	w0, [sp, #0x3e8]
               	add	x0, sp, #0x2a8
               	add	x1, sp, #0x3e8
               	mov	x2, #0x4                // =4
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x3                // =3
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x28]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x28]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x4                // =4
               	mov	x2, #0x18               // =24
               	mov	x3, #0x0                // =0
               	bl	<addr>
               	str	w0, [sp, #0x2a8]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x4                // =4
               	mov	x2, #0x18               // =24
               	mov	x3, #0x1                // =1
               	bl	<addr>
               	str	w0, [sp, #0x3e8]
               	add	x0, sp, #0x2a8
               	add	x1, sp, #0x3e8
               	mov	x2, #0x4                // =4
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x4                // =4
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x28]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x28]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x5                // =5
               	mov	x2, #0x18               // =24
               	mov	x3, #0x0                // =0
               	bl	<addr>
               	str	w0, [sp, #0x2a8]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x5                // =5
               	mov	x2, #0x18               // =24
               	mov	x3, #0x1                // =1
               	bl	<addr>
               	str	w0, [sp, #0x3e8]
               	add	x0, sp, #0x2a8
               	add	x1, sp, #0x3e8
               	mov	x2, #0x4                // =4
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x5                // =5
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x28]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x28]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x6                // =6
               	mov	x2, #0x18               // =24
               	mov	x3, #0x0                // =0
               	bl	<addr>
               	str	w0, [sp, #0x2a8]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x6                // =6
               	mov	x2, #0x18               // =24
               	mov	x3, #0x1                // =1
               	bl	<addr>
               	str	w0, [sp, #0x3e8]
               	add	x0, sp, #0x2a8
               	add	x1, sp, #0x3e8
               	mov	x2, #0x4                // =4
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x6                // =6
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x28]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x28]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x7                // =7
               	mov	x2, #0x18               // =24
               	mov	x3, #0x0                // =0
               	bl	<addr>
               	str	w0, [sp, #0x2a8]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x7                // =7
               	mov	x2, #0x18               // =24
               	mov	x3, #0x1                // =1
               	bl	<addr>
               	str	w0, [sp, #0x3e8]
               	add	x0, sp, #0x2a8
               	add	x1, sp, #0x3e8
               	mov	x2, #0x4                // =4
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x7                // =7
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x28]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x28]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x8                // =8
               	mov	x2, #0x18               // =24
               	mov	x3, #0x0                // =0
               	bl	<addr>
               	str	w0, [sp, #0x2a8]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x8                // =8
               	mov	x2, #0x18               // =24
               	mov	x3, #0x1                // =1
               	bl	<addr>
               	str	w0, [sp, #0x3e8]
               	add	x0, sp, #0x2a8
               	add	x1, sp, #0x3e8
               	mov	x2, #0x4                // =4
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x8                // =8
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x28]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x28]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x9                // =9
               	mov	x2, #0x18               // =24
               	mov	x3, #0x0                // =0
               	bl	<addr>
               	str	w0, [sp, #0x2a8]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x9                // =9
               	mov	x2, #0x18               // =24
               	mov	x3, #0x1                // =1
               	bl	<addr>
               	str	w0, [sp, #0x3e8]
               	add	x0, sp, #0x2a8
               	add	x1, sp, #0x3e8
               	mov	x2, #0x4                // =4
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x9                // =9
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x28]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x28]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0xa                // =10
               	mov	x2, #0x18               // =24
               	mov	x3, #0x0                // =0
               	bl	<addr>
               	str	w0, [sp, #0x2a8]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0xa                // =10
               	mov	x2, #0x18               // =24
               	mov	x3, #0x1                // =1
               	bl	<addr>
               	str	w0, [sp, #0x3e8]
               	add	x0, sp, #0x2a8
               	add	x1, sp, #0x3e8
               	mov	x2, #0x4                // =4
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0xa                // =10
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x28]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x28]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0xb                // =11
               	mov	x2, #0x18               // =24
               	mov	x3, #0x0                // =0
               	bl	<addr>
               	str	w0, [sp, #0x2a8]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0xb                // =11
               	mov	x2, #0x18               // =24
               	mov	x3, #0x1                // =1
               	bl	<addr>
               	str	w0, [sp, #0x3e8]
               	add	x0, sp, #0x2a8
               	add	x1, sp, #0x3e8
               	mov	x2, #0x4                // =4
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0xb                // =11
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x28]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x28]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0xc                // =12
               	mov	x2, #0x18               // =24
               	mov	x3, #0x0                // =0
               	bl	<addr>
               	str	w0, [sp, #0x2a8]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0xc                // =12
               	mov	x2, #0x18               // =24
               	mov	x3, #0x1                // =1
               	bl	<addr>
               	str	w0, [sp, #0x3e8]
               	add	x0, sp, #0x2a8
               	add	x1, sp, #0x3e8
               	mov	x2, #0x4                // =4
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0xc                // =12
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x28]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x28]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0xd                // =13
               	mov	x2, #0x18               // =24
               	mov	x3, #0x0                // =0
               	bl	<addr>
               	str	w0, [sp, #0x2a8]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0xd                // =13
               	mov	x2, #0x18               // =24
               	mov	x3, #0x1                // =1
               	bl	<addr>
               	str	w0, [sp, #0x3e8]
               	add	x0, sp, #0x2a8
               	add	x1, sp, #0x3e8
               	mov	x2, #0x4                // =4
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0xd                // =13
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x28]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x28]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0xe                // =14
               	mov	x2, #0x18               // =24
               	mov	x3, #0x0                // =0
               	bl	<addr>
               	str	w0, [sp, #0x2a8]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0xe                // =14
               	mov	x2, #0x18               // =24
               	mov	x3, #0x1                // =1
               	bl	<addr>
               	str	w0, [sp, #0x3e8]
               	add	x0, sp, #0x2a8
               	add	x1, sp, #0x3e8
               	mov	x2, #0x4                // =4
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0xe                // =14
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x28]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x28]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0xf                // =15
               	mov	x2, #0x18               // =24
               	mov	x3, #0x0                // =0
               	bl	<addr>
               	str	w0, [sp, #0x2a8]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0xf                // =15
               	mov	x2, #0x18               // =24
               	mov	x3, #0x1                // =1
               	bl	<addr>
               	str	w0, [sp, #0x3e8]
               	add	x0, sp, #0x2a8
               	add	x1, sp, #0x3e8
               	mov	x2, #0x4                // =4
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0xf                // =15
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x28]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x28]
               	add	x0, sp, #0x2b0
               	stp	xzr, xzr, [x0]
               	stp	xzr, xzr, [x0, #0x10]
               	stp	xzr, xzr, [x0, #0x20]
               	stp	xzr, xzr, [x0, #0x30]
               	stp	xzr, xzr, [x0, #0x40]
               	stp	xzr, xzr, [x0, #0x50]
               	stp	xzr, xzr, [x0, #0x60]
               	stp	xzr, xzr, [x0, #0x70]
               	stp	xzr, xzr, [x0, #0x80]
               	stp	xzr, xzr, [x0, #0x90]
               	stp	xzr, xzr, [x0, #0xa0]
               	stp	xzr, xzr, [x0, #0xb0]
               	stp	xzr, xzr, [x0, #0xc0]
               	stp	xzr, xzr, [x0, #0xd0]
               	stp	xzr, xzr, [x0, #0xe0]
               	stp	xzr, xzr, [x0, #0xf0]
               	stp	xzr, xzr, [x0, #0x100]
               	stp	xzr, xzr, [x0, #0x110]
               	stp	xzr, xzr, [x0, #0x120]
               	stp	xzr, xzr, [x0, #0x130]
               	str	x0, [sp, #0x160]
               	add	x0, x0, #0xa0
               	str	x0, [sp, #0x168]
               	add	x0, sp, #0x160
               	mov	x1, #0x3                // =3
               	mov	x2, #0x1e               // =30
               	mov	x3, #0x0                // =0
               	bl	<addr>
               	add	x0, sp, #0x160
               	add	x0, x0, #0x8
               	mov	x1, #0x3                // =3
               	mov	x2, #0x1e               // =30
               	mov	x3, #0x1                // =1
               	bl	<addr>
               	add	x0, sp, #0x2b0
               	add	x1, x0, #0xa0
               	mov	x2, #0xa0               // =160
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x3                // =3
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x28]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x28]
               	add	x1, sp, #0x210
               	mov	x0, #0x0                // =0
               	movi	v0.4s, #0x1
               	str	q0, [x1, x0]
               	add	x0, x0, #0x10
               	cmp	x0, #0xa0
               	b.ne	<addr>
               	add	x21, sp, #0x210
               	mov	x0, x21
               	mov	x1, #0x28               // =40
               	bl	<addr>
               	mov	x20, #0x0               // =0
               	b	<addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0x28
               	b.ge	<addr>
               	cmp	w20, #0x6
               	mov	x16, #0x2               // =2
               	mov	x17, #0x3               // =3
               	csel	x0, x16, x17, lt
               	str	w0, [sp, #0x28]
               	add	x0, x21, x20, lsl #2
               	add	x1, sp, #0x28
               	mov	x2, #0x4                // =4
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x2, x20
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x28]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x28]
               	b	<addr>
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x28]
               	cmp	w0, #0x0
               	cset	x0, ne
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x400
               	ldp	x29, x30, [sp], #0x10
               	ret
