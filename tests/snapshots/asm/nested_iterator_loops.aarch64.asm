
nested_iterator_loops.aarch64:	file format elf64-littleaarch64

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

<main>:
               	stp	x20, x21, [sp, #-0x30]!
               	stp	x22, x23, [sp, #0x10]
               	stp	x29, x30, [sp, #0x20]
               	add	x29, sp, #0x20
               	mov	x10, #0x0               // =0
               	mov	x13, #0x7               // =7
               	mov	x6, #0x5556             // =21846
               	movk	x6, #0x5555, lsl #16
               	movk	x6, #0x5555, lsl #32
               	movk	x6, #0x5555, lsl #48
               	adrp	x12, <page>
               	str	x10, [x12, #0x20]
               	ldr	x7, [x12, #0x20]
               	mov	x2, #0x0                // =0
               	mov	x3, #-0x1               // =-1
               	add	x4, x7, #0x2
               	mov	x1, x2
               	cmp	x2, x7
               	b.ge	<addr>
               	add	x8, x2, #0x1
               	mov	x0, x2
               	cmp	x0, x4
               	b.ge	<addr>
               	add	x3, x0, #0x1
               	add	x1, x1, x1, lsl #1
               	madd	x1, x0, x2, x1
               	mov	x16, x3
               	mov	x3, x0
               	mov	x0, x16
               	cmp	x0, x4
               	b.lt	<addr>
               	add	x0, x0, x3
               	add	x1, x1, x0
               	mov	x2, x8
               	cmp	x2, x7
               	b.lt	<addr>
               	madd	x7, x1, x13, x2
               	mov	x2, #0x0                // =0
               	add	x4, x10, #0x2
               	mov	x3, #-0x1               // =-1
               	mov	x1, x2
               	cmp	x2, x10
               	b.ge	<addr>
               	mov	x0, x2
               	cmp	x0, x4
               	b.ge	<addr>
               	add	x1, x1, x1, lsl #1
               	madd	x1, x0, x2, x1
               	add	x3, x0, #0x1
               	mov	x16, x3
               	mov	x3, x0
               	mov	x0, x16
               	cmp	x0, x4
               	b.lt	<addr>
               	add	x0, x4, x3
               	add	x1, x1, x0
               	add	x2, x2, #0x1
               	cmp	x2, x10
               	b.lt	<addr>
               	madd	x0, x1, x13, x10
               	cmp	x7, x0
               	b.ne	<addr>
               	ldr	x11, [x12, #0x20]
               	mov	x8, #0x0                // =0
               	mov	x2, x8
               	mov	x4, x8
               	cmp	x4, x11
               	b.ge	<addr>
               	add	x9, x4, #0x1
               	umulh	x0, x4, x6
               	add	x0, x0, x0, lsl #1
               	sub	x0, x4, x0
               	cmp	w0, #0x1
               	b.ne	<addr>
               	mov	x4, x9
               	cmp	x4, x11
               	b.lt	<addr>
               	b	<addr>
               	mov	x5, #0x0                // =0
               	mov	x0, x5
               	cmp	x0, x4
               	b.lt	<addr>
               	mov	x3, x5
               	cbz	w3, <addr>
               	cmp	w3, #0x1
               	b.ne	<addr>
               	eor	x2, x2, x1
               	cmp	x0, x4
               	b.ge	<addr>
               	b	<addr>
               	cmp	x1, #0x7
               	b.eq	<addr>
               	madd	x3, x1, x8, x4
               	add	x2, x2, x3
               	cmp	x0, x4
               	b.ge	<addr>
               	add	x1, x0, #0x1
               	umulh	x3, x0, x6
               	add	x3, x3, x3, lsl #1
               	sub	x3, x0, x3
               	cmp	w3, #0x1
               	mov	x16, #0x1               // =1
               	mov	x17, #0x2               // =2
               	csel	x3, x16, x17, eq
               	mov	x16, x0
               	mov	x0, x1
               	mov	x1, x16
               	cbnz	w3, <addr>
               	add	x2, x2, x2, lsl #2
               	add	x2, x2, x3
               	add	x2, x2, x0
               	mov	x4, x9
               	cmp	x4, x11
               	b.lt	<addr>
               	add	x8, x8, #0x1
               	cmp	w8, #0x4
               	b.lt	<addr>
               	mov	x8, #0x0                // =0
               	mov	x1, x8
               	mov	x4, x8
               	b	<addr>
               	add	x4, x4, #0x1
               	cmp	x4, x10
               	b.ge	<addr>
               	umulh	x0, x4, x6
               	add	x0, x0, x0, lsl #1
               	sub	x0, x4, x0
               	cmp	w0, #0x1
               	b.eq	<addr>
               	mov	x5, #0x0                // =0
               	mov	x3, x5
               	mov	x0, x5
               	b	<addr>
               	add	x0, x0, #0x1
               	cmp	x0, x4
               	b.ge	<addr>
               	umulh	x7, x0, x6
               	add	x7, x7, x7, lsl #1
               	sub	x7, x0, x7
               	cmp	w7, #0x1
               	b.ne	<addr>
               	cmp	x0, #0x7
               	csel	x3, x5, x3, eq
               	eor	x1, x1, x0
               	b	<addr>
               	cmp	x0, #0x7
               	b.eq	<addr>
               	madd	x7, x0, x8, x4
               	add	x1, x1, x7
               	b	<addr>
               	mov	x3, #0x1                // =1
               	add	x1, x1, x1, lsl #2
               	cmp	x3, #0x0
               	mov	x16, #0x3               // =3
               	csel	x3, x16, xzr, ne
               	add	x1, x1, x3
               	add	x1, x1, x0
               	b	<addr>
               	add	x8, x8, #0x1
               	cmp	w8, #0x4
               	b.lt	<addr>
               	cmp	x2, x1
               	b.ne	<addr>
               	ldr	x4, [x12, #0x20]
               	mov	x3, #0x0                // =0
               	mov	x1, x3
               	cmp	x3, x4
               	b.ge	<addr>
               	tbz	w3, #0x0, <addr>
               	ldr	x0, [x12, #0x20]
               	cmp	x0, #0x5
               	b.ge	<addr>
               	add	x1, x1, x1, lsl #1
               	add	x1, x1, x0
               	add	x0, x0, #0x1
               	cmp	x0, #0x5
               	b.lt	<addr>
               	b	<addr>
               	mov	x0, #0x0                // =0
               	b	<addr>
               	add	x1, x1, x0
               	add	x3, x3, #0x1
               	cmp	x3, x4
               	b.lt	<addr>
               	mov	x5, #0x0                // =0
               	mov	x2, x5
               	cmp	x5, x10
               	b.ge	<addr>
               	tst	x5, #0x1
               	csel	x3, x10, xzr, ne
               	mov	x0, x3
               	cmp	w0, #0x5
               	b.ge	<addr>
               	add	x2, x2, x2, lsl #1
               	add	x2, x2, x0
               	add	x0, x0, #0x1
               	cmp	w0, #0x5
               	b.lt	<addr>
               	cmp	w3, #0x5
               	mov	x16, #0x5               // =5
               	csel	x0, x16, x3, lt
               	add	x2, x2, x0
               	add	x5, x5, #0x1
               	cmp	x5, x10
               	b.lt	<addr>
               	cmp	x1, x2
               	b.ne	<addr>
               	add	x10, x10, #0x1
               	cmp	w10, #0xc
               	b.lt	<addr>
               	adrp	x0, <page>
               	mov	x1, #0xb                // =11
               	str	x1, [x0, #0x20]
               	ldr	x3, [x0, #0x20]
               	mov	x2, #0x0                // =0
               	mov	x4, #0x7                // =7
               	mov	x5, #0x60               // =96
               	adrp	x6, <page>
               	add	x6, x6, <lo12>
               	madd	x0, x2, x5, x6
               	mul	x1, x2, x4
               	scvtf	d0, x1
               	str	d0, [x0]
               	add	x7, x1, #0x5
               	scvtf	d0, x7
               	str	d0, [x0, #0x8]
               	add	x7, x1, #0xa
               	scvtf	d0, x7
               	str	d0, [x0, #0x10]
               	add	x7, x1, #0xf
               	scvtf	d0, x7
               	str	d0, [x0, #0x18]
               	add	x7, x1, #0x14
               	scvtf	d0, x7
               	str	d0, [x0, #0x20]
               	add	x7, x1, #0x19
               	scvtf	d0, x7
               	str	d0, [x0, #0x28]
               	add	x7, x1, #0x1e
               	scvtf	d0, x7
               	str	d0, [x0, #0x30]
               	add	x7, x1, #0x23
               	scvtf	d0, x7
               	str	d0, [x0, #0x38]
               	add	x7, x1, #0x28
               	scvtf	d0, x7
               	str	d0, [x0, #0x40]
               	add	x7, x1, #0x2d
               	scvtf	d0, x7
               	str	d0, [x0, #0x48]
               	add	x7, x1, #0x32
               	scvtf	d0, x7
               	str	d0, [x0, #0x50]
               	add	x1, x1, #0x37
               	scvtf	d0, x1
               	str	d0, [x0, #0x58]
               	add	x2, x2, #0x1
               	cmp	w2, #0xc
               	b.lt	<addr>
               	mov	x10, #0x60              // =96
               	adrp	x15, <page>
               	add	x15, x15, <lo12>
               	sub	x21, x3, #0x1
               	and	x0, x21, #0xfffffffffffffffe
               	lsl	x9, x0, #3
               	add	x4, x0, #0x1
               	mov	x1, #0x1                // =1
               	cmp	x1, x3
               	b.ge	<addr>
               	add	x13, x1, #0x1
               	mov	x0, #0x1                // =1
               	cmp	x3, #0x1
               	cset	x11, gt
               	cmp	x21, #0x4
               	cset	x12, hs
               	mul	x2, x1, x10
               	add	x6, x15, x2
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	add	x2, x5, x2
               	sub	x7, x1, #0x1
               	madd	x7, x7, x10, x5
               	madd	x8, x13, x10, x5
               	and	x5, x11, x12
               	cbz	x5, <addr>
               	adrp	x12, <page>
               	add	x12, x12, <lo12>
               	mul	x14, x1, x10
               	add	x5, x12, x14
               	add	x5, x5, #0x8
               	sub	x20, x5, #0x8
               	add	x5, x12, x14
               	add	x5, x5, #0x8
               	add	x5, x5, #0x8
               	sub	x1, x1, #0x1
               	madd	x1, x1, x10, x12
               	add	x11, x1, #0x8
               	madd	x1, x13, x10, x12
               	add	x12, x1, #0x8
               	add	x1, x15, x14
               	add	x1, x1, #0x8
               	add	x14, x1, x9
               	add	x22, x20, x9
               	cmp	x14, x20
               	cset	x14, ls
               	cmp	x22, x1
               	cset	x22, ls
               	orr	x14, x14, x22
               	add	x22, x1, x9
               	add	x23, x5, x9
               	cmp	x22, x5
               	cset	x22, ls
               	cmp	x23, x1
               	cset	x23, ls
               	orr	x22, x22, x23
               	and	x14, x14, x22
               	add	x22, x1, x9
               	add	x23, x11, x9
               	cmp	x22, x11
               	cset	x22, ls
               	cmp	x23, x1
               	cset	x23, ls
               	orr	x22, x22, x23
               	and	x14, x14, x22
               	add	x22, x1, x9
               	add	x23, x12, x9
               	cmp	x22, x12
               	cset	x22, ls
               	cmp	x23, x1
               	cset	x23, ls
               	orr	x22, x22, x23
               	and	x14, x14, x22
               	cbz	x14, <addr>
               	mov	x0, #0x0                // =0
               	ldr	q0, [x20]
               	ldr	q1, [x5, x0]
               	fadd	v0.2d, v0.2d, v1.2d
               	ldr	q2, [x11, x0]
               	ldr	q3, [x12, x0]
               	fmla	v0.2d, v2.2d, v3.2d
               	str	q0, [x1, x0]
               	add	x0, x0, #0x10
               	cmp	x0, x9
               	b.eq	<addr>
               	mov	v0.16b, v1.16b
               	b	<addr>
               	mov	x0, x4
               	cmp	x0, x3
               	b.ge	<addr>
               	add	x1, x0, #0x1
               	sub	x5, x0, #0x1
               	ldr	d0, [x2, x5, lsl #3]
               	ldr	d1, [x2, x1, lsl #3]
               	fadd	d0, d0, d1
               	ldr	d1, [x7, x0, lsl #3]
               	ldr	d2, [x8, x0, lsl #3]
               	fmadd	d0, d1, d2, d0
               	str	d0, [x6, x0, lsl #3]
               	mov	x0, x1
               	cmp	x0, x3
               	b.lt	<addr>
               	mov	x1, x13
               	cmp	x1, x3
               	b.lt	<addr>
               	mov	x4, #0xc                // =12
               	mov	x5, #0x60               // =96
               	adrp	x6, <page>
               	add	x6, x6, <lo12>
               	mov	x2, #0x0                // =0
               	movi	d1, #0000000000000000
               	madd	x0, x2, x5, x6
               	ldr	d0, [x0]
               	mul	x1, x2, x4
               	add	x3, x1, #0x1
               	scvtf	d2, x3
               	fmadd	d0, d0, d2, d1
               	ldr	d1, [x0, #0x8]
               	add	x3, x1, #0x2
               	scvtf	d2, x3
               	fmadd	d0, d1, d2, d0
               	ldr	d1, [x0, #0x10]
               	add	x3, x1, #0x3
               	scvtf	d2, x3
               	fmadd	d0, d1, d2, d0
               	ldr	d1, [x0, #0x18]
               	add	x3, x1, #0x4
               	scvtf	d2, x3
               	fmadd	d0, d1, d2, d0
               	ldr	d1, [x0, #0x20]
               	add	x3, x1, #0x5
               	scvtf	d2, x3
               	fmadd	d0, d1, d2, d0
               	ldr	d1, [x0, #0x28]
               	add	x3, x1, #0x6
               	scvtf	d2, x3
               	fmadd	d0, d1, d2, d0
               	ldr	d1, [x0, #0x30]
               	add	x3, x1, #0x7
               	scvtf	d2, x3
               	fmadd	d0, d1, d2, d0
               	ldr	d1, [x0, #0x38]
               	add	x3, x1, #0x8
               	scvtf	d2, x3
               	fmadd	d0, d1, d2, d0
               	ldr	d1, [x0, #0x40]
               	add	x3, x1, #0x9
               	scvtf	d2, x3
               	fmadd	d0, d1, d2, d0
               	ldr	d1, [x0, #0x48]
               	add	x3, x1, #0xa
               	scvtf	d2, x3
               	fmadd	d0, d1, d2, d0
               	ldr	d1, [x0, #0x50]
               	add	x3, x1, #0xb
               	scvtf	d2, x3
               	fmadd	d0, d1, d2, d0
               	ldr	d1, [x0, #0x58]
               	add	x0, x1, #0xc
               	scvtf	d2, x0
               	fmadd	d1, d1, d2, d0
               	add	x2, x2, #0x1
               	cmp	w2, #0xc
               	b.lt	<addr>
               	mov	x5, #0x7                // =7
               	mov	x6, #0xc                // =12
               	mov	x2, #0x1                // =1
               	movi	d0, #0000000000000000
               	mul	x0, x2, x5
               	add	x1, x0, #0x5
               	lsl	x3, x1, #1
               	scvtf	d2, x3
               	sub	x3, x1, #0x7
               	scvtf	d3, x3
               	add	x1, x1, #0x7
               	scvtf	d4, x1
               	fmadd	d2, d3, d4, d2
               	mul	x1, x2, x6
               	add	x3, x1, #0x1
               	add	x3, x3, #0x1
               	scvtf	d3, x3
               	fmul	d2, d2, d3
               	fadd	d0, d0, d2
               	add	x3, x0, #0xa
               	lsl	x4, x3, #1
               	scvtf	d2, x4
               	sub	x4, x3, #0x7
               	scvtf	d3, x4
               	add	x3, x3, #0x7
               	scvtf	d4, x3
               	fmadd	d2, d3, d4, d2
               	add	x3, x1, #0x2
               	add	x3, x3, #0x1
               	scvtf	d3, x3
               	fmul	d2, d2, d3
               	fadd	d0, d0, d2
               	add	x3, x0, #0xf
               	lsl	x4, x3, #1
               	scvtf	d2, x4
               	sub	x4, x3, #0x7
               	scvtf	d3, x4
               	add	x3, x3, #0x7
               	scvtf	d4, x3
               	fmadd	d2, d3, d4, d2
               	add	x3, x1, #0x3
               	add	x3, x3, #0x1
               	scvtf	d3, x3
               	fmul	d2, d2, d3
               	fadd	d0, d0, d2
               	add	x3, x0, #0x14
               	lsl	x4, x3, #1
               	scvtf	d2, x4
               	sub	x4, x3, #0x7
               	scvtf	d3, x4
               	add	x3, x3, #0x7
               	scvtf	d4, x3
               	fmadd	d2, d3, d4, d2
               	add	x3, x1, #0x4
               	add	x3, x3, #0x1
               	scvtf	d3, x3
               	fmul	d2, d2, d3
               	fadd	d0, d0, d2
               	add	x3, x0, #0x19
               	lsl	x4, x3, #1
               	scvtf	d2, x4
               	sub	x4, x3, #0x7
               	scvtf	d3, x4
               	add	x3, x3, #0x7
               	scvtf	d4, x3
               	fmadd	d2, d3, d4, d2
               	add	x3, x1, #0x5
               	add	x3, x3, #0x1
               	scvtf	d3, x3
               	fmul	d2, d2, d3
               	fadd	d0, d0, d2
               	add	x3, x0, #0x1e
               	lsl	x4, x3, #1
               	scvtf	d2, x4
               	sub	x4, x3, #0x7
               	scvtf	d3, x4
               	add	x3, x3, #0x7
               	scvtf	d4, x3
               	fmadd	d2, d3, d4, d2
               	add	x3, x1, #0x6
               	add	x3, x3, #0x1
               	scvtf	d3, x3
               	fmul	d2, d2, d3
               	fadd	d0, d0, d2
               	add	x3, x0, #0x23
               	lsl	x4, x3, #1
               	scvtf	d2, x4
               	sub	x4, x3, #0x7
               	scvtf	d3, x4
               	add	x3, x3, #0x7
               	scvtf	d4, x3
               	fmadd	d2, d3, d4, d2
               	add	x3, x1, #0x7
               	add	x3, x3, #0x1
               	scvtf	d3, x3
               	fmul	d2, d2, d3
               	fadd	d0, d0, d2
               	add	x3, x0, #0x28
               	lsl	x4, x3, #1
               	scvtf	d2, x4
               	sub	x4, x3, #0x7
               	scvtf	d3, x4
               	add	x3, x3, #0x7
               	scvtf	d4, x3
               	fmadd	d2, d3, d4, d2
               	add	x3, x1, #0x8
               	add	x3, x3, #0x1
               	scvtf	d3, x3
               	fmul	d2, d2, d3
               	fadd	d0, d0, d2
               	add	x3, x0, #0x2d
               	lsl	x4, x3, #1
               	scvtf	d2, x4
               	sub	x4, x3, #0x7
               	scvtf	d3, x4
               	add	x3, x3, #0x7
               	scvtf	d4, x3
               	fmadd	d2, d3, d4, d2
               	add	x3, x1, #0x9
               	add	x3, x3, #0x1
               	scvtf	d3, x3
               	fmul	d2, d2, d3
               	fadd	d0, d0, d2
               	add	x0, x0, #0x32
               	lsl	x3, x0, #1
               	scvtf	d2, x3
               	sub	x3, x0, #0x7
               	scvtf	d3, x3
               	add	x0, x0, #0x7
               	scvtf	d4, x0
               	fmadd	d2, d3, d4, d2
               	add	x0, x1, #0xa
               	add	x0, x0, #0x1
               	scvtf	d3, x0
               	fmul	d2, d2, d3
               	fadd	d0, d0, d2
               	add	x2, x2, #0x1
               	cmp	w2, #0xb
               	b.lt	<addr>
               	fcmp	d1, d0
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	ldp	x29, x30, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x30
               	ret
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x30
               	ret
               	mov	x0, #0x3                // =3
               	ldp	x29, x30, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x30
               	ret
               	mov	x0, #0x2                // =2
               	ldp	x29, x30, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x30
               	ret
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x30
               	ret
