
loops_with_several_indices.aarch64:	file format elf64-littleaarch64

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

<both_step>:
               	sxtw	x2, w2
               	mov	x3, #0x0                // =0
               	cmp	w2, #0x20
               	b.lt	<addr>
               	and	x4, x2, #0xffffffffffffffe0
               	add	x5, x0, x4
               	add	x6, x1, x4
               	cmp	x5, x1
               	cset	x5, ls
               	cmp	x6, x0
               	cset	x6, ls
               	orr	x5, x5, x6
               	cbz	x5, <addr>
               	mov	x3, #0x0                // =0
               	add	x5, x1, x3
               	ldp	q0, q1, [x5]
               	add	x5, x0, x3
               	stp	q0, q1, [x5]
               	add	x3, x3, #0x20
               	cmp	x3, x4
               	b.ne	<addr>
               	mov	x3, x4
               	add	x4, x1, x3
               	add	x5, x0, x3
               	cmp	w3, w2
               	b.ge	<addr>
               	ldrb	w4, [x4]
               	strb	w4, [x5]
               	add	x3, x3, #0x1
               	add	x4, x1, x3
               	add	x5, x0, x3
               	cmp	w3, w2
               	b.lt	<addr>
               	ret

<down>:
               	sxtw	x2, w2
               	mov	x3, #0x0                // =0
               	sub	x4, x2, #0x4
               	mov	x17, #0xfffb            // =65531
               	movk	x17, #0x7fff, lsl #16
               	cmp	x4, x17
               	b.hi	<addr>
               	and	x3, x2, #0xfffffffffffffffc
               	lsl	x7, x3, #3
               	mov	x4, #0x0                // =0
               	add	x5, x0, x4
               	ldp	q0, q1, [x5]
               	add	x6, x1, x4
               	ldp	q2, q3, [x6]
               	fadd	v0.2d, v0.2d, v2.2d
               	fadd	v1.2d, v1.2d, v3.2d
               	stp	q0, q1, [x5]
               	add	x4, x4, #0x20
               	cmp	x4, x7
               	b.ne	<addr>
               	and	x2, x2, #0x3
               	b	<addr>
               	ldr	d0, [x5]
               	ldr	d1, [x4]
               	fadd	d0, d0, d1
               	str	d0, [x5]
               	add	x3, x3, #0x1
               	lsl	x4, x3, #3
               	add	x5, x0, x4
               	add	x4, x1, x4
               	subs	w2, w2, #0x1
               	b.ge	<addr>
               	ret

