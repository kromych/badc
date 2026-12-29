
perf_loop_shapes.aarch64:	file format elf64-littleaarch64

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

<count_zero>:
               	mov	x3, x0
               	sxtw	x1, w1
               	mov	x0, #0x0                // =0
               	cmp	w1, #0x20
               	b.lt	<addr>
               	and	x0, x1, #0xfffffffffffffff0
               	mov	x2, #0x0                // =0
               	movi	v1.2d, #0000000000000000
               	movi	v2.16b, #0x1
               	movi	v0.2d, #0000000000000000
               	ldr	q3, [x3, x2]
               	cmeq	v3.16b, v3.16b, v1.16b
               	and	v3.16b, v3.16b, v2.16b
               	uaddlp	v3.8h, v3.16b
               	uaddlp	v3.4s, v3.8h
               	uadalp	v0.2d, v3.4s
               	add	x2, x2, #0x10
               	cmp	x2, x0
               	b.ne	<addr>
               	ext	v1.16b, v0.16b, v0.16b, #0x8
               	add	v0.2d, v0.2d, v1.2d
               	mov	x2, v0.d[0]
               	cmp	w0, w1
               	b.ge	<addr>
               	ldrb	w5, [x3, x0]
               	cmp	w5, #0x0
               	cinc	x2, x2, eq
               	add	x0, x0, #0x1
               	cmp	w0, w1
               	b.lt	<addr>
               	mov	x0, x2
               	ret
               	mov	x2, x0
               	b	<addr>

