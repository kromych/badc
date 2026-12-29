
vector_comparisons_shifts_and_negation_in_whole_registers.aarch64:	file format elf64-littleaarch64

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
               	cmge	v2.16b, v0.16b, v1.16b
               	add	x7, sp, #0x50
               	str	q2, [sp, #0x50]
               	cmeq	v0.16b, v0.16b, v1.16b
               	add	x8, sp, #0x60
               	str	q0, [sp, #0x60]
               	mov	x1, #0x0                // =0
               	mov	x0, x1
               	ldrsb	x9, [x4, x0]
               	ldrsb	x10, [x3, x0]
               	ldrsb	x11, [x2, x0]
               	cmp	w11, w10
               	mov	x16, #-0x1              // =-1
               	csel	x10, x16, x1, lt
               	cmp	w9, w10
               	b.ne	<addr>
               	ldrsb	x9, [x5, x0]
               	ldrsb	x10, [x3, x0]
               	ldrsb	x11, [x2, x0]
               	cmp	w11, w10
               	mov	x16, #-0x1              // =-1
               	csel	x10, x16, x1, le
               	cmp	w9, w10
               	b.ne	<addr>
               	ldrsb	x9, [x6, x0]
               	ldrsb	x10, [x3, x0]
               	ldrsb	x11, [x2, x0]
               	cmp	w11, w10
               	mov	x16, #-0x1              // =-1
               	csel	x10, x16, x1, gt
               	cmp	w9, w10
               	b.ne	<addr>
               	ldrsb	x9, [x7, x0]
               	ldrsb	x10, [x3, x0]
               	ldrsb	x11, [x2, x0]
               	cmp	w11, w10
               	mov	x16, #-0x1              // =-1
               	csel	x10, x16, x1, ge
               	cmp	w9, w10
               	b.ne	<addr>
               	ldrsb	x9, [x8, x0]
               	ldrsb	x10, [x3, x0]
               	ldrsb	x11, [x2, x0]
               	cmp	w11, w10
               	mov	x16, #-0x1              // =-1
               	csel	x10, x16, x1, eq
               	cmp	w9, w10
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x0, sp
               	add	x2, sp, #0x70
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldr	q0, [sp]
               	add	x0, sp, #0x10
               	add	x3, sp, #0x80
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x3]
               	ldr	q1, [sp, #0x10]
               	cmhi	v2.16b, v1.16b, v0.16b
               	add	x4, sp, #0x20
               	str	q2, [sp, #0x20]
               	cmhs	v2.16b, v1.16b, v0.16b
               	add	x5, sp, #0x30
               	str	q2, [sp, #0x30]
               	cmhi	v2.16b, v0.16b, v1.16b
               	add	x6, sp, #0x40
               	str	q2, [sp, #0x40]
               	cmhs	v2.16b, v0.16b, v1.16b
               	add	x7, sp, #0x50
               	str	q2, [sp, #0x50]
               	cmeq	v1.16b, v0.16b, v1.16b
               	add	x8, sp, #0x60
               	str	q1, [sp, #0x60]
               	mov	x1, #0x0                // =0
               	mov	x0, x1
               	ldrsb	x9, [x4, x0]
               	ldrb	w10, [x3, x0]
               	ldrb	w11, [x2, x0]
               	cmp	w11, w10
               	mov	x16, #-0x1              // =-1
               	csel	x10, x16, x1, lt
               	cmp	w9, w10
               	b.ne	<addr>
               	ldrsb	x9, [x5, x0]
               	ldrb	w10, [x3, x0]
               	ldrb	w11, [x2, x0]
               	cmp	w11, w10
               	mov	x16, #-0x1              // =-1
               	csel	x10, x16, x1, le
               	cmp	w9, w10
               	b.ne	<addr>
               	ldrsb	x9, [x6, x0]
               	ldrb	w10, [x3, x0]
               	ldrb	w11, [x2, x0]
               	cmp	w11, w10
               	mov	x16, #-0x1              // =-1
               	csel	x10, x16, x1, gt
               	cmp	w9, w10
               	b.ne	<addr>
               	ldrsb	x9, [x7, x0]
               	ldrb	w10, [x3, x0]
               	ldrb	w11, [x2, x0]
               	cmp	w11, w10
               	mov	x16, #-0x1              // =-1
               	csel	x10, x16, x1, ge
               	cmp	w9, w10
               	b.ne	<addr>
               	ldrsb	x9, [x8, x0]
               	ldrb	w10, [x3, x0]
               	ldrb	w11, [x2, x0]
               	cmp	w11, w10
               	mov	x16, #-0x1              // =-1
               	csel	x10, x16, x1, eq
               	cmp	w9, w10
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
               	ldr	d2, [x0]
               	ldr	d1, [sp, #0xc8]
               	cmgt	v2.4h, v2.4h, v1.4h
               	add	x4, sp, #0xe8
               	str	d2, [sp, #0xe8]
               	ldr	d2, [sp, #0xd0]
               	cmge	v3.4h, v2.4h, v1.4h
               	add	x5, sp, #0xf0
               	str	d3, [sp, #0xf0]
               	cmgt	v3.4h, v1.4h, v2.4h
               	add	x6, sp, #0xf8
               	str	d3, [sp, #0xf8]
               	cmge	v3.4h, v1.4h, v2.4h
               	add	x7, sp, #0x100
               	str	d3, [sp, #0x100]
               	cmeq	v1.4h, v1.4h, v2.4h
               	add	x8, sp, #0x108
               	str	d1, [sp, #0x108]
               	mov	x1, #0x0                // =0
               	mov	x0, x1
               	ldrsh	x9, [x4, x0, lsl #1]
               	ldrsh	x10, [x3, x0, lsl #1]
               	ldrsh	x11, [x2, x0, lsl #1]
               	cmp	w11, w10
               	mov	x16, #-0x1              // =-1
               	csel	x10, x16, x1, lt
               	cmp	w9, w10
               	b.ne	<addr>
               	ldrsh	x9, [x5, x0, lsl #1]
               	ldrsh	x10, [x3, x0, lsl #1]
               	ldrsh	x11, [x2, x0, lsl #1]
               	cmp	w11, w10
               	mov	x16, #-0x1              // =-1
               	csel	x10, x16, x1, le
               	cmp	w9, w10
               	b.ne	<addr>
               	ldrsh	x9, [x6, x0, lsl #1]
               	ldrsh	x10, [x3, x0, lsl #1]
               	ldrsh	x11, [x2, x0, lsl #1]
               	cmp	w11, w10
               	mov	x16, #-0x1              // =-1
               	csel	x10, x16, x1, gt
               	cmp	w9, w10
               	b.ne	<addr>
               	ldrsh	x9, [x7, x0, lsl #1]
               	ldrsh	x10, [x3, x0, lsl #1]
               	ldrsh	x11, [x2, x0, lsl #1]
               	cmp	w11, w10
               	mov	x16, #-0x1              // =-1
               	csel	x10, x16, x1, ge
               	cmp	w9, w10
               	b.ne	<addr>
               	ldrsh	x9, [x8, x0, lsl #1]
               	ldrsh	x10, [x3, x0, lsl #1]
               	ldrsh	x11, [x2, x0, lsl #1]
               	cmp	w11, w10
               	mov	x16, #-0x1              // =-1
               	csel	x10, x16, x1, eq
               	cmp	w9, w10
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
               	ldp	d2, d1, [sp, #0xd0]
               	cmhi	v2.4h, v2.4h, v1.4h
               	add	x4, sp, #0xe8
               	str	d2, [sp, #0xe8]
               	ldr	d2, [sp, #0xe0]
               	cmhs	v3.4h, v2.4h, v1.4h
               	add	x5, sp, #0xf0
               	str	d3, [sp, #0xf0]
               	cmhi	v3.4h, v1.4h, v2.4h
               	add	x6, sp, #0xf8
               	str	d3, [sp, #0xf8]
               	cmhs	v3.4h, v1.4h, v2.4h
               	add	x7, sp, #0x100
               	str	d3, [sp, #0x100]
               	cmeq	v1.4h, v1.4h, v2.4h
               	add	x8, sp, #0x108
               	str	d1, [sp, #0x108]
               	mov	x1, #0x0                // =0
               	mov	x0, x1
               	ldrsh	x9, [x4, x0, lsl #1]
               	ldrh	w10, [x3, x0, lsl #1]
               	ldrh	w11, [x2, x0, lsl #1]
               	cmp	w11, w10
               	mov	x16, #-0x1              // =-1
               	csel	x10, x16, x1, lt
               	cmp	w9, w10
               	b.ne	<addr>
               	ldrsh	x9, [x5, x0, lsl #1]
               	ldrh	w10, [x3, x0, lsl #1]
               	ldrh	w11, [x2, x0, lsl #1]
               	cmp	w11, w10
               	mov	x16, #-0x1              // =-1
               	csel	x10, x16, x1, le
               	cmp	w9, w10
               	b.ne	<addr>
               	ldrsh	x9, [x6, x0, lsl #1]
               	ldrh	w10, [x3, x0, lsl #1]
               	ldrh	w11, [x2, x0, lsl #1]
               	cmp	w11, w10
               	mov	x16, #-0x1              // =-1
               	csel	x10, x16, x1, gt
               	cmp	w9, w10
               	b.ne	<addr>
               	ldrsh	x9, [x7, x0, lsl #1]
               	ldrh	w10, [x3, x0, lsl #1]
               	ldrh	w11, [x2, x0, lsl #1]
               	cmp	w11, w10
               	mov	x16, #-0x1              // =-1
               	csel	x10, x16, x1, ge
               	cmp	w9, w10
               	b.ne	<addr>
               	ldrsh	x9, [x8, x0, lsl #1]
               	ldrh	w10, [x3, x0, lsl #1]
               	ldrh	w11, [x2, x0, lsl #1]
               	cmp	w11, w10
               	mov	x16, #-0x1              // =-1
               	csel	x10, x16, x1, eq
               	cmp	w9, w10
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
               	ldr	q2, [x0]
               	ldr	q1, [sp, #0x90]
               	cmgt	v2.4s, v2.4s, v1.4s
               	add	x4, sp, #0x20
               	str	q2, [sp, #0x20]
               	ldr	q2, [sp, #0xa0]
               	cmge	v3.4s, v2.4s, v1.4s
               	add	x5, sp, #0x30
               	str	q3, [sp, #0x30]
               	cmgt	v3.4s, v1.4s, v2.4s
               	add	x6, sp, #0x40
               	str	q3, [sp, #0x40]
               	cmge	v3.4s, v1.4s, v2.4s
               	add	x7, sp, #0x50
               	str	q3, [sp, #0x50]
               	cmeq	v1.4s, v1.4s, v2.4s
               	add	x8, sp, #0x60
               	str	q1, [sp, #0x60]
               	mov	x1, #0x0                // =0
               	mov	x0, x1
               	ldrsw	x9, [x4, x0, lsl #2]
               	ldrsw	x10, [x3, x0, lsl #2]
               	ldrsw	x11, [x2, x0, lsl #2]
               	cmp	w11, w10
               	mov	x16, #-0x1              // =-1
               	csel	x10, x16, x1, lt
               	cmp	w9, w10
               	b.ne	<addr>
               	ldrsw	x9, [x5, x0, lsl #2]
               	ldrsw	x10, [x3, x0, lsl #2]
               	ldrsw	x11, [x2, x0, lsl #2]
               	cmp	w11, w10
               	mov	x16, #-0x1              // =-1
               	csel	x10, x16, x1, le
               	cmp	w9, w10
               	b.ne	<addr>
               	ldrsw	x9, [x6, x0, lsl #2]
               	ldrsw	x10, [x3, x0, lsl #2]
               	ldrsw	x11, [x2, x0, lsl #2]
               	cmp	w11, w10
               	mov	x16, #-0x1              // =-1
               	csel	x10, x16, x1, gt
               	cmp	w9, w10
               	b.ne	<addr>
               	ldrsw	x9, [x7, x0, lsl #2]
               	ldrsw	x10, [x3, x0, lsl #2]
               	ldrsw	x11, [x2, x0, lsl #2]
               	cmp	w11, w10
               	mov	x16, #-0x1              // =-1
               	csel	x10, x16, x1, ge
               	cmp	w9, w10
               	b.ne	<addr>
               	ldrsw	x9, [x8, x0, lsl #2]
               	ldrsw	x10, [x3, x0, lsl #2]
               	ldrsw	x11, [x2, x0, lsl #2]
               	cmp	w11, w10
               	mov	x16, #-0x1              // =-1
               	csel	x10, x16, x1, eq
               	cmp	w9, w10
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	add	x0, sp, #0x90
               	add	x2, sp, #0x10
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldr	q1, [sp, #0x90]
               	add	x0, sp, #0xa0
               	add	x3, sp, #0x80
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x3]
               	ldr	q2, [sp, #0xa0]
               	cmhi	v3.4s, v2.4s, v1.4s
               	add	x4, sp, #0x20
               	str	q3, [sp, #0x20]
               	cmhs	v3.4s, v2.4s, v1.4s
               	add	x5, sp, #0x30
               	str	q3, [sp, #0x30]
               	cmhi	v3.4s, v1.4s, v2.4s
               	add	x6, sp, #0x40
               	str	q3, [sp, #0x40]
               	cmhs	v3.4s, v1.4s, v2.4s
               	add	x7, sp, #0x50
               	str	q3, [sp, #0x50]
               	cmeq	v1.4s, v1.4s, v2.4s
               	add	x8, sp, #0x60
               	str	q1, [sp, #0x60]
               	mov	x1, #0x0                // =0
               	mov	x0, x1
               	ldrsw	x9, [x4, x0, lsl #2]
               	ldr	w10, [x3, x0, lsl #2]
               	ldr	w11, [x2, x0, lsl #2]
               	cmp	w11, w10
               	mov	x16, #-0x1              // =-1
               	csel	x10, x16, x1, lo
               	cmp	w9, w10
               	b.ne	<addr>
               	ldrsw	x9, [x5, x0, lsl #2]
               	ldr	w10, [x3, x0, lsl #2]
               	ldr	w11, [x2, x0, lsl #2]
               	cmp	w11, w10
               	mov	x16, #-0x1              // =-1
               	csel	x10, x16, x1, ls
               	cmp	w9, w10
               	b.ne	<addr>
               	ldrsw	x9, [x6, x0, lsl #2]
               	ldr	w10, [x3, x0, lsl #2]
               	ldr	w11, [x2, x0, lsl #2]
               	cmp	w11, w10
               	mov	x16, #-0x1              // =-1
               	csel	x10, x16, x1, hi
               	cmp	w9, w10
               	b.ne	<addr>
               	ldrsw	x9, [x7, x0, lsl #2]
               	ldr	w10, [x3, x0, lsl #2]
               	ldr	w11, [x2, x0, lsl #2]
               	cmp	w11, w10
               	mov	x16, #-0x1              // =-1
               	csel	x10, x16, x1, hs
               	cmp	w9, w10
               	b.ne	<addr>
               	ldrsw	x9, [x8, x0, lsl #2]
               	ldr	w10, [x3, x0, lsl #2]
               	ldr	w11, [x2, x0, lsl #2]
               	cmp	w11, w10
               	mov	x16, #-0x1              // =-1
               	csel	x10, x16, x1, eq
               	cmp	w9, w10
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
               	ldr	q2, [x0]
               	ldr	q1, [sp, #0xb0]
               	cmgt	v2.2d, v2.2d, v1.2d
               	add	x4, sp, #0x20
               	str	q2, [sp, #0x20]
               	ldr	q2, [sp, #0xa0]
               	cmge	v3.2d, v2.2d, v1.2d
               	add	x5, sp, #0x30
               	str	q3, [sp, #0x30]
               	cmgt	v3.2d, v1.2d, v2.2d
               	add	x6, sp, #0x40
               	str	q3, [sp, #0x40]
               	cmge	v3.2d, v1.2d, v2.2d
               	add	x7, sp, #0x50
               	str	q3, [sp, #0x50]
               	cmeq	v1.2d, v1.2d, v2.2d
               	add	x8, sp, #0x60
               	str	q1, [sp, #0x60]
               	mov	x1, #0x0                // =0
               	mov	x0, x1
               	ldr	x9, [x4, x0, lsl #3]
               	ldr	x10, [x3, x0, lsl #3]
               	ldr	x11, [x2, x0, lsl #3]
               	cmp	x11, x10
               	mov	x16, #-0x1              // =-1
               	csel	x10, x16, x1, lt
               	cmp	x9, x10
               	b.ne	<addr>
               	ldr	x9, [x5, x0, lsl #3]
               	ldr	x10, [x3, x0, lsl #3]
               	ldr	x11, [x2, x0, lsl #3]
               	cmp	x11, x10
               	mov	x16, #-0x1              // =-1
               	csel	x10, x16, x1, le
               	cmp	x9, x10
               	b.ne	<addr>
               	ldr	x9, [x6, x0, lsl #3]
               	ldr	x10, [x3, x0, lsl #3]
               	ldr	x11, [x2, x0, lsl #3]
               	cmp	x11, x10
               	mov	x16, #-0x1              // =-1
               	csel	x10, x16, x1, gt
               	cmp	x9, x10
               	b.ne	<addr>
               	ldr	x9, [x7, x0, lsl #3]
               	ldr	x10, [x3, x0, lsl #3]
               	ldr	x11, [x2, x0, lsl #3]
               	cmp	x11, x10
               	mov	x16, #-0x1              // =-1
               	csel	x10, x16, x1, ge
               	cmp	x9, x10
               	b.ne	<addr>
               	ldr	x9, [x8, x0, lsl #3]
               	ldr	x10, [x3, x0, lsl #3]
               	ldr	x11, [x2, x0, lsl #3]
               	cmp	x11, x10
               	mov	x16, #-0x1              // =-1
               	csel	x10, x16, x1, eq
               	cmp	x9, x10
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	add	x0, sp, #0xb0
               	add	x2, sp, #0x10
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldr	q1, [sp, #0xb0]
               	add	x0, sp, #0xa0
               	add	x3, sp, #0x80
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x3]
               	ldr	q2, [sp, #0xa0]
               	cmhi	v3.2d, v2.2d, v1.2d
               	add	x4, sp, #0x20
               	str	q3, [sp, #0x20]
               	cmhs	v3.2d, v2.2d, v1.2d
               	add	x5, sp, #0x30
               	str	q3, [sp, #0x30]
               	cmhi	v3.2d, v1.2d, v2.2d
               	add	x6, sp, #0x40
               	str	q3, [sp, #0x40]
               	cmhs	v3.2d, v1.2d, v2.2d
               	add	x7, sp, #0x50
               	str	q3, [sp, #0x50]
               	cmeq	v1.2d, v1.2d, v2.2d
               	add	x8, sp, #0x60
               	str	q1, [sp, #0x60]
               	mov	x1, #0x0                // =0
               	mov	x0, x1
               	ldr	x9, [x4, x0, lsl #3]
               	ldr	x10, [x3, x0, lsl #3]
               	ldr	x11, [x2, x0, lsl #3]
               	cmp	x11, x10
               	mov	x16, #-0x1              // =-1
               	csel	x10, x16, x1, lo
               	cmp	x9, x10
               	b.ne	<addr>
               	ldr	x9, [x5, x0, lsl #3]
               	ldr	x10, [x3, x0, lsl #3]
               	ldr	x11, [x2, x0, lsl #3]
               	cmp	x11, x10
               	mov	x16, #-0x1              // =-1
               	csel	x10, x16, x1, ls
               	cmp	x9, x10
               	b.ne	<addr>
               	ldr	x9, [x6, x0, lsl #3]
               	ldr	x10, [x3, x0, lsl #3]
               	ldr	x11, [x2, x0, lsl #3]
               	cmp	x11, x10
               	mov	x16, #-0x1              // =-1
               	csel	x10, x16, x1, hi
               	cmp	x9, x10
               	b.ne	<addr>
               	ldr	x9, [x7, x0, lsl #3]
               	ldr	x10, [x3, x0, lsl #3]
               	ldr	x11, [x2, x0, lsl #3]
               	cmp	x11, x10
               	mov	x16, #-0x1              // =-1
               	csel	x10, x16, x1, hs
               	cmp	x9, x10
               	b.ne	<addr>
               	ldr	x9, [x8, x0, lsl #3]
               	ldr	x10, [x3, x0, lsl #3]
               	ldr	x11, [x2, x0, lsl #3]
               	cmp	x11, x10
               	mov	x16, #-0x1              // =-1
               	csel	x10, x16, x1, eq
               	cmp	x9, x10
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	mov	x4, sp
               	ldr	q1, [sp]
               	shl	v2.16b, v1.16b, #0x3
               	add	x5, sp, #0x40
               	str	q2, [sp, #0x40]
               	sshr	v1.16b, v1.16b, #0x2
               	add	x6, sp, #0x50
               	str	q1, [sp, #0x50]
               	ushr	v1.16b, v0.16b, #0x3
               	add	x7, sp, #0x60
               	str	q1, [sp, #0x60]
               	ldr	d1, [sp, #0xc8]
               	shl	v2.4h, v1.4h, #0x5
               	fmov	x1, d2
               	sshr	v1.4h, v1.4h, #0xf
               	fmov	x2, d1
               	mov	x0, #0x0                // =0
               	add	x8, sp, #0x70
               	ldrsb	x9, [x5, x0]
               	ldrsb	x3, [x4, x0]
               	lsl	x10, x3, #3
               	sxtb	x10, w10
               	cmp	w9, w10
               	b.ne	<addr>
               	ldrsb	x9, [x6, x0]
               	asr	x3, x3, #2
               	cmp	w9, w3
               	b.ne	<addr>
               	ldrb	w3, [x7, x0]
               	ldrb	w9, [x8, x0]
               	eor	x3, x3, x9, lsr #3
               	cbnz	w3, <addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	sxth	x3, w1
               	ldrsh	x0, [sp, #0xc8]
               	lsl	x4, x0, #5
               	sxth	x4, w4
               	cmp	w3, w4
               	b.ne	<addr>
               	sxth	x3, w2
               	asr	x0, x0, #15
               	cmp	w3, w0
               	b.eq	<addr>
               	mov	x0, #0xa                // =10
               	add	sp, sp, #0x110
               	ldp	x29, x30, [sp], #0x10
               	ret
               	lsr	x0, x1, #16
               	sxth	x3, w0
               	ldrsh	x0, [sp, #0xca]
               	lsl	x4, x0, #5
               	sxth	x4, w4
               	cmp	w3, w4
               	b.ne	<addr>
               	lsr	x3, x2, #16
               	sxth	x3, w3
               	asr	x0, x0, #15
               	cmp	w3, w0
               	b.ne	<addr>
               	lsr	x0, x1, #32
               	sxth	x3, w0
               	ldrsh	x0, [sp, #0xcc]
               	lsl	x4, x0, #5
               	sxth	x4, w4
               	cmp	w3, w4
               	b.ne	<addr>
               	lsr	x3, x2, #32
               	sxth	x3, w3
               	asr	x0, x0, #15
               	cmp	w3, w0
               	b.ne	<addr>
               	lsr	x0, x1, #48
               	sxth	x1, w0
               	ldrsh	x0, [sp, #0xce]
               	lsl	x3, x0, #5
               	sxth	x3, w3
               	cmp	w1, w3
               	b.ne	<addr>
               	lsr	x1, x2, #48
               	sxth	x1, w1
               	asr	x0, x0, #15
               	cmp	w1, w0
               	b.ne	<addr>
               	ldr	q1, [sp, #0x90]
               	neg	v2.4s, v1.4s
               	str	q2, [sp, #0x40]
               	mvn	v2.16b, v1.16b
               	str	q2, [sp, #0x50]
               	ldr	q2, [sp, #0xb0]
               	neg	v2.2d, v2.2d
               	mvn	v0.16b, v0.16b
               	str	q0, [sp, #0x60]
               	ldrsw	x0, [sp, #0x40]
               	smov	x1, v1.s[0]
               	neg	x1, x1
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrsw	x0, [sp, #0x50]
               	ldrsw	x1, [sp, #0x90]
               	mvn	x1, x1
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0xb                // =11
               	add	sp, sp, #0x110
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrsw	x1, [sp, #0x44]
               	ldrsw	x0, [sp, #0x94]
               	neg	x2, x0
               	cmp	w1, w2
               	b.ne	<addr>
               	ldrsw	x1, [sp, #0x54]
               	mvn	x0, x0
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrsw	x1, [sp, #0x48]
               	ldrsw	x0, [sp, #0x98]
               	neg	x2, x0
               	cmp	w1, w2
               	b.ne	<addr>
               	ldrsw	x1, [sp, #0x58]
               	mvn	x0, x0
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrsw	x1, [sp, #0x4c]
               	ldrsw	x0, [sp, #0x9c]
               	neg	x2, x0
               	cmp	w1, w2
               	b.ne	<addr>
               	ldrsw	x1, [sp, #0x5c]
               	mvn	x0, x0
               	cmp	w1, w0
               	b.ne	<addr>
               	mov	x0, v2.d[0]
               	cmp	x0, #0x1
               	b.ne	<addr>
               	mov	x0, v2.d[1]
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
