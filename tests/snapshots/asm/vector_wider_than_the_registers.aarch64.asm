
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
               	ldp	q0, q1, [x1]
               	ldp	q2, q3, [x2]
               	add	v4.16b, v0.16b, v2.16b
               	add	v5.16b, v1.16b, v3.16b
               	stp	q4, q5, [x0]
               	sub	v4.16b, v0.16b, v2.16b
               	sub	v5.16b, v1.16b, v3.16b
               	stp	q4, q5, [x0, #0x20]
               	mul	v4.16b, v0.16b, v2.16b
               	mul	v5.16b, v1.16b, v3.16b
               	stp	q4, q5, [x0, #0x40]
               	and	v4.16b, v0.16b, v2.16b
               	and	v5.16b, v1.16b, v3.16b
               	stp	q4, q5, [x0, #0x60]
               	orr	v4.16b, v0.16b, v2.16b
               	orr	v5.16b, v1.16b, v3.16b
               	stp	q4, q5, [x0, #0x80]
               	eor	v4.16b, v0.16b, v2.16b
               	eor	v5.16b, v1.16b, v3.16b
               	stp	q4, q5, [x0, #0xa0]
               	neg	v4.16b, v0.16b
               	neg	v5.16b, v1.16b
               	stp	q4, q5, [x0, #0xc0]
               	mvn	v4.16b, v0.16b
               	mvn	v5.16b, v1.16b
               	stp	q4, q5, [x0, #0xe0]
               	shl	v4.16b, v0.16b, #0x3
               	shl	v5.16b, v1.16b, #0x3
               	stp	q4, q5, [x0, #0x100]
               	sshr	v4.16b, v0.16b, #0x5
               	sshr	v5.16b, v1.16b, #0x5
               	stp	q4, q5, [x0, #0x120]
               	cmgt	v4.16b, v2.16b, v0.16b
               	cmgt	v5.16b, v3.16b, v1.16b
               	stp	q4, q5, [x0, #0x140]
               	cmge	v4.16b, v0.16b, v2.16b
               	cmge	v5.16b, v1.16b, v3.16b
               	stp	q4, q5, [x0, #0x160]
               	cmeq	v0.16b, v0.16b, v2.16b
               	cmeq	v1.16b, v1.16b, v3.16b
               	stp	q0, q1, [x0, #0x180]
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
               	add	x20, sp, #0x80
               	mov	x0, x20
               	add	x1, sp, #0x40
               	add	x2, sp, #0x60
               	bl	<addr>
               	mov	x3, #0x0                // =0
               	add	x4, x20, #0x20
               	add	x5, x20, #0x40
               	add	x6, x20, #0x60
               	add	x7, x20, #0x80
               	add	x8, x20, #0xa0
               	add	x9, x20, #0xc0
               	add	x10, x20, #0xe0
               	mov	x0, x3
               	add	x1, sp, #0x40
               	ldrsb	x1, [x1, x0]
               	add	x2, sp, #0x60
               	ldrsb	x2, [x2, x0]
               	add	x11, x1, x2
               	sxtb	x11, w11
               	sub	x12, x1, x2
               	sxtb	x12, w12
               	mul	x13, x1, x2
               	sxtb	x13, w13
               	and	x14, x1, x2
               	sxtb	x14, w14
               	orr	x15, x1, x2
               	eor	x21, x1, x2
               	neg	x22, x1
               	sxtb	x22, w22
               	mvn	x23, x1
               	lsl	x24, x1, #3
               	sxtb	x24, w24
               	asr	x25, x1, #5
               	cmp	w1, w2
               	cset	x26, lt
               	neg	x26, x26
               	cmp	w1, w2
               	cset	x27, ge
               	neg	x27, x27
               	cmp	w1, w2
               	cset	x1, eq
               	neg	x1, x1
               	ldrsb	x2, [x20, x0]
               	cmp	w2, w11
               	b.ne	<addr>
               	mov	x11, #0x1               // =1
               	ldrsb	x2, [x4, x0]
               	cmp	w2, w12
               	b.ne	<addr>
               	mov	x11, #0x2               // =2
               	ldrsb	x2, [x5, x0]
               	cmp	w2, w13
               	b.ne	<addr>
               	mov	x11, #0x3               // =3
               	ldrsb	x2, [x6, x0]
               	cmp	w2, w14
               	b.ne	<addr>
               	mov	x11, #0x4               // =4
               	ldrsb	x2, [x7, x0]
               	cmp	w2, w15
               	b.ne	<addr>
               	mov	x11, #0x5               // =5
               	ldrsb	x2, [x8, x0]
               	cmp	w2, w21
               	b.ne	<addr>
               	mov	x11, #0x6               // =6
               	ldrsb	x2, [x9, x0]
               	cmp	w2, w22
               	b.ne	<addr>
               	mov	x11, #0x7               // =7
               	ldrsb	x2, [x10, x0]
               	cmp	w2, w23
               	b.ne	<addr>
               	mov	x11, #0x8               // =8
               	add	x2, x20, #0x100
               	ldrsb	x2, [x2, x0]
               	cmp	w2, w24
               	b.ne	<addr>
               	mov	x11, #0x9               // =9
               	add	x2, x20, #0x120
               	ldrsb	x2, [x2, x0]
               	cmp	w2, w25
               	b.ne	<addr>
               	mov	x11, #0xa               // =10
               	add	x2, x20, #0x140
               	ldrsb	x2, [x2, x0]
               	cmp	w2, w26
               	b.ne	<addr>
               	mov	x11, #0xb               // =11
               	add	x2, x20, #0x160
               	ldrsb	x2, [x2, x0]
               	cmp	w2, w27
               	b.ne	<addr>
               	mov	x11, #0xc               // =12
               	add	x2, x20, #0x180
               	ldrsb	x2, [x2, x0]
               	cmp	w2, w1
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
               	mov	x3, x11
               	add	x0, x3, #0x11
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x220
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>

<ops_u8x64>:
               	ldp	q0, q1, [x1]
               	ldp	q2, q3, [x1, #0x20]
               	ldp	q4, q5, [x2]
               	ldp	q6, q7, [x2, #0x20]
               	add	v19.16b, v0.16b, v4.16b
               	add	v20.16b, v1.16b, v5.16b
               	add	v21.16b, v2.16b, v6.16b
               	add	v22.16b, v3.16b, v7.16b
               	stp	q19, q20, [x0]
               	stp	q21, q22, [x0, #0x20]
               	sub	v19.16b, v0.16b, v4.16b
               	sub	v20.16b, v1.16b, v5.16b
               	sub	v21.16b, v2.16b, v6.16b
               	sub	v22.16b, v3.16b, v7.16b
               	stp	q19, q20, [x0, #0x40]
               	stp	q21, q22, [x0, #0x60]
               	mul	v19.16b, v0.16b, v4.16b
               	mul	v20.16b, v1.16b, v5.16b
               	mul	v21.16b, v2.16b, v6.16b
               	mul	v22.16b, v3.16b, v7.16b
               	stp	q19, q20, [x0, #0x80]
               	stp	q21, q22, [x0, #0xa0]
               	and	v19.16b, v0.16b, v4.16b
               	and	v20.16b, v1.16b, v5.16b
               	and	v21.16b, v2.16b, v6.16b
               	and	v22.16b, v3.16b, v7.16b
               	stp	q19, q20, [x0, #0xc0]
               	stp	q21, q22, [x0, #0xe0]
               	orr	v19.16b, v0.16b, v4.16b
               	orr	v20.16b, v1.16b, v5.16b
               	orr	v21.16b, v2.16b, v6.16b
               	orr	v22.16b, v3.16b, v7.16b
               	stp	q19, q20, [x0, #0x100]
               	stp	q21, q22, [x0, #0x120]
               	eor	v19.16b, v0.16b, v4.16b
               	eor	v20.16b, v1.16b, v5.16b
               	eor	v21.16b, v2.16b, v6.16b
               	eor	v22.16b, v3.16b, v7.16b
               	stp	q19, q20, [x0, #0x140]
               	stp	q21, q22, [x0, #0x160]
               	neg	v19.16b, v0.16b
               	neg	v20.16b, v1.16b
               	neg	v21.16b, v2.16b
               	neg	v22.16b, v3.16b
               	stp	q19, q20, [x0, #0x180]
               	stp	q21, q22, [x0, #0x1a0]
               	mvn	v19.16b, v0.16b
               	mvn	v20.16b, v1.16b
               	mvn	v21.16b, v2.16b
               	mvn	v22.16b, v3.16b
               	stp	q19, q20, [x0, #0x1c0]
               	stp	q21, q22, [x0, #0x1e0]
               	shl	v19.16b, v0.16b, #0x3
               	shl	v20.16b, v1.16b, #0x3
               	shl	v21.16b, v2.16b, #0x3
               	shl	v22.16b, v3.16b, #0x3
               	stp	q19, q20, [x0, #0x200]
               	stp	q21, q22, [x0, #0x220]
               	ushr	v19.16b, v0.16b, #0x5
               	ushr	v20.16b, v1.16b, #0x5
               	ushr	v21.16b, v2.16b, #0x5
               	ushr	v22.16b, v3.16b, #0x5
               	stp	q19, q20, [x0, #0x240]
               	stp	q21, q22, [x0, #0x260]
               	cmhi	v19.16b, v4.16b, v0.16b
               	cmhi	v20.16b, v5.16b, v1.16b
               	cmhi	v21.16b, v6.16b, v2.16b
               	cmhi	v22.16b, v7.16b, v3.16b
               	stp	q19, q20, [x0, #0x280]
               	stp	q21, q22, [x0, #0x2a0]
               	cmhs	v19.16b, v0.16b, v4.16b
               	cmhs	v20.16b, v1.16b, v5.16b
               	cmhs	v21.16b, v2.16b, v6.16b
               	cmhs	v22.16b, v3.16b, v7.16b
               	stp	q19, q20, [x0, #0x2c0]
               	stp	q21, q22, [x0, #0x2e0]
               	cmeq	v0.16b, v0.16b, v4.16b
               	cmeq	v1.16b, v1.16b, v5.16b
               	cmeq	v2.16b, v2.16b, v6.16b
               	cmeq	v3.16b, v3.16b, v7.16b
               	stp	q0, q1, [x0, #0x300]
               	stp	q2, q3, [x0, #0x320]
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
               	add	x20, sp, #0xc0
               	mov	x0, x20
               	add	x1, sp, #0x40
               	add	x2, sp, #0x80
               	bl	<addr>
               	mov	x3, #0x0                // =0
               	add	x4, x20, #0x40
               	add	x5, x20, #0x80
               	add	x6, x20, #0xc0
               	add	x7, x20, #0x100
               	add	x8, x20, #0x140
               	add	x9, x20, #0x180
               	add	x10, x20, #0x1c0
               	mov	x0, x3
               	add	x1, sp, #0x40
               	ldrb	w1, [x1, x0]
               	add	x2, sp, #0x80
               	ldrb	w2, [x2, x0]
               	add	x11, x1, x2
               	and	x11, x11, #0xff
               	sub	x12, x1, x2
               	and	x12, x12, #0xff
               	mul	x13, x1, x2
               	and	x13, x13, #0xff
               	and	x14, x1, x2
               	orr	x15, x1, x2
               	eor	x21, x1, x2
               	neg	x22, x1
               	and	x22, x22, #0xff
               	mvn	x23, x1
               	and	x23, x23, #0xff
               	lsl	x24, x1, #3
               	and	x24, x24, #0xff
               	lsr	x25, x1, #5
               	cmp	w1, w2
               	cset	x26, lt
               	neg	x26, x26
               	and	x26, x26, #0xff
               	cmp	w1, w2
               	cset	x27, ge
               	neg	x27, x27
               	and	x27, x27, #0xff
               	cmp	w1, w2
               	cset	x1, eq
               	neg	x1, x1
               	and	x1, x1, #0xff
               	ldrb	w2, [x20, x0]
               	cmp	w2, w11
               	b.ne	<addr>
               	mov	x11, #0x1               // =1
               	ldrb	w2, [x4, x0]
               	cmp	w2, w12
               	b.ne	<addr>
               	mov	x11, #0x2               // =2
               	ldrb	w2, [x5, x0]
               	cmp	w2, w13
               	b.ne	<addr>
               	mov	x11, #0x3               // =3
               	ldrb	w2, [x6, x0]
               	cmp	w2, w14
               	b.ne	<addr>
               	mov	x11, #0x4               // =4
               	ldrb	w2, [x7, x0]
               	cmp	w2, w15
               	b.ne	<addr>
               	mov	x11, #0x5               // =5
               	ldrb	w2, [x8, x0]
               	cmp	w2, w21
               	b.ne	<addr>
               	mov	x11, #0x6               // =6
               	ldrb	w2, [x9, x0]
               	cmp	w2, w22
               	b.ne	<addr>
               	mov	x11, #0x7               // =7
               	ldrb	w2, [x10, x0]
               	cmp	w2, w23
               	b.ne	<addr>
               	mov	x11, #0x8               // =8
               	add	x2, x20, #0x200
               	ldrb	w2, [x2, x0]
               	cmp	w2, w24
               	b.ne	<addr>
               	mov	x11, #0x9               // =9
               	add	x2, x20, #0x240
               	ldrb	w2, [x2, x0]
               	cmp	w2, w25
               	b.ne	<addr>
               	mov	x11, #0xa               // =10
               	add	x2, x20, #0x280
               	ldrb	w2, [x2, x0]
               	cmp	w2, w26
               	b.ne	<addr>
               	mov	x11, #0xb               // =11
               	add	x2, x20, #0x2c0
               	ldrb	w2, [x2, x0]
               	cmp	w2, w27
               	b.ne	<addr>
               	mov	x11, #0xc               // =12
               	add	x2, x20, #0x300
               	ldrb	w2, [x2, x0]
               	cmp	w2, w1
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
               	mov	x3, x11
               	add	x0, x3, #0x21
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x400
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>

<ops_u16x16>:
               	ldp	q0, q1, [x1]
               	ldp	q2, q3, [x2]
               	add	v4.8h, v0.8h, v2.8h
               	add	v5.8h, v1.8h, v3.8h
               	stp	q4, q5, [x0]
               	sub	v4.8h, v0.8h, v2.8h
               	sub	v5.8h, v1.8h, v3.8h
               	stp	q4, q5, [x0, #0x20]
               	mul	v4.8h, v0.8h, v2.8h
               	mul	v5.8h, v1.8h, v3.8h
               	stp	q4, q5, [x0, #0x40]
               	and	v4.16b, v0.16b, v2.16b
               	and	v5.16b, v1.16b, v3.16b
               	stp	q4, q5, [x0, #0x60]
               	orr	v4.16b, v0.16b, v2.16b
               	orr	v5.16b, v1.16b, v3.16b
               	stp	q4, q5, [x0, #0x80]
               	eor	v4.16b, v0.16b, v2.16b
               	eor	v5.16b, v1.16b, v3.16b
               	stp	q4, q5, [x0, #0xa0]
               	neg	v4.8h, v0.8h
               	neg	v5.8h, v1.8h
               	stp	q4, q5, [x0, #0xc0]
               	mvn	v4.16b, v0.16b
               	mvn	v5.16b, v1.16b
               	stp	q4, q5, [x0, #0xe0]
               	shl	v4.8h, v0.8h, #0x3
               	shl	v5.8h, v1.8h, #0x3
               	stp	q4, q5, [x0, #0x100]
               	ushr	v4.8h, v0.8h, #0x5
               	ushr	v5.8h, v1.8h, #0x5
               	stp	q4, q5, [x0, #0x120]
               	cmhi	v4.8h, v2.8h, v0.8h
               	cmhi	v5.8h, v3.8h, v1.8h
               	stp	q4, q5, [x0, #0x140]
               	cmhs	v4.8h, v0.8h, v2.8h
               	cmhs	v5.8h, v1.8h, v3.8h
               	stp	q4, q5, [x0, #0x160]
               	cmeq	v0.8h, v0.8h, v2.8h
               	cmeq	v1.8h, v1.8h, v3.8h
               	stp	q0, q1, [x0, #0x180]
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
               	add	x20, sp, #0x80
               	mov	x0, x20
               	add	x1, sp, #0x40
               	add	x2, sp, #0x60
               	bl	<addr>
               	mov	x3, #0x0                // =0
               	add	x4, x20, #0x20
               	add	x5, x20, #0x40
               	add	x6, x20, #0x60
               	add	x7, x20, #0x80
               	add	x8, x20, #0xa0
               	add	x9, x20, #0xc0
               	add	x10, x20, #0xe0
               	mov	x0, x3
               	add	x1, sp, #0x40
               	ldrh	w1, [x1, x0, lsl #1]
               	add	x2, sp, #0x60
               	ldrh	w2, [x2, x0, lsl #1]
               	add	x11, x1, x2
               	and	x11, x11, #0xffff
               	sub	x12, x1, x2
               	and	x12, x12, #0xffff
               	mul	x13, x1, x2
               	and	x13, x13, #0xffff
               	and	x14, x1, x2
               	orr	x15, x1, x2
               	eor	x21, x1, x2
               	neg	x22, x1
               	and	x22, x22, #0xffff
               	mvn	x23, x1
               	and	x23, x23, #0xffff
               	lsl	x24, x1, #3
               	and	x24, x24, #0xffff
               	lsr	x25, x1, #5
               	cmp	w1, w2
               	cset	x26, lt
               	neg	x26, x26
               	and	x26, x26, #0xffff
               	cmp	w1, w2
               	cset	x27, ge
               	neg	x27, x27
               	and	x27, x27, #0xffff
               	cmp	w1, w2
               	cset	x1, eq
               	neg	x1, x1
               	and	x1, x1, #0xffff
               	ldrh	w2, [x20, x0, lsl #1]
               	cmp	w2, w11
               	b.ne	<addr>
               	mov	x11, #0x1               // =1
               	ldrh	w2, [x4, x0, lsl #1]
               	cmp	w2, w12
               	b.ne	<addr>
               	mov	x11, #0x2               // =2
               	ldrh	w2, [x5, x0, lsl #1]
               	cmp	w2, w13
               	b.ne	<addr>
               	mov	x11, #0x3               // =3
               	ldrh	w2, [x6, x0, lsl #1]
               	cmp	w2, w14
               	b.ne	<addr>
               	mov	x11, #0x4               // =4
               	ldrh	w2, [x7, x0, lsl #1]
               	cmp	w2, w15
               	b.ne	<addr>
               	mov	x11, #0x5               // =5
               	ldrh	w2, [x8, x0, lsl #1]
               	cmp	w2, w21
               	b.ne	<addr>
               	mov	x11, #0x6               // =6
               	ldrh	w2, [x9, x0, lsl #1]
               	cmp	w2, w22
               	b.ne	<addr>
               	mov	x11, #0x7               // =7
               	ldrh	w2, [x10, x0, lsl #1]
               	cmp	w2, w23
               	b.ne	<addr>
               	mov	x11, #0x8               // =8
               	add	x2, x20, #0x100
               	ldrh	w2, [x2, x0, lsl #1]
               	cmp	w2, w24
               	b.ne	<addr>
               	mov	x11, #0x9               // =9
               	add	x2, x20, #0x120
               	ldrh	w2, [x2, x0, lsl #1]
               	cmp	w2, w25
               	b.ne	<addr>
               	mov	x11, #0xa               // =10
               	add	x2, x20, #0x140
               	ldrh	w2, [x2, x0, lsl #1]
               	cmp	w2, w26
               	b.ne	<addr>
               	mov	x11, #0xb               // =11
               	add	x2, x20, #0x160
               	ldrh	w2, [x2, x0, lsl #1]
               	cmp	w2, w27
               	b.ne	<addr>
               	mov	x11, #0xc               // =12
               	add	x2, x20, #0x180
               	ldrh	w2, [x2, x0, lsl #1]
               	cmp	w2, w1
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
               	mov	x3, x11
               	add	x0, x3, #0x31
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x220
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>

<ops_s16x32>:
               	ldp	q0, q1, [x1]
               	ldp	q2, q3, [x1, #0x20]
               	ldp	q4, q5, [x2]
               	ldp	q6, q7, [x2, #0x20]
               	add	v19.8h, v0.8h, v4.8h
               	add	v20.8h, v1.8h, v5.8h
               	add	v21.8h, v2.8h, v6.8h
               	add	v22.8h, v3.8h, v7.8h
               	stp	q19, q20, [x0]
               	stp	q21, q22, [x0, #0x20]
               	sub	v19.8h, v0.8h, v4.8h
               	sub	v20.8h, v1.8h, v5.8h
               	sub	v21.8h, v2.8h, v6.8h
               	sub	v22.8h, v3.8h, v7.8h
               	stp	q19, q20, [x0, #0x40]
               	stp	q21, q22, [x0, #0x60]
               	mul	v19.8h, v0.8h, v4.8h
               	mul	v20.8h, v1.8h, v5.8h
               	mul	v21.8h, v2.8h, v6.8h
               	mul	v22.8h, v3.8h, v7.8h
               	stp	q19, q20, [x0, #0x80]
               	stp	q21, q22, [x0, #0xa0]
               	and	v19.16b, v0.16b, v4.16b
               	and	v20.16b, v1.16b, v5.16b
               	and	v21.16b, v2.16b, v6.16b
               	and	v22.16b, v3.16b, v7.16b
               	stp	q19, q20, [x0, #0xc0]
               	stp	q21, q22, [x0, #0xe0]
               	orr	v19.16b, v0.16b, v4.16b
               	orr	v20.16b, v1.16b, v5.16b
               	orr	v21.16b, v2.16b, v6.16b
               	orr	v22.16b, v3.16b, v7.16b
               	stp	q19, q20, [x0, #0x100]
               	stp	q21, q22, [x0, #0x120]
               	eor	v19.16b, v0.16b, v4.16b
               	eor	v20.16b, v1.16b, v5.16b
               	eor	v21.16b, v2.16b, v6.16b
               	eor	v22.16b, v3.16b, v7.16b
               	stp	q19, q20, [x0, #0x140]
               	stp	q21, q22, [x0, #0x160]
               	neg	v19.8h, v0.8h
               	neg	v20.8h, v1.8h
               	neg	v21.8h, v2.8h
               	neg	v22.8h, v3.8h
               	stp	q19, q20, [x0, #0x180]
               	stp	q21, q22, [x0, #0x1a0]
               	mvn	v19.16b, v0.16b
               	mvn	v20.16b, v1.16b
               	mvn	v21.16b, v2.16b
               	mvn	v22.16b, v3.16b
               	stp	q19, q20, [x0, #0x1c0]
               	stp	q21, q22, [x0, #0x1e0]
               	shl	v19.8h, v0.8h, #0x3
               	shl	v20.8h, v1.8h, #0x3
               	shl	v21.8h, v2.8h, #0x3
               	shl	v22.8h, v3.8h, #0x3
               	stp	q19, q20, [x0, #0x200]
               	stp	q21, q22, [x0, #0x220]
               	sshr	v19.8h, v0.8h, #0x5
               	sshr	v20.8h, v1.8h, #0x5
               	sshr	v21.8h, v2.8h, #0x5
               	sshr	v22.8h, v3.8h, #0x5
               	stp	q19, q20, [x0, #0x240]
               	stp	q21, q22, [x0, #0x260]
               	cmgt	v19.8h, v4.8h, v0.8h
               	cmgt	v20.8h, v5.8h, v1.8h
               	cmgt	v21.8h, v6.8h, v2.8h
               	cmgt	v22.8h, v7.8h, v3.8h
               	stp	q19, q20, [x0, #0x280]
               	stp	q21, q22, [x0, #0x2a0]
               	cmge	v19.8h, v0.8h, v4.8h
               	cmge	v20.8h, v1.8h, v5.8h
               	cmge	v21.8h, v2.8h, v6.8h
               	cmge	v22.8h, v3.8h, v7.8h
               	stp	q19, q20, [x0, #0x2c0]
               	stp	q21, q22, [x0, #0x2e0]
               	cmeq	v0.8h, v0.8h, v4.8h
               	cmeq	v1.8h, v1.8h, v5.8h
               	cmeq	v2.8h, v2.8h, v6.8h
               	cmeq	v3.8h, v3.8h, v7.8h
               	stp	q0, q1, [x0, #0x300]
               	stp	q2, q3, [x0, #0x320]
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
               	add	x20, sp, #0xc0
               	mov	x0, x20
               	add	x1, sp, #0x40
               	add	x2, sp, #0x80
               	bl	<addr>
               	mov	x3, #0x0                // =0
               	add	x4, x20, #0x40
               	add	x5, x20, #0x80
               	add	x6, x20, #0xc0
               	add	x7, x20, #0x100
               	add	x8, x20, #0x140
               	add	x9, x20, #0x180
               	add	x10, x20, #0x1c0
               	mov	x0, x3
               	add	x1, sp, #0x40
               	ldrsh	x1, [x1, x0, lsl #1]
               	add	x2, sp, #0x80
               	ldrsh	x2, [x2, x0, lsl #1]
               	add	x11, x1, x2
               	sxth	x11, w11
               	sub	x12, x1, x2
               	sxth	x12, w12
               	mul	x13, x1, x2
               	sxth	x13, w13
               	and	x14, x1, x2
               	sxth	x14, w14
               	orr	x15, x1, x2
               	eor	x21, x1, x2
               	neg	x22, x1
               	sxth	x22, w22
               	mvn	x23, x1
               	lsl	x24, x1, #3
               	sxth	x24, w24
               	asr	x25, x1, #5
               	cmp	w1, w2
               	cset	x26, lt
               	neg	x26, x26
               	cmp	w1, w2
               	cset	x27, ge
               	neg	x27, x27
               	cmp	w1, w2
               	cset	x1, eq
               	neg	x1, x1
               	ldrsh	x2, [x20, x0, lsl #1]
               	cmp	w2, w11
               	b.ne	<addr>
               	mov	x11, #0x1               // =1
               	ldrsh	x2, [x4, x0, lsl #1]
               	cmp	w2, w12
               	b.ne	<addr>
               	mov	x11, #0x2               // =2
               	ldrsh	x2, [x5, x0, lsl #1]
               	cmp	w2, w13
               	b.ne	<addr>
               	mov	x11, #0x3               // =3
               	ldrsh	x2, [x6, x0, lsl #1]
               	cmp	w2, w14
               	b.ne	<addr>
               	mov	x11, #0x4               // =4
               	ldrsh	x2, [x7, x0, lsl #1]
               	cmp	w2, w15
               	b.ne	<addr>
               	mov	x11, #0x5               // =5
               	ldrsh	x2, [x8, x0, lsl #1]
               	cmp	w2, w21
               	b.ne	<addr>
               	mov	x11, #0x6               // =6
               	ldrsh	x2, [x9, x0, lsl #1]
               	cmp	w2, w22
               	b.ne	<addr>
               	mov	x11, #0x7               // =7
               	ldrsh	x2, [x10, x0, lsl #1]
               	cmp	w2, w23
               	b.ne	<addr>
               	mov	x11, #0x8               // =8
               	add	x2, x20, #0x200
               	ldrsh	x2, [x2, x0, lsl #1]
               	cmp	w2, w24
               	b.ne	<addr>
               	mov	x11, #0x9               // =9
               	add	x2, x20, #0x240
               	ldrsh	x2, [x2, x0, lsl #1]
               	cmp	w2, w25
               	b.ne	<addr>
               	mov	x11, #0xa               // =10
               	add	x2, x20, #0x280
               	ldrsh	x2, [x2, x0, lsl #1]
               	cmp	w2, w26
               	b.ne	<addr>
               	mov	x11, #0xb               // =11
               	add	x2, x20, #0x2c0
               	ldrsh	x2, [x2, x0, lsl #1]
               	cmp	w2, w27
               	b.ne	<addr>
               	mov	x11, #0xc               // =12
               	add	x2, x20, #0x300
               	ldrsh	x2, [x2, x0, lsl #1]
               	cmp	w2, w1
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
               	mov	x3, x11
               	add	x0, x3, #0x41
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x400
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>

<ops_s32x8>:
               	ldp	q0, q1, [x1]
               	ldp	q2, q3, [x2]
               	add	v4.4s, v0.4s, v2.4s
               	add	v5.4s, v1.4s, v3.4s
               	stp	q4, q5, [x0]
               	sub	v4.4s, v0.4s, v2.4s
               	sub	v5.4s, v1.4s, v3.4s
               	stp	q4, q5, [x0, #0x20]
               	mul	v4.4s, v0.4s, v2.4s
               	mul	v5.4s, v1.4s, v3.4s
               	stp	q4, q5, [x0, #0x40]
               	and	v4.16b, v0.16b, v2.16b
               	and	v5.16b, v1.16b, v3.16b
               	stp	q4, q5, [x0, #0x60]
               	orr	v4.16b, v0.16b, v2.16b
               	orr	v5.16b, v1.16b, v3.16b
               	stp	q4, q5, [x0, #0x80]
               	eor	v4.16b, v0.16b, v2.16b
               	eor	v5.16b, v1.16b, v3.16b
               	stp	q4, q5, [x0, #0xa0]
               	neg	v4.4s, v0.4s
               	neg	v5.4s, v1.4s
               	stp	q4, q5, [x0, #0xc0]
               	mvn	v4.16b, v0.16b
               	mvn	v5.16b, v1.16b
               	stp	q4, q5, [x0, #0xe0]
               	shl	v4.4s, v0.4s, #0x3
               	shl	v5.4s, v1.4s, #0x3
               	stp	q4, q5, [x0, #0x100]
               	sshr	v4.4s, v0.4s, #0x5
               	sshr	v5.4s, v1.4s, #0x5
               	stp	q4, q5, [x0, #0x120]
               	cmgt	v4.4s, v2.4s, v0.4s
               	cmgt	v5.4s, v3.4s, v1.4s
               	stp	q4, q5, [x0, #0x140]
               	cmge	v4.4s, v0.4s, v2.4s
               	cmge	v5.4s, v1.4s, v3.4s
               	stp	q4, q5, [x0, #0x160]
               	cmeq	v0.4s, v0.4s, v2.4s
               	cmeq	v1.4s, v1.4s, v3.4s
               	stp	q0, q1, [x0, #0x180]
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
               	add	x20, sp, #0x80
               	mov	x0, x20
               	add	x1, sp, #0x40
               	add	x2, sp, #0x60
               	bl	<addr>
               	mov	x3, #0x0                // =0
               	add	x4, x20, #0x20
               	add	x5, x20, #0x40
               	add	x6, x20, #0x60
               	add	x7, x20, #0x80
               	add	x8, x20, #0xa0
               	add	x9, x20, #0xc0
               	add	x10, x20, #0xe0
               	mov	x0, x3
               	add	x1, sp, #0x40
               	ldrsw	x1, [x1, x0, lsl #2]
               	add	x2, sp, #0x60
               	ldrsw	x2, [x2, x0, lsl #2]
               	add	x11, x1, x2
               	sub	x12, x1, x2
               	mul	x13, x1, x2
               	and	x14, x1, x2
               	orr	x15, x1, x2
               	eor	x21, x1, x2
               	neg	x22, x1
               	mvn	x23, x1
               	lsl	x24, x1, #3
               	asr	x25, x1, #5
               	cmp	w1, w2
               	cset	x26, lt
               	neg	x26, x26
               	cmp	w1, w2
               	cset	x27, ge
               	neg	x27, x27
               	cmp	w1, w2
               	cset	x1, eq
               	neg	x1, x1
               	ldrsw	x2, [x20, x0, lsl #2]
               	cmp	w2, w11
               	b.ne	<addr>
               	mov	x11, #0x1               // =1
               	ldrsw	x2, [x4, x0, lsl #2]
               	cmp	w2, w12
               	b.ne	<addr>
               	mov	x11, #0x2               // =2
               	ldrsw	x2, [x5, x0, lsl #2]
               	cmp	w2, w13
               	b.ne	<addr>
               	mov	x11, #0x3               // =3
               	ldrsw	x2, [x6, x0, lsl #2]
               	cmp	w2, w14
               	b.ne	<addr>
               	mov	x11, #0x4               // =4
               	ldrsw	x2, [x7, x0, lsl #2]
               	cmp	w2, w15
               	b.ne	<addr>
               	mov	x11, #0x5               // =5
               	ldrsw	x2, [x8, x0, lsl #2]
               	cmp	w2, w21
               	b.ne	<addr>
               	mov	x11, #0x6               // =6
               	ldrsw	x2, [x9, x0, lsl #2]
               	cmp	w2, w22
               	b.ne	<addr>
               	mov	x11, #0x7               // =7
               	ldrsw	x2, [x10, x0, lsl #2]
               	cmp	w2, w23
               	b.ne	<addr>
               	mov	x11, #0x8               // =8
               	add	x2, x20, #0x100
               	ldrsw	x2, [x2, x0, lsl #2]
               	cmp	w2, w24
               	b.ne	<addr>
               	mov	x11, #0x9               // =9
               	add	x2, x20, #0x120
               	ldrsw	x2, [x2, x0, lsl #2]
               	cmp	w2, w25
               	b.ne	<addr>
               	mov	x11, #0xa               // =10
               	add	x2, x20, #0x140
               	ldrsw	x2, [x2, x0, lsl #2]
               	cmp	w2, w26
               	b.ne	<addr>
               	mov	x11, #0xb               // =11
               	add	x2, x20, #0x160
               	ldrsw	x2, [x2, x0, lsl #2]
               	cmp	w2, w27
               	b.ne	<addr>
               	mov	x11, #0xc               // =12
               	add	x2, x20, #0x180
               	ldrsw	x2, [x2, x0, lsl #2]
               	cmp	w2, w1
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
               	mov	x3, x11
               	add	x0, x3, #0x51
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x220
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>

<ops_u32x16>:
               	ldp	q0, q1, [x1]
               	ldp	q2, q3, [x1, #0x20]
               	ldp	q4, q5, [x2]
               	ldp	q6, q7, [x2, #0x20]
               	add	v19.4s, v0.4s, v4.4s
               	add	v20.4s, v1.4s, v5.4s
               	add	v21.4s, v2.4s, v6.4s
               	add	v22.4s, v3.4s, v7.4s
               	stp	q19, q20, [x0]
               	stp	q21, q22, [x0, #0x20]
               	sub	v19.4s, v0.4s, v4.4s
               	sub	v20.4s, v1.4s, v5.4s
               	sub	v21.4s, v2.4s, v6.4s
               	sub	v22.4s, v3.4s, v7.4s
               	stp	q19, q20, [x0, #0x40]
               	stp	q21, q22, [x0, #0x60]
               	mul	v19.4s, v0.4s, v4.4s
               	mul	v20.4s, v1.4s, v5.4s
               	mul	v21.4s, v2.4s, v6.4s
               	mul	v22.4s, v3.4s, v7.4s
               	stp	q19, q20, [x0, #0x80]
               	stp	q21, q22, [x0, #0xa0]
               	and	v19.16b, v0.16b, v4.16b
               	and	v20.16b, v1.16b, v5.16b
               	and	v21.16b, v2.16b, v6.16b
               	and	v22.16b, v3.16b, v7.16b
               	stp	q19, q20, [x0, #0xc0]
               	stp	q21, q22, [x0, #0xe0]
               	orr	v19.16b, v0.16b, v4.16b
               	orr	v20.16b, v1.16b, v5.16b
               	orr	v21.16b, v2.16b, v6.16b
               	orr	v22.16b, v3.16b, v7.16b
               	stp	q19, q20, [x0, #0x100]
               	stp	q21, q22, [x0, #0x120]
               	eor	v19.16b, v0.16b, v4.16b
               	eor	v20.16b, v1.16b, v5.16b
               	eor	v21.16b, v2.16b, v6.16b
               	eor	v22.16b, v3.16b, v7.16b
               	stp	q19, q20, [x0, #0x140]
               	stp	q21, q22, [x0, #0x160]
               	neg	v19.4s, v0.4s
               	neg	v20.4s, v1.4s
               	neg	v21.4s, v2.4s
               	neg	v22.4s, v3.4s
               	stp	q19, q20, [x0, #0x180]
               	stp	q21, q22, [x0, #0x1a0]
               	mvn	v19.16b, v0.16b
               	mvn	v20.16b, v1.16b
               	mvn	v21.16b, v2.16b
               	mvn	v22.16b, v3.16b
               	stp	q19, q20, [x0, #0x1c0]
               	stp	q21, q22, [x0, #0x1e0]
               	shl	v19.4s, v0.4s, #0x3
               	shl	v20.4s, v1.4s, #0x3
               	shl	v21.4s, v2.4s, #0x3
               	shl	v22.4s, v3.4s, #0x3
               	stp	q19, q20, [x0, #0x200]
               	stp	q21, q22, [x0, #0x220]
               	ushr	v19.4s, v0.4s, #0x5
               	ushr	v20.4s, v1.4s, #0x5
               	ushr	v21.4s, v2.4s, #0x5
               	ushr	v22.4s, v3.4s, #0x5
               	stp	q19, q20, [x0, #0x240]
               	stp	q21, q22, [x0, #0x260]
               	cmhi	v19.4s, v4.4s, v0.4s
               	cmhi	v20.4s, v5.4s, v1.4s
               	cmhi	v21.4s, v6.4s, v2.4s
               	cmhi	v22.4s, v7.4s, v3.4s
               	stp	q19, q20, [x0, #0x280]
               	stp	q21, q22, [x0, #0x2a0]
               	cmhs	v19.4s, v0.4s, v4.4s
               	cmhs	v20.4s, v1.4s, v5.4s
               	cmhs	v21.4s, v2.4s, v6.4s
               	cmhs	v22.4s, v3.4s, v7.4s
               	stp	q19, q20, [x0, #0x2c0]
               	stp	q21, q22, [x0, #0x2e0]
               	cmeq	v0.4s, v0.4s, v4.4s
               	cmeq	v1.4s, v1.4s, v5.4s
               	cmeq	v2.4s, v2.4s, v6.4s
               	cmeq	v3.4s, v3.4s, v7.4s
               	stp	q0, q1, [x0, #0x300]
               	stp	q2, q3, [x0, #0x320]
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
               	add	x20, sp, #0xc0
               	mov	x0, x20
               	add	x1, sp, #0x40
               	add	x2, sp, #0x80
               	bl	<addr>
               	mov	x3, #0x0                // =0
               	add	x4, x20, #0x40
               	add	x5, x20, #0x80
               	add	x6, x20, #0xc0
               	add	x7, x20, #0x100
               	add	x8, x20, #0x140
               	add	x9, x20, #0x180
               	add	x10, x20, #0x1c0
               	mov	x0, x3
               	add	x1, sp, #0x40
               	ldr	w1, [x1, x0, lsl #2]
               	add	x2, sp, #0x80
               	ldr	w2, [x2, x0, lsl #2]
               	add	x11, x1, x2
               	sub	x12, x1, x2
               	mul	x13, x1, x2
               	and	x14, x1, x2
               	orr	x15, x1, x2
               	eor	x21, x1, x2
               	neg	x22, x1
               	mvn	x23, x1
               	lsl	x24, x1, #3
               	lsr	x25, x1, #5
               	cmp	w1, w2
               	cset	x26, lo
               	neg	x26, x26
               	cmp	w1, w2
               	cset	x27, hs
               	neg	x27, x27
               	cmp	w1, w2
               	cset	x1, eq
               	neg	x1, x1
               	ldr	w2, [x20, x0, lsl #2]
               	cmp	w2, w11
               	b.ne	<addr>
               	mov	x11, #0x1               // =1
               	ldr	w2, [x4, x0, lsl #2]
               	cmp	w2, w12
               	b.ne	<addr>
               	mov	x11, #0x2               // =2
               	ldr	w2, [x5, x0, lsl #2]
               	cmp	w2, w13
               	b.ne	<addr>
               	mov	x11, #0x3               // =3
               	ldr	w2, [x6, x0, lsl #2]
               	cmp	w2, w14
               	b.ne	<addr>
               	mov	x11, #0x4               // =4
               	ldr	w2, [x7, x0, lsl #2]
               	cmp	w2, w15
               	b.ne	<addr>
               	mov	x11, #0x5               // =5
               	ldr	w2, [x8, x0, lsl #2]
               	cmp	w2, w21
               	b.ne	<addr>
               	mov	x11, #0x6               // =6
               	ldr	w2, [x9, x0, lsl #2]
               	cmp	w2, w22
               	b.ne	<addr>
               	mov	x11, #0x7               // =7
               	ldr	w2, [x10, x0, lsl #2]
               	cmp	w2, w23
               	b.ne	<addr>
               	mov	x11, #0x8               // =8
               	add	x2, x20, #0x200
               	ldr	w2, [x2, x0, lsl #2]
               	cmp	w2, w24
               	b.ne	<addr>
               	mov	x11, #0x9               // =9
               	add	x2, x20, #0x240
               	ldr	w2, [x2, x0, lsl #2]
               	cmp	w2, w25
               	b.ne	<addr>
               	mov	x11, #0xa               // =10
               	add	x2, x20, #0x280
               	ldr	w2, [x2, x0, lsl #2]
               	cmp	w2, w26
               	b.ne	<addr>
               	mov	x11, #0xb               // =11
               	add	x2, x20, #0x2c0
               	ldr	w2, [x2, x0, lsl #2]
               	cmp	w2, w27
               	b.ne	<addr>
               	mov	x11, #0xc               // =12
               	add	x2, x20, #0x300
               	ldr	w2, [x2, x0, lsl #2]
               	cmp	w2, w1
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
               	mov	x3, x11
               	add	x0, x3, #0x61
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x400
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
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
               	stp	q0, q1, [x0]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x20]
               	sub	v0.2d, v0.2d, v1.2d
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [sp, #0x30]
               	sub	v1.2d, v1.2d, v2.2d
               	stp	q0, q1, [x0, #0x20]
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
               	stp	q0, q1, [x0, #0x60]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x20]
               	orr	v0.16b, v0.16b, v1.16b
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [sp, #0x30]
               	orr	v1.16b, v1.16b, v2.16b
               	stp	q0, q1, [x0, #0x80]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x20]
               	eor	v0.16b, v0.16b, v1.16b
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [sp, #0x30]
               	eor	v1.16b, v1.16b, v2.16b
               	stp	q0, q1, [x0, #0xa0]
               	ldr	q0, [sp]
               	neg	v0.2d, v0.2d
               	ldr	q1, [sp, #0x10]
               	neg	v1.2d, v1.2d
               	stp	q0, q1, [x0, #0xc0]
               	ldr	q0, [sp]
               	mvn	v0.16b, v0.16b
               	ldr	q1, [sp, #0x10]
               	mvn	v1.16b, v1.16b
               	stp	q0, q1, [x0, #0xe0]
               	ldr	q0, [sp]
               	shl	v0.2d, v0.2d, #0x3
               	ldr	q1, [sp, #0x10]
               	shl	v1.2d, v1.2d, #0x3
               	stp	q0, q1, [x0, #0x100]
               	ldr	q0, [sp]
               	ushr	v0.2d, v0.2d, #0x5
               	ldr	q1, [sp, #0x10]
               	ushr	v1.2d, v1.2d, #0x5
               	stp	q0, q1, [x0, #0x120]
               	ldr	q0, [sp, #0x20]
               	ldr	q1, [sp]
               	cmhi	v0.2d, v0.2d, v1.2d
               	ldr	q1, [sp, #0x30]
               	ldr	q2, [sp, #0x10]
               	cmhi	v1.2d, v1.2d, v2.2d
               	stp	q0, q1, [x0, #0x140]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x20]
               	cmhs	v0.2d, v0.2d, v1.2d
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [sp, #0x30]
               	cmhs	v1.2d, v1.2d, v2.2d
               	stp	q0, q1, [x0, #0x160]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x20]
               	cmeq	v0.2d, v0.2d, v1.2d
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [sp, #0x30]
               	cmeq	v1.2d, v1.2d, v2.2d
               	stp	q0, q1, [x0, #0x180]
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
               	lsr	x1, x1, #11
               	str	x1, [sp, #0x40]
               	str	x1, [sp, #0x60]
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
               	lsr	x1, x1, #11
               	str	x1, [sp, #0x48]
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
               	lsr	x1, x1, #11
               	str	x1, [sp, #0x68]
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
               	lsr	x1, x1, #11
               	str	x1, [sp, #0x50]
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
               	lsr	x1, x1, #11
               	str	x1, [sp, #0x70]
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
               	str	x0, [sp, #0x58]
               	str	x0, [sp, #0x78]
               	add	x20, sp, #0x80
               	mov	x0, x20
               	add	x1, sp, #0x40
               	add	x2, sp, #0x60
               	bl	<addr>
               	mov	x3, #0x0                // =0
               	add	x4, x20, #0x20
               	add	x5, x20, #0x40
               	add	x6, x20, #0x60
               	add	x7, x20, #0x80
               	add	x8, x20, #0xa0
               	add	x9, x20, #0xc0
               	add	x10, x20, #0xe0
               	mov	x0, x3
               	add	x1, sp, #0x40
               	ldr	x1, [x1, x0, lsl #3]
               	add	x2, sp, #0x60
               	ldr	x2, [x2, x0, lsl #3]
               	add	x11, x1, x2
               	sub	x12, x1, x2
               	mul	x13, x1, x2
               	and	x14, x1, x2
               	orr	x15, x1, x2
               	eor	x21, x1, x2
               	neg	x22, x1
               	mvn	x23, x1
               	lsl	x24, x1, #3
               	lsr	x25, x1, #5
               	cmp	x1, x2
               	cset	x26, lo
               	neg	x26, x26
               	cmp	x1, x2
               	cset	x27, hs
               	neg	x27, x27
               	cmp	x1, x2
               	cset	x1, eq
               	neg	x1, x1
               	ldr	x2, [x20, x0, lsl #3]
               	cmp	x2, x11
               	b.ne	<addr>
               	mov	x11, #0x1               // =1
               	ldr	x2, [x4, x0, lsl #3]
               	cmp	x2, x12
               	b.ne	<addr>
               	mov	x11, #0x2               // =2
               	ldr	x2, [x5, x0, lsl #3]
               	cmp	x2, x13
               	b.ne	<addr>
               	mov	x11, #0x3               // =3
               	ldr	x2, [x6, x0, lsl #3]
               	cmp	x2, x14
               	b.ne	<addr>
               	mov	x11, #0x4               // =4
               	ldr	x2, [x7, x0, lsl #3]
               	cmp	x2, x15
               	b.ne	<addr>
               	mov	x11, #0x5               // =5
               	ldr	x2, [x8, x0, lsl #3]
               	cmp	x2, x21
               	b.ne	<addr>
               	mov	x11, #0x6               // =6
               	ldr	x2, [x9, x0, lsl #3]
               	cmp	x2, x22
               	b.ne	<addr>
               	mov	x11, #0x7               // =7
               	ldr	x2, [x10, x0, lsl #3]
               	cmp	x2, x23
               	b.ne	<addr>
               	mov	x11, #0x8               // =8
               	add	x2, x20, #0x100
               	ldr	x2, [x2, x0, lsl #3]
               	cmp	x2, x24
               	b.ne	<addr>
               	mov	x11, #0x9               // =9
               	add	x2, x20, #0x120
               	ldr	x2, [x2, x0, lsl #3]
               	cmp	x2, x25
               	b.ne	<addr>
               	mov	x11, #0xa               // =10
               	add	x2, x20, #0x140
               	ldr	x2, [x2, x0, lsl #3]
               	cmp	x2, x26
               	b.ne	<addr>
               	mov	x11, #0xb               // =11
               	add	x2, x20, #0x160
               	ldr	x2, [x2, x0, lsl #3]
               	cmp	x2, x27
               	b.ne	<addr>
               	mov	x11, #0xc               // =12
               	add	x2, x20, #0x180
               	ldr	x2, [x2, x0, lsl #3]
               	cmp	x2, x1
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
               	mov	x3, x11
               	add	x0, x3, #0x71
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x220
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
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
               	stp	q0, q1, [x0]
               	stp	q2, q3, [x0, #0x20]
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
               	stp	q0, q1, [x0, #0x40]
               	stp	q2, q3, [x0, #0x60]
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
               	stp	q0, q1, [x0, #0xc0]
               	stp	q2, q3, [x0, #0xe0]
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
               	stp	q0, q1, [x0, #0x100]
               	stp	q2, q3, [x0, #0x120]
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
               	stp	q0, q1, [x0, #0x140]
               	stp	q2, q3, [x0, #0x160]
               	ldr	q0, [sp]
               	neg	v0.2d, v0.2d
               	ldr	q1, [sp, #0x10]
               	neg	v1.2d, v1.2d
               	ldr	q2, [sp, #0x20]
               	neg	v2.2d, v2.2d
               	ldr	q3, [sp, #0x30]
               	neg	v3.2d, v3.2d
               	stp	q0, q1, [x0, #0x180]
               	stp	q2, q3, [x0, #0x1a0]
               	ldr	q0, [sp]
               	mvn	v0.16b, v0.16b
               	ldr	q1, [sp, #0x10]
               	mvn	v1.16b, v1.16b
               	ldr	q2, [sp, #0x20]
               	mvn	v2.16b, v2.16b
               	ldr	q3, [sp, #0x30]
               	mvn	v3.16b, v3.16b
               	stp	q0, q1, [x0, #0x1c0]
               	stp	q2, q3, [x0, #0x1e0]
               	ldr	q0, [sp]
               	shl	v0.2d, v0.2d, #0x3
               	ldr	q1, [sp, #0x10]
               	shl	v1.2d, v1.2d, #0x3
               	ldr	q2, [sp, #0x20]
               	shl	v2.2d, v2.2d, #0x3
               	ldr	q3, [sp, #0x30]
               	shl	v3.2d, v3.2d, #0x3
               	stp	q0, q1, [x0, #0x200]
               	stp	q2, q3, [x0, #0x220]
               	ldr	q0, [sp]
               	sshr	v0.2d, v0.2d, #0x5
               	ldr	q1, [sp, #0x10]
               	sshr	v1.2d, v1.2d, #0x5
               	ldr	q2, [sp, #0x20]
               	sshr	v2.2d, v2.2d, #0x5
               	ldr	q3, [sp, #0x30]
               	sshr	v3.2d, v3.2d, #0x5
               	stp	q0, q1, [x0, #0x240]
               	stp	q2, q3, [x0, #0x260]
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
               	stp	q0, q1, [x0, #0x280]
               	stp	q2, q3, [x0, #0x2a0]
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
               	stp	q0, q1, [x0, #0x2c0]
               	stp	q2, q3, [x0, #0x2e0]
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
               	stp	q0, q1, [x0, #0x300]
               	stp	q2, q3, [x0, #0x320]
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
               	add	x20, sp, #0xc0
               	mov	x0, x20
               	add	x1, sp, #0x40
               	add	x2, sp, #0x80
               	bl	<addr>
               	mov	x3, #0x0                // =0
               	add	x4, x20, #0x40
               	add	x5, x20, #0x80
               	add	x6, x20, #0xc0
               	add	x7, x20, #0x100
               	add	x8, x20, #0x140
               	add	x9, x20, #0x180
               	add	x10, x20, #0x1c0
               	mov	x0, x3
               	add	x1, sp, #0x40
               	ldr	x1, [x1, x0, lsl #3]
               	add	x2, sp, #0x80
               	ldr	x2, [x2, x0, lsl #3]
               	add	x11, x1, x2
               	sub	x12, x1, x2
               	mul	x13, x1, x2
               	and	x14, x1, x2
               	orr	x15, x1, x2
               	eor	x21, x1, x2
               	neg	x22, x1
               	mvn	x23, x1
               	lsl	x24, x1, #3
               	asr	x25, x1, #5
               	cmp	x1, x2
               	cset	x26, lt
               	neg	x26, x26
               	cmp	x1, x2
               	cset	x27, ge
               	neg	x27, x27
               	cmp	x1, x2
               	cset	x1, eq
               	neg	x1, x1
               	ldr	x2, [x20, x0, lsl #3]
               	cmp	x2, x11
               	b.ne	<addr>
               	mov	x11, #0x1               // =1
               	ldr	x2, [x4, x0, lsl #3]
               	cmp	x2, x12
               	b.ne	<addr>
               	mov	x11, #0x2               // =2
               	ldr	x2, [x5, x0, lsl #3]
               	cmp	x2, x13
               	b.ne	<addr>
               	mov	x11, #0x3               // =3
               	ldr	x2, [x6, x0, lsl #3]
               	cmp	x2, x14
               	b.ne	<addr>
               	mov	x11, #0x4               // =4
               	ldr	x2, [x7, x0, lsl #3]
               	cmp	x2, x15
               	b.ne	<addr>
               	mov	x11, #0x5               // =5
               	ldr	x2, [x8, x0, lsl #3]
               	cmp	x2, x21
               	b.ne	<addr>
               	mov	x11, #0x6               // =6
               	ldr	x2, [x9, x0, lsl #3]
               	cmp	x2, x22
               	b.ne	<addr>
               	mov	x11, #0x7               // =7
               	ldr	x2, [x10, x0, lsl #3]
               	cmp	x2, x23
               	b.ne	<addr>
               	mov	x11, #0x8               // =8
               	add	x2, x20, #0x200
               	ldr	x2, [x2, x0, lsl #3]
               	cmp	x2, x24
               	b.ne	<addr>
               	mov	x11, #0x9               // =9
               	add	x2, x20, #0x240
               	ldr	x2, [x2, x0, lsl #3]
               	cmp	x2, x25
               	b.ne	<addr>
               	mov	x11, #0xa               // =10
               	add	x2, x20, #0x280
               	ldr	x2, [x2, x0, lsl #3]
               	cmp	x2, x26
               	b.ne	<addr>
               	mov	x11, #0xb               // =11
               	add	x2, x20, #0x2c0
               	ldr	x2, [x2, x0, lsl #3]
               	cmp	x2, x27
               	b.ne	<addr>
               	mov	x11, #0xc               // =12
               	add	x2, x20, #0x300
               	ldr	x2, [x2, x0, lsl #3]
               	cmp	x2, x1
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
               	mov	x3, x11
               	add	x0, x3, #0x81
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x400
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>
               	mov	x3, x11
               	b	<addr>

<ops_f32x8>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x20
               	mov	x3, sp
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x3]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x3, #0x10]
               	ldp	q0, q1, [x2]
               	ldr	q2, [x1]
               	fadd	v2.4s, v2.4s, v0.4s
               	ldr	q3, [x1, #0x10]
               	fadd	v3.4s, v3.4s, v1.4s
               	stp	q2, q3, [x0]
               	ldr	q2, [sp]
               	fsub	v2.4s, v2.4s, v0.4s
               	ldr	q3, [sp, #0x10]
               	fsub	v3.4s, v3.4s, v1.4s
               	stp	q2, q3, [x0, #0x20]
               	ldr	q2, [sp]
               	fmul	v2.4s, v2.4s, v0.4s
               	ldr	q3, [sp, #0x10]
               	fmul	v3.4s, v3.4s, v1.4s
               	stp	q2, q3, [x0, #0x40]
               	ldr	q2, [sp]
               	fdiv	v0.4s, v2.4s, v0.4s
               	ldr	q2, [sp, #0x10]
               	fdiv	v1.4s, v2.4s, v1.4s
               	stp	q0, q1, [x0, #0x60]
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
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret

<check_f32x8>:
               	stp	x20, x21, [sp, #-0x110]!
               	str	x22, [sp, #0x10]
               	stp	x29, x30, [sp, #0x100]
               	add	x29, sp, #0x100
               	add	x21, sp, #0x20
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
               	str	s1, [sp, #0x20]
               	add	x22, sp, #0x40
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
               	scvtf	s2, x3
               	fmov	s1, #4.00000000
               	fdiv	s2, s2, s1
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
               	fdiv	s2, s2, s0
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
               	scvtf	s2, x3
               	fdiv	s2, s2, s1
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
               	fdiv	s2, s2, s0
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
               	scvtf	s2, x3
               	fdiv	s2, s2, s1
               	str	s2, [sp, #0x48]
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
               	str	s2, [sp, #0x2c]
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
               	scvtf	s2, x3
               	fdiv	s2, s2, s1
               	str	s2, [sp, #0x4c]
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
               	scvtf	s2, x3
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
               	scvtf	s2, x3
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
               	str	s2, [sp, #0x38]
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
               	scvtf	s2, x3
               	fdiv	s2, s2, s1
               	str	s2, [sp, #0x58]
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
               	scvtf	s2, x1
               	fdiv	s0, s2, s0
               	str	s0, [sp, #0x3c]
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
               	scvtf	s0, x0
               	fdiv	s0, s0, s1
               	str	s0, [sp, #0x5c]
               	add	x20, sp, #0x60
               	mov	x0, x20
               	mov	x2, x22
               	mov	x1, x21
               	bl	<addr>
               	mov	x1, #0x0                // =0
               	add	x2, x20, #0x20
               	add	x3, x20, #0x40
               	add	x4, x20, #0x60
               	add	x5, x20, #0x80
               	mov	x0, x1
               	ldr	s0, [x21, x0, lsl #2]
               	ldr	s1, [x22, x0, lsl #2]
               	fadd	s2, s0, s1
               	fsub	s3, s0, s1
               	fmul	s4, s0, s1
               	fdiv	s1, s0, s1
               	fneg	s0, s0
               	ldr	s5, [x20, x0, lsl #2]
               	fcmp	s5, s2
               	b.ne	<addr>
               	mov	x7, #0x1                // =1
               	ldr	s2, [x2, x0, lsl #2]
               	fcmp	s2, s3
               	b.ne	<addr>
               	mov	x7, #0x2                // =2
               	ldr	s2, [x3, x0, lsl #2]
               	fcmp	s2, s4
               	b.ne	<addr>
               	mov	x7, #0x3                // =3
               	ldr	s2, [x4, x0, lsl #2]
               	fcmp	s2, s1
               	b.ne	<addr>
               	mov	x7, #0x4                // =4
               	ldr	s1, [x5, x0, lsl #2]
               	fcmp	s1, s0
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0x100]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x110
               	ret
               	mov	x1, x7
               	add	x0, x1, #0x91
               	ldp	x29, x30, [sp, #0x100]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x110
               	ret
               	mov	x1, x7
               	b	<addr>
               	mov	x1, x7
               	b	<addr>
               	mov	x1, x7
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
               	ldp	q0, q1, [x2]
               	ldp	q2, q3, [x2, #0x20]
               	ldr	q4, [x1]
               	fadd	v4.4s, v4.4s, v0.4s
               	ldr	q5, [x1, #0x10]
               	fadd	v5.4s, v5.4s, v1.4s
               	ldr	q6, [x1, #0x20]
               	fadd	v6.4s, v6.4s, v2.4s
               	ldr	q7, [x1, #0x30]
               	fadd	v7.4s, v7.4s, v3.4s
               	stp	q4, q5, [x0]
               	stp	q6, q7, [x0, #0x20]
               	ldr	q4, [sp]
               	fsub	v4.4s, v4.4s, v0.4s
               	ldr	q5, [sp, #0x10]
               	fsub	v5.4s, v5.4s, v1.4s
               	ldr	q6, [sp, #0x20]
               	fsub	v6.4s, v6.4s, v2.4s
               	ldr	q7, [sp, #0x30]
               	fsub	v7.4s, v7.4s, v3.4s
               	stp	q4, q5, [x0, #0x40]
               	stp	q6, q7, [x0, #0x60]
               	ldr	q4, [sp]
               	fmul	v4.4s, v4.4s, v0.4s
               	ldr	q5, [sp, #0x10]
               	fmul	v5.4s, v5.4s, v1.4s
               	ldr	q6, [sp, #0x20]
               	fmul	v6.4s, v6.4s, v2.4s
               	ldr	q7, [sp, #0x30]
               	fmul	v7.4s, v7.4s, v3.4s
               	stp	q4, q5, [x0, #0x80]
               	stp	q6, q7, [x0, #0xa0]
               	ldr	q4, [sp]
               	fdiv	v0.4s, v4.4s, v0.4s
               	ldr	q4, [sp, #0x10]
               	fdiv	v1.4s, v4.4s, v1.4s
               	ldr	q4, [sp, #0x20]
               	fdiv	v2.4s, v4.4s, v2.4s
               	ldr	q4, [sp, #0x30]
               	fdiv	v3.4s, v4.4s, v3.4s
               	stp	q0, q1, [x0, #0xc0]
               	stp	q2, q3, [x0, #0xe0]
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
               	stp	x20, x21, [sp, #-0x1f0]!
               	str	x22, [sp, #0x10]
               	stp	x29, x30, [sp, #0x1e0]
               	add	x29, sp, #0x1e0
               	add	x21, sp, #0x20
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
               	str	s1, [sp, #0x20]
               	add	x22, sp, #0x60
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
               	scvtf	s2, x3
               	fmov	s1, #4.00000000
               	fdiv	s2, s2, s1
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
               	fdiv	s2, s2, s0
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
               	scvtf	s2, x3
               	fdiv	s2, s2, s1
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
               	fdiv	s2, s2, s0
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
               	scvtf	s2, x3
               	fdiv	s2, s2, s1
               	str	s2, [sp, #0x68]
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
               	str	s2, [sp, #0x2c]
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
               	scvtf	s2, x3
               	fdiv	s2, s2, s1
               	str	s2, [sp, #0x6c]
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
               	scvtf	s2, x3
               	fdiv	s2, s2, s1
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
               	fdiv	s2, s2, s0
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
               	scvtf	s2, x3
               	fdiv	s2, s2, s1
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
               	fdiv	s2, s2, s0
               	str	s2, [sp, #0x38]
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
               	scvtf	s2, x3
               	fdiv	s2, s2, s1
               	str	s2, [sp, #0x78]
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
               	str	s2, [sp, #0x3c]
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
               	scvtf	s2, x3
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
               	scvtf	s2, x3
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
               	scvtf	s2, x3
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
               	fdiv	s2, s2, s0
               	str	s2, [sp, #0x48]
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
               	scvtf	s2, x3
               	fdiv	s2, s2, s1
               	str	s2, [sp, #0x88]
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
               	str	s2, [sp, #0x4c]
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
               	scvtf	s2, x3
               	fdiv	s2, s2, s1
               	str	s2, [sp, #0x8c]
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
               	umulh	x4, x3, x2
               	mov	x5, #0x3e8              // =1000
               	msub	x3, x4, x5, x3
               	add	x3, x3, #0x1
               	scvtf	s2, x3
               	fdiv	s2, s2, s1
               	str	s2, [sp, #0x90]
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
               	umulh	x4, x3, x2
               	mov	x5, #0x3e8              // =1000
               	msub	x3, x4, x5, x3
               	add	x3, x3, #0x1
               	scvtf	s2, x3
               	fdiv	s2, s2, s1
               	str	s2, [sp, #0x94]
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
               	str	s2, [sp, #0x58]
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
               	scvtf	s2, x3
               	fdiv	s2, s2, s1
               	str	s2, [sp, #0x98]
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
               	scvtf	s2, x1
               	fdiv	s0, s2, s0
               	str	s0, [sp, #0x5c]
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
               	scvtf	s0, x0
               	fdiv	s0, s0, s1
               	str	s0, [sp, #0x9c]
               	add	x20, sp, #0xa0
               	mov	x0, x20
               	mov	x2, x22
               	mov	x1, x21
               	bl	<addr>
               	mov	x1, #0x0                // =0
               	add	x2, x20, #0x40
               	add	x3, x20, #0x80
               	add	x4, x20, #0xc0
               	add	x5, x20, #0x100
               	mov	x0, x1
               	ldr	s0, [x21, x0, lsl #2]
               	ldr	s1, [x22, x0, lsl #2]
               	fadd	s2, s0, s1
               	fsub	s3, s0, s1
               	fmul	s4, s0, s1
               	fdiv	s1, s0, s1
               	fneg	s0, s0
               	ldr	s5, [x20, x0, lsl #2]
               	fcmp	s5, s2
               	b.ne	<addr>
               	mov	x7, #0x1                // =1
               	ldr	s2, [x2, x0, lsl #2]
               	fcmp	s2, s3
               	b.ne	<addr>
               	mov	x7, #0x2                // =2
               	ldr	s2, [x3, x0, lsl #2]
               	fcmp	s2, s4
               	b.ne	<addr>
               	mov	x7, #0x3                // =3
               	ldr	s2, [x4, x0, lsl #2]
               	fcmp	s2, s1
               	b.ne	<addr>
               	mov	x7, #0x4                // =4
               	ldr	s1, [x5, x0, lsl #2]
               	fcmp	s1, s0
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0x1e0]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x1f0
               	ret
               	mov	x1, x7
               	add	x0, x1, #0xa1
               	ldp	x29, x30, [sp, #0x1e0]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x1f0
               	ret
               	mov	x1, x7
               	b	<addr>
               	mov	x1, x7
               	b	<addr>
               	mov	x1, x7
               	b	<addr>

<ops_f64x4>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x20
               	mov	x3, sp
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x3]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x3, #0x10]
               	ldp	q0, q1, [x2]
               	ldr	q2, [x1]
               	fadd	v2.2d, v2.2d, v0.2d
               	ldr	q3, [x1, #0x10]
               	fadd	v3.2d, v3.2d, v1.2d
               	stp	q2, q3, [x0]
               	ldr	q2, [sp]
               	fsub	v2.2d, v2.2d, v0.2d
               	ldr	q3, [sp, #0x10]
               	fsub	v3.2d, v3.2d, v1.2d
               	stp	q2, q3, [x0, #0x20]
               	ldr	q2, [sp]
               	fmul	v2.2d, v2.2d, v0.2d
               	ldr	q3, [sp, #0x10]
               	fmul	v3.2d, v3.2d, v1.2d
               	stp	q2, q3, [x0, #0x40]
               	ldr	q2, [sp]
               	fdiv	v0.2d, v2.2d, v0.2d
               	ldr	q2, [sp, #0x10]
               	fdiv	v1.2d, v2.2d, v1.2d
               	stp	q0, q1, [x0, #0x60]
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
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret

<check_f64x4>:
               	stp	x20, x21, [sp, #-0x110]!
               	str	x22, [sp, #0x10]
               	stp	x29, x30, [sp, #0x100]
               	add	x29, sp, #0x100
               	add	x21, sp, #0x20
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
               	str	d1, [sp, #0x20]
               	add	x22, sp, #0x40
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
               	scvtf	d2, x3
               	fmov	d1, #4.00000000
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
               	umulh	x4, x3, x1
               	mov	x5, #0x7d1              // =2001
               	msub	x3, x4, x5, x3
               	sub	x3, x3, #0x3e8
               	scvtf	d2, x3
               	fdiv	d2, d2, d0
               	str	d2, [sp, #0x28]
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
               	scvtf	d2, x3
               	fdiv	d2, d2, d1
               	str	d2, [sp, #0x48]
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
               	scvtf	d2, x3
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
               	umulh	x1, x3, x1
               	mov	x4, #0x7d1              // =2001
               	msub	x1, x1, x4, x3
               	sub	x1, x1, #0x3e8
               	scvtf	d2, x1
               	fdiv	d0, d2, d0
               	str	d0, [sp, #0x38]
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
               	scvtf	d0, x0
               	fdiv	d0, d0, d1
               	str	d0, [sp, #0x58]
               	add	x20, sp, #0x60
               	mov	x0, x20
               	mov	x2, x22
               	mov	x1, x21
               	bl	<addr>
               	mov	x1, #0x0                // =0
               	add	x2, x20, #0x20
               	add	x3, x20, #0x40
               	add	x4, x20, #0x60
               	add	x5, x20, #0x80
               	mov	x0, x1
               	ldr	d0, [x21, x0, lsl #3]
               	ldr	d1, [x22, x0, lsl #3]
               	fadd	d2, d0, d1
               	fsub	d3, d0, d1
               	fmul	d4, d0, d1
               	fdiv	d1, d0, d1
               	fneg	d0, d0
               	ldr	d5, [x20, x0, lsl #3]
               	fcmp	d5, d2
               	b.ne	<addr>
               	mov	x7, #0x1                // =1
               	ldr	d2, [x2, x0, lsl #3]
               	fcmp	d2, d3
               	b.ne	<addr>
               	mov	x7, #0x2                // =2
               	ldr	d2, [x3, x0, lsl #3]
               	fcmp	d2, d4
               	b.ne	<addr>
               	mov	x7, #0x3                // =3
               	ldr	d2, [x4, x0, lsl #3]
               	fcmp	d2, d1
               	b.ne	<addr>
               	mov	x7, #0x4                // =4
               	ldr	d1, [x5, x0, lsl #3]
               	fcmp	d1, d0
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0x100]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x110
               	ret
               	mov	x1, x7
               	add	x0, x1, #0xb1
               	ldp	x29, x30, [sp, #0x100]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x110
               	ret
               	mov	x1, x7
               	b	<addr>
               	mov	x1, x7
               	b	<addr>
               	mov	x1, x7
               	b	<addr>

<ops_f64x8>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x40
               	mov	x3, sp
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x3]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x3, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x3, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x3, #0x30]
               	ldp	q0, q1, [x2]
               	ldp	q2, q3, [x2, #0x20]
               	ldr	q4, [x1]
               	fadd	v4.2d, v4.2d, v0.2d
               	ldr	q5, [x1, #0x10]
               	fadd	v5.2d, v5.2d, v1.2d
               	ldr	q6, [x1, #0x20]
               	fadd	v6.2d, v6.2d, v2.2d
               	ldr	q7, [x1, #0x30]
               	fadd	v7.2d, v7.2d, v3.2d
               	stp	q4, q5, [x0]
               	stp	q6, q7, [x0, #0x20]
               	ldr	q4, [sp]
               	fsub	v4.2d, v4.2d, v0.2d
               	ldr	q5, [sp, #0x10]
               	fsub	v5.2d, v5.2d, v1.2d
               	ldr	q6, [sp, #0x20]
               	fsub	v6.2d, v6.2d, v2.2d
               	ldr	q7, [sp, #0x30]
               	fsub	v7.2d, v7.2d, v3.2d
               	stp	q4, q5, [x0, #0x40]
               	stp	q6, q7, [x0, #0x60]
               	ldr	q4, [sp]
               	fmul	v4.2d, v4.2d, v0.2d
               	ldr	q5, [sp, #0x10]
               	fmul	v5.2d, v5.2d, v1.2d
               	ldr	q6, [sp, #0x20]
               	fmul	v6.2d, v6.2d, v2.2d
               	ldr	q7, [sp, #0x30]
               	fmul	v7.2d, v7.2d, v3.2d
               	stp	q4, q5, [x0, #0x80]
               	stp	q6, q7, [x0, #0xa0]
               	ldr	q4, [sp]
               	fdiv	v0.2d, v4.2d, v0.2d
               	ldr	q4, [sp, #0x10]
               	fdiv	v1.2d, v4.2d, v1.2d
               	ldr	q4, [sp, #0x20]
               	fdiv	v2.2d, v4.2d, v2.2d
               	ldr	q4, [sp, #0x30]
               	fdiv	v3.2d, v4.2d, v3.2d
               	stp	q0, q1, [x0, #0xc0]
               	stp	q2, q3, [x0, #0xe0]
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
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret

<check_f64x8>:
               	stp	x20, x21, [sp, #-0x1f0]!
               	str	x22, [sp, #0x10]
               	stp	x29, x30, [sp, #0x1e0]
               	add	x29, sp, #0x1e0
               	add	x21, sp, #0x20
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
               	str	d1, [sp, #0x20]
               	add	x22, sp, #0x60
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
               	scvtf	d2, x3
               	fmov	d1, #4.00000000
               	fdiv	d2, d2, d1
               	str	d2, [sp, #0x60]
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
               	str	d2, [sp, #0x28]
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
               	scvtf	d2, x3
               	fdiv	d2, d2, d1
               	str	d2, [sp, #0x68]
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
               	scvtf	d2, x3
               	fdiv	d2, d2, d1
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
               	fdiv	d2, d2, d0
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
               	scvtf	d2, x3
               	fdiv	d2, d2, d1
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
               	fdiv	d2, d2, d0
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
               	scvtf	d2, x3
               	fdiv	d2, d2, d1
               	str	d2, [sp, #0x80]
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
               	str	d2, [sp, #0x48]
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
               	scvtf	d2, x3
               	fdiv	d2, d2, d1
               	str	d2, [sp, #0x88]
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
               	umulh	x4, x3, x2
               	mov	x5, #0x3e8              // =1000
               	msub	x3, x4, x5, x3
               	add	x3, x3, #0x1
               	scvtf	d2, x3
               	fdiv	d2, d2, d1
               	str	d2, [sp, #0x90]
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
               	scvtf	d2, x1
               	fdiv	d0, d2, d0
               	str	d0, [sp, #0x58]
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
               	scvtf	d0, x0
               	fdiv	d0, d0, d1
               	str	d0, [sp, #0x98]
               	add	x20, sp, #0xa0
               	mov	x0, x20
               	mov	x2, x22
               	mov	x1, x21
               	bl	<addr>
               	mov	x1, #0x0                // =0
               	add	x2, x20, #0x40
               	add	x3, x20, #0x80
               	add	x4, x20, #0xc0
               	add	x5, x20, #0x100
               	mov	x0, x1
               	ldr	d0, [x21, x0, lsl #3]
               	ldr	d1, [x22, x0, lsl #3]
               	fadd	d2, d0, d1
               	fsub	d3, d0, d1
               	fmul	d4, d0, d1
               	fdiv	d1, d0, d1
               	fneg	d0, d0
               	ldr	d5, [x20, x0, lsl #3]
               	fcmp	d5, d2
               	b.ne	<addr>
               	mov	x7, #0x1                // =1
               	ldr	d2, [x2, x0, lsl #3]
               	fcmp	d2, d3
               	b.ne	<addr>
               	mov	x7, #0x2                // =2
               	ldr	d2, [x3, x0, lsl #3]
               	fcmp	d2, d4
               	b.ne	<addr>
               	mov	x7, #0x3                // =3
               	ldr	d2, [x4, x0, lsl #3]
               	fcmp	d2, d1
               	b.ne	<addr>
               	mov	x7, #0x4                // =4
               	ldr	d1, [x5, x0, lsl #3]
               	fcmp	d1, d0
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0x1e0]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x1f0
               	ret
               	mov	x1, x7
               	add	x0, x1, #0xc1
               	ldp	x29, x30, [sp, #0x1e0]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x1f0
               	ret
               	mov	x1, x7
               	b	<addr>
               	mov	x1, x7
               	b	<addr>
               	mov	x1, x7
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