<partition>:
               	mov	x1, #0x0                // =0
               	mov	x2, #0x8                // =8
               	cmp	w1, w2
               	b.gt	<addr>
               	ldrsw	x3, [x0, w1, sxtw #2]
               	cmp	w3, #0x4
               	b.ge	<addr>
               	add	x1, x1, #0x1
               	ldrsw	x3, [x0, w1, sxtw #2]
               	cmp	w3, #0x4
               	b.lt	<addr>
               	ldrsw	x3, [x0, w2, sxtw #2]
               	cmp	w3, #0x4
               	b.le	<addr>
               	sub	x2, x2, #0x1
               	ldrsw	x3, [x0, w2, sxtw #2]
               	cmp	w3, #0x4
               	b.gt	<addr>
               	cmp	w1, w2
               	b.gt	<addr>
               	ldrsw	x4, [x0, w1, sxtw #2]
               	str	w3, [x0, w1, sxtw #2]
               	str	w4, [x0, w2, sxtw #2]
               	add	x1, x1, #0x1
               	sub	x2, x2, #0x1
               	cmp	w1, w2
               	b.le	<addr>
               	ret

<digit_power_sums>:
               	mov	x3, #0x0                // =0
               	mov	x5, #0xa                // =10
               	mov	x6, #0x999a             // =39322
               	movk	x6, #0x1999, lsl #16
               	adrp	x7, <page>
               	add	x7, x7, <lo12>
               	mov	x9, x3
               	b	<addr>
               	add	x3, x3, #0x1
               	cmp	w3, #0xfa0
               	b.ge	<addr>
               	mov	x2, #0x0                // =0
               	mov	x0, x3
               	cmp	w0, #0x0
               	b.le	<addr>
               	mul	x4, x0, x6
               	lsr	x4, x4, #32
               	msub	x8, x4, x5, x0
               	ldrsw	x8, [x7, x8, lsl #2]
               	add	x2, x2, x8
               	cmp	w2, w3
               	b.gt	<addr>
               	mov	x0, x4
               	cmp	w0, #0x0
               	b.gt	<addr>
               	cmp	w2, w3
               	b.ne	<addr>
               	add	x9, x9, #0x1
               	ldr	x0, [x1]
               	add	x0, x0, x3
               	str	x0, [x1]
               	b	<addr>
               	mov	x0, x9
               	ret

<sieve>:
               	mov	x2, #0x2                // =2
               	b	<addr>
               	add	x2, x2, #0x1
               	mul	x1, x2, x2
               	cmp	x1, #0x3e8
               	b.ge	<addr>
               	ldrb	w3, [x0, x2]
               	cbnz	w3, <addr>
               	cmp	w1, #0x3e8
               	b.ge	<addr>
               	mov	x3, #0x1                // =1
               	strb	w3, [x0, x1]
               	add	x1, x1, x2
               	cmp	w1, #0x3e8
               	b.lt	<addr>
               	b	<addr>
               	add	x0, x0, #0x2
               	mov	x1, #0x3e6              // =998
               	b	<addr>

<square_at>:
               	sxtw	x1, w1
               	ldrsw	x0, [x0, w1, sxtw #2]
               	mul	x0, x0, x0
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x40
               	add	x0, sp, #0x8
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldr	x16, [x1]
               	str	x16, [x0]
               	mov	x1, #0x0                // =0
               	bl	<addr>
               	cbz	x0, <addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, sp, #0x8
               	mov	x1, #0x8                // =8
               	bl	<addr>
               	cmp	x0, #0x5
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, sp, #0x18
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldr	w16, [x1, #0x20]
               	str	w16, [x0, #0x20]
               	mov	x1, #0x0                // =0
               	mov	x2, #0x8                // =8
               	mov	x3, #0x4                // =4
               	bl	<addr>
               	mov	x0, #0x0                // =0
               	add	x1, sp, #0x18
               	ldrsw	x2, [sp, #0x18]
               	cmp	w2, #0x4
               	b.gt	<addr>
               	mov	x0, #0x1                // =1
               	ldrsw	x2, [sp, #0x1c]
               	cmp	w2, #0x4
               	b.gt	<addr>
               	mov	x0, #0x2                // =2
               	ldrsw	x2, [sp, #0x20]
               	cmp	w2, #0x4
               	b.gt	<addr>
               	mov	x0, #0x3                // =3
               	ldrsw	x2, [sp, #0x24]
               	cmp	w2, #0x4
               	b.gt	<addr>
               	mov	x0, #0x4                // =4
               	ldrsw	x2, [sp, #0x28]
               	cmp	w2, #0x4
               	b.gt	<addr>
               	mov	x0, #0x5                // =5
               	ldrsw	x2, [sp, #0x2c]
               	cmp	w2, #0x4
               	b.gt	<addr>
               	mov	x0, #0x6                // =6
               	ldrsw	x2, [sp, #0x30]
               	cmp	w2, #0x4
               	b.gt	<addr>
               	mov	x0, #0x7                // =7
               	ldrsw	x2, [sp, #0x34]
               	cmp	w2, #0x4
               	b.gt	<addr>
               	mov	x0, #0x8                // =8
               	ldrsw	x2, [sp, #0x38]
               	cmp	w2, #0x4
               	b.gt	<addr>
               	mov	x0, #0x9                // =9
               	b	<addr>
               	ldrsw	x2, [x1, x0, lsl #2]
               	cmp	w2, #0x4
               	b.lt	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x9
               	b.lt	<addr>
               	str	xzr, [sp, #0x10]
               	mov	x0, #0xfa0              // =4000
               	add	x1, sp, #0x10
               	bl	<addr>
               	cmp	x0, #0x3
               	b.ne	<addr>
               	ldr	x0, [sp, #0x10]
               	cmp	x0, #0xd6c
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x3e8              // =1000
               	bl	<addr>
               	cmp	x0, #0xa8
               	b.eq	<addr>
               	mov	x0, #0x8                // =8
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, sp, #0x18
               	mov	x1, #0x0                // =0
               	bl	<addr>
               	ldrsw	x1, [sp, #0x18]
               	mul	x1, x1, x1
               	cmp	x0, x1
               	b.ne	<addr>
               	add	x0, sp, #0x18
               	mov	x1, #0x8                // =8
               	bl	<addr>
               	ldrsw	x1, [sp, #0x38]
               	mul	x1, x1, x1
               	cmp	x0, x1
               	b.eq	<addr>
               	mov	x0, #0xd                // =13
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