<beside_index>:
               	sxtw	x2, w2
               	sxtw	x3, w3
               	sub	x5, x1, x2, lsl #3
               	cmp	w2, w3
               	cset	x4, lt
               	sub	x1, x3, x2
               	cmp	x1, #0x4
               	cset	x6, hs
               	and	x4, x4, x6
               	cbz	x4, <addr>
               	and	x1, x1, #0xfffffffffffffffc
               	lsl	x7, x1, #3
               	lsl	x4, x2, #3
               	add	x8, x0, x4
               	add	x9, x5, x4
               	add	x2, x2, x1
               	mov	x1, #0x0                // =0
               	add	x4, x8, x1
               	ldp	q0, q1, [x4]
               	add	x6, x9, x1
               	ldp	q2, q3, [x6]
               	fadd	v0.2d, v0.2d, v2.2d
               	fadd	v1.2d, v1.2d, v3.2d
               	stp	q0, q1, [x4]
               	add	x1, x1, #0x20
               	cmp	x1, x7
               	b.ne	<addr>
               	add	x1, x5, x2, lsl #3
               	cmp	w2, w3
               	b.ge	<addr>
               	ldr	d0, [x0, x2, lsl #3]
               	ldr	d1, [x1]
               	fadd	d0, d0, d1
               	str	d0, [x0, x2, lsl #3]
               	add	x2, x2, #0x1
               	add	x1, x5, x2, lsl #3
               	cmp	w2, w3
               	b.lt	<addr>
               	ret

<second_index>:
               	sxtw	x3, w3
               	mov	x2, #0x0                // =0
               	cmp	w3, #0x8
               	b.lt	<addr>
               	and	x2, x3, #0xfffffffffffffff8
               	lsl	x7, x2, #2
               	sub	x8, x0, #0x10
               	mov	x4, #0x0                // =0
               	add	x5, x8, x4
               	ldp	q0, q1, [x5]
               	add	x6, x1, x4
               	ldp	q2, q3, [x6]
               	fadd	v0.4s, v0.4s, v2.4s
               	fadd	v1.4s, v1.4s, v3.4s
               	stp	q0, q1, [x5]
               	add	x4, x4, #0x20
               	cmp	x4, x7
               	b.ne	<addr>
               	sub	x4, x2, #0x4
               	cmp	w2, w3
               	b.ge	<addr>
               	ldr	s0, [x0, x4, lsl #2]
               	ldr	s1, [x1, x2, lsl #2]
               	fadd	s0, s0, s1
               	str	s0, [x0, x4, lsl #2]
               	add	x2, x2, #0x1
               	sub	x4, x2, #0x4
               	cmp	w2, w3
               	b.lt	<addr>
               	ret

<wrapping_index>:
               	mov	x2, #0x0                // =0
               	mov	w4, w3
               	cmp	w4, #0x8
               	cset	x6, hs
               	mov	x5, #0x4                // =4
               	movk	x5, #0x8000, lsl #16
               	cmp	w5, w4
               	csel	x4, x5, x4, lo
               	cmp	w4, #0x8
               	cset	x5, hs
               	mov	x7, #0xfffffffc         // =4294967292
               	and	x5, x6, x5
               	cbz	x5, <addr>
               	and	x4, x4, #0xfffffffffffffffc
               	lsl	x6, x4, #2
               	sub	x8, x0, #0x10
               	add	x5, x8, x6
               	add	x9, x1, x6
               	cmp	x5, x1
               	cset	x5, ls
               	cmp	x9, x8
               	cset	x9, ls
               	orr	x5, x5, x9
               	cbz	x5, <addr>
               	mov	x2, #0x0                // =0
               	add	x5, x8, x2
               	ldr	q0, [x5]
               	ldr	q1, [x1, x2]
               	add	v0.4s, v0.4s, v1.4s
               	str	q0, [x5]
               	add	x2, x2, #0x10
               	cmp	x2, x6
               	b.ne	<addr>
               	mov	x2, x4
               	add	x4, x2, x7
               	cmp	w2, w3
               	b.hs	<addr>
               	ldrsw	x5, [x0, w4, sxtw #2]
               	ldrsw	x6, [x1, x2, lsl #2]
               	add	x5, x5, x6
               	str	w5, [x0, w4, sxtw #2]
               	add	x2, x2, #0x1
               	add	x4, x2, x7
               	cmp	w2, w3
               	b.lo	<addr>
               	ret

<sum>:
               	mov	x2, x0
               	mov	x0, #0x0                // =0
               	movi	d0, #0000000000000000
               	cmp	x0, x1
               	b.ge	<addr>
               	ldr	d1, [x2], #0x8
               	fadd	d0, d0, d1
               	add	x0, x0, #0x1
               	cmp	x0, x1
               	b.lt	<addr>
               	ret

<dot>:
               	mov	x5, x0
               	mov	x0, #0x0                // =0
               	mov	x3, #0x0                // =0
               	sub	x4, x2, #0x8
               	mov	x17, #0xfff7            // =65527
               	movk	x17, #0x7fff, lsl #16
               	cmp	x4, x17
               	b.hi	<addr>
               	and	x3, x2, #0xfffffffffffffffc
               	lsl	x0, x3, #2
               	mov	x4, #0x0                // =0
               	movi	v0.2d, #0000000000000000
               	ldr	q1, [x5, x4]
               	ldr	q2, [x1, x4]
               	mul	v1.4s, v1.4s, v2.4s
               	add	v0.4s, v0.4s, v1.4s
               	add	x4, x4, #0x10
               	cmp	x4, x0
               	b.ne	<addr>
               	addv	s0, v0.4s
               	smov	x0, v0.s[0]
               	and	x2, x2, #0x3
               	b	<addr>
               	ldrsw	x6, [x6]
               	ldrsw	x4, [x4]
               	madd	x0, x6, x4, x0
               	add	x3, x3, #0x1
               	lsl	x4, x3, #2
               	add	x6, x5, x4
               	add	x4, x1, x4
               	subs	w2, w2, #0x1
               	b.hs	<addr>
               	ret

<every_other>:
               	mov	x3, #0x0                // =0
               	cmp	w3, w2
               	b.ge	<addr>
               	ldrsw	x4, [x0]
               	ldrsw	x5, [x1, x3, lsl #2]
               	add	x4, x4, x5
               	str	w4, [x0]
               	add	x3, x3, #0x1
               	add	x0, x0, #0x8
               	cmp	w3, w2
               	b.lt	<addr>
               	ret

<end_of>:
               	sxtw	x2, w2
               	mov	x3, #0x0                // =0
               	cmp	w2, #0x10
               	b.lt	<addr>
               	and	x3, x2, #0xfffffffffffffff0
               	lsl	x6, x3, #1
               	mov	x4, #0x0                // =0
               	add	x5, x1, x4
               	ldp	q0, q1, [x5]
               	add	x5, x0, x4
               	stp	q0, q1, [x5]
               	add	x4, x4, #0x20
               	cmp	x4, x6
               	b.ne	<addr>
               	lsl	x4, x3, #1
               	add	x5, x1, x4
               	add	x4, x0, x4
               	cmp	w3, w2
               	b.ge	<addr>
               	ldrsh	x5, [x5]
               	strh	w5, [x4]
               	add	x3, x3, #0x1
               	lsl	x4, x3, #1
               	add	x5, x1, x4
               	add	x4, x0, x4
               	cmp	w3, w2
               	b.lt	<addr>
               	mov	x0, x4
               	ret

<shifted>:
               	add	x3, x0, #0x4
               	mov	x2, #0x0                // =0
               	cmp	w2, w1
               	b.ge	<addr>
               	add	x3, x3, #0x4
               	ldrsw	x4, [x0], #0x4
               	add	x4, x4, #0x1
               	stur	w4, [x3, #-0x4]
               	add	x2, x2, #0x1
               	cmp	w2, w1
               	b.lt	<addr>
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0xd70
               	stp	x20, x21, [sp]
               	stp	x22, x23, [sp, #0x10]
               	stp	x24, x25, [sp, #0x20]
               	stp	x26, x27, [sp, #0x30]
               	str	x28, [sp, #0x40]
               	mov	x0, #-0x1               // =-1
               	add	x20, sp, #0xab8
               	add	x1, sp, #0x778
               	add	x24, x1, #0x8
               	add	x1, sp, #0x298
               	add	x25, x1, #0x8
               	add	x1, sp, #0x2f0
               	add	x26, x1, #0x40
               	add	x1, sp, #0x58
               	add	x27, x1, #0x40
               	add	x1, sp, #0x2f0
               	add	x28, x1, #0x40
               	str	w0, [sp, #0xd50]
               	b	<addr>
               	ldrsw	x0, [sp, #0xd50]
               	add	x0, x0, #0x1
               	str	w0, [sp, #0xd50]
               	ldrsw	x0, [sp, #0xd50]
               	cmp	w0, #0x43
               	b.gt	<addr>
               	mov	x0, #0xa0               // =160
               	add	x2, sp, #0xca8
               	add	x3, sp, #0x778
               	mov	x1, #0x0                // =0
               	adrp	x16, <page>
               	ldr	q0, [x16, #0xb0]
               	movi	v2.16b, #0x10
               	movi	v3.16b, #0x3
               	movi	v4.16b, #0x1
               	mul	v1.16b, v0.16b, v3.16b
               	add	v1.16b, v1.16b, v4.16b
               	str	q1, [x2, x1]
               	str	q1, [x3, x1]
               	add	v0.16b, v0.16b, v2.16b
               	add	x1, x1, #0x10
               	cmp	x1, #0xa0
               	b.ne	<addr>
               	cmp	w0, #0xa6
               	b.ge	<addr>
               	add	x2, sp, #0x778
               	add	x3, sp, #0xca8
               	add	x1, x0, x0, lsl #1
               	add	x1, x1, #0x1
               	and	x1, x1, #0xff
               	strb	w1, [x3, x0]
               	strb	w1, [x2, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0xa6
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	add	x2, sp, #0x298
               	mul	x1, x0, x0
               	mov	x17, #0x5c29            // =23593
               	movk	x17, #0x28f, lsl #16
               	mul	x3, x1, x17
               	lsr	x3, x3, #32
               	mov	x4, #0x64               // =100
               	msub	x1, x3, x4, x1
               	add	x1, x1, #0x2
               	strb	w1, [x2, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x53
               	b.lt	<addr>
               	add	x21, sp, #0x298
               	ldrsw	x2, [sp, #0xd50]
               	mov	x0, x24
               	mov	x1, x25
               	bl	<addr>
               	str	wzr, [sp, #0xd58]
               	b	<addr>
               	add	x0, sp, #0xca8
               	ldrsw	x1, [sp, #0xd58]
               	add	x1, x1, #0x8
               	ldrsw	x2, [sp, #0xd58]
               	add	x2, x2, #0x8
               	ldrb	w2, [x21, w2, sxtw]
               	strb	w2, [x0, w1, sxtw]
               	ldrsw	x0, [sp, #0xd58]
               	add	x0, x0, #0x1
               	str	w0, [sp, #0xd58]
               	ldrsw	x0, [sp, #0xd58]
               	ldrsw	x1, [sp, #0xd50]
               	cmp	w0, w1
               	b.lt	<addr>
               	ldrsw	x21, [sp, #0xd50]
               	add	x0, sp, #0x778
               	add	x1, sp, #0xca8
               	mov	x2, #0xa6               // =166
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
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	mov	x0, #0x0                // =0
               	add	x1, sp, #0x2f0
               	add	x2, sp, #0x820
               	add	x3, x0, x0, lsl #1
               	add	x3, x3, #0x1
               	scvtf	d0, x3
               	str	d0, [x2, x0, lsl #3]
               	str	d0, [x1, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0xa6
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	add	x2, sp, #0x58
               	mul	x1, x0, x0
               	mov	x17, #0x5c29            // =23593
               	movk	x17, #0x28f, lsl #16
               	mul	x3, x1, x17
               	lsr	x3, x3, #32
               	mov	x4, #0x64               // =100
               	msub	x1, x3, x4, x1
               	add	x1, x1, #0x2
               	scvtf	d0, x1
               	str	d0, [x2, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x53
               	b.lt	<addr>
               	add	x21, sp, #0x58
               	ldrsw	x2, [sp, #0xd50]
               	mov	x0, x26
               	mov	x1, x27
               	bl	<addr>
               	str	wzr, [sp, #0xd58]
               	b	<addr>
               	add	x0, sp, #0x820
               	ldrsw	x1, [sp, #0xd58]
               	add	x1, x1, #0x8
               	ldr	d0, [x0, w1, sxtw #3]
               	ldrsw	x2, [sp, #0xd58]
               	add	x2, x2, #0x8
               	ldr	d1, [x21, w2, sxtw #3]
               	fadd	d0, d0, d1
               	str	d0, [x0, w1, sxtw #3]
               	ldrsw	x0, [sp, #0xd58]
               	add	x0, x0, #0x1
               	str	w0, [sp, #0xd58]
               	ldrsw	x0, [sp, #0xd58]
               	ldrsw	x1, [sp, #0xd50]
               	cmp	w0, w1
               	b.lt	<addr>
               	ldrsw	x22, [sp, #0xd50]
               	add	x21, sp, #0x820
               	mov	x1, x21
               	add	x0, sp, #0x2f0
               	mov	x2, #0x530              // =1328
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x2, x22
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	add	x22, sp, #0x58
               	add	x1, x22, #0x40
               	mov	x23, #0x3               // =3
               	ldrsw	x3, [sp, #0xd50]
               	mov	x0, x28
               	mov	x2, x23
               	bl	<addr>
               	str	w23, [sp, #0xd58]
               	b	<addr>
               	ldrsw	x0, [sp, #0xd58]
               	add	x0, x0, #0x8
               	ldr	d0, [x21, w0, sxtw #3]
               	ldrsw	x1, [sp, #0xd58]
               	add	x1, x1, #0x8
               	sub	x1, x1, #0x3
               	ldr	d1, [x22, w1, sxtw #3]
               	fadd	d0, d0, d1
               	str	d0, [x21, w0, sxtw #3]
               	ldrsw	x0, [sp, #0xd58]
               	add	x0, x0, #0x1
               	str	w0, [sp, #0xd58]
               	ldrsw	x0, [sp, #0xd58]
               	ldrsw	x1, [sp, #0xd50]
               	cmp	w0, w1
               	b.lt	<addr>
               	ldrsw	x23, [sp, #0xd50]
               	add	x22, sp, #0x2f0
               	add	x21, sp, #0x820
               	mov	x0, x22
               	mov	x1, x21
               	mov	x2, #0x530              // =1328
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x2, x23
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	add	x0, x22, #0x40
               	add	x22, sp, #0x58
               	add	x1, x22, #0x40
               	mov	x23, #-0x5              // =-5
               	ldrsw	x3, [sp, #0xd50]
               	mov	x2, x23
               	bl	<addr>
               	str	w23, [sp, #0xd58]
               	b	<addr>
               	ldrsw	x0, [sp, #0xd58]
               	add	x0, x0, #0x8
               	ldr	d0, [x21, w0, sxtw #3]
               	ldrsw	x1, [sp, #0xd58]
               	add	x1, x1, #0x8
               	add	x1, x1, #0x5
               	ldr	d1, [x22, w1, sxtw #3]
               	fadd	d0, d0, d1
               	str	d0, [x21, w0, sxtw #3]
               	ldrsw	x0, [sp, #0xd58]
               	add	x0, x0, #0x1
               	str	w0, [sp, #0xd58]
               	ldrsw	x0, [sp, #0xd58]
               	ldrsw	x1, [sp, #0xd50]
               	cmp	w0, w1
               	b.lt	<addr>
               	ldrsw	x21, [sp, #0xd50]
               	add	x0, sp, #0x2f0
               	add	x1, sp, #0x820
               	mov	x2, #0x530              // =1328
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
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	str	xzr, [sp, #0xd60]
               	str	wzr, [sp, #0xd58]
               	b	<addr>
               	ldr	d0, [sp, #0xd60]
               	ldrsw	x0, [sp, #0xd58]
               	ldr	d1, [x22, x0, lsl #3]
               	fadd	d0, d0, d1
               	str	d0, [sp, #0xd60]
               	ldrsw	x0, [sp, #0xd58]
               	add	x0, x0, #0x1
               	str	w0, [sp, #0xd58]
               	ldrsw	x0, [sp, #0xd58]
               	ldrsw	x1, [sp, #0xd50]
               	cmp	w0, w1
               	b.lt	<addr>
               	ldrsw	x1, [sp, #0xd50]
               	add	x0, sp, #0x58
               	bl	<addr>
               	ldr	d1, [sp, #0xd60]
               	fcmp	d0, d1
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	ldrsw	x1, [sp, #0xd50]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x0                // =0
               	add	x1, sp, #0x588
               	add	x2, x0, x0, lsl #1
               	add	x2, x2, #0x1
               	scvtf	s0, x2
               	str	s0, [x20, x0, lsl #2]
               	str	s0, [x1, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0xa6
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	add	x2, sp, #0x1a0
               	mul	x1, x0, x0
               	mov	x17, #0x5c29            // =23593
               	movk	x17, #0x28f, lsl #16
               	mul	x3, x1, x17
               	lsr	x3, x3, #32
               	mov	x4, #0x64               // =100
               	msub	x1, x3, x4, x1
               	add	x1, x1, #0x2
               	scvtf	s0, x1
               	str	s0, [x2, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x53
               	b.lt	<addr>
               	add	x0, sp, #0x588
               	add	x0, x0, #0x20
               	add	x21, sp, #0x1a0
               	ldrsw	x3, [sp, #0xd50]
               	mov	x1, x21
               	mov	x2, #-0x4               // =-4
               	bl	<addr>
               	str	wzr, [sp, #0xd58]
               	b	<addr>
               	ldrsw	x0, [sp, #0xd58]
               	add	x0, x0, #0x4
               	ldr	s0, [x20, w0, sxtw #2]
               	ldrsw	x1, [sp, #0xd58]
               	ldr	s1, [x21, x1, lsl #2]
               	fadd	s0, s0, s1
               	str	s0, [x20, w0, sxtw #2]
               	ldrsw	x0, [sp, #0xd58]
               	add	x0, x0, #0x1
               	str	w0, [sp, #0xd58]
               	ldrsw	x0, [sp, #0xd58]
               	ldrsw	x1, [sp, #0xd50]
               	cmp	w0, w1
               	b.lt	<addr>
               	ldrsw	x22, [sp, #0xd50]
               	add	x21, sp, #0x588
               	mov	x0, x21
               	mov	x1, x20
               	mov	x2, #0x298              // =664
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x2, x22
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	mov	x0, #0xa0               // =160
               	add	x2, sp, #0xc00
               	add	x3, sp, #0x6d0
               	mov	x1, #0x0                // =0
               	adrp	x16, <page>
               	ldr	q0, [x16, #0xc0]
               	movi	v2.8h, #0x8
               	movi	v3.8h, #0x3
               	movi	v4.8h, #0x1
               	mul	v1.8h, v0.8h, v3.8h
               	add	v1.8h, v1.8h, v4.8h
               	str	q1, [x2, x1]
               	str	q1, [x3, x1]
               	add	v0.8h, v0.8h, v2.8h
               	add	x1, x1, #0x10
               	cmp	x1, #0x140
               	b.ne	<addr>
               	cmp	w0, #0xa6
               	b.ge	<addr>
               	add	x2, sp, #0x6d0
               	add	x3, sp, #0xc00
               	add	x1, x0, x0, lsl #1
               	add	x1, x1, #0x1
               	strh	w1, [x3, x0, lsl #1]
               	strh	w1, [x2, x0, lsl #1]
               	add	x0, x0, #0x1
               	cmp	w0, #0xa6
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	add	x2, sp, #0x248
               	mul	x1, x0, x0
               	mov	x17, #0x5c29            // =23593
               	movk	x17, #0x28f, lsl #16
               	mul	x3, x1, x17
               	lsr	x3, x3, #32
               	mov	x4, #0x64               // =100
               	msub	x1, x3, x4, x1
               	add	x1, x1, #0x2
               	strh	w1, [x2, x0, lsl #1]
               	add	x0, x0, #0x1
               	cmp	w0, #0x53
               	b.lt	<addr>
               	add	x23, sp, #0x6d0
               	add	x22, sp, #0x248
               	ldrsw	x2, [sp, #0xd50]
               	mov	x0, x23
               	mov	x1, x22
               	bl	<addr>
               	ldrsw	x1, [sp, #0xd50]
               	cmp	w1, #0x0
               	b.le	<addr>
               	ldrsw	x1, [sp, #0xd50]
               	add	x1, x23, x1, lsl #1
               	cmp	x0, x1
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	str	wzr, [sp, #0xd58]
               	b	<addr>
               	add	x0, sp, #0xc00
               	ldrsw	x1, [sp, #0xd58]
               	ldrsw	x2, [sp, #0xd58]
               	ldrsh	x2, [x22, x2, lsl #1]
               	strh	w2, [x0, x1, lsl #1]
               	ldrsw	x0, [sp, #0xd58]
               	add	x0, x0, #0x1
               	str	w0, [sp, #0xd58]
               	ldrsw	x0, [sp, #0xd58]
               	ldrsw	x1, [sp, #0xd50]
               	cmp	w0, w1
               	b.lt	<addr>
               	ldrsw	x22, [sp, #0xd50]
               	add	x0, sp, #0x6d0
               	add	x1, sp, #0xc00
               	mov	x2, #0x14c              // =332
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x2, x22
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	mov	x0, #0xa4               // =164
               	mov	x1, #0x0                // =0
               	adrp	x16, <page>
               	ldr	q0, [x16, #0xd0]
               	movi	v2.4s, #0x4
               	movi	v3.4s, #0x3
               	movi	v4.4s, #0x1
               	mul	v1.4s, v0.4s, v3.4s
               	add	v1.4s, v1.4s, v4.4s
               	str	q1, [x20, x1]
               	str	q1, [x21, x1]
               	add	v0.4s, v0.4s, v2.4s
               	add	x1, x1, #0x10
               	cmp	x1, #0x290
               	b.ne	<addr>
               	cmp	w0, #0xa6
               	b.ge	<addr>
               	add	x1, x0, x0, lsl #1
               	add	x1, x1, #0x1
               	str	w1, [x20, x0, lsl #2]
               	str	w1, [x21, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0xa6
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	add	x2, sp, #0x1a0
               	mul	x1, x0, x0
               	mov	x17, #0x5c29            // =23593
               	movk	x17, #0x28f, lsl #16
               	mul	x3, x1, x17
               	lsr	x3, x3, #32
               	mov	x4, #0x64               // =100
               	msub	x1, x3, x4, x1
               	add	x1, x1, #0x2
               	str	w1, [x2, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x53
               	b.lt	<addr>
               	ldrsw	x0, [sp, #0xd50]
               	tbnz	w0, #0x1f, <addr>
               	add	x0, sp, #0x588
               	add	x0, x0, #0x20
               	add	x21, sp, #0x1a0
               	ldrsw	x3, [sp, #0xd50]
               	mov	x1, x21
               	mov	x2, #0xfffffffc         // =4294967292
               	bl	<addr>
               	str	wzr, [sp, #0xd58]
               	b	<addr>
               	ldrsw	x0, [sp, #0xd58]
               	add	x0, x0, #0x4
               	ldrsw	x1, [x20, w0, sxtw #2]
               	ldrsw	x2, [sp, #0xd58]
               	ldrsw	x2, [x21, x2, lsl #2]
               	add	x1, x1, x2
               	str	w1, [x20, w0, sxtw #2]
               	ldrsw	x0, [sp, #0xd58]
               	add	x0, x0, #0x1
               	str	w0, [sp, #0xd58]
               	ldrsw	x0, [sp, #0xd58]
               	ldrsw	x1, [sp, #0xd50]
               	cmp	w0, w1
               	b.lt	<addr>
               	ldrsw	x23, [sp, #0xd50]
               	add	x22, sp, #0x588
               	mov	x0, x22
               	mov	x1, x20
               	mov	x2, #0x298              // =664
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x2, x23
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	str	wzr, [sp, #0xd68]
               	str	wzr, [sp, #0xd58]
               	b	<addr>
               	ldrsw	x0, [sp, #0xd68]
               	ldrsw	x1, [sp, #0xd58]
               	ldrsw	x1, [x22, x1, lsl #2]
               	ldrsw	x2, [sp, #0xd58]
               	ldrsw	x2, [x21, x2, lsl #2]
               	madd	x0, x1, x2, x0
               	str	w0, [sp, #0xd68]
               	ldrsw	x0, [sp, #0xd58]
               	add	x0, x0, #0x1
               	str	w0, [sp, #0xd58]
               	ldrsw	x0, [sp, #0xd58]
               	ldrsw	x1, [sp, #0xd50]
               	cmp	w0, w1
               	b.lt	<addr>
               	ldrsw	x2, [sp, #0xd50]
               	add	x0, sp, #0x588
               	add	x1, sp, #0x1a0
               	bl	<addr>
               	ldrsw	x1, [sp, #0xd68]
               	cmp	w0, w1
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	ldrsw	x1, [sp, #0xd50]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	add	x22, sp, #0x588
               	add	x21, sp, #0x1a0
               	ldrsw	x2, [sp, #0xd50]
               	mov	x0, x22
               	mov	x1, x21
               	bl	<addr>
               	ldrsw	x1, [sp, #0xd50]
               	cmp	w1, #0x0
               	b.le	<addr>
               	ldrsw	x1, [sp, #0xd50]
               	lsl	x1, x1, #1
               	sxtw	x1, w1
               	add	x1, x22, x1, lsl #2
               	cmp	x0, x1
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	str	wzr, [sp, #0xd58]
               	b	<addr>
               	ldrsw	x0, [sp, #0xd58]
               	lsl	x0, x0, #1
               	ldrsw	x1, [x20, w0, sxtw #2]
               	ldrsw	x2, [sp, #0xd58]
               	ldrsw	x2, [x21, x2, lsl #2]
               	add	x1, x1, x2
               	str	w1, [x20, w0, sxtw #2]
               	ldrsw	x0, [sp, #0xd58]
               	add	x0, x0, #0x1
               	str	w0, [sp, #0xd58]
               	ldrsw	x0, [sp, #0xd58]
               	ldrsw	x1, [sp, #0xd50]
               	cmp	w0, w1
               	b.lt	<addr>
               	ldrsw	x21, [sp, #0xd50]
               	mov	x1, x20
               	add	x0, sp, #0x588
               	mov	x2, #0x298              // =664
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
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	ldrsw	x1, [sp, #0xd50]
               	add	x0, sp, #0x588
               	bl	<addr>
               	str	wzr, [sp, #0xd58]
               	b	<addr>
               	ldrsw	x0, [sp, #0xd58]
               	add	x0, x0, #0x1
               	ldrsw	x1, [sp, #0xd58]
               	ldrsw	x1, [x20, x1, lsl #2]
               	add	x1, x1, #0x1
               	str	w1, [x20, w0, sxtw #2]
               	ldrsw	x0, [sp, #0xd58]
               	add	x0, x0, #0x1
               	str	w0, [sp, #0xd58]
               	ldrsw	x0, [sp, #0xd58]
               	ldrsw	x1, [sp, #0xd50]
               	cmp	w0, w1
               	b.lt	<addr>
               	ldrsw	x21, [sp, #0xd50]
               	mov	x1, x20
               	add	x0, sp, #0x588
               	mov	x2, #0x298              // =664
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
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	b	<addr>
               	mov	x1, #0x0                // =0
               	b	<addr>
               	mov	x1, #0x0                // =0
               	b	<addr>
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x20]
               	cmp	w0, #0x0
               	cset	x0, ne
               	ldr	x28, [sp, #0x40]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0xd70
               	ldp	x29, x30, [sp], #0x10
               	ret
