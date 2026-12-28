
vector_wider_than_the_registers.aarch64:	file format elf64-littleaarch64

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

<ops_s8x32>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x40
               	mov	x3, sp
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x3]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x3, #0x10]
               	add	x1, sp, #0x20
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldr	q0, [sp]
               	ldr	q1, [x2]
               	add	v0.16b, v0.16b, v1.16b
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [x2, #0x10]
               	add	v1.16b, v1.16b, v2.16b
               	str	q0, [x0]
               	str	q1, [x0, #0x10]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x20]
               	sub	v0.16b, v0.16b, v1.16b
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [sp, #0x30]
               	sub	v1.16b, v1.16b, v2.16b
               	str	q0, [x0, #0x20]
               	str	q1, [x0, #0x30]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x20]
               	mul	v0.16b, v0.16b, v1.16b
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [sp, #0x30]
               	mul	v1.16b, v1.16b, v2.16b
               	str	q0, [x0, #0x40]
               	str	q1, [x0, #0x50]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x20]
               	and	v0.16b, v0.16b, v1.16b
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [sp, #0x30]
               	and	v1.16b, v1.16b, v2.16b
               	str	q0, [x0, #0x60]
               	str	q1, [x0, #0x70]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x20]
               	orr	v0.16b, v0.16b, v1.16b
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [sp, #0x30]
               	orr	v1.16b, v1.16b, v2.16b
               	str	q0, [x0, #0x80]
               	str	q1, [x0, #0x90]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x20]
               	eor	v0.16b, v0.16b, v1.16b
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [sp, #0x30]
               	eor	v1.16b, v1.16b, v2.16b
               	str	q0, [x0, #0xa0]
               	str	q1, [x0, #0xb0]
               	ldr	q0, [sp]
               	neg	v0.16b, v0.16b
               	ldr	q1, [sp, #0x10]
               	neg	v1.16b, v1.16b
               	str	q0, [x0, #0xc0]
               	str	q1, [x0, #0xd0]
               	ldr	q0, [sp]
               	mvn	v0.16b, v0.16b
               	ldr	q1, [sp, #0x10]
               	mvn	v1.16b, v1.16b
               	str	q0, [x0, #0xe0]
               	str	q1, [x0, #0xf0]
               	ldr	q0, [sp]
               	shl	v0.16b, v0.16b, #0x3
               	ldr	q1, [sp, #0x10]
               	shl	v1.16b, v1.16b, #0x3
               	str	q0, [x0, #0x100]
               	str	q1, [x0, #0x110]
               	ldr	q0, [sp]
               	sshr	v0.16b, v0.16b, #0x5
               	ldr	q1, [sp, #0x10]
               	sshr	v1.16b, v1.16b, #0x5
               	str	q0, [x0, #0x120]
               	str	q1, [x0, #0x130]
               	ldr	q0, [sp, #0x20]
               	ldr	q1, [sp]
               	cmgt	v0.16b, v0.16b, v1.16b
               	ldr	q1, [sp, #0x30]
               	ldr	q2, [sp, #0x10]
               	cmgt	v1.16b, v1.16b, v2.16b
               	str	q0, [x0, #0x140]
               	str	q1, [x0, #0x150]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x20]
               	cmge	v0.16b, v0.16b, v1.16b
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [sp, #0x30]
               	cmge	v1.16b, v1.16b, v2.16b
               	str	q0, [x0, #0x160]
               	str	q1, [x0, #0x170]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x20]
               	cmeq	v0.16b, v0.16b, v1.16b
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [sp, #0x30]
               	cmeq	v1.16b, v1.16b, v2.16b
               	str	q0, [x0, #0x180]
               	str	q1, [x0, #0x190]
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret

<check_s8x32>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x220
               	stp	x20, x21, [sp]
               	stp	x22, x23, [sp, #0x10]
               	stp	x24, x25, [sp, #0x20]
               	stp	x26, x27, [sp, #0x30]
               	mov	x0, #0x0                // =0
               	mov	x6, #0x5556             // =21846
               	movk	x6, #0x5555, lsl #16
               	mov	x4, #0x814f             // =33103
               	movk	x4, #0xf767, lsl #16
               	movk	x4, #0x7b7e, lsl #32
               	movk	x4, #0x1405, lsl #48
               	mov	x5, #0x7f2d             // =32557
               	movk	x5, #0x4c95, lsl #16
               	movk	x5, #0xf42d, lsl #32
               	movk	x5, #0x5851, lsl #48
               	adrp	x1, <page>
               	add	x7, sp, #0x60
               	add	x8, sp, #0x40
               	b	<addr>
               	strb	w2, [x7, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x20
               	b.ge	<addr>
               	ldr	x2, [x1, #0x10]
               	mul	x2, x2, x5
               	add	x2, x2, x4
               	str	x2, [x1, #0x10]
               	lsr	x3, x2, #11
               	sxtb	x2, w3
               	strb	w3, [x8, x0]
               	mul	x3, x0, x6
               	lsr	x3, x3, #32
               	add	x3, x3, x3, lsl #1
               	sub	x3, x0, x3
               	cbz	x3, <addr>
               	ldr	x2, [x1, #0x10]
               	mul	x2, x2, x5
               	add	x2, x2, x4
               	str	x2, [x1, #0x10]
               	lsr	x2, x2, #11
               	sxtb	x2, w2
               	b	<addr>
               	add	x20, sp, #0x40
               	add	x21, sp, #0x60
               	mov	x1, x20
               	mov	x2, x21
               	add	x0, sp, #0x80
               	bl	<addr>
               	mov	x4, #0x0                // =0
               	add	x2, sp, #0x80
               	add	x5, x2, #0x20
               	add	x6, x2, #0x40
               	add	x7, x2, #0x60
               	add	x8, x2, #0x80
               	add	x9, x2, #0xa0
               	mov	x0, x4
               	ldrsb	x1, [x20, x0]
               	ldrsb	x3, [x21, x0]
               	add	x10, x1, x3
               	sxtb	x10, w10
               	sub	x11, x1, x3
               	sxtb	x11, w11
               	mul	x12, x1, x3
               	sxtb	x12, w12
               	and	x13, x1, x3
               	sxtb	x13, w13
               	orr	x14, x1, x3
               	eor	x15, x1, x3
               	neg	x3, x1
               	sxtb	x22, w3
               	mvn	x23, x1
               	lsl	x1, x1, #3
               	sxtb	x24, w1
               	ldrsb	x1, [x20, x0]
               	asr	x25, x1, #5
               	add	x3, sp, #0x60
               	ldrsb	x3, [x3, x0]
               	cmp	w1, w3
               	cset	x1, lt
               	neg	x1, x1
               	add	x26, sp, #0x40
               	ldrsb	x26, [x26, x0]
               	cmp	w26, w3
               	cset	x3, ge
               	neg	x3, x3
               	add	x26, sp, #0x40
               	ldrsb	x26, [x26, x0]
               	add	x27, sp, #0x60
               	ldrsb	x27, [x27, x0]
               	cmp	w26, w27
               	cset	x26, eq
               	neg	x26, x26
               	ldrsb	x27, [x2, x0]
               	cmp	w27, w10
               	b.ne	<addr>
               	mov	x27, #0x1               // =1
               	ldrsb	x10, [x5, x0]
               	cmp	w10, w11
               	b.ne	<addr>
               	mov	x11, #0x2               // =2
               	ldrsb	x10, [x6, x0]
               	cmp	w10, w12
               	b.ne	<addr>
               	mov	x11, #0x3               // =3
               	ldrsb	x10, [x7, x0]
               	cmp	w10, w13
               	b.ne	<addr>
               	mov	x11, #0x4               // =4
               	ldrsb	x10, [x8, x0]
               	cmp	w10, w14
               	b.ne	<addr>
               	mov	x11, #0x5               // =5
               	ldrsb	x10, [x9, x0]
               	cmp	w10, w15
               	b.ne	<addr>
               	mov	x11, #0x6               // =6
               	add	x10, x2, #0xc0
               	ldrsb	x10, [x10, x0]
               	cmp	w10, w22
               	b.ne	<addr>
               	mov	x11, #0x7               // =7
               	add	x10, x2, #0xe0
               	ldrsb	x10, [x10, x0]
               	cmp	w10, w23
               	b.ne	<addr>
               	mov	x11, #0x8               // =8
               	add	x10, x2, #0x100
               	ldrsb	x10, [x10, x0]
               	cmp	w10, w24
               	b.ne	<addr>
               	mov	x11, #0x9               // =9
               	add	x10, x2, #0x120
               	ldrsb	x10, [x10, x0]
               	cmp	w10, w25
               	b.ne	<addr>
               	mov	x11, #0xa               // =10
               	add	x10, x2, #0x140
               	ldrsb	x10, [x10, x0]
               	cmp	w10, w1
               	b.ne	<addr>
               	mov	x10, #0xb               // =11
               	add	x1, x2, #0x160
               	ldrsb	x1, [x1, x0]
               	cmp	w1, w3
               	b.ne	<addr>
               	mov	x3, #0xc                // =12
               	add	x1, x2, #0x180
               	ldrsb	x1, [x1, x0]
               	cmp	w1, w26
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x20
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x220
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x4, x3
               	add	x0, x4, #0x10
               	add	x0, x0, #0x1
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x220
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x4, x10
               	b	<addr>
               	mov	x4, x11
               	b	<addr>
               	mov	x4, x11
               	b	<addr>
               	mov	x4, x11
               	b	<addr>
               	mov	x4, x11
               	b	<addr>
               	mov	x4, x11
               	b	<addr>
               	mov	x4, x11
               	b	<addr>
               	mov	x4, x11
               	b	<addr>
               	mov	x4, x11
               	b	<addr>
               	mov	x4, x11
               	b	<addr>
               	mov	x4, x27
               	b	<addr>

<ops_u8x64>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x80
               	mov	x3, sp
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x3]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x3, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x3, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x3, #0x30]
               	add	x1, sp, #0x40
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x2, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	ldp	x16, x17, [x2, #0x30]
               	stp	x16, x17, [x1, #0x30]
               	ldr	q0, [sp]
               	ldr	q1, [x2]
               	add	v0.16b, v0.16b, v1.16b
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [x2, #0x10]
               	add	v1.16b, v1.16b, v2.16b
               	ldr	q2, [sp, #0x20]
               	ldr	q3, [x2, #0x20]
               	add	v2.16b, v2.16b, v3.16b
               	ldr	q3, [sp, #0x30]
               	ldr	q4, [x2, #0x30]
               	add	v3.16b, v3.16b, v4.16b
               	str	q0, [x0]
               	str	q1, [x0, #0x10]
               	str	q2, [x0, #0x20]
               	str	q3, [x0, #0x30]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x40]
               	sub	v0.16b, v0.16b, v1.16b
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [sp, #0x50]
               	sub	v1.16b, v1.16b, v2.16b
               	ldr	q2, [sp, #0x20]
               	ldr	q3, [sp, #0x60]
               	sub	v2.16b, v2.16b, v3.16b
               	ldr	q3, [sp, #0x30]
               	ldr	q4, [sp, #0x70]
               	sub	v3.16b, v3.16b, v4.16b
               	str	q0, [x0, #0x40]
               	str	q1, [x0, #0x50]
               	str	q2, [x0, #0x60]
               	str	q3, [x0, #0x70]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x40]
               	mul	v0.16b, v0.16b, v1.16b
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [sp, #0x50]
               	mul	v1.16b, v1.16b, v2.16b
               	ldr	q2, [sp, #0x20]
               	ldr	q3, [sp, #0x60]
               	mul	v2.16b, v2.16b, v3.16b
               	ldr	q3, [sp, #0x30]
               	ldr	q4, [sp, #0x70]
               	mul	v3.16b, v3.16b, v4.16b
               	str	q0, [x0, #0x80]
               	str	q1, [x0, #0x90]
               	str	q2, [x0, #0xa0]
               	str	q3, [x0, #0xb0]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x40]
               	and	v0.16b, v0.16b, v1.16b
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [sp, #0x50]
               	and	v1.16b, v1.16b, v2.16b
               	ldr	q2, [sp, #0x20]
               	ldr	q3, [sp, #0x60]
               	and	v2.16b, v2.16b, v3.16b
               	ldr	q3, [sp, #0x30]
               	ldr	q4, [sp, #0x70]
               	and	v3.16b, v3.16b, v4.16b
               	str	q0, [x0, #0xc0]
               	str	q1, [x0, #0xd0]
               	str	q2, [x0, #0xe0]
               	str	q3, [x0, #0xf0]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x40]
               	orr	v0.16b, v0.16b, v1.16b
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [sp, #0x50]
               	orr	v1.16b, v1.16b, v2.16b
               	ldr	q2, [sp, #0x20]
               	ldr	q3, [sp, #0x60]
               	orr	v2.16b, v2.16b, v3.16b
               	ldr	q3, [sp, #0x30]
               	ldr	q4, [sp, #0x70]
               	orr	v3.16b, v3.16b, v4.16b
               	str	q0, [x0, #0x100]
               	str	q1, [x0, #0x110]
               	str	q2, [x0, #0x120]
               	str	q3, [x0, #0x130]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x40]
               	eor	v0.16b, v0.16b, v1.16b
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [sp, #0x50]
               	eor	v1.16b, v1.16b, v2.16b
               	ldr	q2, [sp, #0x20]
               	ldr	q3, [sp, #0x60]
               	eor	v2.16b, v2.16b, v3.16b
               	ldr	q3, [sp, #0x30]
               	ldr	q4, [sp, #0x70]
               	eor	v3.16b, v3.16b, v4.16b
               	str	q0, [x0, #0x140]
               	str	q1, [x0, #0x150]
               	str	q2, [x0, #0x160]
               	str	q3, [x0, #0x170]
               	ldr	q0, [sp]
               	neg	v0.16b, v0.16b
               	ldr	q1, [sp, #0x10]
               	neg	v1.16b, v1.16b
               	ldr	q2, [sp, #0x20]
               	neg	v2.16b, v2.16b
               	ldr	q3, [sp, #0x30]
               	neg	v3.16b, v3.16b
               	str	q0, [x0, #0x180]
               	str	q1, [x0, #0x190]
               	str	q2, [x0, #0x1a0]
               	str	q3, [x0, #0x1b0]
               	ldr	q0, [sp]
               	mvn	v0.16b, v0.16b
               	ldr	q1, [sp, #0x10]
               	mvn	v1.16b, v1.16b
               	ldr	q2, [sp, #0x20]
               	mvn	v2.16b, v2.16b
               	ldr	q3, [sp, #0x30]
               	mvn	v3.16b, v3.16b
               	str	q0, [x0, #0x1c0]
               	str	q1, [x0, #0x1d0]
               	str	q2, [x0, #0x1e0]
               	str	q3, [x0, #0x1f0]
               	ldr	q0, [sp]
               	shl	v0.16b, v0.16b, #0x3
               	ldr	q1, [sp, #0x10]
               	shl	v1.16b, v1.16b, #0x3
               	ldr	q2, [sp, #0x20]
               	shl	v2.16b, v2.16b, #0x3
               	ldr	q3, [sp, #0x30]
               	shl	v3.16b, v3.16b, #0x3
               	str	q0, [x0, #0x200]
               	str	q1, [x0, #0x210]
               	str	q2, [x0, #0x220]
               	str	q3, [x0, #0x230]
               	ldr	q0, [sp]
               	ushr	v0.16b, v0.16b, #0x5
               	ldr	q1, [sp, #0x10]
               	ushr	v1.16b, v1.16b, #0x5
               	ldr	q2, [sp, #0x20]
               	ushr	v2.16b, v2.16b, #0x5
               	ldr	q3, [sp, #0x30]
               	ushr	v3.16b, v3.16b, #0x5
               	str	q0, [x0, #0x240]
               	str	q1, [x0, #0x250]
               	str	q2, [x0, #0x260]
               	str	q3, [x0, #0x270]
               	ldr	q0, [sp, #0x40]
               	ldr	q1, [sp]
               	cmhi	v0.16b, v0.16b, v1.16b
               	ldr	q1, [sp, #0x50]
               	ldr	q2, [sp, #0x10]
               	cmhi	v1.16b, v1.16b, v2.16b
               	ldr	q2, [sp, #0x60]
               	ldr	q3, [sp, #0x20]
               	cmhi	v2.16b, v2.16b, v3.16b
               	ldr	q3, [sp, #0x70]
               	ldr	q4, [sp, #0x30]
               	cmhi	v3.16b, v3.16b, v4.16b
               	str	q0, [x0, #0x280]
               	str	q1, [x0, #0x290]
               	str	q2, [x0, #0x2a0]
               	str	q3, [x0, #0x2b0]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x40]
               	cmhs	v0.16b, v0.16b, v1.16b
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [sp, #0x50]
               	cmhs	v1.16b, v1.16b, v2.16b
               	ldr	q2, [sp, #0x20]
               	ldr	q3, [sp, #0x60]
               	cmhs	v2.16b, v2.16b, v3.16b
               	ldr	q3, [sp, #0x30]
               	ldr	q4, [sp, #0x70]
               	cmhs	v3.16b, v3.16b, v4.16b
               	str	q0, [x0, #0x2c0]
               	str	q1, [x0, #0x2d0]
               	str	q2, [x0, #0x2e0]
               	str	q3, [x0, #0x2f0]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x40]
               	cmeq	v0.16b, v0.16b, v1.16b
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [sp, #0x50]
               	cmeq	v1.16b, v1.16b, v2.16b
               	ldr	q2, [sp, #0x20]
               	ldr	q3, [sp, #0x60]
               	cmeq	v2.16b, v2.16b, v3.16b
               	ldr	q3, [sp, #0x30]
               	ldr	q4, [sp, #0x70]
               	cmeq	v3.16b, v3.16b, v4.16b
               	str	q0, [x0, #0x300]
               	str	q1, [x0, #0x310]
               	str	q2, [x0, #0x320]
               	str	q3, [x0, #0x330]
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret

<check_u8x64>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x400
               	stp	x20, x21, [sp]
               	stp	x22, x23, [sp, #0x10]
               	stp	x24, x25, [sp, #0x20]
               	stp	x26, x27, [sp, #0x30]
               	mov	x0, #0x0                // =0
               	mov	x5, #0x5556             // =21846
               	movk	x5, #0x5555, lsl #16
               	mov	x3, #0x814f             // =33103
               	movk	x3, #0xf767, lsl #16
               	movk	x3, #0x7b7e, lsl #32
               	movk	x3, #0x1405, lsl #48
               	mov	x4, #0x7f2d             // =32557
               	movk	x4, #0x4c95, lsl #16
               	movk	x4, #0xf42d, lsl #32
               	movk	x4, #0x5851, lsl #48
               	adrp	x2, <page>
               	add	x6, sp, #0x80
               	add	x7, sp, #0x40
               	b	<addr>
               	strb	w1, [x6, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x40
               	b.ge	<addr>
               	ldr	x1, [x2, #0x10]
               	mul	x1, x1, x4
               	add	x1, x1, x3
               	str	x1, [x2, #0x10]
               	ubfx	x1, x1, #11, #8
               	strb	w1, [x7, x0]
               	mul	x8, x0, x5
               	lsr	x8, x8, #32
               	add	x8, x8, x8, lsl #1
               	sub	x8, x0, x8
               	cbz	x8, <addr>
               	ldr	x1, [x2, #0x10]
               	mul	x1, x1, x4
               	add	x1, x1, x3
               	str	x1, [x2, #0x10]
               	ubfx	x1, x1, #11, #8
               	b	<addr>
               	add	x20, sp, #0x40
               	add	x21, sp, #0x80
               	mov	x1, x20
               	mov	x2, x21
               	add	x0, sp, #0xc0
               	bl	<addr>
               	mov	x4, #0x0                // =0
               	add	x2, sp, #0xc0
               	add	x5, x2, #0x40
               	add	x6, x2, #0x80
               	add	x7, x2, #0xc0
               	add	x8, x2, #0x100
               	add	x9, x2, #0x140
               	mov	x0, x4
               	ldrb	w1, [x20, x0]
               	ldrb	w3, [x21, x0]
               	add	x10, x1, x3
               	and	x10, x10, #0xff
               	sub	x11, x1, x3
               	and	x11, x11, #0xff
               	mul	x12, x1, x3
               	and	x12, x12, #0xff
               	and	x13, x1, x3
               	orr	x14, x1, x3
               	eor	x15, x1, x3
               	neg	x3, x1
               	and	x22, x3, #0xff
               	mvn	x3, x1
               	and	x23, x3, #0xff
               	lsl	x1, x1, #3
               	and	x24, x1, #0xff
               	ldrb	w1, [x20, x0]
               	lsr	x25, x1, #5
               	add	x3, sp, #0x80
               	ldrb	w3, [x3, x0]
               	cmp	w1, w3
               	cset	x1, lt
               	neg	x1, x1
               	and	x1, x1, #0xff
               	add	x26, sp, #0x40
               	ldrb	w26, [x26, x0]
               	cmp	w26, w3
               	cset	x3, ge
               	neg	x3, x3
               	and	x3, x3, #0xff
               	add	x26, sp, #0x40
               	ldrb	w26, [x26, x0]
               	add	x27, sp, #0x80
               	ldrb	w27, [x27, x0]
               	cmp	w26, w27
               	cset	x26, eq
               	neg	x26, x26
               	and	x26, x26, #0xff
               	ldrb	w27, [x2, x0]
               	cmp	w27, w10
               	b.ne	<addr>
               	mov	x27, #0x1               // =1
               	ldrb	w10, [x5, x0]
               	cmp	w10, w11
               	b.ne	<addr>
               	mov	x11, #0x2               // =2
               	ldrb	w10, [x6, x0]
               	cmp	w10, w12
               	b.ne	<addr>
               	mov	x11, #0x3               // =3
               	ldrb	w10, [x7, x0]
               	cmp	w10, w13
               	b.ne	<addr>
               	mov	x11, #0x4               // =4
               	ldrb	w10, [x8, x0]
               	cmp	w10, w14
               	b.ne	<addr>
               	mov	x11, #0x5               // =5
               	ldrb	w10, [x9, x0]
               	cmp	w10, w15
               	b.ne	<addr>
               	mov	x11, #0x6               // =6
               	add	x10, x2, #0x180
               	ldrb	w10, [x10, x0]
               	cmp	w10, w22
               	b.ne	<addr>
               	mov	x11, #0x7               // =7
               	add	x10, x2, #0x1c0
               	ldrb	w10, [x10, x0]
               	cmp	w10, w23
               	b.ne	<addr>
               	mov	x11, #0x8               // =8
               	add	x10, x2, #0x200
               	ldrb	w10, [x10, x0]
               	cmp	w10, w24
               	b.ne	<addr>
               	mov	x11, #0x9               // =9
               	add	x10, x2, #0x240
               	ldrb	w10, [x10, x0]
               	cmp	w10, w25
               	b.ne	<addr>
               	mov	x11, #0xa               // =10
               	add	x10, x2, #0x280
               	ldrb	w10, [x10, x0]
               	cmp	w10, w1
               	b.ne	<addr>
               	mov	x10, #0xb               // =11
               	add	x1, x2, #0x2c0
               	ldrb	w1, [x1, x0]
               	cmp	w1, w3
               	b.ne	<addr>
               	mov	x3, #0xc                // =12
               	add	x1, x2, #0x300
               	ldrb	w1, [x1, x0]
               	cmp	w1, w26
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x40
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x400
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x4, x3
               	add	x0, x4, #0x20
               	add	x0, x0, #0x1
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x400
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x4, x10
               	b	<addr>
               	mov	x4, x11
               	b	<addr>
               	mov	x4, x11
               	b	<addr>
               	mov	x4, x11
               	b	<addr>
               	mov	x4, x11
               	b	<addr>
               	mov	x4, x11
               	b	<addr>
               	mov	x4, x11
               	b	<addr>
               	mov	x4, x11
               	b	<addr>
               	mov	x4, x11
               	b	<addr>
               	mov	x4, x11
               	b	<addr>
               	mov	x4, x27
               	b	<addr>

<ops_u16x16>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x40
               	mov	x3, sp
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x3]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x3, #0x10]
               	add	x1, sp, #0x20
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldr	q0, [sp]
               	ldr	q1, [x2]
               	add	v0.8h, v0.8h, v1.8h
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [x2, #0x10]
               	add	v1.8h, v1.8h, v2.8h
               	str	q0, [x0]
               	str	q1, [x0, #0x10]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x20]
               	sub	v0.8h, v0.8h, v1.8h
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [sp, #0x30]
               	sub	v1.8h, v1.8h, v2.8h
               	str	q0, [x0, #0x20]
               	str	q1, [x0, #0x30]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x20]
               	mul	v0.8h, v0.8h, v1.8h
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [sp, #0x30]
               	mul	v1.8h, v1.8h, v2.8h
               	str	q0, [x0, #0x40]
               	str	q1, [x0, #0x50]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x20]
               	and	v0.16b, v0.16b, v1.16b
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [sp, #0x30]
               	and	v1.16b, v1.16b, v2.16b
               	str	q0, [x0, #0x60]
               	str	q1, [x0, #0x70]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x20]
               	orr	v0.16b, v0.16b, v1.16b
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [sp, #0x30]
               	orr	v1.16b, v1.16b, v2.16b
               	str	q0, [x0, #0x80]
               	str	q1, [x0, #0x90]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x20]
               	eor	v0.16b, v0.16b, v1.16b
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [sp, #0x30]
               	eor	v1.16b, v1.16b, v2.16b
               	str	q0, [x0, #0xa0]
               	str	q1, [x0, #0xb0]
               	ldr	q0, [sp]
               	neg	v0.8h, v0.8h
               	ldr	q1, [sp, #0x10]
               	neg	v1.8h, v1.8h
               	str	q0, [x0, #0xc0]
               	str	q1, [x0, #0xd0]
               	ldr	q0, [sp]
               	mvn	v0.16b, v0.16b
               	ldr	q1, [sp, #0x10]
               	mvn	v1.16b, v1.16b
               	str	q0, [x0, #0xe0]
               	str	q1, [x0, #0xf0]
               	ldr	q0, [sp]
               	shl	v0.8h, v0.8h, #0x3
               	ldr	q1, [sp, #0x10]
               	shl	v1.8h, v1.8h, #0x3
               	str	q0, [x0, #0x100]
               	str	q1, [x0, #0x110]
               	ldr	q0, [sp]
               	ushr	v0.8h, v0.8h, #0x5
               	ldr	q1, [sp, #0x10]
               	ushr	v1.8h, v1.8h, #0x5
               	str	q0, [x0, #0x120]
               	str	q1, [x0, #0x130]
               	ldr	q0, [sp, #0x20]
               	ldr	q1, [sp]
               	cmhi	v0.8h, v0.8h, v1.8h
               	ldr	q1, [sp, #0x30]
               	ldr	q2, [sp, #0x10]
               	cmhi	v1.8h, v1.8h, v2.8h
               	str	q0, [x0, #0x140]
               	str	q1, [x0, #0x150]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x20]
               	cmhs	v0.8h, v0.8h, v1.8h
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [sp, #0x30]
               	cmhs	v1.8h, v1.8h, v2.8h
               	str	q0, [x0, #0x160]
               	str	q1, [x0, #0x170]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x20]
               	cmeq	v0.8h, v0.8h, v1.8h
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [sp, #0x30]
               	cmeq	v1.8h, v1.8h, v2.8h
               	str	q0, [x0, #0x180]
               	str	q1, [x0, #0x190]
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret

<check_u16x16>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x220
               	stp	x20, x21, [sp]
               	stp	x22, x23, [sp, #0x10]
               	stp	x24, x25, [sp, #0x20]
               	stp	x26, x27, [sp, #0x30]
               	mov	x0, #0x0                // =0
               	mov	x5, #0x5556             // =21846
               	movk	x5, #0x5555, lsl #16
               	mov	x3, #0x814f             // =33103
               	movk	x3, #0xf767, lsl #16
               	movk	x3, #0x7b7e, lsl #32
               	movk	x3, #0x1405, lsl #48
               	mov	x4, #0x7f2d             // =32557
               	movk	x4, #0x4c95, lsl #16
               	movk	x4, #0xf42d, lsl #32
               	movk	x4, #0x5851, lsl #48
               	adrp	x2, <page>
               	add	x6, sp, #0x60
               	add	x7, sp, #0x40
               	b	<addr>
               	strh	w1, [x6, x0, lsl #1]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.ge	<addr>
               	ldr	x1, [x2, #0x10]
               	mul	x1, x1, x4
               	add	x1, x1, x3
               	str	x1, [x2, #0x10]
               	ubfx	x1, x1, #11, #16
               	strh	w1, [x7, x0, lsl #1]
               	mul	x8, x0, x5
               	lsr	x8, x8, #32
               	add	x8, x8, x8, lsl #1
               	sub	x8, x0, x8
               	cbz	x8, <addr>
               	ldr	x1, [x2, #0x10]
               	mul	x1, x1, x4
               	add	x1, x1, x3
               	str	x1, [x2, #0x10]
               	ubfx	x1, x1, #11, #16
               	b	<addr>
               	add	x20, sp, #0x40
               	add	x21, sp, #0x60
               	mov	x1, x20
               	mov	x2, x21
               	add	x0, sp, #0x80
               	bl	<addr>
               	mov	x4, #0x0                // =0
               	add	x2, sp, #0x80
               	add	x5, x2, #0x20
               	add	x6, x2, #0x40
               	add	x7, x2, #0x60
               	add	x8, x2, #0x80
               	add	x9, x2, #0xa0
               	mov	x0, x4
               	ldrh	w1, [x20, x0, lsl #1]
               	ldrh	w3, [x21, x0, lsl #1]
               	add	x10, x1, x3
               	and	x10, x10, #0xffff
               	sub	x11, x1, x3
               	and	x11, x11, #0xffff
               	mul	x12, x1, x3
               	and	x12, x12, #0xffff
               	and	x13, x1, x3
               	orr	x14, x1, x3
               	eor	x15, x1, x3
               	neg	x3, x1
               	and	x22, x3, #0xffff
               	mvn	x3, x1
               	and	x23, x3, #0xffff
               	lsl	x1, x1, #3
               	and	x24, x1, #0xffff
               	ldrh	w1, [x20, x0, lsl #1]
               	lsr	x25, x1, #5
               	add	x3, sp, #0x60
               	ldrh	w3, [x3, x0, lsl #1]
               	cmp	w1, w3
               	cset	x1, lt
               	neg	x1, x1
               	and	x1, x1, #0xffff
               	add	x26, sp, #0x40
               	ldrh	w26, [x26, x0, lsl #1]
               	cmp	w26, w3
               	cset	x3, ge
               	neg	x3, x3
               	and	x3, x3, #0xffff
               	add	x26, sp, #0x40
               	ldrh	w26, [x26, x0, lsl #1]
               	add	x27, sp, #0x60
               	ldrh	w27, [x27, x0, lsl #1]
               	cmp	w26, w27
               	cset	x26, eq
               	neg	x26, x26
               	and	x26, x26, #0xffff
               	ldrh	w27, [x2, x0, lsl #1]
               	cmp	w27, w10
               	b.ne	<addr>
               	mov	x27, #0x1               // =1
               	ldrh	w10, [x5, x0, lsl #1]
               	cmp	w10, w11
               	b.ne	<addr>
               	mov	x11, #0x2               // =2
               	ldrh	w10, [x6, x0, lsl #1]
               	cmp	w10, w12
               	b.ne	<addr>
               	mov	x11, #0x3               // =3
               	ldrh	w10, [x7, x0, lsl #1]
               	cmp	w10, w13
               	b.ne	<addr>
               	mov	x11, #0x4               // =4
               	ldrh	w10, [x8, x0, lsl #1]
               	cmp	w10, w14
               	b.ne	<addr>
               	mov	x11, #0x5               // =5
               	ldrh	w10, [x9, x0, lsl #1]
               	cmp	w10, w15
               	b.ne	<addr>
               	mov	x11, #0x6               // =6
               	add	x10, x2, #0xc0
               	ldrh	w10, [x10, x0, lsl #1]
               	cmp	w10, w22
               	b.ne	<addr>
               	mov	x11, #0x7               // =7
               	add	x10, x2, #0xe0
               	ldrh	w10, [x10, x0, lsl #1]
               	cmp	w10, w23
               	b.ne	<addr>
               	mov	x11, #0x8               // =8
               	add	x10, x2, #0x100
               	ldrh	w10, [x10, x0, lsl #1]
               	cmp	w10, w24
               	b.ne	<addr>
               	mov	x11, #0x9               // =9
               	add	x10, x2, #0x120
               	ldrh	w10, [x10, x0, lsl #1]
               	cmp	w10, w25
               	b.ne	<addr>
               	mov	x11, #0xa               // =10
               	add	x10, x2, #0x140
               	ldrh	w10, [x10, x0, lsl #1]
               	cmp	w10, w1
               	b.ne	<addr>
               	mov	x10, #0xb               // =11
               	add	x1, x2, #0x160
               	ldrh	w1, [x1, x0, lsl #1]
               	cmp	w1, w3
               	b.ne	<addr>
               	mov	x3, #0xc                // =12
               	add	x1, x2, #0x180
               	ldrh	w1, [x1, x0, lsl #1]
               	cmp	w1, w26
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x220
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x4, x3
               	add	x0, x4, #0x30
               	add	x0, x0, #0x1
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x220
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x4, x10
               	b	<addr>
               	mov	x4, x11
               	b	<addr>
               	mov	x4, x11
               	b	<addr>
               	mov	x4, x11
               	b	<addr>
               	mov	x4, x11
               	b	<addr>
               	mov	x4, x11
               	b	<addr>
               	mov	x4, x11
               	b	<addr>
               	mov	x4, x11
               	b	<addr>
               	mov	x4, x11
               	b	<addr>
               	mov	x4, x11
               	b	<addr>
               	mov	x4, x27
               	b	<addr>

<ops_s16x32>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x80
               	mov	x3, sp
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x3]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x3, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x3, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x3, #0x30]
               	add	x1, sp, #0x40
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x2, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	ldp	x16, x17, [x2, #0x30]
               	stp	x16, x17, [x1, #0x30]
               	ldr	q0, [sp]
               	ldr	q1, [x2]
               	add	v0.8h, v0.8h, v1.8h
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [x2, #0x10]
               	add	v1.8h, v1.8h, v2.8h
               	ldr	q2, [sp, #0x20]
               	ldr	q3, [x2, #0x20]
               	add	v2.8h, v2.8h, v3.8h
               	ldr	q3, [sp, #0x30]
               	ldr	q4, [x2, #0x30]
               	add	v3.8h, v3.8h, v4.8h
               	str	q0, [x0]
               	str	q1, [x0, #0x10]
               	str	q2, [x0, #0x20]
               	str	q3, [x0, #0x30]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x40]
               	sub	v0.8h, v0.8h, v1.8h
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [sp, #0x50]
               	sub	v1.8h, v1.8h, v2.8h
               	ldr	q2, [sp, #0x20]
               	ldr	q3, [sp, #0x60]
               	sub	v2.8h, v2.8h, v3.8h
               	ldr	q3, [sp, #0x30]
               	ldr	q4, [sp, #0x70]
               	sub	v3.8h, v3.8h, v4.8h
               	str	q0, [x0, #0x40]
               	str	q1, [x0, #0x50]
               	str	q2, [x0, #0x60]
               	str	q3, [x0, #0x70]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x40]
               	mul	v0.8h, v0.8h, v1.8h
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [sp, #0x50]
               	mul	v1.8h, v1.8h, v2.8h
               	ldr	q2, [sp, #0x20]
               	ldr	q3, [sp, #0x60]
               	mul	v2.8h, v2.8h, v3.8h
               	ldr	q3, [sp, #0x30]
               	ldr	q4, [sp, #0x70]
               	mul	v3.8h, v3.8h, v4.8h
               	str	q0, [x0, #0x80]
               	str	q1, [x0, #0x90]
               	str	q2, [x0, #0xa0]
               	str	q3, [x0, #0xb0]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x40]
               	and	v0.16b, v0.16b, v1.16b
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [sp, #0x50]
               	and	v1.16b, v1.16b, v2.16b
               	ldr	q2, [sp, #0x20]
               	ldr	q3, [sp, #0x60]
               	and	v2.16b, v2.16b, v3.16b
               	ldr	q3, [sp, #0x30]
               	ldr	q4, [sp, #0x70]
               	and	v3.16b, v3.16b, v4.16b
               	str	q0, [x0, #0xc0]
               	str	q1, [x0, #0xd0]
               	str	q2, [x0, #0xe0]
               	str	q3, [x0, #0xf0]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x40]
               	orr	v0.16b, v0.16b, v1.16b
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [sp, #0x50]
               	orr	v1.16b, v1.16b, v2.16b
               	ldr	q2, [sp, #0x20]
               	ldr	q3, [sp, #0x60]
               	orr	v2.16b, v2.16b, v3.16b
               	ldr	q3, [sp, #0x30]
               	ldr	q4, [sp, #0x70]
               	orr	v3.16b, v3.16b, v4.16b
               	str	q0, [x0, #0x100]
               	str	q1, [x0, #0x110]
               	str	q2, [x0, #0x120]
               	str	q3, [x0, #0x130]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x40]
               	eor	v0.16b, v0.16b, v1.16b
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [sp, #0x50]
               	eor	v1.16b, v1.16b, v2.16b
               	ldr	q2, [sp, #0x20]
               	ldr	q3, [sp, #0x60]
               	eor	v2.16b, v2.16b, v3.16b
               	ldr	q3, [sp, #0x30]
               	ldr	q4, [sp, #0x70]
               	eor	v3.16b, v3.16b, v4.16b
               	str	q0, [x0, #0x140]
               	str	q1, [x0, #0x150]
               	str	q2, [x0, #0x160]
               	str	q3, [x0, #0x170]
               	ldr	q0, [sp]
               	neg	v0.8h, v0.8h
               	ldr	q1, [sp, #0x10]
               	neg	v1.8h, v1.8h
               	ldr	q2, [sp, #0x20]
               	neg	v2.8h, v2.8h
               	ldr	q3, [sp, #0x30]
               	neg	v3.8h, v3.8h
               	str	q0, [x0, #0x180]
               	str	q1, [x0, #0x190]
               	str	q2, [x0, #0x1a0]
               	str	q3, [x0, #0x1b0]
               	ldr	q0, [sp]
               	mvn	v0.16b, v0.16b
               	ldr	q1, [sp, #0x10]
               	mvn	v1.16b, v1.16b
               	ldr	q2, [sp, #0x20]
               	mvn	v2.16b, v2.16b
               	ldr	q3, [sp, #0x30]
               	mvn	v3.16b, v3.16b
               	str	q0, [x0, #0x1c0]
               	str	q1, [x0, #0x1d0]
               	str	q2, [x0, #0x1e0]
               	str	q3, [x0, #0x1f0]
               	ldr	q0, [sp]
               	shl	v0.8h, v0.8h, #0x3
               	ldr	q1, [sp, #0x10]
               	shl	v1.8h, v1.8h, #0x3
               	ldr	q2, [sp, #0x20]
               	shl	v2.8h, v2.8h, #0x3
               	ldr	q3, [sp, #0x30]
               	shl	v3.8h, v3.8h, #0x3
               	str	q0, [x0, #0x200]
               	str	q1, [x0, #0x210]
               	str	q2, [x0, #0x220]
               	str	q3, [x0, #0x230]
               	ldr	q0, [sp]
               	sshr	v0.8h, v0.8h, #0x5
               	ldr	q1, [sp, #0x10]
               	sshr	v1.8h, v1.8h, #0x5
               	ldr	q2, [sp, #0x20]
               	sshr	v2.8h, v2.8h, #0x5
               	ldr	q3, [sp, #0x30]
               	sshr	v3.8h, v3.8h, #0x5
               	str	q0, [x0, #0x240]
               	str	q1, [x0, #0x250]
               	str	q2, [x0, #0x260]
               	str	q3, [x0, #0x270]
               	ldr	q0, [sp, #0x40]
               	ldr	q1, [sp]
               	cmgt	v0.8h, v0.8h, v1.8h
               	ldr	q1, [sp, #0x50]
               	ldr	q2, [sp, #0x10]
               	cmgt	v1.8h, v1.8h, v2.8h
               	ldr	q2, [sp, #0x60]
               	ldr	q3, [sp, #0x20]
               	cmgt	v2.8h, v2.8h, v3.8h
               	ldr	q3, [sp, #0x70]
               	ldr	q4, [sp, #0x30]
               	cmgt	v3.8h, v3.8h, v4.8h
               	str	q0, [x0, #0x280]
               	str	q1, [x0, #0x290]
               	str	q2, [x0, #0x2a0]
               	str	q3, [x0, #0x2b0]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x40]
               	cmge	v0.8h, v0.8h, v1.8h
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [sp, #0x50]
               	cmge	v1.8h, v1.8h, v2.8h
               	ldr	q2, [sp, #0x20]
               	ldr	q3, [sp, #0x60]
               	cmge	v2.8h, v2.8h, v3.8h
               	ldr	q3, [sp, #0x30]
               	ldr	q4, [sp, #0x70]
               	cmge	v3.8h, v3.8h, v4.8h
               	str	q0, [x0, #0x2c0]
               	str	q1, [x0, #0x2d0]
               	str	q2, [x0, #0x2e0]
               	str	q3, [x0, #0x2f0]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x40]
               	cmeq	v0.8h, v0.8h, v1.8h
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [sp, #0x50]
               	cmeq	v1.8h, v1.8h, v2.8h
               	ldr	q2, [sp, #0x20]
               	ldr	q3, [sp, #0x60]
               	cmeq	v2.8h, v2.8h, v3.8h
               	ldr	q3, [sp, #0x30]
               	ldr	q4, [sp, #0x70]
               	cmeq	v3.8h, v3.8h, v4.8h
               	str	q0, [x0, #0x300]
               	str	q1, [x0, #0x310]
               	str	q2, [x0, #0x320]
               	str	q3, [x0, #0x330]
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret

<check_s16x32>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x400
               	stp	x20, x21, [sp]
               	stp	x22, x23, [sp, #0x10]
               	stp	x24, x25, [sp, #0x20]
               	stp	x26, x27, [sp, #0x30]
               	mov	x0, #0x0                // =0
               	mov	x6, #0x5556             // =21846
               	movk	x6, #0x5555, lsl #16
               	mov	x4, #0x814f             // =33103
               	movk	x4, #0xf767, lsl #16
               	movk	x4, #0x7b7e, lsl #32
               	movk	x4, #0x1405, lsl #48
               	mov	x5, #0x7f2d             // =32557
               	movk	x5, #0x4c95, lsl #16
               	movk	x5, #0xf42d, lsl #32
               	movk	x5, #0x5851, lsl #48
               	adrp	x1, <page>
               	add	x7, sp, #0x80
               	add	x8, sp, #0x40
               	b	<addr>
               	strh	w2, [x7, x0, lsl #1]
               	add	x0, x0, #0x1
               	cmp	w0, #0x20
               	b.ge	<addr>
               	ldr	x2, [x1, #0x10]
               	mul	x2, x2, x5
               	add	x2, x2, x4
               	str	x2, [x1, #0x10]
               	lsr	x3, x2, #11
               	sxth	x2, w3
               	strh	w3, [x8, x0, lsl #1]
               	mul	x3, x0, x6
               	lsr	x3, x3, #32
               	add	x3, x3, x3, lsl #1
               	sub	x3, x0, x3
               	cbz	x3, <addr>
               	ldr	x2, [x1, #0x10]
               	mul	x2, x2, x5
               	add	x2, x2, x4
               	str	x2, [x1, #0x10]
               	lsr	x2, x2, #11
               	sxth	x2, w2
               	b	<addr>
               	add	x20, sp, #0x40
               	add	x21, sp, #0x80
               	mov	x1, x20
               	mov	x2, x21
               	add	x0, sp, #0xc0
               	bl	<addr>
               	mov	x4, #0x0                // =0
               	add	x2, sp, #0xc0
               	add	x5, x2, #0x40
               	add	x6, x2, #0x80
               	add	x7, x2, #0xc0
               	add	x8, x2, #0x100
               	add	x9, x2, #0x140
               	mov	x0, x4
               	ldrsh	x1, [x20, x0, lsl #1]
               	ldrsh	x3, [x21, x0, lsl #1]
               	add	x10, x1, x3
               	sxth	x10, w10
               	sub	x11, x1, x3
               	sxth	x11, w11
               	mul	x12, x1, x3
               	sxth	x12, w12
               	and	x13, x1, x3
               	sxth	x13, w13
               	orr	x14, x1, x3
               	eor	x15, x1, x3
               	neg	x3, x1
               	sxth	x22, w3
               	mvn	x23, x1
               	lsl	x1, x1, #3
               	sxth	x24, w1
               	ldrsh	x1, [x20, x0, lsl #1]
               	asr	x25, x1, #5
               	add	x3, sp, #0x80
               	ldrsh	x3, [x3, x0, lsl #1]
               	cmp	w1, w3
               	cset	x1, lt
               	neg	x1, x1
               	add	x26, sp, #0x40
               	ldrsh	x26, [x26, x0, lsl #1]
               	cmp	w26, w3
               	cset	x3, ge
               	neg	x3, x3
               	add	x26, sp, #0x40
               	ldrsh	x26, [x26, x0, lsl #1]
               	add	x27, sp, #0x80
               	ldrsh	x27, [x27, x0, lsl #1]
               	cmp	w26, w27
               	cset	x26, eq
               	neg	x26, x26
               	ldrsh	x27, [x2, x0, lsl #1]
               	cmp	w27, w10
               	b.ne	<addr>
               	mov	x27, #0x1               // =1
               	ldrsh	x10, [x5, x0, lsl #1]
               	cmp	w10, w11
               	b.ne	<addr>
               	mov	x11, #0x2               // =2
               	ldrsh	x10, [x6, x0, lsl #1]
               	cmp	w10, w12
               	b.ne	<addr>
               	mov	x11, #0x3               // =3
               	ldrsh	x10, [x7, x0, lsl #1]
               	cmp	w10, w13
               	b.ne	<addr>
               	mov	x11, #0x4               // =4
               	ldrsh	x10, [x8, x0, lsl #1]
               	cmp	w10, w14
               	b.ne	<addr>
               	mov	x11, #0x5               // =5
               	ldrsh	x10, [x9, x0, lsl #1]
               	cmp	w10, w15
               	b.ne	<addr>
               	mov	x11, #0x6               // =6
               	add	x10, x2, #0x180
               	ldrsh	x10, [x10, x0, lsl #1]
               	cmp	w10, w22
               	b.ne	<addr>
               	mov	x11, #0x7               // =7
               	add	x10, x2, #0x1c0
               	ldrsh	x10, [x10, x0, lsl #1]
               	cmp	w10, w23
               	b.ne	<addr>
               	mov	x11, #0x8               // =8
               	add	x10, x2, #0x200
               	ldrsh	x10, [x10, x0, lsl #1]
               	cmp	w10, w24
               	b.ne	<addr>
               	mov	x11, #0x9               // =9
               	add	x10, x2, #0x240
               	ldrsh	x10, [x10, x0, lsl #1]
               	cmp	w10, w25
               	b.ne	<addr>
               	mov	x11, #0xa               // =10
               	add	x10, x2, #0x280
               	ldrsh	x10, [x10, x0, lsl #1]
               	cmp	w10, w1
               	b.ne	<addr>
               	mov	x10, #0xb               // =11
               	add	x1, x2, #0x2c0
               	ldrsh	x1, [x1, x0, lsl #1]
               	cmp	w1, w3
               	b.ne	<addr>
               	mov	x3, #0xc                // =12
               	add	x1, x2, #0x300
               	ldrsh	x1, [x1, x0, lsl #1]
               	cmp	w1, w26
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x20
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x400
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x4, x3
               	add	x0, x4, #0x40
               	add	x0, x0, #0x1
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x400
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x4, x10
               	b	<addr>
               	mov	x4, x11
               	b	<addr>
               	mov	x4, x11
               	b	<addr>
               	mov	x4, x11
               	b	<addr>
               	mov	x4, x11
               	b	<addr>
               	mov	x4, x11
               	b	<addr>
               	mov	x4, x11
               	b	<addr>
               	mov	x4, x11
               	b	<addr>
               	mov	x4, x11
               	b	<addr>
               	mov	x4, x11
               	b	<addr>
               	mov	x4, x27
               	b	<addr>

<ops_s32x8>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x40
               	mov	x3, sp
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x3]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x3, #0x10]
               	add	x1, sp, #0x20
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldr	q0, [sp]
               	ldr	q1, [x2]
               	add	v0.4s, v0.4s, v1.4s
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [x2, #0x10]
               	add	v1.4s, v1.4s, v2.4s
               	str	q0, [x0]
               	str	q1, [x0, #0x10]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x20]
               	sub	v0.4s, v0.4s, v1.4s
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [sp, #0x30]
               	sub	v1.4s, v1.4s, v2.4s
               	str	q0, [x0, #0x20]
               	str	q1, [x0, #0x30]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x20]
               	mul	v0.4s, v0.4s, v1.4s
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [sp, #0x30]
               	mul	v1.4s, v1.4s, v2.4s
               	str	q0, [x0, #0x40]
               	str	q1, [x0, #0x50]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x20]
               	and	v0.16b, v0.16b, v1.16b
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [sp, #0x30]
               	and	v1.16b, v1.16b, v2.16b
               	str	q0, [x0, #0x60]
               	str	q1, [x0, #0x70]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x20]
               	orr	v0.16b, v0.16b, v1.16b
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [sp, #0x30]
               	orr	v1.16b, v1.16b, v2.16b
               	str	q0, [x0, #0x80]
               	str	q1, [x0, #0x90]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x20]
               	eor	v0.16b, v0.16b, v1.16b
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [sp, #0x30]
               	eor	v1.16b, v1.16b, v2.16b
               	str	q0, [x0, #0xa0]
               	str	q1, [x0, #0xb0]
               	ldr	q0, [sp]
               	neg	v0.4s, v0.4s
               	ldr	q1, [sp, #0x10]
               	neg	v1.4s, v1.4s
               	str	q0, [x0, #0xc0]
               	str	q1, [x0, #0xd0]
               	ldr	q0, [sp]
               	mvn	v0.16b, v0.16b
               	ldr	q1, [sp, #0x10]
               	mvn	v1.16b, v1.16b
               	str	q0, [x0, #0xe0]
               	str	q1, [x0, #0xf0]
               	ldr	q0, [sp]
               	shl	v0.4s, v0.4s, #0x3
               	ldr	q1, [sp, #0x10]
               	shl	v1.4s, v1.4s, #0x3
               	str	q0, [x0, #0x100]
               	str	q1, [x0, #0x110]
               	ldr	q0, [sp]
               	sshr	v0.4s, v0.4s, #0x5
               	ldr	q1, [sp, #0x10]
               	sshr	v1.4s, v1.4s, #0x5
               	str	q0, [x0, #0x120]
               	str	q1, [x0, #0x130]
               	ldr	q0, [sp, #0x20]
               	ldr	q1, [sp]
               	cmgt	v0.4s, v0.4s, v1.4s
               	ldr	q1, [sp, #0x30]
               	ldr	q2, [sp, #0x10]
               	cmgt	v1.4s, v1.4s, v2.4s
               	str	q0, [x0, #0x140]
               	str	q1, [x0, #0x150]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x20]
               	cmge	v0.4s, v0.4s, v1.4s
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [sp, #0x30]
               	cmge	v1.4s, v1.4s, v2.4s
               	str	q0, [x0, #0x160]
               	str	q1, [x0, #0x170]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x20]
               	cmeq	v0.4s, v0.4s, v1.4s
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [sp, #0x30]
               	cmeq	v1.4s, v1.4s, v2.4s
               	str	q0, [x0, #0x180]
               	str	q1, [x0, #0x190]
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret

<check_s32x8>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x220
               	stp	x20, x21, [sp]
               	stp	x22, x23, [sp, #0x10]
               	stp	x24, x25, [sp, #0x20]
               	stp	x26, x27, [sp, #0x30]
               	mov	x0, #0x0                // =0
               	mov	x5, #0x5556             // =21846
               	movk	x5, #0x5555, lsl #16
               	mov	x3, #0x814f             // =33103
               	movk	x3, #0xf767, lsl #16
               	movk	x3, #0x7b7e, lsl #32
               	movk	x3, #0x1405, lsl #48
               	mov	x4, #0x7f2d             // =32557
               	movk	x4, #0x4c95, lsl #16
               	movk	x4, #0xf42d, lsl #32
               	movk	x4, #0x5851, lsl #48
               	adrp	x2, <page>
               	add	x6, sp, #0x60
               	add	x7, sp, #0x40
               	b	<addr>
               	str	w1, [x6, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.ge	<addr>
               	ldr	x1, [x2, #0x10]
               	mul	x1, x1, x4
               	add	x1, x1, x3
               	str	x1, [x2, #0x10]
               	lsr	x1, x1, #11
               	str	w1, [x7, x0, lsl #2]
               	mul	x8, x0, x5
               	lsr	x8, x8, #32
               	add	x8, x8, x8, lsl #1
               	sub	x8, x0, x8
               	cbz	x8, <addr>
               	ldr	x1, [x2, #0x10]
               	mul	x1, x1, x4
               	add	x1, x1, x3
               	str	x1, [x2, #0x10]
               	lsr	x1, x1, #11
               	b	<addr>
               	add	x20, sp, #0x40
               	add	x21, sp, #0x60
               	mov	x1, x20
               	mov	x2, x21
               	add	x0, sp, #0x80
               	bl	<addr>
               	mov	x4, #0x0                // =0
               	add	x2, sp, #0x80
               	add	x5, x2, #0x20
               	add	x6, x2, #0x40
               	add	x7, x2, #0x60
               	add	x8, x2, #0x80
               	add	x9, x2, #0xa0
               	mov	x0, x4
               	ldrsw	x1, [x20, x0, lsl #2]
               	ldrsw	x3, [x21, x0, lsl #2]
               	add	x10, x1, x3
               	sub	x11, x1, x3
               	mul	x12, x1, x3
               	and	x13, x1, x3
               	orr	x14, x1, x3
               	eor	x15, x1, x3
               	neg	x22, x1
               	mvn	x23, x1
               	lsl	x24, x1, #3
               	asr	x25, x1, #5
               	add	x3, sp, #0x60
               	ldrsw	x3, [x3, x0, lsl #2]
               	cmp	w1, w3
               	cset	x1, lt
               	neg	x1, x1
               	add	x26, sp, #0x40
               	ldrsw	x26, [x26, x0, lsl #2]
               	cmp	w26, w3
               	cset	x3, ge
               	neg	x3, x3
               	add	x26, sp, #0x40
               	ldrsw	x26, [x26, x0, lsl #2]
               	add	x27, sp, #0x60
               	ldrsw	x27, [x27, x0, lsl #2]
               	cmp	w26, w27
               	cset	x26, eq
               	neg	x26, x26
               	ldrsw	x27, [x2, x0, lsl #2]
               	cmp	w27, w10
               	b.ne	<addr>
               	mov	x27, #0x1               // =1
               	ldrsw	x10, [x5, x0, lsl #2]
               	cmp	w10, w11
               	b.ne	<addr>
               	mov	x11, #0x2               // =2
               	ldrsw	x10, [x6, x0, lsl #2]
               	cmp	w10, w12
               	b.ne	<addr>
               	mov	x11, #0x3               // =3
               	ldrsw	x10, [x7, x0, lsl #2]
               	cmp	w10, w13
               	b.ne	<addr>
               	mov	x11, #0x4               // =4
               	ldrsw	x10, [x8, x0, lsl #2]
               	cmp	w10, w14
               	b.ne	<addr>
               	mov	x11, #0x5               // =5
               	ldrsw	x10, [x9, x0, lsl #2]
               	cmp	w10, w15
               	b.ne	<addr>
               	mov	x11, #0x6               // =6
               	add	x10, x2, #0xc0
               	ldrsw	x10, [x10, x0, lsl #2]
               	cmp	w10, w22
               	b.ne	<addr>
               	mov	x11, #0x7               // =7
               	add	x10, x2, #0xe0
               	ldrsw	x10, [x10, x0, lsl #2]
               	cmp	w10, w23
               	b.ne	<addr>
               	mov	x11, #0x8               // =8
               	add	x10, x2, #0x100
               	ldrsw	x10, [x10, x0, lsl #2]
               	cmp	w10, w24
               	b.ne	<addr>
               	mov	x11, #0x9               // =9
               	add	x10, x2, #0x120
               	ldrsw	x10, [x10, x0, lsl #2]
               	cmp	w10, w25
               	b.ne	<addr>
               	mov	x11, #0xa               // =10
               	add	x10, x2, #0x140
               	ldrsw	x10, [x10, x0, lsl #2]
               	cmp	w10, w1
               	b.ne	<addr>
               	mov	x10, #0xb               // =11
               	add	x1, x2, #0x160
               	ldrsw	x1, [x1, x0, lsl #2]
               	cmp	w1, w3
               	b.ne	<addr>
               	mov	x3, #0xc                // =12
               	add	x1, x2, #0x180
               	ldrsw	x1, [x1, x0, lsl #2]
               	cmp	w1, w26
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x220
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x4, x3
               	add	x0, x4, #0x50
               	add	x0, x0, #0x1
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x220
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x4, x10
               	b	<addr>
               	mov	x4, x11
               	b	<addr>
               	mov	x4, x11
               	b	<addr>
               	mov	x4, x11
               	b	<addr>
               	mov	x4, x11
               	b	<addr>
               	mov	x4, x11
               	b	<addr>
               	mov	x4, x11
               	b	<addr>
               	mov	x4, x11
               	b	<addr>
               	mov	x4, x11
               	b	<addr>
               	mov	x4, x11
               	b	<addr>
               	mov	x4, x27
               	b	<addr>

<ops_u32x16>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x80
               	mov	x3, sp
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x3]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x3, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x3, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x3, #0x30]
               	add	x1, sp, #0x40
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x2, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	ldp	x16, x17, [x2, #0x30]
               	stp	x16, x17, [x1, #0x30]
               	ldr	q0, [sp]
               	ldr	q1, [x2]
               	add	v0.4s, v0.4s, v1.4s
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [x2, #0x10]
               	add	v1.4s, v1.4s, v2.4s
               	ldr	q2, [sp, #0x20]
               	ldr	q3, [x2, #0x20]
               	add	v2.4s, v2.4s, v3.4s
               	ldr	q3, [sp, #0x30]
               	ldr	q4, [x2, #0x30]
               	add	v3.4s, v3.4s, v4.4s
               	str	q0, [x0]
               	str	q1, [x0, #0x10]
               	str	q2, [x0, #0x20]
               	str	q3, [x0, #0x30]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x40]
               	sub	v0.4s, v0.4s, v1.4s
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [sp, #0x50]
               	sub	v1.4s, v1.4s, v2.4s
               	ldr	q2, [sp, #0x20]
               	ldr	q3, [sp, #0x60]
               	sub	v2.4s, v2.4s, v3.4s
               	ldr	q3, [sp, #0x30]
               	ldr	q4, [sp, #0x70]
               	sub	v3.4s, v3.4s, v4.4s
               	str	q0, [x0, #0x40]
               	str	q1, [x0, #0x50]
               	str	q2, [x0, #0x60]
               	str	q3, [x0, #0x70]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x40]
               	mul	v0.4s, v0.4s, v1.4s
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [sp, #0x50]
               	mul	v1.4s, v1.4s, v2.4s
               	ldr	q2, [sp, #0x20]
               	ldr	q3, [sp, #0x60]
               	mul	v2.4s, v2.4s, v3.4s
               	ldr	q3, [sp, #0x30]
               	ldr	q4, [sp, #0x70]
               	mul	v3.4s, v3.4s, v4.4s
               	str	q0, [x0, #0x80]
               	str	q1, [x0, #0x90]
               	str	q2, [x0, #0xa0]
               	str	q3, [x0, #0xb0]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x40]
               	and	v0.16b, v0.16b, v1.16b
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [sp, #0x50]
               	and	v1.16b, v1.16b, v2.16b
               	ldr	q2, [sp, #0x20]
               	ldr	q3, [sp, #0x60]
               	and	v2.16b, v2.16b, v3.16b
               	ldr	q3, [sp, #0x30]
               	ldr	q4, [sp, #0x70]
               	and	v3.16b, v3.16b, v4.16b
               	str	q0, [x0, #0xc0]
               	str	q1, [x0, #0xd0]
               	str	q2, [x0, #0xe0]
               	str	q3, [x0, #0xf0]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x40]
               	orr	v0.16b, v0.16b, v1.16b
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [sp, #0x50]
               	orr	v1.16b, v1.16b, v2.16b
               	ldr	q2, [sp, #0x20]
               	ldr	q3, [sp, #0x60]
               	orr	v2.16b, v2.16b, v3.16b
               	ldr	q3, [sp, #0x30]
               	ldr	q4, [sp, #0x70]
               	orr	v3.16b, v3.16b, v4.16b
               	str	q0, [x0, #0x100]
               	str	q1, [x0, #0x110]
               	str	q2, [x0, #0x120]
               	str	q3, [x0, #0x130]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x40]
               	eor	v0.16b, v0.16b, v1.16b
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [sp, #0x50]
               	eor	v1.16b, v1.16b, v2.16b
               	ldr	q2, [sp, #0x20]
               	ldr	q3, [sp, #0x60]
               	eor	v2.16b, v2.16b, v3.16b
               	ldr	q3, [sp, #0x30]
               	ldr	q4, [sp, #0x70]
               	eor	v3.16b, v3.16b, v4.16b
               	str	q0, [x0, #0x140]
               	str	q1, [x0, #0x150]
               	str	q2, [x0, #0x160]
               	str	q3, [x0, #0x170]
               	ldr	q0, [sp]
               	neg	v0.4s, v0.4s
               	ldr	q1, [sp, #0x10]
               	neg	v1.4s, v1.4s
               	ldr	q2, [sp, #0x20]
               	neg	v2.4s, v2.4s
               	ldr	q3, [sp, #0x30]
               	neg	v3.4s, v3.4s
               	str	q0, [x0, #0x180]
               	str	q1, [x0, #0x190]
               	str	q2, [x0, #0x1a0]
               	str	q3, [x0, #0x1b0]
               	ldr	q0, [sp]
               	mvn	v0.16b, v0.16b
               	ldr	q1, [sp, #0x10]
               	mvn	v1.16b, v1.16b
               	ldr	q2, [sp, #0x20]
               	mvn	v2.16b, v2.16b
               	ldr	q3, [sp, #0x30]
               	mvn	v3.16b, v3.16b
               	str	q0, [x0, #0x1c0]
               	str	q1, [x0, #0x1d0]
               	str	q2, [x0, #0x1e0]
               	str	q3, [x0, #0x1f0]
               	ldr	q0, [sp]
               	shl	v0.4s, v0.4s, #0x3
               	ldr	q1, [sp, #0x10]
               	shl	v1.4s, v1.4s, #0x3
               	ldr	q2, [sp, #0x20]
               	shl	v2.4s, v2.4s, #0x3
               	ldr	q3, [sp, #0x30]
               	shl	v3.4s, v3.4s, #0x3
               	str	q0, [x0, #0x200]
               	str	q1, [x0, #0x210]
               	str	q2, [x0, #0x220]
               	str	q3, [x0, #0x230]
               	ldr	q0, [sp]
               	ushr	v0.4s, v0.4s, #0x5
               	ldr	q1, [sp, #0x10]
               	ushr	v1.4s, v1.4s, #0x5
               	ldr	q2, [sp, #0x20]
               	ushr	v2.4s, v2.4s, #0x5
               	ldr	q3, [sp, #0x30]
               	ushr	v3.4s, v3.4s, #0x5
               	str	q0, [x0, #0x240]
               	str	q1, [x0, #0x250]
               	str	q2, [x0, #0x260]
               	str	q3, [x0, #0x270]
               	ldr	q0, [sp, #0x40]
               	ldr	q1, [sp]
               	cmhi	v0.4s, v0.4s, v1.4s
               	ldr	q1, [sp, #0x50]
               	ldr	q2, [sp, #0x10]
               	cmhi	v1.4s, v1.4s, v2.4s
               	ldr	q2, [sp, #0x60]
               	ldr	q3, [sp, #0x20]
               	cmhi	v2.4s, v2.4s, v3.4s
               	ldr	q3, [sp, #0x70]
               	ldr	q4, [sp, #0x30]
               	cmhi	v3.4s, v3.4s, v4.4s
               	str	q0, [x0, #0x280]
               	str	q1, [x0, #0x290]
               	str	q2, [x0, #0x2a0]
               	str	q3, [x0, #0x2b0]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x40]
               	cmhs	v0.4s, v0.4s, v1.4s
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [sp, #0x50]
               	cmhs	v1.4s, v1.4s, v2.4s
               	ldr	q2, [sp, #0x20]
               	ldr	q3, [sp, #0x60]
               	cmhs	v2.4s, v2.4s, v3.4s
               	ldr	q3, [sp, #0x30]
               	ldr	q4, [sp, #0x70]
               	cmhs	v3.4s, v3.4s, v4.4s
               	str	q0, [x0, #0x2c0]
               	str	q1, [x0, #0x2d0]
               	str	q2, [x0, #0x2e0]
               	str	q3, [x0, #0x2f0]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x40]
               	cmeq	v0.4s, v0.4s, v1.4s
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [sp, #0x50]
               	cmeq	v1.4s, v1.4s, v2.4s
               	ldr	q2, [sp, #0x20]
               	ldr	q3, [sp, #0x60]
               	cmeq	v2.4s, v2.4s, v3.4s
               	ldr	q3, [sp, #0x30]
               	ldr	q4, [sp, #0x70]
               	cmeq	v3.4s, v3.4s, v4.4s
               	str	q0, [x0, #0x300]
               	str	q1, [x0, #0x310]
               	str	q2, [x0, #0x320]
               	str	q3, [x0, #0x330]
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret

<check_u32x16>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x400
               	stp	x20, x21, [sp]
               	stp	x22, x23, [sp, #0x10]
               	stp	x24, x25, [sp, #0x20]
               	stp	x26, x27, [sp, #0x30]
               	mov	x0, #0x0                // =0
               	mov	x5, #0x5556             // =21846
               	movk	x5, #0x5555, lsl #16
               	mov	x3, #0x814f             // =33103
               	movk	x3, #0xf767, lsl #16
               	movk	x3, #0x7b7e, lsl #32
               	movk	x3, #0x1405, lsl #48
               	mov	x4, #0x7f2d             // =32557
               	movk	x4, #0x4c95, lsl #16
               	movk	x4, #0xf42d, lsl #32
               	movk	x4, #0x5851, lsl #48
               	adrp	x2, <page>
               	add	x6, sp, #0x80
               	add	x7, sp, #0x40
               	b	<addr>
               	str	w1, [x6, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.ge	<addr>
               	ldr	x1, [x2, #0x10]
               	mul	x1, x1, x4
               	add	x1, x1, x3
               	str	x1, [x2, #0x10]
               	lsr	x1, x1, #11
               	str	w1, [x7, x0, lsl #2]
               	mul	x8, x0, x5
               	lsr	x8, x8, #32
               	add	x8, x8, x8, lsl #1
               	sub	x8, x0, x8
               	cbz	x8, <addr>
               	ldr	x1, [x2, #0x10]
               	mul	x1, x1, x4
               	add	x1, x1, x3
               	str	x1, [x2, #0x10]
               	lsr	x1, x1, #11
               	b	<addr>
               	add	x20, sp, #0x40
               	add	x21, sp, #0x80
               	mov	x1, x20
               	mov	x2, x21
               	add	x0, sp, #0xc0
               	bl	<addr>
               	mov	x4, #0x0                // =0
               	add	x2, sp, #0xc0
               	add	x5, x2, #0x40
               	add	x6, x2, #0x80
               	add	x7, x2, #0xc0
               	add	x8, x2, #0x100
               	add	x9, x2, #0x140
               	mov	x0, x4
               	ldr	w1, [x20, x0, lsl #2]
               	ldr	w3, [x21, x0, lsl #2]
               	add	x10, x1, x3
               	sub	x11, x1, x3
               	mul	x12, x1, x3
               	and	x13, x1, x3
               	orr	x14, x1, x3
               	eor	x15, x1, x3
               	neg	x22, x1
               	mvn	x23, x1
               	lsl	x24, x1, #3
               	lsr	x25, x1, #5
               	add	x3, sp, #0x80
               	ldr	w3, [x3, x0, lsl #2]
               	cmp	w1, w3
               	cset	x1, lo
               	neg	x1, x1
               	add	x26, sp, #0x40
               	ldr	w26, [x26, x0, lsl #2]
               	cmp	w26, w3
               	cset	x3, hs
               	neg	x3, x3
               	add	x26, sp, #0x40
               	ldr	w26, [x26, x0, lsl #2]
               	add	x27, sp, #0x80
               	ldr	w27, [x27, x0, lsl #2]
               	cmp	w26, w27
               	cset	x26, eq
               	neg	x26, x26
               	ldr	w27, [x2, x0, lsl #2]
               	cmp	w27, w10
               	b.ne	<addr>
               	mov	x27, #0x1               // =1
               	ldr	w10, [x5, x0, lsl #2]
               	cmp	w10, w11
               	b.ne	<addr>
               	mov	x11, #0x2               // =2
               	ldr	w10, [x6, x0, lsl #2]
               	cmp	w10, w12
               	b.ne	<addr>
               	mov	x11, #0x3               // =3
               	ldr	w10, [x7, x0, lsl #2]
               	cmp	w10, w13
               	b.ne	<addr>
               	mov	x11, #0x4               // =4
               	ldr	w10, [x8, x0, lsl #2]
               	cmp	w10, w14
               	b.ne	<addr>
               	mov	x11, #0x5               // =5
               	ldr	w10, [x9, x0, lsl #2]
               	cmp	w10, w15
               	b.ne	<addr>
               	mov	x11, #0x6               // =6
               	add	x10, x2, #0x180
               	ldr	w10, [x10, x0, lsl #2]
               	cmp	w10, w22
               	b.ne	<addr>
               	mov	x11, #0x7               // =7
               	add	x10, x2, #0x1c0
               	ldr	w10, [x10, x0, lsl #2]
               	cmp	w10, w23
               	b.ne	<addr>
               	mov	x11, #0x8               // =8
               	add	x10, x2, #0x200
               	ldr	w10, [x10, x0, lsl #2]
               	cmp	w10, w24
               	b.ne	<addr>
               	mov	x11, #0x9               // =9
               	add	x10, x2, #0x240
               	ldr	w10, [x10, x0, lsl #2]
               	cmp	w10, w25
               	b.ne	<addr>
               	mov	x11, #0xa               // =10
               	add	x10, x2, #0x280
               	ldr	w10, [x10, x0, lsl #2]
               	cmp	w10, w1
               	b.ne	<addr>
               	mov	x10, #0xb               // =11
               	add	x1, x2, #0x2c0
               	ldr	w1, [x1, x0, lsl #2]
               	cmp	w1, w3
               	b.ne	<addr>
               	mov	x3, #0xc                // =12
               	add	x1, x2, #0x300
               	ldr	w1, [x1, x0, lsl #2]
               	cmp	w1, w26
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x400
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x4, x3
               	add	x0, x4, #0x60
               	add	x0, x0, #0x1
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x400
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x4, x10
               	b	<addr>
               	mov	x4, x11
               	b	<addr>
               	mov	x4, x11
               	b	<addr>
               	mov	x4, x11
               	b	<addr>
               	mov	x4, x11
               	b	<addr>
               	mov	x4, x11
               	b	<addr>
               	mov	x4, x11
               	b	<addr>
               	mov	x4, x11
               	b	<addr>
               	mov	x4, x11
               	b	<addr>
               	mov	x4, x11
               	b	<addr>
               	mov	x4, x27
               	b	<addr>

<ops_u64x4>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x40
               	mov	x3, sp
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x3]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x3, #0x10]
               	add	x1, sp, #0x20
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldr	q0, [sp]
               	ldr	q1, [x2]
               	add	v0.2d, v0.2d, v1.2d
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [x2, #0x10]
               	add	v1.2d, v1.2d, v2.2d
               	str	q0, [x0]
               	str	q1, [x0, #0x10]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x20]
               	sub	v0.2d, v0.2d, v1.2d
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [sp, #0x30]
               	sub	v1.2d, v1.2d, v2.2d
               	str	q0, [x0, #0x20]
               	str	q1, [x0, #0x30]
               	ldr	x1, [sp]
               	ldr	x2, [sp, #0x20]
               	mul	x1, x1, x2
               	ldr	x2, [sp, #0x8]
               	ldr	x3, [sp, #0x28]
               	mul	x2, x2, x3
               	ldr	x3, [sp, #0x10]
               	ldr	x4, [sp, #0x30]
               	mul	x3, x3, x4
               	ldr	x4, [sp, #0x18]
               	ldr	x5, [sp, #0x38]
               	mul	x4, x4, x5
               	stp	x1, x2, [x0, #0x40]
               	stp	x3, x4, [x0, #0x50]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x20]
               	and	v0.16b, v0.16b, v1.16b
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [sp, #0x30]
               	and	v1.16b, v1.16b, v2.16b
               	str	q0, [x0, #0x60]
               	str	q1, [x0, #0x70]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x20]
               	orr	v0.16b, v0.16b, v1.16b
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [sp, #0x30]
               	orr	v1.16b, v1.16b, v2.16b
               	str	q0, [x0, #0x80]
               	str	q1, [x0, #0x90]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x20]
               	eor	v0.16b, v0.16b, v1.16b
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [sp, #0x30]
               	eor	v1.16b, v1.16b, v2.16b
               	str	q0, [x0, #0xa0]
               	str	q1, [x0, #0xb0]
               	ldr	q0, [sp]
               	neg	v0.2d, v0.2d
               	ldr	q1, [sp, #0x10]
               	neg	v1.2d, v1.2d
               	str	q0, [x0, #0xc0]
               	str	q1, [x0, #0xd0]
               	ldr	q0, [sp]
               	mvn	v0.16b, v0.16b
               	ldr	q1, [sp, #0x10]
               	mvn	v1.16b, v1.16b
               	str	q0, [x0, #0xe0]
               	str	q1, [x0, #0xf0]
               	ldr	q0, [sp]
               	shl	v0.2d, v0.2d, #0x3
               	ldr	q1, [sp, #0x10]
               	shl	v1.2d, v1.2d, #0x3
               	str	q0, [x0, #0x100]
               	str	q1, [x0, #0x110]
               	ldr	q0, [sp]
               	ushr	v0.2d, v0.2d, #0x5
               	ldr	q1, [sp, #0x10]
               	ushr	v1.2d, v1.2d, #0x5
               	str	q0, [x0, #0x120]
               	str	q1, [x0, #0x130]
               	ldr	q0, [sp, #0x20]
               	ldr	q1, [sp]
               	cmhi	v0.2d, v0.2d, v1.2d
               	ldr	q1, [sp, #0x30]
               	ldr	q2, [sp, #0x10]
               	cmhi	v1.2d, v1.2d, v2.2d
               	str	q0, [x0, #0x140]
               	str	q1, [x0, #0x150]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x20]
               	cmhs	v0.2d, v0.2d, v1.2d
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [sp, #0x30]
               	cmhs	v1.2d, v1.2d, v2.2d
               	str	q0, [x0, #0x160]
               	str	q1, [x0, #0x170]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x20]
               	cmeq	v0.2d, v0.2d, v1.2d
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [sp, #0x30]
               	cmeq	v1.2d, v1.2d, v2.2d
               	str	q0, [x0, #0x180]
               	str	q1, [x0, #0x190]
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret

<check_u64x4>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x220
               	stp	x20, x21, [sp]
               	stp	x22, x23, [sp, #0x10]
               	stp	x24, x25, [sp, #0x20]
               	stp	x26, x27, [sp, #0x30]
               	mov	x0, #0x0                // =0
               	mov	x5, #0x5556             // =21846
               	movk	x5, #0x5555, lsl #16
               	mov	x3, #0x814f             // =33103
               	movk	x3, #0xf767, lsl #16
               	movk	x3, #0x7b7e, lsl #32
               	movk	x3, #0x1405, lsl #48
               	mov	x4, #0x7f2d             // =32557
               	movk	x4, #0x4c95, lsl #16
               	movk	x4, #0xf42d, lsl #32
               	movk	x4, #0x5851, lsl #48
               	adrp	x2, <page>
               	add	x6, sp, #0x60
               	add	x7, sp, #0x40
               	b	<addr>
               	str	x1, [x6, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.ge	<addr>
               	ldr	x1, [x2, #0x10]
               	mul	x1, x1, x4
               	add	x1, x1, x3
               	str	x1, [x2, #0x10]
               	lsr	x1, x1, #11
               	str	x1, [x7, x0, lsl #3]
               	mul	x8, x0, x5
               	lsr	x8, x8, #32
               	add	x8, x8, x8, lsl #1
               	sub	x8, x0, x8
               	cbz	x8, <addr>
               	ldr	x1, [x2, #0x10]
               	mul	x1, x1, x4
               	add	x1, x1, x3
               	str	x1, [x2, #0x10]
               	lsr	x1, x1, #11
               	b	<addr>
               	add	x20, sp, #0x40
               	add	x21, sp, #0x60
               	mov	x1, x20
               	mov	x2, x21
               	add	x0, sp, #0x80
               	bl	<addr>
               	mov	x4, #0x0                // =0
               	add	x2, sp, #0x80
               	add	x5, x2, #0x20
               	add	x6, x2, #0x40
               	add	x7, x2, #0x60
               	add	x8, x2, #0x80
               	add	x9, x2, #0xa0
               	mov	x0, x4
               	ldr	x1, [x20, x0, lsl #3]
               	ldr	x3, [x21, x0, lsl #3]
               	add	x10, x1, x3
               	sub	x11, x1, x3
               	mul	x12, x1, x3
               	and	x13, x1, x3
               	orr	x14, x1, x3
               	eor	x15, x1, x3
               	neg	x22, x1
               	mvn	x23, x1
               	lsl	x24, x1, #3
               	lsr	x25, x1, #5
               	add	x3, sp, #0x60
               	ldr	x3, [x3, x0, lsl #3]
               	cmp	x1, x3
               	cset	x1, lo
               	neg	x1, x1
               	add	x26, sp, #0x40
               	ldr	x26, [x26, x0, lsl #3]
               	cmp	x26, x3
               	cset	x3, hs
               	neg	x3, x3
               	add	x26, sp, #0x40
               	ldr	x26, [x26, x0, lsl #3]
               	add	x27, sp, #0x60
               	ldr	x27, [x27, x0, lsl #3]
               	cmp	x26, x27
               	cset	x26, eq
               	neg	x26, x26
               	ldr	x27, [x2, x0, lsl #3]
               	cmp	x27, x10
               	b.ne	<addr>
               	mov	x27, #0x1               // =1
               	ldr	x10, [x5, x0, lsl #3]
               	cmp	x10, x11
               	b.ne	<addr>
               	mov	x11, #0x2               // =2
               	ldr	x10, [x6, x0, lsl #3]
               	cmp	x10, x12
               	b.ne	<addr>
               	mov	x11, #0x3               // =3
               	ldr	x10, [x7, x0, lsl #3]
               	cmp	x10, x13
               	b.ne	<addr>
               	mov	x11, #0x4               // =4
               	ldr	x10, [x8, x0, lsl #3]
               	cmp	x10, x14
               	b.ne	<addr>
               	mov	x11, #0x5               // =5
               	ldr	x10, [x9, x0, lsl #3]
               	cmp	x10, x15
               	b.ne	<addr>
               	mov	x11, #0x6               // =6
               	add	x10, x2, #0xc0
               	ldr	x10, [x10, x0, lsl #3]
               	cmp	x10, x22
               	b.ne	<addr>
               	mov	x11, #0x7               // =7
               	add	x10, x2, #0xe0
               	ldr	x10, [x10, x0, lsl #3]
               	cmp	x10, x23
               	b.ne	<addr>
               	mov	x11, #0x8               // =8
               	add	x10, x2, #0x100
               	ldr	x10, [x10, x0, lsl #3]
               	cmp	x10, x24
               	b.ne	<addr>
               	mov	x11, #0x9               // =9
               	add	x10, x2, #0x120
               	ldr	x10, [x10, x0, lsl #3]
               	cmp	x10, x25
               	b.ne	<addr>
               	mov	x11, #0xa               // =10
               	add	x10, x2, #0x140
               	ldr	x10, [x10, x0, lsl #3]
               	cmp	x10, x1
               	b.ne	<addr>
               	mov	x10, #0xb               // =11
               	add	x1, x2, #0x160
               	ldr	x1, [x1, x0, lsl #3]
               	cmp	x1, x3
               	b.ne	<addr>
               	mov	x3, #0xc                // =12
               	add	x1, x2, #0x180
               	ldr	x1, [x1, x0, lsl #3]
               	cmp	x1, x26
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x220
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x4, x3
               	add	x0, x4, #0x70
               	add	x0, x0, #0x1
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x220
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x4, x10
               	b	<addr>
               	mov	x4, x11
               	b	<addr>
               	mov	x4, x11
               	b	<addr>
               	mov	x4, x11
               	b	<addr>
               	mov	x4, x11
               	b	<addr>
               	mov	x4, x11
               	b	<addr>
               	mov	x4, x11
               	b	<addr>
               	mov	x4, x11
               	b	<addr>
               	mov	x4, x11
               	b	<addr>
               	mov	x4, x11
               	b	<addr>
               	mov	x4, x27
               	b	<addr>

<ops_s64x8>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x80
               	mov	x3, sp
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x3]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x3, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x3, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x3, #0x30]
               	add	x1, sp, #0x40
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x2, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	ldp	x16, x17, [x2, #0x30]
               	stp	x16, x17, [x1, #0x30]
               	ldr	q0, [sp]
               	ldr	q1, [x2]
               	add	v0.2d, v0.2d, v1.2d
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [x2, #0x10]
               	add	v1.2d, v1.2d, v2.2d
               	ldr	q2, [sp, #0x20]
               	ldr	q3, [x2, #0x20]
               	add	v2.2d, v2.2d, v3.2d
               	ldr	q3, [sp, #0x30]
               	ldr	q4, [x2, #0x30]
               	add	v3.2d, v3.2d, v4.2d
               	str	q0, [x0]
               	str	q1, [x0, #0x10]
               	str	q2, [x0, #0x20]
               	str	q3, [x0, #0x30]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x40]
               	sub	v0.2d, v0.2d, v1.2d
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [sp, #0x50]
               	sub	v1.2d, v1.2d, v2.2d
               	ldr	q2, [sp, #0x20]
               	ldr	q3, [sp, #0x60]
               	sub	v2.2d, v2.2d, v3.2d
               	ldr	q3, [sp, #0x30]
               	ldr	q4, [sp, #0x70]
               	sub	v3.2d, v3.2d, v4.2d
               	str	q0, [x0, #0x40]
               	str	q1, [x0, #0x50]
               	str	q2, [x0, #0x60]
               	str	q3, [x0, #0x70]
               	ldr	x1, [sp]
               	ldr	x2, [sp, #0x40]
               	mul	x1, x1, x2
               	ldr	x2, [sp, #0x8]
               	ldr	x3, [sp, #0x48]
               	mul	x2, x2, x3
               	ldr	x3, [sp, #0x10]
               	ldr	x4, [sp, #0x50]
               	mul	x3, x3, x4
               	ldr	x4, [sp, #0x18]
               	ldr	x5, [sp, #0x58]
               	mul	x4, x4, x5
               	ldr	x5, [sp, #0x20]
               	ldr	x6, [sp, #0x60]
               	mul	x5, x5, x6
               	ldr	x6, [sp, #0x28]
               	ldr	x7, [sp, #0x68]
               	mul	x6, x6, x7
               	ldr	x7, [sp, #0x30]
               	ldr	x8, [sp, #0x70]
               	mul	x7, x7, x8
               	ldr	x8, [sp, #0x38]
               	ldr	x9, [sp, #0x78]
               	mul	x8, x8, x9
               	stp	x1, x2, [x0, #0x80]
               	stp	x3, x4, [x0, #0x90]
               	stp	x5, x6, [x0, #0xa0]
               	stp	x7, x8, [x0, #0xb0]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x40]
               	and	v0.16b, v0.16b, v1.16b
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [sp, #0x50]
               	and	v1.16b, v1.16b, v2.16b
               	ldr	q2, [sp, #0x20]
               	ldr	q3, [sp, #0x60]
               	and	v2.16b, v2.16b, v3.16b
               	ldr	q3, [sp, #0x30]
               	ldr	q4, [sp, #0x70]
               	and	v3.16b, v3.16b, v4.16b
               	str	q0, [x0, #0xc0]
               	str	q1, [x0, #0xd0]
               	str	q2, [x0, #0xe0]
               	str	q3, [x0, #0xf0]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x40]
               	orr	v0.16b, v0.16b, v1.16b
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [sp, #0x50]
               	orr	v1.16b, v1.16b, v2.16b
               	ldr	q2, [sp, #0x20]
               	ldr	q3, [sp, #0x60]
               	orr	v2.16b, v2.16b, v3.16b
               	ldr	q3, [sp, #0x30]
               	ldr	q4, [sp, #0x70]
               	orr	v3.16b, v3.16b, v4.16b
               	str	q0, [x0, #0x100]
               	str	q1, [x0, #0x110]
               	str	q2, [x0, #0x120]
               	str	q3, [x0, #0x130]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x40]
               	eor	v0.16b, v0.16b, v1.16b
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [sp, #0x50]
               	eor	v1.16b, v1.16b, v2.16b
               	ldr	q2, [sp, #0x20]
               	ldr	q3, [sp, #0x60]
               	eor	v2.16b, v2.16b, v3.16b
               	ldr	q3, [sp, #0x30]
               	ldr	q4, [sp, #0x70]
               	eor	v3.16b, v3.16b, v4.16b
               	str	q0, [x0, #0x140]
               	str	q1, [x0, #0x150]
               	str	q2, [x0, #0x160]
               	str	q3, [x0, #0x170]
               	ldr	q0, [sp]
               	neg	v0.2d, v0.2d
               	ldr	q1, [sp, #0x10]
               	neg	v1.2d, v1.2d
               	ldr	q2, [sp, #0x20]
               	neg	v2.2d, v2.2d
               	ldr	q3, [sp, #0x30]
               	neg	v3.2d, v3.2d
               	str	q0, [x0, #0x180]
               	str	q1, [x0, #0x190]
               	str	q2, [x0, #0x1a0]
               	str	q3, [x0, #0x1b0]
               	ldr	q0, [sp]
               	mvn	v0.16b, v0.16b
               	ldr	q1, [sp, #0x10]
               	mvn	v1.16b, v1.16b
               	ldr	q2, [sp, #0x20]
               	mvn	v2.16b, v2.16b
               	ldr	q3, [sp, #0x30]
               	mvn	v3.16b, v3.16b
               	str	q0, [x0, #0x1c0]
               	str	q1, [x0, #0x1d0]
               	str	q2, [x0, #0x1e0]
               	str	q3, [x0, #0x1f0]
               	ldr	q0, [sp]
               	shl	v0.2d, v0.2d, #0x3
               	ldr	q1, [sp, #0x10]
               	shl	v1.2d, v1.2d, #0x3
               	ldr	q2, [sp, #0x20]
               	shl	v2.2d, v2.2d, #0x3
               	ldr	q3, [sp, #0x30]
               	shl	v3.2d, v3.2d, #0x3
               	str	q0, [x0, #0x200]
               	str	q1, [x0, #0x210]
               	str	q2, [x0, #0x220]
               	str	q3, [x0, #0x230]
               	ldr	q0, [sp]
               	sshr	v0.2d, v0.2d, #0x5
               	ldr	q1, [sp, #0x10]
               	sshr	v1.2d, v1.2d, #0x5
               	ldr	q2, [sp, #0x20]
               	sshr	v2.2d, v2.2d, #0x5
               	ldr	q3, [sp, #0x30]
               	sshr	v3.2d, v3.2d, #0x5
               	str	q0, [x0, #0x240]
               	str	q1, [x0, #0x250]
               	str	q2, [x0, #0x260]
               	str	q3, [x0, #0x270]
               	ldr	q0, [sp, #0x40]
               	ldr	q1, [sp]
               	cmgt	v0.2d, v0.2d, v1.2d
               	ldr	q1, [sp, #0x50]
               	ldr	q2, [sp, #0x10]
               	cmgt	v1.2d, v1.2d, v2.2d
               	ldr	q2, [sp, #0x60]
               	ldr	q3, [sp, #0x20]
               	cmgt	v2.2d, v2.2d, v3.2d
               	ldr	q3, [sp, #0x70]
               	ldr	q4, [sp, #0x30]
               	cmgt	v3.2d, v3.2d, v4.2d
               	str	q0, [x0, #0x280]
               	str	q1, [x0, #0x290]
               	str	q2, [x0, #0x2a0]
               	str	q3, [x0, #0x2b0]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x40]
               	cmge	v0.2d, v0.2d, v1.2d
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [sp, #0x50]
               	cmge	v1.2d, v1.2d, v2.2d
               	ldr	q2, [sp, #0x20]
               	ldr	q3, [sp, #0x60]
               	cmge	v2.2d, v2.2d, v3.2d
               	ldr	q3, [sp, #0x30]
               	ldr	q4, [sp, #0x70]
               	cmge	v3.2d, v3.2d, v4.2d
               	str	q0, [x0, #0x2c0]
               	str	q1, [x0, #0x2d0]
               	str	q2, [x0, #0x2e0]
               	str	q3, [x0, #0x2f0]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x40]
               	cmeq	v0.2d, v0.2d, v1.2d
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [sp, #0x50]
               	cmeq	v1.2d, v1.2d, v2.2d
               	ldr	q2, [sp, #0x20]
               	ldr	q3, [sp, #0x60]
               	cmeq	v2.2d, v2.2d, v3.2d
               	ldr	q3, [sp, #0x30]
               	ldr	q4, [sp, #0x70]
               	cmeq	v3.2d, v3.2d, v4.2d
               	str	q0, [x0, #0x300]
               	str	q1, [x0, #0x310]
               	str	q2, [x0, #0x320]
               	str	q3, [x0, #0x330]
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret

<check_s64x8>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x400
               	stp	x20, x21, [sp]
               	stp	x22, x23, [sp, #0x10]
               	stp	x24, x25, [sp, #0x20]
               	stp	x26, x27, [sp, #0x30]
               	mov	x0, #0x0                // =0
               	mov	x5, #0x5556             // =21846
               	movk	x5, #0x5555, lsl #16
               	mov	x3, #0x814f             // =33103
               	movk	x3, #0xf767, lsl #16
               	movk	x3, #0x7b7e, lsl #32
               	movk	x3, #0x1405, lsl #48
               	mov	x4, #0x7f2d             // =32557
               	movk	x4, #0x4c95, lsl #16
               	movk	x4, #0xf42d, lsl #32
               	movk	x4, #0x5851, lsl #48
               	adrp	x2, <page>
               	add	x6, sp, #0x80
               	add	x7, sp, #0x40
               	b	<addr>
               	str	x1, [x6, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.ge	<addr>
               	ldr	x1, [x2, #0x10]
               	mul	x1, x1, x4
               	add	x1, x1, x3
               	str	x1, [x2, #0x10]
               	lsr	x1, x1, #11
               	str	x1, [x7, x0, lsl #3]
               	mul	x8, x0, x5
               	lsr	x8, x8, #32
               	add	x8, x8, x8, lsl #1
               	sub	x8, x0, x8
               	cbz	x8, <addr>
               	ldr	x1, [x2, #0x10]
               	mul	x1, x1, x4
               	add	x1, x1, x3
               	str	x1, [x2, #0x10]
               	lsr	x1, x1, #11
               	b	<addr>
               	add	x20, sp, #0x40
               	add	x21, sp, #0x80
               	mov	x1, x20
               	mov	x2, x21
               	add	x0, sp, #0xc0
               	bl	<addr>
               	mov	x4, #0x0                // =0
               	add	x2, sp, #0xc0
               	add	x5, x2, #0x40
               	add	x6, x2, #0x80
               	add	x7, x2, #0xc0
               	add	x8, x2, #0x100
               	add	x9, x2, #0x140
               	mov	x0, x4
               	ldr	x1, [x20, x0, lsl #3]
               	ldr	x3, [x21, x0, lsl #3]
               	add	x10, x1, x3
               	sub	x11, x1, x3
               	mul	x12, x1, x3
               	and	x13, x1, x3
               	orr	x14, x1, x3
               	eor	x15, x1, x3
               	neg	x22, x1
               	mvn	x23, x1
               	lsl	x24, x1, #3
               	asr	x25, x1, #5
               	add	x3, sp, #0x80
               	ldr	x3, [x3, x0, lsl #3]
               	cmp	x1, x3
               	cset	x1, lt
               	neg	x1, x1
               	add	x26, sp, #0x40
               	ldr	x26, [x26, x0, lsl #3]
               	cmp	x26, x3
               	cset	x3, ge
               	neg	x3, x3
               	add	x26, sp, #0x40
               	ldr	x26, [x26, x0, lsl #3]
               	add	x27, sp, #0x80
               	ldr	x27, [x27, x0, lsl #3]
               	cmp	x26, x27
               	cset	x26, eq
               	neg	x26, x26
               	ldr	x27, [x2, x0, lsl #3]
               	cmp	x27, x10
               	b.ne	<addr>
               	mov	x27, #0x1               // =1
               	ldr	x10, [x5, x0, lsl #3]
               	cmp	x10, x11
               	b.ne	<addr>
               	mov	x11, #0x2               // =2
               	ldr	x10, [x6, x0, lsl #3]
               	cmp	x10, x12
               	b.ne	<addr>
               	mov	x11, #0x3               // =3
               	ldr	x10, [x7, x0, lsl #3]
               	cmp	x10, x13
               	b.ne	<addr>
               	mov	x11, #0x4               // =4
               	ldr	x10, [x8, x0, lsl #3]
               	cmp	x10, x14
               	b.ne	<addr>
               	mov	x11, #0x5               // =5
               	ldr	x10, [x9, x0, lsl #3]
               	cmp	x10, x15
               	b.ne	<addr>
               	mov	x11, #0x6               // =6
               	add	x10, x2, #0x180
               	ldr	x10, [x10, x0, lsl #3]
               	cmp	x10, x22
               	b.ne	<addr>
               	mov	x11, #0x7               // =7
               	add	x10, x2, #0x1c0
               	ldr	x10, [x10, x0, lsl #3]
               	cmp	x10, x23
               	b.ne	<addr>
               	mov	x11, #0x8               // =8
               	add	x10, x2, #0x200
               	ldr	x10, [x10, x0, lsl #3]
               	cmp	x10, x24
               	b.ne	<addr>
               	mov	x11, #0x9               // =9
               	add	x10, x2, #0x240
               	ldr	x10, [x10, x0, lsl #3]
               	cmp	x10, x25
               	b.ne	<addr>
               	mov	x11, #0xa               // =10
               	add	x10, x2, #0x280
               	ldr	x10, [x10, x0, lsl #3]
               	cmp	x10, x1
               	b.ne	<addr>
               	mov	x10, #0xb               // =11
               	add	x1, x2, #0x2c0
               	ldr	x1, [x1, x0, lsl #3]
               	cmp	x1, x3
               	b.ne	<addr>
               	mov	x3, #0xc                // =12
               	add	x1, x2, #0x300
               	ldr	x1, [x1, x0, lsl #3]
               	cmp	x1, x26
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x400
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x4, x3
               	add	x0, x4, #0x80
               	add	x0, x0, #0x1
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x400
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x4, x10
               	b	<addr>
               	mov	x4, x11
               	b	<addr>
               	mov	x4, x11
               	b	<addr>
               	mov	x4, x11
               	b	<addr>
               	mov	x4, x11
               	b	<addr>
               	mov	x4, x11
               	b	<addr>
               	mov	x4, x11
               	b	<addr>
               	mov	x4, x11
               	b	<addr>
               	mov	x4, x11
               	b	<addr>
               	mov	x4, x11
               	b	<addr>
               	mov	x4, x27
               	b	<addr>

<ops_f32x8>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x40
               	mov	x3, sp
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x3]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x3, #0x10]
               	add	x1, sp, #0x20
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldr	q0, [sp]
               	ldr	q1, [x2]
               	fadd	v0.4s, v0.4s, v1.4s
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [x2, #0x10]
               	fadd	v1.4s, v1.4s, v2.4s
               	str	q0, [x0]
               	str	q1, [x0, #0x10]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x20]
               	fsub	v0.4s, v0.4s, v1.4s
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [sp, #0x30]
               	fsub	v1.4s, v1.4s, v2.4s
               	str	q0, [x0, #0x20]
               	str	q1, [x0, #0x30]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x20]
               	fmul	v0.4s, v0.4s, v1.4s
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [sp, #0x30]
               	fmul	v1.4s, v1.4s, v2.4s
               	str	q0, [x0, #0x40]
               	str	q1, [x0, #0x50]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x20]
               	fdiv	v0.4s, v0.4s, v1.4s
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [sp, #0x30]
               	fdiv	v1.4s, v1.4s, v2.4s
               	str	q0, [x0, #0x60]
               	str	q1, [x0, #0x70]
               	ldp	s0, s1, [sp]
               	ldp	s2, s3, [sp, #0x8]
               	mov	v0.s[1], v1.s[0]
               	mov	v0.s[2], v2.s[0]
               	mov	v0.s[3], v3.s[0]
               	fneg	v0.4s, v0.4s
               	ldp	s1, s2, [sp, #0x10]
               	ldp	s3, s4, [sp, #0x18]
               	mov	v1.s[1], v2.s[0]
               	mov	v1.s[2], v3.s[0]
               	mov	v1.s[3], v4.s[0]
               	fneg	v1.4s, v1.4s
               	str	q0, [x0, #0x80]
               	str	q1, [x0, #0x90]
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret

<check_f32x8>:
               	stp	x20, x21, [sp, #-0x100]!
               	stp	x29, x30, [sp, #0xf0]
               	add	x29, sp, #0xf0
               	adrp	x0, <page>
               	ldr	x1, [x0, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x1, x1, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x1, x1, x17
               	str	x1, [x0, #0x10]
               	lsr	x2, x1, #11
               	mov	x1, #0xf065             // =61541
               	movk	x1, #0x7159, lsl #16
               	movk	x1, #0xc06a, lsl #32
               	movk	x1, #0x20, lsl #48
               	umulh	x3, x2, x1
               	mov	x4, #0x7d1              // =2001
               	msub	x2, x3, x4, x2
               	sub	x2, x2, #0x3e8
               	scvtf	s1, x2
               	fmov	s0, #8.00000000
               	fdiv	s1, s1, s0
               	str	s1, [sp, #0x10]
               	ldr	x2, [x0, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x2, x2, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x2, x2, x17
               	str	x2, [x0, #0x10]
               	lsr	x3, x2, #11
               	mov	x2, #0xa7f0             // =42992
               	movk	x2, #0x4bc6, lsl #16
               	movk	x2, #0x8937, lsl #32
               	movk	x2, #0x41, lsl #48
               	umulh	x4, x3, x2
               	mov	x5, #0x3e8              // =1000
               	msub	x3, x4, x5, x3
               	add	x3, x3, #0x1
               	ucvtf	s2, x3
               	fmov	s1, #4.00000000
               	fdiv	s2, s2, s1
               	str	s2, [sp, #0x30]
               	ldr	x3, [x0, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x3, x3, x17
               	str	x3, [x0, #0x10]
               	lsr	x3, x3, #11
               	umulh	x4, x3, x1
               	mov	x5, #0x7d1              // =2001
               	msub	x3, x4, x5, x3
               	sub	x3, x3, #0x3e8
               	scvtf	s2, x3
               	fdiv	s2, s2, s0
               	str	s2, [sp, #0x14]
               	ldr	x3, [x0, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x3, x3, x17
               	str	x3, [x0, #0x10]
               	lsr	x3, x3, #11
               	umulh	x4, x3, x2
               	mov	x5, #0x3e8              // =1000
               	msub	x3, x4, x5, x3
               	add	x3, x3, #0x1
               	ucvtf	s2, x3
               	fdiv	s2, s2, s1
               	str	s2, [sp, #0x34]
               	ldr	x3, [x0, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x3, x3, x17
               	str	x3, [x0, #0x10]
               	lsr	x3, x3, #11
               	umulh	x4, x3, x1
               	mov	x5, #0x7d1              // =2001
               	msub	x3, x4, x5, x3
               	sub	x3, x3, #0x3e8
               	scvtf	s2, x3
               	fdiv	s2, s2, s0
               	str	s2, [sp, #0x18]
               	ldr	x3, [x0, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x3, x3, x17
               	str	x3, [x0, #0x10]
               	lsr	x3, x3, #11
               	umulh	x4, x3, x2
               	mov	x5, #0x3e8              // =1000
               	msub	x3, x4, x5, x3
               	add	x3, x3, #0x1
               	ucvtf	s2, x3
               	fdiv	s1, s2, s1
               	str	s1, [sp, #0x38]
               	ldr	x3, [x0, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x3, x3, x17
               	str	x3, [x0, #0x10]
               	lsr	x3, x3, #11
               	umulh	x4, x3, x1
               	mov	x5, #0x7d1              // =2001
               	msub	x3, x4, x5, x3
               	sub	x3, x3, #0x3e8
               	scvtf	s1, x3
               	fdiv	s0, s1, s0
               	str	s0, [sp, #0x1c]
               	ldr	x3, [x0, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x3, x3, x17
               	str	x3, [x0, #0x10]
               	lsr	x0, x3, #11
               	umulh	x3, x0, x2
               	mov	x4, #0x3e8              // =1000
               	msub	x0, x3, x4, x0
               	add	x0, x0, #0x1
               	ucvtf	s1, x0
               	fmov	s0, #4.00000000
               	fdiv	s1, s1, s0
               	str	s1, [sp, #0x3c]
               	adrp	x0, <page>
               	ldr	x3, [x0, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x3, x3, x17
               	str	x3, [x0, #0x10]
               	lsr	x3, x3, #11
               	umulh	x4, x3, x1
               	mov	x5, #0x7d1              // =2001
               	msub	x3, x4, x5, x3
               	sub	x3, x3, #0x3e8
               	scvtf	s2, x3
               	fmov	s1, #8.00000000
               	fdiv	s2, s2, s1
               	str	s2, [sp, #0x20]
               	ldr	x3, [x0, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x3, x3, x17
               	str	x3, [x0, #0x10]
               	lsr	x3, x3, #11
               	umulh	x4, x3, x2
               	mov	x5, #0x3e8              // =1000
               	msub	x3, x4, x5, x3
               	add	x3, x3, #0x1
               	ucvtf	s2, x3
               	fdiv	s2, s2, s0
               	str	s2, [sp, #0x40]
               	ldr	x3, [x0, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x3, x3, x17
               	str	x3, [x0, #0x10]
               	lsr	x3, x3, #11
               	umulh	x4, x3, x1
               	mov	x5, #0x7d1              // =2001
               	msub	x3, x4, x5, x3
               	sub	x3, x3, #0x3e8
               	scvtf	s2, x3
               	fdiv	s2, s2, s1
               	str	s2, [sp, #0x24]
               	ldr	x3, [x0, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x3, x3, x17
               	str	x3, [x0, #0x10]
               	lsr	x3, x3, #11
               	umulh	x4, x3, x2
               	mov	x5, #0x3e8              // =1000
               	msub	x3, x4, x5, x3
               	add	x3, x3, #0x1
               	ucvtf	s2, x3
               	fdiv	s2, s2, s0
               	str	s2, [sp, #0x44]
               	ldr	x3, [x0, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x3, x3, x17
               	str	x3, [x0, #0x10]
               	lsr	x3, x3, #11
               	umulh	x4, x3, x1
               	mov	x5, #0x7d1              // =2001
               	msub	x3, x4, x5, x3
               	sub	x3, x3, #0x3e8
               	scvtf	s2, x3
               	fdiv	s2, s2, s1
               	str	s2, [sp, #0x28]
               	ldr	x3, [x0, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x3, x3, x17
               	str	x3, [x0, #0x10]
               	lsr	x3, x3, #11
               	umulh	x4, x3, x2
               	mov	x5, #0x3e8              // =1000
               	msub	x3, x4, x5, x3
               	add	x3, x3, #0x1
               	ucvtf	s2, x3
               	fdiv	s0, s2, s0
               	str	s0, [sp, #0x48]
               	ldr	x3, [x0, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x3, x3, x17
               	str	x3, [x0, #0x10]
               	lsr	x0, x3, #11
               	umulh	x1, x0, x1
               	mov	x3, #0x7d1              // =2001
               	msub	x0, x1, x3, x0
               	sub	x0, x0, #0x3e8
               	scvtf	s0, x0
               	fdiv	s0, s0, s1
               	str	s0, [sp, #0x2c]
               	add	x20, sp, #0x30
               	adrp	x0, <page>
               	ldr	x1, [x0, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x1, x1, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x1, x1, x17
               	str	x1, [x0, #0x10]
               	lsr	x0, x1, #11
               	umulh	x1, x0, x2
               	mov	x2, #0x3e8              // =1000
               	msub	x0, x1, x2, x0
               	add	x0, x0, #0x1
               	ucvtf	s0, x0
               	fmov	s1, #4.00000000
               	fdiv	s0, s0, s1
               	str	s0, [sp, #0x4c]
               	add	x21, sp, #0x10
               	mov	x1, x21
               	mov	x2, x20
               	add	x0, sp, #0x50
               	bl	<addr>
               	mov	x2, #0x0                // =0
               	add	x1, sp, #0x50
               	add	x3, sp, #0x30
               	add	x4, sp, #0x10
               	add	x5, x1, #0x20
               	add	x6, x1, #0x40
               	add	x7, x1, #0x60
               	add	x8, x1, #0x80
               	mov	x0, x2
               	ldr	s0, [x21, x0, lsl #2]
               	ldr	s1, [x20, x0, lsl #2]
               	fadd	s2, s0, s1
               	fsub	s3, s0, s1
               	ldr	s1, [x3, x0, lsl #2]
               	fmul	s4, s0, s1
               	ldr	s0, [x4, x0, lsl #2]
               	fdiv	s1, s0, s1
               	fneg	s0, s0
               	ldr	s5, [x1, x0, lsl #2]
               	fcmp	s5, s2
               	b.ne	<addr>
               	mov	x10, #0x1               // =1
               	ldr	s2, [x5, x0, lsl #2]
               	fcmp	s2, s3
               	b.ne	<addr>
               	mov	x10, #0x2               // =2
               	ldr	s2, [x6, x0, lsl #2]
               	fcmp	s2, s4
               	b.ne	<addr>
               	mov	x10, #0x3               // =3
               	ldr	s2, [x7, x0, lsl #2]
               	fcmp	s2, s1
               	b.ne	<addr>
               	mov	x10, #0x4               // =4
               	ldr	s1, [x8, x0, lsl #2]
               	fcmp	s1, s0
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0xf0]
               	ldp	x20, x21, [sp], #0x100
               	ret
               	mov	x2, x10
               	add	x0, x2, #0x90
               	add	x0, x0, #0x1
               	ldp	x29, x30, [sp, #0xf0]
               	ldp	x20, x21, [sp], #0x100
               	ret
               	mov	x2, x10
               	b	<addr>
               	mov	x2, x10
               	b	<addr>
               	mov	x2, x10
               	b	<addr>

<ops_f32x16>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x80
               	mov	x3, sp
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x3]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x3, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x3, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x3, #0x30]
               	add	x1, sp, #0x40
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x2, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	ldp	x16, x17, [x2, #0x30]
               	stp	x16, x17, [x1, #0x30]
               	ldr	q0, [sp]
               	ldr	q1, [x2]
               	fadd	v0.4s, v0.4s, v1.4s
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [x2, #0x10]
               	fadd	v1.4s, v1.4s, v2.4s
               	ldr	q2, [sp, #0x20]
               	ldr	q3, [x2, #0x20]
               	fadd	v2.4s, v2.4s, v3.4s
               	ldr	q3, [sp, #0x30]
               	ldr	q4, [x2, #0x30]
               	fadd	v3.4s, v3.4s, v4.4s
               	str	q0, [x0]
               	str	q1, [x0, #0x10]
               	str	q2, [x0, #0x20]
               	str	q3, [x0, #0x30]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x40]
               	fsub	v0.4s, v0.4s, v1.4s
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [sp, #0x50]
               	fsub	v1.4s, v1.4s, v2.4s
               	ldr	q2, [sp, #0x20]
               	ldr	q3, [sp, #0x60]
               	fsub	v2.4s, v2.4s, v3.4s
               	ldr	q3, [sp, #0x30]
               	ldr	q4, [sp, #0x70]
               	fsub	v3.4s, v3.4s, v4.4s
               	str	q0, [x0, #0x40]
               	str	q1, [x0, #0x50]
               	str	q2, [x0, #0x60]
               	str	q3, [x0, #0x70]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x40]
               	fmul	v0.4s, v0.4s, v1.4s
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [sp, #0x50]
               	fmul	v1.4s, v1.4s, v2.4s
               	ldr	q2, [sp, #0x20]
               	ldr	q3, [sp, #0x60]
               	fmul	v2.4s, v2.4s, v3.4s
               	ldr	q3, [sp, #0x30]
               	ldr	q4, [sp, #0x70]
               	fmul	v3.4s, v3.4s, v4.4s
               	str	q0, [x0, #0x80]
               	str	q1, [x0, #0x90]
               	str	q2, [x0, #0xa0]
               	str	q3, [x0, #0xb0]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x40]
               	fdiv	v0.4s, v0.4s, v1.4s
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [sp, #0x50]
               	fdiv	v1.4s, v1.4s, v2.4s
               	ldr	q2, [sp, #0x20]
               	ldr	q3, [sp, #0x60]
               	fdiv	v2.4s, v2.4s, v3.4s
               	ldr	q3, [sp, #0x30]
               	ldr	q4, [sp, #0x70]
               	fdiv	v3.4s, v3.4s, v4.4s
               	str	q0, [x0, #0xc0]
               	str	q1, [x0, #0xd0]
               	str	q2, [x0, #0xe0]
               	str	q3, [x0, #0xf0]
               	add	x0, x0, #0x100
               	add	x1, sp, #0x40
               	ldr	s0, [sp]
               	fneg	s0, s0
               	str	s0, [sp, #0x40]
               	ldr	s0, [sp, #0x4]
               	fneg	s0, s0
               	str	s0, [sp, #0x44]
               	ldr	s0, [sp, #0x8]
               	fneg	s0, s0
               	str	s0, [sp, #0x48]
               	ldr	s0, [sp, #0xc]
               	fneg	s0, s0
               	str	s0, [sp, #0x4c]
               	ldr	s0, [sp, #0x10]
               	fneg	s0, s0
               	str	s0, [sp, #0x50]
               	ldr	s0, [sp, #0x14]
               	fneg	s0, s0
               	str	s0, [sp, #0x54]
               	ldr	s0, [sp, #0x18]
               	fneg	s0, s0
               	str	s0, [sp, #0x58]
               	ldr	s0, [sp, #0x1c]
               	fneg	s0, s0
               	str	s0, [sp, #0x5c]
               	ldr	s0, [sp, #0x20]
               	fneg	s0, s0
               	str	s0, [sp, #0x60]
               	ldr	s0, [sp, #0x24]
               	fneg	s0, s0
               	str	s0, [sp, #0x64]
               	ldr	s0, [sp, #0x28]
               	fneg	s0, s0
               	str	s0, [sp, #0x68]
               	ldr	s0, [sp, #0x2c]
               	fneg	s0, s0
               	str	s0, [sp, #0x6c]
               	ldr	s0, [sp, #0x30]
               	fneg	s0, s0
               	str	s0, [sp, #0x70]
               	ldr	s0, [sp, #0x34]
               	fneg	s0, s0
               	str	s0, [sp, #0x74]
               	ldr	s0, [sp, #0x38]
               	fneg	s0, s0
               	str	s0, [sp, #0x78]
               	ldr	s0, [sp, #0x3c]
               	fneg	s0, s0
               	str	s0, [sp, #0x7c]
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret

<check_f32x16>:
               	stp	x20, x21, [sp, #-0x1e0]!
               	stp	x29, x30, [sp, #0x1d0]
               	add	x29, sp, #0x1d0
               	adrp	x0, <page>
               	ldr	x1, [x0, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x1, x1, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x1, x1, x17
               	str	x1, [x0, #0x10]
               	lsr	x2, x1, #11
               	mov	x1, #0xf065             // =61541
               	movk	x1, #0x7159, lsl #16
               	movk	x1, #0xc06a, lsl #32
               	movk	x1, #0x20, lsl #48
               	umulh	x3, x2, x1
               	mov	x4, #0x7d1              // =2001
               	msub	x2, x3, x4, x2
               	sub	x2, x2, #0x3e8
               	scvtf	s1, x2
               	fmov	s0, #8.00000000
               	fdiv	s1, s1, s0
               	str	s1, [sp, #0x10]
               	ldr	x2, [x0, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x2, x2, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x2, x2, x17
               	str	x2, [x0, #0x10]
               	lsr	x3, x2, #11
               	mov	x2, #0xa7f0             // =42992
               	movk	x2, #0x4bc6, lsl #16
               	movk	x2, #0x8937, lsl #32
               	movk	x2, #0x41, lsl #48
               	umulh	x4, x3, x2
               	mov	x5, #0x3e8              // =1000
               	msub	x3, x4, x5, x3
               	add	x3, x3, #0x1
               	ucvtf	s2, x3
               	fmov	s1, #4.00000000
               	fdiv	s2, s2, s1
               	str	s2, [sp, #0x50]
               	ldr	x3, [x0, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x3, x3, x17
               	str	x3, [x0, #0x10]
               	lsr	x3, x3, #11
               	umulh	x4, x3, x1
               	mov	x5, #0x7d1              // =2001
               	msub	x3, x4, x5, x3
               	sub	x3, x3, #0x3e8
               	scvtf	s2, x3
               	fdiv	s2, s2, s0
               	str	s2, [sp, #0x14]
               	ldr	x3, [x0, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x3, x3, x17
               	str	x3, [x0, #0x10]
               	lsr	x3, x3, #11
               	umulh	x4, x3, x2
               	mov	x5, #0x3e8              // =1000
               	msub	x3, x4, x5, x3
               	add	x3, x3, #0x1
               	ucvtf	s2, x3
               	fdiv	s2, s2, s1
               	str	s2, [sp, #0x54]
               	ldr	x3, [x0, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x3, x3, x17
               	str	x3, [x0, #0x10]
               	lsr	x3, x3, #11
               	umulh	x4, x3, x1
               	mov	x5, #0x7d1              // =2001
               	msub	x3, x4, x5, x3
               	sub	x3, x3, #0x3e8
               	scvtf	s2, x3
               	fdiv	s2, s2, s0
               	str	s2, [sp, #0x18]
               	ldr	x3, [x0, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x3, x3, x17
               	str	x3, [x0, #0x10]
               	lsr	x3, x3, #11
               	umulh	x4, x3, x2
               	mov	x5, #0x3e8              // =1000
               	msub	x3, x4, x5, x3
               	add	x3, x3, #0x1
               	ucvtf	s2, x3
               	fdiv	s1, s2, s1
               	str	s1, [sp, #0x58]
               	ldr	x3, [x0, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x3, x3, x17
               	str	x3, [x0, #0x10]
               	lsr	x3, x3, #11
               	umulh	x4, x3, x1
               	mov	x5, #0x7d1              // =2001
               	msub	x3, x4, x5, x3
               	sub	x3, x3, #0x3e8
               	scvtf	s1, x3
               	fdiv	s0, s1, s0
               	str	s0, [sp, #0x1c]
               	ldr	x3, [x0, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x3, x3, x17
               	str	x3, [x0, #0x10]
               	lsr	x0, x3, #11
               	umulh	x3, x0, x2
               	mov	x4, #0x3e8              // =1000
               	msub	x0, x3, x4, x0
               	add	x0, x0, #0x1
               	ucvtf	s1, x0
               	fmov	s0, #4.00000000
               	fdiv	s1, s1, s0
               	str	s1, [sp, #0x5c]
               	adrp	x0, <page>
               	ldr	x3, [x0, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x3, x3, x17
               	str	x3, [x0, #0x10]
               	lsr	x3, x3, #11
               	umulh	x4, x3, x1
               	mov	x5, #0x7d1              // =2001
               	msub	x3, x4, x5, x3
               	sub	x3, x3, #0x3e8
               	scvtf	s2, x3
               	fmov	s1, #8.00000000
               	fdiv	s2, s2, s1
               	str	s2, [sp, #0x20]
               	ldr	x3, [x0, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x3, x3, x17
               	str	x3, [x0, #0x10]
               	lsr	x3, x3, #11
               	umulh	x4, x3, x2
               	mov	x5, #0x3e8              // =1000
               	msub	x3, x4, x5, x3
               	add	x3, x3, #0x1
               	ucvtf	s2, x3
               	fdiv	s2, s2, s0
               	str	s2, [sp, #0x60]
               	ldr	x3, [x0, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x3, x3, x17
               	str	x3, [x0, #0x10]
               	lsr	x3, x3, #11
               	umulh	x4, x3, x1
               	mov	x5, #0x7d1              // =2001
               	msub	x3, x4, x5, x3
               	sub	x3, x3, #0x3e8
               	scvtf	s2, x3
               	fdiv	s2, s2, s1
               	str	s2, [sp, #0x24]
               	ldr	x3, [x0, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x3, x3, x17
               	str	x3, [x0, #0x10]
               	lsr	x3, x3, #11
               	umulh	x4, x3, x2
               	mov	x5, #0x3e8              // =1000
               	msub	x3, x4, x5, x3
               	add	x3, x3, #0x1
               	ucvtf	s2, x3
               	fdiv	s2, s2, s0
               	str	s2, [sp, #0x64]
               	ldr	x3, [x0, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x3, x3, x17
               	str	x3, [x0, #0x10]
               	lsr	x3, x3, #11
               	umulh	x4, x3, x1
               	mov	x5, #0x7d1              // =2001
               	msub	x3, x4, x5, x3
               	sub	x3, x3, #0x3e8
               	scvtf	s2, x3
               	fdiv	s2, s2, s1
               	str	s2, [sp, #0x28]
               	ldr	x3, [x0, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x3, x3, x17
               	str	x3, [x0, #0x10]
               	lsr	x3, x3, #11
               	umulh	x4, x3, x2
               	mov	x5, #0x3e8              // =1000
               	msub	x3, x4, x5, x3
               	add	x3, x3, #0x1
               	ucvtf	s2, x3
               	fdiv	s0, s2, s0
               	str	s0, [sp, #0x68]
               	ldr	x3, [x0, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x3, x3, x17
               	str	x3, [x0, #0x10]
               	lsr	x0, x3, #11
               	umulh	x3, x0, x1
               	mov	x4, #0x7d1              // =2001
               	msub	x0, x3, x4, x0
               	sub	x0, x0, #0x3e8
               	scvtf	s0, x0
               	fdiv	s0, s0, s1
               	str	s0, [sp, #0x2c]
               	adrp	x0, <page>
               	ldr	x3, [x0, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x3, x3, x17
               	str	x3, [x0, #0x10]
               	lsr	x3, x3, #11
               	umulh	x4, x3, x2
               	mov	x5, #0x3e8              // =1000
               	msub	x3, x4, x5, x3
               	add	x3, x3, #0x1
               	ucvtf	s1, x3
               	fmov	s0, #4.00000000
               	fdiv	s1, s1, s0
               	str	s1, [sp, #0x6c]
               	ldr	x3, [x0, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x3, x3, x17
               	str	x3, [x0, #0x10]
               	lsr	x3, x3, #11
               	umulh	x4, x3, x1
               	mov	x5, #0x7d1              // =2001
               	msub	x3, x4, x5, x3
               	sub	x3, x3, #0x3e8
               	scvtf	s2, x3
               	fmov	s1, #8.00000000
               	fdiv	s2, s2, s1
               	str	s2, [sp, #0x30]
               	ldr	x3, [x0, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x3, x3, x17
               	str	x3, [x0, #0x10]
               	lsr	x3, x3, #11
               	umulh	x4, x3, x2
               	mov	x5, #0x3e8              // =1000
               	msub	x3, x4, x5, x3
               	add	x3, x3, #0x1
               	ucvtf	s2, x3
               	fdiv	s2, s2, s0
               	str	s2, [sp, #0x70]
               	ldr	x3, [x0, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x3, x3, x17
               	str	x3, [x0, #0x10]
               	lsr	x3, x3, #11
               	umulh	x4, x3, x1
               	mov	x5, #0x7d1              // =2001
               	msub	x3, x4, x5, x3
               	sub	x3, x3, #0x3e8
               	scvtf	s2, x3
               	fdiv	s2, s2, s1
               	str	s2, [sp, #0x34]
               	ldr	x3, [x0, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x3, x3, x17
               	str	x3, [x0, #0x10]
               	lsr	x3, x3, #11
               	umulh	x4, x3, x2
               	mov	x5, #0x3e8              // =1000
               	msub	x3, x4, x5, x3
               	add	x3, x3, #0x1
               	ucvtf	s2, x3
               	fdiv	s2, s2, s0
               	str	s2, [sp, #0x74]
               	ldr	x3, [x0, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x3, x3, x17
               	str	x3, [x0, #0x10]
               	lsr	x3, x3, #11
               	umulh	x4, x3, x1
               	mov	x5, #0x7d1              // =2001
               	msub	x3, x4, x5, x3
               	sub	x3, x3, #0x3e8
               	scvtf	s2, x3
               	fdiv	s1, s2, s1
               	str	s1, [sp, #0x38]
               	ldr	x3, [x0, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x3, x3, x17
               	str	x3, [x0, #0x10]
               	lsr	x3, x3, #11
               	umulh	x4, x3, x2
               	mov	x5, #0x3e8              // =1000
               	msub	x3, x4, x5, x3
               	add	x3, x3, #0x1
               	ucvtf	s1, x3
               	fdiv	s0, s1, s0
               	str	s0, [sp, #0x78]
               	ldr	x3, [x0, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x3, x3, x17
               	str	x3, [x0, #0x10]
               	lsr	x0, x3, #11
               	umulh	x3, x0, x1
               	mov	x4, #0x7d1              // =2001
               	msub	x0, x3, x4, x0
               	sub	x0, x0, #0x3e8
               	scvtf	s1, x0
               	fmov	s0, #8.00000000
               	fdiv	s1, s1, s0
               	str	s1, [sp, #0x3c]
               	adrp	x0, <page>
               	ldr	x3, [x0, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x3, x3, x17
               	str	x3, [x0, #0x10]
               	lsr	x3, x3, #11
               	umulh	x4, x3, x2
               	mov	x5, #0x3e8              // =1000
               	msub	x3, x4, x5, x3
               	add	x3, x3, #0x1
               	ucvtf	s2, x3
               	fmov	s1, #4.00000000
               	fdiv	s2, s2, s1
               	str	s2, [sp, #0x7c]
               	ldr	x3, [x0, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x3, x3, x17
               	str	x3, [x0, #0x10]
               	lsr	x3, x3, #11
               	umulh	x4, x3, x1
               	mov	x5, #0x7d1              // =2001
               	msub	x3, x4, x5, x3
               	sub	x3, x3, #0x3e8
               	scvtf	s2, x3
               	fdiv	s2, s2, s0
               	str	s2, [sp, #0x40]
               	ldr	x3, [x0, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x3, x3, x17
               	str	x3, [x0, #0x10]
               	lsr	x3, x3, #11
               	umulh	x4, x3, x2
               	mov	x5, #0x3e8              // =1000
               	msub	x3, x4, x5, x3
               	add	x3, x3, #0x1
               	ucvtf	s2, x3
               	fdiv	s2, s2, s1
               	str	s2, [sp, #0x80]
               	ldr	x3, [x0, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x3, x3, x17
               	str	x3, [x0, #0x10]
               	lsr	x3, x3, #11
               	umulh	x4, x3, x1
               	mov	x5, #0x7d1              // =2001
               	msub	x3, x4, x5, x3
               	sub	x3, x3, #0x3e8
               	scvtf	s2, x3
               	fdiv	s2, s2, s0
               	str	s2, [sp, #0x44]
               	ldr	x3, [x0, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x3, x3, x17
               	str	x3, [x0, #0x10]
               	lsr	x3, x3, #11
               	umulh	x4, x3, x2
               	mov	x5, #0x3e8              // =1000
               	msub	x3, x4, x5, x3
               	add	x3, x3, #0x1
               	ucvtf	s2, x3
               	fdiv	s2, s2, s1
               	str	s2, [sp, #0x84]
               	ldr	x3, [x0, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x3, x3, x17
               	str	x3, [x0, #0x10]
               	lsr	x3, x3, #11
               	umulh	x4, x3, x1
               	mov	x5, #0x7d1              // =2001
               	msub	x3, x4, x5, x3
               	sub	x3, x3, #0x3e8
               	scvtf	s2, x3
               	fdiv	s0, s2, s0
               	str	s0, [sp, #0x48]
               	ldr	x3, [x0, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x3, x3, x17
               	str	x3, [x0, #0x10]
               	lsr	x0, x3, #11
               	umulh	x3, x0, x2
               	mov	x4, #0x3e8              // =1000
               	msub	x0, x3, x4, x0
               	add	x0, x0, #0x1
               	ucvtf	s0, x0
               	fdiv	s0, s0, s1
               	str	s0, [sp, #0x88]
               	add	x20, sp, #0x10
               	adrp	x0, <page>
               	ldr	x3, [x0, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x3, x3, x17
               	str	x3, [x0, #0x10]
               	lsr	x3, x3, #11
               	umulh	x1, x3, x1
               	mov	x4, #0x7d1              // =2001
               	msub	x1, x1, x4, x3
               	sub	x1, x1, #0x3e8
               	scvtf	s0, x1
               	fmov	s1, #8.00000000
               	fdiv	s0, s0, s1
               	str	s0, [sp, #0x4c]
               	add	x21, sp, #0x50
               	ldr	x1, [x0, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x1, x1, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x1, x1, x17
               	str	x1, [x0, #0x10]
               	lsr	x0, x1, #11
               	umulh	x1, x0, x2
               	mov	x2, #0x3e8              // =1000
               	msub	x0, x1, x2, x0
               	add	x0, x0, #0x1
               	ucvtf	s0, x0
               	fmov	s1, #4.00000000
               	fdiv	s0, s0, s1
               	str	s0, [sp, #0x8c]
               	mov	x1, x20
               	mov	x2, x21
               	add	x0, sp, #0x90
               	bl	<addr>
               	mov	x2, #0x0                // =0
               	add	x1, sp, #0x90
               	add	x3, sp, #0x50
               	add	x4, sp, #0x10
               	add	x5, x1, #0x40
               	add	x6, x1, #0x80
               	add	x7, x1, #0xc0
               	add	x8, x1, #0x100
               	mov	x0, x2
               	ldr	s0, [x20, x0, lsl #2]
               	ldr	s1, [x21, x0, lsl #2]
               	fadd	s2, s0, s1
               	fsub	s3, s0, s1
               	ldr	s1, [x3, x0, lsl #2]
               	fmul	s4, s0, s1
               	ldr	s0, [x4, x0, lsl #2]
               	fdiv	s1, s0, s1
               	fneg	s0, s0
               	ldr	s5, [x1, x0, lsl #2]
               	fcmp	s5, s2
               	b.ne	<addr>
               	mov	x10, #0x1               // =1
               	ldr	s2, [x5, x0, lsl #2]
               	fcmp	s2, s3
               	b.ne	<addr>
               	mov	x10, #0x2               // =2
               	ldr	s2, [x6, x0, lsl #2]
               	fcmp	s2, s4
               	b.ne	<addr>
               	mov	x10, #0x3               // =3
               	ldr	s2, [x7, x0, lsl #2]
               	fcmp	s2, s1
               	b.ne	<addr>
               	mov	x10, #0x4               // =4
               	ldr	s1, [x8, x0, lsl #2]
               	fcmp	s1, s0
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0x1d0]
               	ldp	x20, x21, [sp], #0x1e0
               	ret
               	mov	x2, x10
               	add	x0, x2, #0xa0
               	add	x0, x0, #0x1
               	ldp	x29, x30, [sp, #0x1d0]
               	ldp	x20, x21, [sp], #0x1e0
               	ret
               	mov	x2, x10
               	b	<addr>
               	mov	x2, x10
               	b	<addr>
               	mov	x2, x10
               	b	<addr>

<ops_f64x4>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x40
               	mov	x3, sp
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x3]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x3, #0x10]
               	add	x1, sp, #0x20
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldr	q0, [sp]
               	ldr	q1, [x2]
               	fadd	v0.2d, v0.2d, v1.2d
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [x2, #0x10]
               	fadd	v1.2d, v1.2d, v2.2d
               	str	q0, [x0]
               	str	q1, [x0, #0x10]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x20]
               	fsub	v0.2d, v0.2d, v1.2d
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [sp, #0x30]
               	fsub	v1.2d, v1.2d, v2.2d
               	str	q0, [x0, #0x20]
               	str	q1, [x0, #0x30]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x20]
               	fmul	v0.2d, v0.2d, v1.2d
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [sp, #0x30]
               	fmul	v1.2d, v1.2d, v2.2d
               	str	q0, [x0, #0x40]
               	str	q1, [x0, #0x50]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x20]
               	fdiv	v0.2d, v0.2d, v1.2d
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [sp, #0x30]
               	fdiv	v1.2d, v1.2d, v2.2d
               	str	q0, [x0, #0x60]
               	str	q1, [x0, #0x70]
               	ldr	d0, [sp]
               	fneg	d0, d0
               	ldr	d1, [sp, #0x8]
               	fneg	d1, d1
               	ldr	d2, [sp, #0x10]
               	fneg	d2, d2
               	ldr	d3, [sp, #0x18]
               	fneg	d3, d3
               	stp	d0, d1, [x0, #0x80]
               	stp	d2, d3, [x0, #0x90]
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret

<check_f64x4>:
               	stp	x20, x21, [sp, #-0x100]!
               	stp	x29, x30, [sp, #0xf0]
               	add	x29, sp, #0xf0
               	adrp	x0, <page>
               	ldr	x1, [x0, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x1, x1, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x1, x1, x17
               	str	x1, [x0, #0x10]
               	lsr	x2, x1, #11
               	mov	x1, #0xf065             // =61541
               	movk	x1, #0x7159, lsl #16
               	movk	x1, #0xc06a, lsl #32
               	movk	x1, #0x20, lsl #48
               	umulh	x3, x2, x1
               	mov	x4, #0x7d1              // =2001
               	msub	x2, x3, x4, x2
               	sub	x2, x2, #0x3e8
               	scvtf	d1, x2
               	fmov	d0, #8.00000000
               	fdiv	d1, d1, d0
               	str	d1, [sp, #0x10]
               	ldr	x2, [x0, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x2, x2, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x2, x2, x17
               	str	x2, [x0, #0x10]
               	lsr	x3, x2, #11
               	mov	x2, #0xa7f0             // =42992
               	movk	x2, #0x4bc6, lsl #16
               	movk	x2, #0x8937, lsl #32
               	movk	x2, #0x41, lsl #48
               	umulh	x4, x3, x2
               	mov	x5, #0x3e8              // =1000
               	msub	x3, x4, x5, x3
               	add	x3, x3, #0x1
               	ucvtf	d2, x3
               	fmov	d1, #4.00000000
               	fdiv	d2, d2, d1
               	str	d2, [sp, #0x30]
               	ldr	x3, [x0, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x3, x3, x17
               	str	x3, [x0, #0x10]
               	lsr	x3, x3, #11
               	umulh	x4, x3, x1
               	mov	x5, #0x7d1              // =2001
               	msub	x3, x4, x5, x3
               	sub	x3, x3, #0x3e8
               	scvtf	d2, x3
               	fdiv	d2, d2, d0
               	str	d2, [sp, #0x18]
               	ldr	x3, [x0, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x3, x3, x17
               	str	x3, [x0, #0x10]
               	lsr	x3, x3, #11
               	umulh	x4, x3, x2
               	mov	x5, #0x3e8              // =1000
               	msub	x3, x4, x5, x3
               	add	x3, x3, #0x1
               	ucvtf	d2, x3
               	fdiv	d2, d2, d1
               	str	d2, [sp, #0x38]
               	ldr	x3, [x0, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x3, x3, x17
               	str	x3, [x0, #0x10]
               	lsr	x3, x3, #11
               	umulh	x4, x3, x1
               	mov	x5, #0x7d1              // =2001
               	msub	x3, x4, x5, x3
               	sub	x3, x3, #0x3e8
               	scvtf	d2, x3
               	fdiv	d2, d2, d0
               	str	d2, [sp, #0x20]
               	ldr	x3, [x0, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x3, x3, x17
               	str	x3, [x0, #0x10]
               	lsr	x3, x3, #11
               	umulh	x4, x3, x2
               	mov	x5, #0x3e8              // =1000
               	msub	x3, x4, x5, x3
               	add	x3, x3, #0x1
               	ucvtf	d2, x3
               	fdiv	d1, d2, d1
               	str	d1, [sp, #0x40]
               	ldr	x3, [x0, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x3, x3, x17
               	str	x3, [x0, #0x10]
               	lsr	x3, x3, #11
               	umulh	x1, x3, x1
               	mov	x4, #0x7d1              // =2001
               	msub	x1, x1, x4, x3
               	sub	x1, x1, #0x3e8
               	scvtf	d1, x1
               	fdiv	d0, d1, d0
               	str	d0, [sp, #0x28]
               	ldr	x1, [x0, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x1, x1, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x1, x1, x17
               	str	x1, [x0, #0x10]
               	lsr	x0, x1, #11
               	umulh	x1, x0, x2
               	mov	x2, #0x3e8              // =1000
               	msub	x0, x1, x2, x0
               	add	x0, x0, #0x1
               	ucvtf	d0, x0
               	fmov	d1, #4.00000000
               	fdiv	d0, d0, d1
               	str	d0, [sp, #0x48]
               	add	x20, sp, #0x10
               	add	x21, sp, #0x30
               	mov	x1, x20
               	mov	x2, x21
               	add	x0, sp, #0x50
               	bl	<addr>
               	mov	x2, #0x0                // =0
               	add	x1, sp, #0x50
               	add	x3, sp, #0x30
               	add	x4, sp, #0x10
               	add	x5, x1, #0x20
               	add	x6, x1, #0x40
               	add	x7, x1, #0x60
               	add	x8, x1, #0x80
               	mov	x0, x2
               	ldr	d0, [x20, x0, lsl #3]
               	ldr	d1, [x21, x0, lsl #3]
               	fadd	d2, d0, d1
               	fsub	d3, d0, d1
               	ldr	d1, [x3, x0, lsl #3]
               	fmul	d4, d0, d1
               	ldr	d0, [x4, x0, lsl #3]
               	fdiv	d1, d0, d1
               	fneg	d0, d0
               	ldr	d5, [x1, x0, lsl #3]
               	fcmp	d5, d2
               	b.ne	<addr>
               	mov	x10, #0x1               // =1
               	ldr	d2, [x5, x0, lsl #3]
               	fcmp	d2, d3
               	b.ne	<addr>
               	mov	x10, #0x2               // =2
               	ldr	d2, [x6, x0, lsl #3]
               	fcmp	d2, d4
               	b.ne	<addr>
               	mov	x10, #0x3               // =3
               	ldr	d2, [x7, x0, lsl #3]
               	fcmp	d2, d1
               	b.ne	<addr>
               	mov	x10, #0x4               // =4
               	ldr	d1, [x8, x0, lsl #3]
               	fcmp	d1, d0
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0xf0]
               	ldp	x20, x21, [sp], #0x100
               	ret
               	mov	x2, x10
               	add	x0, x2, #0xb0
               	add	x0, x0, #0x1
               	ldp	x29, x30, [sp, #0xf0]
               	ldp	x20, x21, [sp], #0x100
               	ret
               	mov	x2, x10
               	b	<addr>
               	mov	x2, x10
               	b	<addr>
               	mov	x2, x10
               	b	<addr>

<ops_f64x8>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x80
               	mov	x3, sp
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x3]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x3, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x3, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x3, #0x30]
               	add	x1, sp, #0x40
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x2, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	ldp	x16, x17, [x2, #0x30]
               	stp	x16, x17, [x1, #0x30]
               	ldr	q0, [sp]
               	ldr	q1, [x2]
               	fadd	v0.2d, v0.2d, v1.2d
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [x2, #0x10]
               	fadd	v1.2d, v1.2d, v2.2d
               	ldr	q2, [sp, #0x20]
               	ldr	q3, [x2, #0x20]
               	fadd	v2.2d, v2.2d, v3.2d
               	ldr	q3, [sp, #0x30]
               	ldr	q4, [x2, #0x30]
               	fadd	v3.2d, v3.2d, v4.2d
               	str	q0, [x0]
               	str	q1, [x0, #0x10]
               	str	q2, [x0, #0x20]
               	str	q3, [x0, #0x30]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x40]
               	fsub	v0.2d, v0.2d, v1.2d
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [sp, #0x50]
               	fsub	v1.2d, v1.2d, v2.2d
               	ldr	q2, [sp, #0x20]
               	ldr	q3, [sp, #0x60]
               	fsub	v2.2d, v2.2d, v3.2d
               	ldr	q3, [sp, #0x30]
               	ldr	q4, [sp, #0x70]
               	fsub	v3.2d, v3.2d, v4.2d
               	str	q0, [x0, #0x40]
               	str	q1, [x0, #0x50]
               	str	q2, [x0, #0x60]
               	str	q3, [x0, #0x70]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x40]
               	fmul	v0.2d, v0.2d, v1.2d
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [sp, #0x50]
               	fmul	v1.2d, v1.2d, v2.2d
               	ldr	q2, [sp, #0x20]
               	ldr	q3, [sp, #0x60]
               	fmul	v2.2d, v2.2d, v3.2d
               	ldr	q3, [sp, #0x30]
               	ldr	q4, [sp, #0x70]
               	fmul	v3.2d, v3.2d, v4.2d
               	str	q0, [x0, #0x80]
               	str	q1, [x0, #0x90]
               	str	q2, [x0, #0xa0]
               	str	q3, [x0, #0xb0]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x40]
               	fdiv	v0.2d, v0.2d, v1.2d
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [sp, #0x50]
               	fdiv	v1.2d, v1.2d, v2.2d
               	ldr	q2, [sp, #0x20]
               	ldr	q3, [sp, #0x60]
               	fdiv	v2.2d, v2.2d, v3.2d
               	ldr	q3, [sp, #0x30]
               	ldr	q4, [sp, #0x70]
               	fdiv	v3.2d, v3.2d, v4.2d
               	str	q0, [x0, #0xc0]
               	str	q1, [x0, #0xd0]
               	str	q2, [x0, #0xe0]
               	str	q3, [x0, #0xf0]
               	ldr	d0, [sp]
               	fneg	d0, d0
               	ldr	d1, [sp, #0x8]
               	fneg	d1, d1
               	ldr	d2, [sp, #0x10]
               	fneg	d2, d2
               	ldr	d3, [sp, #0x18]
               	fneg	d3, d3
               	ldr	d4, [sp, #0x20]
               	fneg	d4, d4
               	ldr	d5, [sp, #0x28]
               	fneg	d5, d5
               	ldr	d6, [sp, #0x30]
               	fneg	d6, d6
               	ldr	d7, [sp, #0x38]
               	fneg	d7, d7
               	stp	d0, d1, [x0, #0x100]
               	stp	d2, d3, [x0, #0x110]
               	stp	d4, d5, [x0, #0x120]
               	stp	d6, d7, [x0, #0x130]
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret

<check_f64x8>:
               	stp	x20, x21, [sp, #-0x1e0]!
               	stp	x29, x30, [sp, #0x1d0]
               	add	x29, sp, #0x1d0
               	adrp	x0, <page>
               	ldr	x1, [x0, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x1, x1, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x1, x1, x17
               	str	x1, [x0, #0x10]
               	lsr	x2, x1, #11
               	mov	x1, #0xf065             // =61541
               	movk	x1, #0x7159, lsl #16
               	movk	x1, #0xc06a, lsl #32
               	movk	x1, #0x20, lsl #48
               	umulh	x3, x2, x1
               	mov	x4, #0x7d1              // =2001
               	msub	x2, x3, x4, x2
               	sub	x2, x2, #0x3e8
               	scvtf	d1, x2
               	fmov	d0, #8.00000000
               	fdiv	d1, d1, d0
               	str	d1, [sp, #0x10]
               	ldr	x2, [x0, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x2, x2, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x2, x2, x17
               	str	x2, [x0, #0x10]
               	lsr	x3, x2, #11
               	mov	x2, #0xa7f0             // =42992
               	movk	x2, #0x4bc6, lsl #16
               	movk	x2, #0x8937, lsl #32
               	movk	x2, #0x41, lsl #48
               	umulh	x4, x3, x2
               	mov	x5, #0x3e8              // =1000
               	msub	x3, x4, x5, x3
               	add	x3, x3, #0x1
               	ucvtf	d2, x3
               	fmov	d1, #4.00000000
               	fdiv	d2, d2, d1
               	str	d2, [sp, #0x50]
               	ldr	x3, [x0, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x3, x3, x17
               	str	x3, [x0, #0x10]
               	lsr	x3, x3, #11
               	umulh	x4, x3, x1
               	mov	x5, #0x7d1              // =2001
               	msub	x3, x4, x5, x3
               	sub	x3, x3, #0x3e8
               	scvtf	d2, x3
               	fdiv	d2, d2, d0
               	str	d2, [sp, #0x18]
               	ldr	x3, [x0, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x3, x3, x17
               	str	x3, [x0, #0x10]
               	lsr	x3, x3, #11
               	umulh	x4, x3, x2
               	mov	x5, #0x3e8              // =1000
               	msub	x3, x4, x5, x3
               	add	x3, x3, #0x1
               	ucvtf	d2, x3
               	fdiv	d2, d2, d1
               	str	d2, [sp, #0x58]
               	ldr	x3, [x0, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x3, x3, x17
               	str	x3, [x0, #0x10]
               	lsr	x3, x3, #11
               	umulh	x4, x3, x1
               	mov	x5, #0x7d1              // =2001
               	msub	x3, x4, x5, x3
               	sub	x3, x3, #0x3e8
               	scvtf	d2, x3
               	fdiv	d2, d2, d0
               	str	d2, [sp, #0x20]
               	ldr	x3, [x0, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x3, x3, x17
               	str	x3, [x0, #0x10]
               	lsr	x3, x3, #11
               	umulh	x4, x3, x2
               	mov	x5, #0x3e8              // =1000
               	msub	x3, x4, x5, x3
               	add	x3, x3, #0x1
               	ucvtf	d2, x3
               	fdiv	d1, d2, d1
               	str	d1, [sp, #0x60]
               	ldr	x3, [x0, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x3, x3, x17
               	str	x3, [x0, #0x10]
               	lsr	x3, x3, #11
               	umulh	x4, x3, x1
               	mov	x5, #0x7d1              // =2001
               	msub	x3, x4, x5, x3
               	sub	x3, x3, #0x3e8
               	scvtf	d1, x3
               	fdiv	d0, d1, d0
               	str	d0, [sp, #0x28]
               	ldr	x3, [x0, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x3, x3, x17
               	str	x3, [x0, #0x10]
               	lsr	x0, x3, #11
               	umulh	x3, x0, x2
               	mov	x4, #0x3e8              // =1000
               	msub	x0, x3, x4, x0
               	add	x0, x0, #0x1
               	ucvtf	d1, x0
               	fmov	d0, #4.00000000
               	fdiv	d1, d1, d0
               	str	d1, [sp, #0x68]
               	adrp	x0, <page>
               	ldr	x3, [x0, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x3, x3, x17
               	str	x3, [x0, #0x10]
               	lsr	x3, x3, #11
               	umulh	x4, x3, x1
               	mov	x5, #0x7d1              // =2001
               	msub	x3, x4, x5, x3
               	sub	x3, x3, #0x3e8
               	scvtf	d2, x3
               	fmov	d1, #8.00000000
               	fdiv	d2, d2, d1
               	str	d2, [sp, #0x30]
               	ldr	x3, [x0, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x3, x3, x17
               	str	x3, [x0, #0x10]
               	lsr	x3, x3, #11
               	umulh	x4, x3, x2
               	mov	x5, #0x3e8              // =1000
               	msub	x3, x4, x5, x3
               	add	x3, x3, #0x1
               	ucvtf	d2, x3
               	fdiv	d2, d2, d0
               	str	d2, [sp, #0x70]
               	ldr	x3, [x0, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x3, x3, x17
               	str	x3, [x0, #0x10]
               	lsr	x3, x3, #11
               	umulh	x4, x3, x1
               	mov	x5, #0x7d1              // =2001
               	msub	x3, x4, x5, x3
               	sub	x3, x3, #0x3e8
               	scvtf	d2, x3
               	fdiv	d2, d2, d1
               	str	d2, [sp, #0x38]
               	ldr	x3, [x0, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x3, x3, x17
               	str	x3, [x0, #0x10]
               	lsr	x3, x3, #11
               	umulh	x4, x3, x2
               	mov	x5, #0x3e8              // =1000
               	msub	x3, x4, x5, x3
               	add	x3, x3, #0x1
               	ucvtf	d2, x3
               	fdiv	d2, d2, d0
               	str	d2, [sp, #0x78]
               	ldr	x3, [x0, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x3, x3, x17
               	str	x3, [x0, #0x10]
               	lsr	x3, x3, #11
               	umulh	x4, x3, x1
               	mov	x5, #0x7d1              // =2001
               	msub	x3, x4, x5, x3
               	sub	x3, x3, #0x3e8
               	scvtf	d2, x3
               	fdiv	d2, d2, d1
               	str	d2, [sp, #0x40]
               	ldr	x3, [x0, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x3, x3, x17
               	str	x3, [x0, #0x10]
               	lsr	x3, x3, #11
               	umulh	x4, x3, x2
               	mov	x5, #0x3e8              // =1000
               	msub	x3, x4, x5, x3
               	add	x3, x3, #0x1
               	ucvtf	d2, x3
               	fdiv	d0, d2, d0
               	str	d0, [sp, #0x80]
               	ldr	x3, [x0, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x3, x3, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x3, x3, x17
               	str	x3, [x0, #0x10]
               	lsr	x0, x3, #11
               	umulh	x1, x0, x1
               	mov	x3, #0x7d1              // =2001
               	msub	x0, x1, x3, x0
               	sub	x0, x0, #0x3e8
               	scvtf	d0, x0
               	fdiv	d0, d0, d1
               	str	d0, [sp, #0x48]
               	add	x20, sp, #0x50
               	adrp	x0, <page>
               	ldr	x1, [x0, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x1, x1, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x1, x1, x17
               	str	x1, [x0, #0x10]
               	lsr	x0, x1, #11
               	umulh	x1, x0, x2
               	mov	x2, #0x3e8              // =1000
               	msub	x0, x1, x2, x0
               	add	x0, x0, #0x1
               	ucvtf	d0, x0
               	fmov	d1, #4.00000000
               	fdiv	d0, d0, d1
               	str	d0, [sp, #0x88]
               	add	x21, sp, #0x10
               	mov	x1, x21
               	mov	x2, x20
               	add	x0, sp, #0x90
               	bl	<addr>
               	mov	x2, #0x0                // =0
               	add	x1, sp, #0x90
               	add	x3, sp, #0x50
               	add	x4, sp, #0x10
               	add	x5, x1, #0x40
               	add	x6, x1, #0x80
               	add	x7, x1, #0xc0
               	add	x8, x1, #0x100
               	mov	x0, x2
               	ldr	d0, [x21, x0, lsl #3]
               	ldr	d1, [x20, x0, lsl #3]
               	fadd	d2, d0, d1
               	fsub	d3, d0, d1
               	ldr	d1, [x3, x0, lsl #3]
               	fmul	d4, d0, d1
               	ldr	d0, [x4, x0, lsl #3]
               	fdiv	d1, d0, d1
               	fneg	d0, d0
               	ldr	d5, [x1, x0, lsl #3]
               	fcmp	d5, d2
               	b.ne	<addr>
               	mov	x10, #0x1               // =1
               	ldr	d2, [x5, x0, lsl #3]
               	fcmp	d2, d3
               	b.ne	<addr>
               	mov	x10, #0x2               // =2
               	ldr	d2, [x6, x0, lsl #3]
               	fcmp	d2, d4
               	b.ne	<addr>
               	mov	x10, #0x3               // =3
               	ldr	d2, [x7, x0, lsl #3]
               	fcmp	d2, d1
               	b.ne	<addr>
               	mov	x10, #0x4               // =4
               	ldr	d1, [x8, x0, lsl #3]
               	fcmp	d1, d0
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0x1d0]
               	ldp	x20, x21, [sp], #0x1e0
               	ret
               	mov	x2, x10
               	add	x0, x2, #0xc0
               	add	x0, x0, #0x1
               	ldp	x29, x30, [sp, #0x1d0]
               	ldp	x20, x21, [sp], #0x1e0
               	ret
               	mov	x2, x10
               	b	<addr>
               	mov	x2, x10
               	b	<addr>
               	mov	x2, x10
               	b	<addr>

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	ldp	x29, x30, [sp], #0x10
               	ret
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp], #0x10
               	ret
