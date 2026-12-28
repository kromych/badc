
vectorize_loop_reuse.aarch64:	file format elf64-littleaarch64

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

<columns>:
               	cmp	w4, #0x0
               	b.le	<addr>
               	stp	x20, x21, [sp, #-0x40]!
               	stp	x22, x23, [sp, #0x10]
               	stp	x24, x25, [sp, #0x20]
               	stp	x29, x30, [sp, #0x30]
               	add	x29, sp, #0x30
               	sxtw	x7, w3
               	sxtw	x4, w4
               	mov	x6, #0x0                // =0
               	mov	x20, #0xfffd            // =65533
               	movk	x20, #0x7fff, lsl #16
               	sub	x15, x7, #0x4
               	and	x9, x7, #0xfffffffffffffffc
               	lsl	x11, x9, #3
               	add	x21, x0, x11
               	and	x8, x7, #0x3
               	sub	x22, x11, #0x1
               	add	x24, x11, x22
               	mov	x3, #0x8                // =8
               	sub	x23, x3, #0x1
               	add	x25, x11, x23
               	ldr	d0, [x2, x6, lsl #3]
               	mov	x5, #0x0                // =0
               	mov	x17, #0xfffb            // =65531
               	movk	x17, #0x7fff, lsl #16
               	cmp	x15, x17
               	b.hi	<addr>
               	lsl	x3, x6, #5
               	add	x10, x1, x3, lsl #3
               	add	x3, x10, x11
               	cmp	x21, x10
               	cset	x12, ls
               	cmp	x3, x0
               	cset	x3, ls
               	orr	x3, x12, x3
               	cbz	x3, <addr>
               	mov	x5, #0x0                // =0
               	add	x3, x6, #0x1
               	sub	x12, x4, #0x2
               	cmp	x12, x20
               	cset	x12, ls
               	cmp	x6, x20
               	cset	x13, ls
               	and	x12, x12, x13
               	cmp	w8, #0x0
               	cset	x13, eq
               	and	x12, x12, x13
               	lsl	x13, x3, #5
               	add	x14, x1, x13, lsl #3
               	sub	x13, x14, x0
               	add	x13, x13, x22
               	cmp	x13, x24
               	cset	x13, hs
               	and	x12, x12, x13
               	add	x13, x2, x3, lsl #3
               	sub	x13, x13, x0
               	add	x13, x13, x23
               	cmp	x13, x25
               	cset	x13, hs
               	and	x12, x12, x13
               	cbz	x12, <addr>
               	ldr	d1, [x2, x3, lsl #3]
               	mov	x5, #0x0                // =0
               	add	x3, x0, x5
               	ldr	q2, [x3]
               	add	x12, x10, x5
               	ldr	q3, [x12]
               	fmul	v3.2d, v3.2d, v0.d[0]
               	fadd	v2.2d, v2.2d, v3.2d
               	add	x13, x14, x5
               	ldr	q3, [x13]
               	fmul	v3.2d, v3.2d, v1.d[0]
               	fadd	v2.2d, v2.2d, v3.2d
               	str	q2, [x3]
               	ldr	q2, [x3, #0x10]
               	ldr	q3, [x12, #0x10]
               	fmul	v3.2d, v3.2d, v0.d[0]
               	fadd	v2.2d, v2.2d, v3.2d
               	ldr	q3, [x13, #0x10]
               	fmul	v3.2d, v3.2d, v1.d[0]
               	fadd	v2.2d, v2.2d, v3.2d
               	str	q2, [x3, #0x10]
               	add	x5, x5, #0x20
               	cmp	x5, x11
               	b.ne	<addr>
               	add	x6, x6, #0x2
               	sub	x4, x4, #0x2
               	cmp	w4, #0x0
               	b.gt	<addr>
               	b	<addr>
               	add	x3, x0, x5
               	ldr	q1, [x3]
               	add	x12, x10, x5
               	ldr	q2, [x12]
               	fmul	v2.2d, v2.2d, v0.d[0]
               	fadd	v1.2d, v1.2d, v2.2d
               	str	q1, [x3]
               	ldr	q1, [x3, #0x10]
               	ldr	q2, [x12, #0x10]
               	fmul	v2.2d, v2.2d, v0.d[0]
               	fadd	v1.2d, v1.2d, v2.2d
               	str	q1, [x3, #0x10]
               	add	x5, x5, #0x20
               	cmp	x5, x11
               	b.ne	<addr>
               	mov	x3, x8
               	mov	x5, x9
               	cmp	w3, #0x0
               	b.le	<addr>
               	ldr	d1, [x0, x5, lsl #3]
               	add	x10, x5, x6, lsl #5
               	ldr	d2, [x1, w10, sxtw #3]
               	fmul	d2, d0, d2
               	fadd	d1, d1, d2
               	str	d1, [x0, x5, lsl #3]
               	add	x5, x5, #0x1
               	sub	x3, x3, #0x1
               	cmp	w3, #0x0
               	b.gt	<addr>
               	b	<addr>
               	mov	x3, x7
               	cmp	w3, #0x0
               	b.gt	<addr>
               	add	x6, x6, #0x1
               	sub	x4, x4, #0x1
               	cmp	w4, #0x0
               	b.gt	<addr>
               	ldp	x29, x30, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x40
               	ret
               	ret

<neighbors>:
               	sxtw	x2, w2
               	mov	x3, #0x0                // =0
               	cmp	w2, #0x4
               	b.lt	<addr>
               	and	x4, x2, #0xfffffffffffffffe
               	lsl	x5, x4, #3
               	add	x6, x1, #0x10
               	add	x7, x1, #0x8
               	add	x8, x1, #0x18
               	add	x9, x0, x5
               	add	x10, x1, x5
               	cmp	x9, x1
               	cset	x9, ls
               	cmp	x10, x0
               	cset	x10, ls
               	orr	x9, x9, x10
               	add	x10, x0, x5
               	add	x11, x6, x5
               	cmp	x10, x6
               	cset	x10, ls
               	cmp	x11, x0
               	cset	x11, ls
               	orr	x10, x10, x11
               	and	x9, x9, x10
               	add	x10, x0, x5
               	add	x11, x7, x5
               	cmp	x10, x7
               	cset	x10, ls
               	cmp	x11, x0
               	cset	x11, ls
               	orr	x10, x10, x11
               	and	x9, x9, x10
               	add	x10, x0, x5
               	add	x11, x8, x5
               	cmp	x10, x8
               	cset	x10, ls
               	cmp	x11, x0
               	cset	x11, ls
               	orr	x10, x10, x11
               	and	x9, x9, x10
               	cbz	x9, <addr>
               	mov	x3, #0x0                // =0
               	ldr	q0, [x1]
               	ldr	q1, [x6, x3]
               	fadd	v0.2d, v0.2d, v1.2d
               	ldr	q2, [x7, x3]
               	fadd	v0.2d, v0.2d, v2.2d
               	ldr	q2, [x8, x3]
               	fadd	v0.2d, v0.2d, v2.2d
               	str	q0, [x0, x3]
               	add	x3, x3, #0x10
               	cmp	x3, x5
               	b.eq	<addr>
               	mov	v0.16b, v1.16b
               	b	<addr>
               	mov	x3, x4
               	cmp	w3, w2
               	b.ge	<addr>
               	ldr	d0, [x1, x3, lsl #3]
               	add	x4, x3, #0x2
               	ldr	d1, [x1, w4, sxtw #3]
               	fadd	d0, d0, d1
               	add	x4, x3, #0x1
               	ldr	d1, [x1, x4, lsl #3]
               	fadd	d0, d0, d1
               	add	x5, x3, #0x3
               	ldr	d1, [x1, w5, sxtw #3]
               	fadd	d0, d0, d1
               	str	d0, [x0, x3, lsl #3]
               	mov	x3, x4
               	cmp	w3, w2
               	b.lt	<addr>
               	ret

<pair>:
               	sxtw	x3, w3
               	mov	x4, #0x0                // =0
               	cmp	w3, #0x4
               	b.lt	<addr>
               	and	x5, x3, #0xfffffffffffffffe
               	lsl	x6, x5, #3
               	add	x7, x0, x6
               	add	x8, x2, x6
               	cmp	x7, x2
               	cset	x7, ls
               	cmp	x8, x0
               	cset	x8, ls
               	orr	x7, x7, x8
               	add	x8, x0, x6
               	add	x9, x1, x6
               	cmp	x8, x1
               	cset	x8, ls
               	cmp	x9, x0
               	cset	x9, ls
               	orr	x8, x8, x9
               	and	x7, x7, x8
               	cbz	x7, <addr>
               	mov	x4, #0x0                // =0
               	ldr	q2, [x2, x4]
               	ldr	q3, [x1, x4]
               	fmul	v3.2d, v3.2d, v0.d[0]
               	add	x7, x0, x4
               	ldr	q4, [x7]
               	fadd	v3.2d, v4.2d, v3.2d
               	fmul	v2.2d, v2.2d, v1.d[0]
               	fadd	v2.2d, v3.2d, v2.2d
               	str	q2, [x7]
               	add	x4, x4, #0x10
               	cmp	x4, x6
               	b.ne	<addr>
               	mov	x4, x5
               	cmp	w4, w3
               	b.ge	<addr>
               	ldr	d2, [x2, x4, lsl #3]
               	ldr	d3, [x1, x4, lsl #3]
               	fmul	d3, d0, d3
               	ldr	d4, [x0, x4, lsl #3]
               	fadd	d3, d4, d3
               	fmul	d2, d1, d2
               	fadd	d2, d3, d2
               	str	d2, [x0, x4, lsl #3]
               	add	x4, x4, #0x1
               	cmp	w4, w3
               	b.lt	<addr>
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x420
               	add	x0, sp, #0x20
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
               	add	x0, sp, #0x8
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	mov	x0, #0x0                // =0
               	add	x1, sp, #0x120
               	add	x2, x0, #0x1
               	scvtf	d0, x2
               	str	d0, [x1, x0, lsl #3]
               	add	x3, x0, #0x2
               	scvtf	d0, x3
               	str	d0, [x1, x2, lsl #3]
               	add	x2, x0, #0x3
               	scvtf	d0, x2
               	str	d0, [x1, x3, lsl #3]
               	add	x0, x0, #0x4
               	scvtf	d0, x0
               	str	d0, [x1, x2, lsl #3]
               	cmp	w0, #0x60
               	b.lt	<addr>
               	add	x0, sp, #0x20
               	add	x1, sp, #0x120
               	add	x2, sp, #0x8
               	mov	x3, #0x20               // =32
               	mov	x4, #0x3                // =3
               	bl	<addr>
               	ldr	d0, [sp, #0x20]
               	adrp	x16, <page>
               	ldr	d1, [x16, #0x18]
               	fcmp	d0, d1
               	b.ne	<addr>
               	ldr	d0, [sp, #0x118]
               	mov	x16, #0x4068000000000000 // =4640959416005296128
               	fmov	d1, x16
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x420
               	ldp	x29, x30, [sp], #0x10
               	ret
               	fmov	d0, #1.00000000
               	str	d0, [sp, #0x20]
               	str	xzr, [sp, #0x28]
               	add	x0, sp, #0x20
               	add	x1, sp, #0x120
               	add	x2, sp, #0x20
               	mov	x3, #0x20               // =32
               	mov	x4, #0x2                // =2
               	bl	<addr>
               	ldr	d0, [sp, #0x20]
               	mov	x16, #0x4051000000000000 // =4634485491540951040
               	fmov	d1, x16
               	fcmp	d0, d1
               	b.ne	<addr>
               	ldr	d0, [sp, #0x28]
               	adrp	x16, <page>
               	ldr	d1, [x16, #0x20]
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x420
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, sp, #0x20
               	add	x1, sp, #0x120
               	mov	x2, #0x20               // =32
               	bl	<addr>
               	ldr	d0, [sp, #0x20]
               	fmov	d1, #10.00000000
               	fcmp	d0, d1
               	b.ne	<addr>
               	ldr	d0, [sp, #0x118]
               	adrp	x16, <page>
               	ldr	d1, [x16, #0x28]
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x420
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x1, sp, #0x120
               	add	x2, x1, #0x100
               	fmov	d0, #1.00000000
               	fmov	d1, #-1.00000000
               	add	x0, sp, #0x20
               	mov	x3, #0x20               // =32
               	bl	<addr>
               	ldr	d0, [sp, #0x20]
               	fmov	d1, #-22.00000000
               	fcmp	d0, d1
               	b.ne	<addr>
               	ldr	d0, [sp, #0x118]
               	adrp	x16, <page>
               	ldr	d1, [x16, #0x30]
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0x420
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x420
               	ldp	x29, x30, [sp], #0x10
               	ret
