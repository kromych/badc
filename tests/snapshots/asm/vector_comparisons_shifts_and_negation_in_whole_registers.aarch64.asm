
vector_comparisons_shifts_and_negation_in_whole_registers.aarch64:	file format elf64-littleaarch64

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

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x110
               	mov	x2, sp
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	add	x3, sp, #0x10
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x3]
               	ldr	q1, [x0]
               	ldr	q0, [sp]
               	cmgt	v1.16b, v1.16b, v0.16b
               	add	x4, sp, #0x20
               	str	q1, [sp, #0x20]
               	ldr	q1, [sp, #0x10]
               	cmge	v2.16b, v1.16b, v0.16b
               	add	x5, sp, #0x30
               	str	q2, [sp, #0x30]
               	cmgt	v2.16b, v0.16b, v1.16b
               	add	x6, sp, #0x40
               	str	q2, [sp, #0x40]
               	cmge	v0.16b, v0.16b, v1.16b
               	add	x7, sp, #0x50
               	str	q0, [sp, #0x50]
               	ldr	q0, [sp]
               	cmeq	v0.16b, v0.16b, v1.16b
               	add	x8, sp, #0x60
               	str	q0, [sp, #0x60]
               	mov	x1, #0x0                // =0
               	add	x9, sp, #0x10
               	mov	x10, sp
               	mov	x0, x1
               	ldrsb	x11, [x4, x0]
               	ldrsb	x12, [x3, x0]
               	ldrsb	x13, [x2, x0]
               	cmp	w13, w12
               	mov	x16, #-0x1              // =-1
               	csel	x12, x16, x1, lt
               	cmp	w11, w12
               	b.ne	<addr>
               	ldrsb	x11, [x5, x0]
               	ldrsb	x12, [x3, x0]
               	ldrsb	x13, [x2, x0]
               	cmp	w13, w12
               	mov	x16, #-0x1              // =-1
               	csel	x12, x16, x1, le
               	cmp	w11, w12
               	b.ne	<addr>
               	ldrsb	x11, [x6, x0]
               	ldrsb	x12, [x3, x0]
               	ldrsb	x13, [x2, x0]
               	cmp	w13, w12
               	mov	x16, #-0x1              // =-1
               	csel	x12, x16, x1, gt
               	cmp	w11, w12
               	b.ne	<addr>
               	ldrsb	x11, [x7, x0]
               	ldrsb	x12, [x3, x0]
               	ldrsb	x13, [x2, x0]
               	cmp	w13, w12
               	mov	x16, #-0x1              // =-1
               	csel	x12, x16, x1, ge
               	cmp	w11, w12
               	b.ne	<addr>
               	ldrsb	x11, [x8, x0]
               	ldrsb	x12, [x9, x0]
               	ldrsb	x13, [x10, x0]
               	cmp	w13, w12
               	mov	x16, #-0x1              // =-1
               	csel	x12, x16, xzr, eq
               	cmp	w11, w12
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x0, sp
               	add	x2, sp, #0x70
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	add	x0, sp, #0x10
               	add	x3, sp, #0x80
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x3]
               	ldr	q1, [sp, #0x10]
               	ldr	q0, [sp, #0x70]
               	cmhi	v1.16b, v1.16b, v0.16b
               	add	x4, sp, #0x20
               	str	q1, [sp, #0x20]
               	ldr	q1, [sp, #0x80]
               	cmhs	v2.16b, v1.16b, v0.16b
               	add	x5, sp, #0x30
               	str	q2, [sp, #0x30]
               	cmhi	v2.16b, v0.16b, v1.16b
               	add	x6, sp, #0x40
               	str	q2, [sp, #0x40]
               	cmhs	v0.16b, v0.16b, v1.16b
               	add	x7, sp, #0x50
               	str	q0, [sp, #0x50]
               	ldr	q0, [sp, #0x70]
               	cmeq	v0.16b, v0.16b, v1.16b
               	add	x8, sp, #0x60
               	str	q0, [sp, #0x60]
               	mov	x1, #0x0                // =0
               	add	x9, sp, #0x80
               	add	x10, sp, #0x70
               	mov	x0, x1
               	ldrsb	x11, [x4, x0]
               	ldrb	w12, [x3, x0]
               	ldrb	w13, [x2, x0]
               	cmp	w13, w12
               	mov	x16, #-0x1              // =-1
               	csel	x12, x16, x1, lt
               	cmp	w11, w12
               	b.ne	<addr>
               	ldrsb	x11, [x5, x0]
               	ldrb	w12, [x3, x0]
               	ldrb	w13, [x2, x0]
               	cmp	w13, w12
               	mov	x16, #-0x1              // =-1
               	csel	x12, x16, x1, le
               	cmp	w11, w12
               	b.ne	<addr>
               	ldrsb	x11, [x6, x0]
               	ldrb	w12, [x3, x0]
               	ldrb	w13, [x2, x0]
               	cmp	w13, w12
               	mov	x16, #-0x1              // =-1
               	csel	x12, x16, x1, gt
               	cmp	w11, w12
               	b.ne	<addr>
               	ldrsb	x11, [x7, x0]
               	ldrb	w12, [x3, x0]
               	ldrb	w13, [x2, x0]
               	cmp	w13, w12
               	mov	x16, #-0x1              // =-1
               	csel	x12, x16, x1, ge
               	cmp	w11, w12
               	b.ne	<addr>
               	ldrsb	x11, [x8, x0]
               	ldrb	w12, [x9, x0]
               	ldrb	w13, [x10, x0]
               	cmp	w13, w12
               	mov	x16, #-0x1              // =-1
               	csel	x12, x16, xzr, eq
               	cmp	w11, w12
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x2, sp, #0xc8
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	x16, [x0]
               	str	x16, [x2]
               	add	x3, sp, #0xd0
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	x16, [x0]
               	str	x16, [x3]
               	ldr	d1, [x0]
               	ldr	d0, [sp, #0xc8]
               	cmgt	v1.4h, v1.4h, v0.4h
               	add	x4, sp, #0xe8
               	str	d1, [sp, #0xe8]
               	ldr	d1, [sp, #0xd0]
               	cmge	v2.4h, v1.4h, v0.4h
               	add	x5, sp, #0xf0
               	str	d2, [sp, #0xf0]
               	cmgt	v2.4h, v0.4h, v1.4h
               	add	x6, sp, #0xf8
               	str	d2, [sp, #0xf8]
               	cmge	v0.4h, v0.4h, v1.4h
               	add	x7, sp, #0x100
               	str	d0, [sp, #0x100]
               	ldr	d0, [sp, #0xc8]
               	cmeq	v0.4h, v0.4h, v1.4h
               	add	x8, sp, #0x108
               	str	d0, [sp, #0x108]
               	mov	x1, #0x0                // =0
               	add	x9, sp, #0xc8
               	add	x10, sp, #0xd0
               	mov	x0, x1
               	ldrsh	x11, [x4, x0, lsl #1]
               	ldrsh	x12, [x3, x0, lsl #1]
               	ldrsh	x13, [x2, x0, lsl #1]
               	cmp	w13, w12
               	mov	x16, #-0x1              // =-1
               	csel	x12, x16, x1, lt
               	cmp	w11, w12
               	b.ne	<addr>
               	ldrsh	x11, [x5, x0, lsl #1]
               	ldrsh	x12, [x3, x0, lsl #1]
               	ldrsh	x13, [x2, x0, lsl #1]
               	cmp	w13, w12
               	mov	x16, #-0x1              // =-1
               	csel	x12, x16, x1, le
               	cmp	w11, w12
               	b.ne	<addr>
               	ldrsh	x11, [x6, x0, lsl #1]
               	ldrsh	x12, [x3, x0, lsl #1]
               	ldrsh	x13, [x2, x0, lsl #1]
               	cmp	w13, w12
               	mov	x16, #-0x1              // =-1
               	csel	x12, x16, x1, gt
               	cmp	w11, w12
               	b.ne	<addr>
               	ldrsh	x11, [x7, x0, lsl #1]
               	ldrsh	x12, [x3, x0, lsl #1]
               	ldrsh	x13, [x2, x0, lsl #1]
               	cmp	w13, w12
               	mov	x16, #-0x1              // =-1
               	csel	x12, x16, x1, ge
               	cmp	w11, w12
               	b.ne	<addr>
               	ldrsh	x11, [x8, x0, lsl #1]
               	ldrsh	x12, [x10, x0, lsl #1]
               	ldrsh	x13, [x9, x0, lsl #1]
               	cmp	w13, w12
               	mov	x16, #-0x1              // =-1
               	csel	x12, x16, xzr, eq
               	cmp	w11, w12
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	add	x0, sp, #0xc8
               	add	x2, sp, #0xd8
               	ldr	x16, [x0]
               	str	x16, [x2]
               	add	x0, sp, #0xd0
               	add	x3, sp, #0xe0
               	ldr	x16, [x0]
               	str	x16, [x3]
               	ldr	d1, [sp, #0xd0]
               	ldr	d0, [sp, #0xd8]
               	cmhi	v1.4h, v1.4h, v0.4h
               	add	x4, sp, #0xe8
               	str	d1, [sp, #0xe8]
               	ldr	d1, [sp, #0xe0]
               	cmhs	v2.4h, v1.4h, v0.4h
               	add	x5, sp, #0xf0
               	str	d2, [sp, #0xf0]
               	cmhi	v2.4h, v0.4h, v1.4h
               	add	x6, sp, #0xf8
               	str	d2, [sp, #0xf8]
               	cmhs	v0.4h, v0.4h, v1.4h
               	add	x7, sp, #0x100
               	str	d0, [sp, #0x100]
               	ldr	d0, [sp, #0xd8]
               	cmeq	v0.4h, v0.4h, v1.4h
               	add	x8, sp, #0x108
               	str	d0, [sp, #0x108]
               	mov	x1, #0x0                // =0
               	add	x9, sp, #0xd8
               	add	x10, sp, #0xe0
               	mov	x0, x1
               	ldrsh	x11, [x4, x0, lsl #1]
               	ldrh	w12, [x3, x0, lsl #1]
               	ldrh	w13, [x2, x0, lsl #1]
               	cmp	w13, w12
               	mov	x16, #-0x1              // =-1
               	csel	x12, x16, x1, lt
               	cmp	w11, w12
               	b.ne	<addr>
               	ldrsh	x11, [x5, x0, lsl #1]
               	ldrh	w12, [x3, x0, lsl #1]
               	ldrh	w13, [x2, x0, lsl #1]
               	cmp	w13, w12
               	mov	x16, #-0x1              // =-1
               	csel	x12, x16, x1, le
               	cmp	w11, w12
               	b.ne	<addr>
               	ldrsh	x11, [x6, x0, lsl #1]
               	ldrh	w12, [x3, x0, lsl #1]
               	ldrh	w13, [x2, x0, lsl #1]
               	cmp	w13, w12
               	mov	x16, #-0x1              // =-1
               	csel	x12, x16, x1, gt
               	cmp	w11, w12
               	b.ne	<addr>
               	ldrsh	x11, [x7, x0, lsl #1]
               	ldrh	w12, [x3, x0, lsl #1]
               	ldrh	w13, [x2, x0, lsl #1]
               	cmp	w13, w12
               	mov	x16, #-0x1              // =-1
               	csel	x12, x16, x1, ge
               	cmp	w11, w12
               	b.ne	<addr>
               	ldrsh	x11, [x8, x0, lsl #1]
               	ldrh	w12, [x10, x0, lsl #1]
               	ldrh	w13, [x9, x0, lsl #1]
               	cmp	w13, w12
               	mov	x16, #-0x1              // =-1
               	csel	x12, x16, xzr, eq
               	cmp	w11, w12
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	add	x2, sp, #0x90
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	add	x3, sp, #0xa0
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x3]
               	ldr	q1, [x0]
               	ldr	q0, [sp, #0x90]
               	cmgt	v1.4s, v1.4s, v0.4s
               	add	x4, sp, #0x20
               	str	q1, [sp, #0x20]
               	ldr	q1, [sp, #0xa0]
               	cmge	v2.4s, v1.4s, v0.4s
               	add	x5, sp, #0x30
               	str	q2, [sp, #0x30]
               	cmgt	v2.4s, v0.4s, v1.4s
               	add	x6, sp, #0x40
               	str	q2, [sp, #0x40]
               	cmge	v0.4s, v0.4s, v1.4s
               	add	x7, sp, #0x50
               	str	q0, [sp, #0x50]
               	ldr	q0, [sp, #0x90]
               	cmeq	v0.4s, v0.4s, v1.4s
               	add	x8, sp, #0x60
               	str	q0, [sp, #0x60]
               	mov	x1, #0x0                // =0
               	add	x9, sp, #0xa0
               	add	x10, sp, #0x90
               	mov	x0, x1
               	ldrsw	x11, [x4, x0, lsl #2]
               	ldrsw	x12, [x3, x0, lsl #2]
               	ldrsw	x13, [x2, x0, lsl #2]
               	cmp	w13, w12
               	mov	x16, #-0x1              // =-1
               	csel	x12, x16, x1, lt
               	cmp	w11, w12
               	b.ne	<addr>
               	ldrsw	x11, [x5, x0, lsl #2]
               	ldrsw	x12, [x3, x0, lsl #2]
               	ldrsw	x13, [x2, x0, lsl #2]
               	cmp	w13, w12
               	mov	x16, #-0x1              // =-1
               	csel	x12, x16, x1, le
               	cmp	w11, w12
               	b.ne	<addr>
               	ldrsw	x11, [x6, x0, lsl #2]
               	ldrsw	x12, [x3, x0, lsl #2]
               	ldrsw	x13, [x2, x0, lsl #2]
               	cmp	w13, w12
               	mov	x16, #-0x1              // =-1
               	csel	x12, x16, x1, gt
               	cmp	w11, w12
               	b.ne	<addr>
               	ldrsw	x11, [x7, x0, lsl #2]
               	ldrsw	x12, [x3, x0, lsl #2]
               	ldrsw	x13, [x2, x0, lsl #2]
               	cmp	w13, w12
               	mov	x16, #-0x1              // =-1
               	csel	x12, x16, x1, ge
               	cmp	w11, w12
               	b.ne	<addr>
               	ldrsw	x11, [x8, x0, lsl #2]
               	ldrsw	x12, [x9, x0, lsl #2]
               	ldrsw	x13, [x10, x0, lsl #2]
               	cmp	w13, w12
               	mov	x16, #-0x1              // =-1
               	csel	x12, x16, xzr, eq
               	cmp	w11, w12
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	add	x0, sp, #0x90
               	add	x2, sp, #0x10
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	add	x0, sp, #0xa0
               	add	x3, sp, #0x80
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x3]
               	ldr	q1, [sp, #0xa0]
               	ldr	q0, [sp, #0x10]
               	cmhi	v1.4s, v1.4s, v0.4s
               	add	x4, sp, #0x20
               	str	q1, [sp, #0x20]
               	ldr	q1, [sp, #0x80]
               	cmhs	v2.4s, v1.4s, v0.4s
               	add	x5, sp, #0x30
               	str	q2, [sp, #0x30]
               	cmhi	v2.4s, v0.4s, v1.4s
               	add	x6, sp, #0x40
               	str	q2, [sp, #0x40]
               	cmhs	v0.4s, v0.4s, v1.4s
               	add	x7, sp, #0x50
               	str	q0, [sp, #0x50]
               	ldr	q0, [sp, #0x10]
               	cmeq	v0.4s, v0.4s, v1.4s
               	add	x8, sp, #0x60
               	str	q0, [sp, #0x60]
               	mov	x1, #0x0                // =0
               	add	x9, sp, #0x80
               	add	x10, sp, #0x10
               	mov	x0, x1
               	ldrsw	x11, [x4, x0, lsl #2]
               	ldr	w12, [x3, x0, lsl #2]
               	ldr	w13, [x2, x0, lsl #2]
               	cmp	w13, w12
               	mov	x16, #-0x1              // =-1
               	csel	x12, x16, x1, lo
               	cmp	w11, w12
               	b.ne	<addr>
               	ldrsw	x11, [x5, x0, lsl #2]
               	ldr	w12, [x3, x0, lsl #2]
               	ldr	w13, [x2, x0, lsl #2]
               	cmp	w13, w12
               	mov	x16, #-0x1              // =-1
               	csel	x12, x16, x1, ls
               	cmp	w11, w12
               	b.ne	<addr>
               	ldrsw	x11, [x6, x0, lsl #2]
               	ldr	w12, [x3, x0, lsl #2]
               	ldr	w13, [x2, x0, lsl #2]
               	cmp	w13, w12
               	mov	x16, #-0x1              // =-1
               	csel	x12, x16, x1, hi
               	cmp	w11, w12
               	b.ne	<addr>
               	ldrsw	x11, [x7, x0, lsl #2]
               	ldr	w12, [x3, x0, lsl #2]
               	ldr	w13, [x2, x0, lsl #2]
               	cmp	w13, w12
               	mov	x16, #-0x1              // =-1
               	csel	x12, x16, x1, hs
               	cmp	w11, w12
               	b.ne	<addr>
               	ldrsw	x11, [x8, x0, lsl #2]
               	ldr	w12, [x9, x0, lsl #2]
               	ldr	w13, [x10, x0, lsl #2]
               	cmp	w13, w12
               	mov	x16, #-0x1              // =-1
               	csel	x12, x16, xzr, eq
               	cmp	w11, w12
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	add	x2, sp, #0xb0
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	add	x3, sp, #0xa0
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x3]
               	ldr	q1, [x0]
               	ldr	q0, [sp, #0xb0]
               	cmgt	v1.2d, v1.2d, v0.2d
               	add	x4, sp, #0x20
               	str	q1, [sp, #0x20]
               	ldr	q1, [sp, #0xa0]
               	cmge	v2.2d, v1.2d, v0.2d
               	add	x5, sp, #0x30
               	str	q2, [sp, #0x30]
               	cmgt	v2.2d, v0.2d, v1.2d
               	add	x6, sp, #0x40
               	str	q2, [sp, #0x40]
               	cmge	v0.2d, v0.2d, v1.2d
               	add	x7, sp, #0x50
               	str	q0, [sp, #0x50]
               	ldr	q0, [sp, #0xb0]
               	cmeq	v0.2d, v0.2d, v1.2d
               	add	x8, sp, #0x60
               	str	q0, [sp, #0x60]
               	mov	x1, #0x0                // =0
               	add	x9, sp, #0xa0
               	add	x10, sp, #0xb0
               	mov	x0, x1
               	ldr	x11, [x4, x0, lsl #3]
               	ldr	x12, [x3, x0, lsl #3]
               	ldr	x13, [x2, x0, lsl #3]
               	cmp	x13, x12
               	mov	x16, #-0x1              // =-1
               	csel	x12, x16, x1, lt
               	cmp	x11, x12
               	b.ne	<addr>
               	ldr	x11, [x5, x0, lsl #3]
               	ldr	x12, [x3, x0, lsl #3]
               	ldr	x13, [x2, x0, lsl #3]
               	cmp	x13, x12
               	mov	x16, #-0x1              // =-1
               	csel	x12, x16, x1, le
               	cmp	x11, x12
               	b.ne	<addr>
               	ldr	x11, [x6, x0, lsl #3]
               	ldr	x12, [x3, x0, lsl #3]
               	ldr	x13, [x2, x0, lsl #3]
               	cmp	x13, x12
               	mov	x16, #-0x1              // =-1
               	csel	x12, x16, x1, gt
               	cmp	x11, x12
               	b.ne	<addr>
               	ldr	x11, [x7, x0, lsl #3]
               	ldr	x12, [x3, x0, lsl #3]
               	ldr	x13, [x2, x0, lsl #3]
               	cmp	x13, x12
               	mov	x16, #-0x1              // =-1
               	csel	x12, x16, x1, ge
               	cmp	x11, x12
               	b.ne	<addr>
               	ldr	x11, [x8, x0, lsl #3]
               	ldr	x12, [x9, x0, lsl #3]
               	ldr	x13, [x10, x0, lsl #3]
               	cmp	x13, x12
               	mov	x16, #-0x1              // =-1
               	csel	x12, x16, xzr, eq
               	cmp	x11, x12
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	add	x0, sp, #0xb0
               	add	x2, sp, #0x10
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	add	x0, sp, #0xa0
               	add	x3, sp, #0x80
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x3]
               	ldr	q1, [sp, #0xa0]
               	ldr	q0, [sp, #0x10]
               	cmhi	v1.2d, v1.2d, v0.2d
               	add	x4, sp, #0x20
               	str	q1, [sp, #0x20]
               	ldr	q1, [sp, #0x80]
               	cmhs	v2.2d, v1.2d, v0.2d
               	add	x5, sp, #0x30
               	str	q2, [sp, #0x30]
               	cmhi	v2.2d, v0.2d, v1.2d
               	add	x6, sp, #0x40
               	str	q2, [sp, #0x40]
               	cmhs	v0.2d, v0.2d, v1.2d
               	add	x7, sp, #0x50
               	str	q0, [sp, #0x50]
               	ldr	q0, [sp, #0x10]
               	cmeq	v0.2d, v0.2d, v1.2d
               	add	x8, sp, #0x60
               	str	q0, [sp, #0x60]
               	mov	x1, #0x0                // =0
               	add	x9, sp, #0x80
               	add	x10, sp, #0x10
               	mov	x0, x1
               	ldr	x11, [x4, x0, lsl #3]
               	ldr	x12, [x3, x0, lsl #3]
               	ldr	x13, [x2, x0, lsl #3]
               	cmp	x13, x12
               	mov	x16, #-0x1              // =-1
               	csel	x12, x16, x1, lo
               	cmp	x11, x12
               	b.ne	<addr>
               	ldr	x11, [x5, x0, lsl #3]
               	ldr	x12, [x3, x0, lsl #3]
               	ldr	x13, [x2, x0, lsl #3]
               	cmp	x13, x12
               	mov	x16, #-0x1              // =-1
               	csel	x12, x16, x1, ls
               	cmp	x11, x12
               	b.ne	<addr>
               	ldr	x11, [x6, x0, lsl #3]
               	ldr	x12, [x3, x0, lsl #3]
               	ldr	x13, [x2, x0, lsl #3]
               	cmp	x13, x12
               	mov	x16, #-0x1              // =-1
               	csel	x12, x16, x1, hi
               	cmp	x11, x12
               	b.ne	<addr>
               	ldr	x11, [x7, x0, lsl #3]
               	ldr	x12, [x3, x0, lsl #3]
               	ldr	x13, [x2, x0, lsl #3]
               	cmp	x13, x12
               	mov	x16, #-0x1              // =-1
               	csel	x12, x16, x1, hs
               	cmp	x11, x12
               	b.ne	<addr>
               	ldr	x11, [x8, x0, lsl #3]
               	ldr	x12, [x9, x0, lsl #3]
               	ldr	x13, [x10, x0, lsl #3]
               	cmp	x13, x12
               	mov	x16, #-0x1              // =-1
               	csel	x12, x16, xzr, eq
               	cmp	x11, x12
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	mov	x2, sp
               	ldr	q0, [sp]
               	shl	v1.16b, v0.16b, #0x3
               	add	x3, sp, #0x40
               	str	q1, [sp, #0x40]
               	sshr	v0.16b, v0.16b, #0x2
               	add	x4, sp, #0x50
               	str	q0, [sp, #0x50]
               	add	x5, sp, #0x70
               	ldr	q0, [sp, #0x70]
               	ushr	v0.16b, v0.16b, #0x3
               	add	x6, sp, #0x60
               	str	q0, [sp, #0x60]
               	add	x7, sp, #0xc8
               	ldr	d0, [sp, #0xc8]
               	shl	v1.4h, v0.4h, #0x5
               	add	x8, sp, #0x100
               	str	d1, [sp, #0x100]
               	sshr	v0.4h, v0.4h, #0xf
               	add	x9, sp, #0x108
               	str	d0, [sp, #0x108]
               	mov	x0, #0x0                // =0
               	ldrsb	x10, [x3, x0]
               	ldrsb	x1, [x2, x0]
               	lsl	x11, x1, #3
               	sxtb	x11, w11
               	cmp	w10, w11
               	b.ne	<addr>
               	ldrsb	x10, [x4, x0]
               	asr	x1, x1, #2
               	cmp	w10, w1
               	b.ne	<addr>
               	ldrb	w1, [x6, x0]
               	ldrb	w10, [x5, x0]
               	eor	x1, x1, x10, lsr #3
               	cbnz	w1, <addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	ldrsh	x2, [x8, x0, lsl #1]
               	ldrsh	x1, [x7, x0, lsl #1]
               	lsl	x3, x1, #5
               	sxth	x3, w3
               	cmp	w2, w3
               	b.ne	<addr>
               	ldrsh	x2, [x9, x0, lsl #1]
               	asr	x1, x1, #15
               	cmp	w2, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	add	x2, sp, #0x90
               	ldr	q0, [sp, #0x90]
               	neg	v1.4s, v0.4s
               	add	x3, sp, #0x40
               	str	q1, [sp, #0x40]
               	mvn	v0.16b, v0.16b
               	add	x4, sp, #0x50
               	str	q0, [sp, #0x50]
               	ldr	q0, [sp, #0xb0]
               	neg	v0.2d, v0.2d
               	ldr	q1, [sp, #0x70]
               	mvn	v1.16b, v1.16b
               	str	q1, [sp, #0x60]
               	mov	x0, #0x0                // =0
               	ldrsw	x5, [x3, x0, lsl #2]
               	ldrsw	x1, [x2, x0, lsl #2]
               	neg	x6, x1
               	cmp	w5, w6
               	b.ne	<addr>
               	ldrsw	x5, [x4, x0, lsl #2]
               	mvn	x1, x1
               	cmp	w5, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	mov	x0, v0.d[0]
               	cmp	x0, #0x1
               	b.ne	<addr>
               	mov	x0, v0.d[1]
               	cmn	x0, #0x5
               	b.eq	<addr>
               	mov	x0, #0xc                // =12
               	add	sp, sp, #0x110
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w0, [sp, #0x60]
               	cmp	w0, #0x7f
               	b.eq	<addr>
               	mov	x0, #0xd                // =13
               	add	sp, sp, #0x110
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w0, [sp, #0x61]
               	cbnz	w0, <addr>
               	ldrb	w0, [sp, #0x62]
               	cmp	w0, #0xff
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x63]
               	cmp	w0, #0xfe
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x64]
               	cmp	w0, #0x80
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x65]
               	cmp	w0, #0xfa
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x66]
               	cmp	w0, #0x4
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x67]
               	cmp	w0, #0xfc
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x68]
               	cmp	w0, #0xfc
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x69]
               	cmp	w0, #0xf6
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x6a]
               	cmp	w0, #0x8
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x6b]
               	cmp	w0, #0x9b
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x6c]
               	cmp	w0, #0x63
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x6d]
               	cmp	w0, #0xff
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x6e]
               	cmp	w0, #0xf8
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x6f]
               	cmp	w0, #0xf7
               	b.ne	<addr>
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x110
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0xb                // =11
               	add	sp, sp, #0x110
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0xa                // =10
               	add	sp, sp, #0x110
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x9                // =9
               	add	sp, sp, #0x110
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x8                // =8
               	add	sp, sp, #0x110
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x7                // =7
               	add	sp, sp, #0x110
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x6                // =6
               	add	sp, sp, #0x110
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0x110
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0x110
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x110
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x110
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x110
               	ldp	x29, x30, [sp], #0x10
               	ret
