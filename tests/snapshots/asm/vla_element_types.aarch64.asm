
vla_element_types.aarch64:	file format elf64-littleaarch64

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
               	stp	x20, x21, [sp, #-0x90]!
               	stp	x22, x23, [sp, #0x10]
               	stp	x24, x25, [sp, #0x20]
               	stp	x26, x27, [sp, #0x30]
               	str	x28, [sp, #0x40]
               	stp	x29, x30, [sp, #0x80]
               	add	x29, sp, #0x80
               	adrp	x0, <page>
               	ldrsw	x14, [x0, #0xc]
               	ldrsw	x1, [x0, #0xc]
               	add	x1, x1, #0x1
               	sxtw	x6, w1
               	ldrsw	x0, [x0, #0xc]
               	sub	x0, x0, #0x1
               	sxtw	x1, w0
               	lsl	x12, x6, #2
               	mul	x27, x14, x12
               	add	x17, x27, #0xf
               	and	x17, x17, #0xfffffffffffffff0
               	mov	x11, sp
               	sub	x11, x11, x17
               	lsr	x17, x17, #12
               	cbz	x17, <addr>
               	sub	sp, sp, #0x1, lsl #12   // =0x1000
               	str	xzr, [sp]
               	subs	x17, x17, #0x1
               	b.ne	<addr>
               	mov	sp, x11
               	mov	x7, #0x0                // =0
               	mov	x10, #0xa               // =10
               	mov	x13, #0x2               // =2
               	movk	x13, #0x3, lsl #32
               	and	x2, x6, #0xfffffffffffffffc
               	lsl	x8, x2, #2
               	mov	x16, #0x100000000       // =4294967296
               	dup	v4.2d, x16
               	movi	v1.4s, #0x4
               	cmp	w7, w14
               	b.ge	<addr>
               	mov	x0, #0x0                // =0
               	madd	x4, x7, x12, x11
               	mul	x5, x7, x10
               	cmp	x6, #0x8
               	b.lt	<addr>
               	madd	x3, x7, x12, x11
               	mov	x0, #0x0                // =0
               	mov	v0.16b, v4.16b
               	mov	v0.d[1], x13
               	mul	x9, x7, x10
               	dup	v2.4s, w9
               	add	v3.4s, v2.4s, v0.4s
               	add	x9, x3, x0
               	str	q3, [x9]
               	add	v0.4s, v0.4s, v1.4s
               	add	x0, x0, #0x10
               	cmp	x0, x8
               	b.ne	<addr>
               	mov	x0, x2
               	cmp	w0, w6
               	b.ge	<addr>
               	add	x3, x5, x0
               	str	w3, [x4, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, w6
               	b.lt	<addr>
               	add	x7, x7, #0x1
               	cmp	w7, w14
               	b.lt	<addr>
               	lsl	x20, x6, #2
               	add	x0, x20, x20, lsl #1
               	stur	x0, [x29, #-0x20]
               	add	x17, x0, #0xf
               	and	x17, x17, #0xfffffffffffffff0
               	mov	x21, sp
               	sub	x21, x21, x17
               	lsr	x17, x17, #12
               	cbz	x17, <addr>
               	sub	sp, sp, #0x1, lsl #12   // =0x1000
               	str	xzr, [sp]
               	subs	x17, x17, #0x1
               	b.ne	<addr>
               	mov	sp, x21
               	mov	x7, #0x0                // =0
               	and	x2, x6, #0xfffffffffffffffc
               	lsl	x8, x2, #2
               	mov	x0, #0x0                // =0
               	madd	x4, x7, x20, x21
               	madd	x5, x7, x12, x11
               	cmp	x6, #0x8
               	b.lt	<addr>
               	madd	x3, x7, x12, x11
               	madd	x9, x7, x20, x21
               	add	x10, x9, x8
               	add	x13, x3, x8
               	cmp	x10, x3
               	cset	x10, ls
               	cmp	x13, x9
               	cset	x13, ls
               	orr	x10, x10, x13
               	cbz	x10, <addr>
               	mov	x0, #0x0                // =0
               	add	x10, x3, x0
               	ldr	q0, [x10]
               	shl	v0.4s, v0.4s, #0x1
               	add	x10, x9, x0
               	str	q0, [x10]
               	add	x0, x0, #0x10
               	cmp	x0, x8
               	b.ne	<addr>
               	mov	x0, x2
               	cmp	w0, w6
               	b.ge	<addr>
               	ldrsw	x3, [x5, x0, lsl #2]
               	lsl	x3, x3, #1
               	str	w3, [x4, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, w6
               	b.lt	<addr>
               	add	x7, x7, #0x1
               	cmp	w7, #0x3
               	b.lt	<addr>
               	lsl	x7, x1, #3
               	mul	x24, x6, x7
               	mul	x28, x14, x24
               	add	x17, x28, #0xf
               	and	x17, x17, #0xfffffffffffffff0
               	mov	x25, sp
               	sub	x25, x25, x17
               	lsr	x17, x17, #12
               	cbz	x17, <addr>
               	sub	sp, sp, #0x1, lsl #12   // =0x1000
               	str	xzr, [sp]
               	subs	x17, x17, #0x1
               	b.ne	<addr>
               	mov	sp, x25
               	mov	x13, #0x0               // =0
               	mov	x8, #0xa                // =10
               	mov	x15, #0x64              // =100
               	cmp	w13, w14
               	b.ge	<addr>
               	mov	x5, #0x0                // =0
               	madd	x9, x13, x24, x25
               	mul	x10, x13, x15
               	cmp	w5, w6
               	b.ge	<addr>
               	mov	x0, #0x0                // =0
               	madd	x2, x5, x7, x9
               	madd	x3, x5, x8, x10
               	cmp	w0, w1
               	b.ge	<addr>
               	add	x4, x3, x0
               	sxtw	x4, w4
               	str	x4, [x2, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, w1
               	b.lt	<addr>
               	add	x5, x5, #0x1
               	cmp	w5, w6
               	b.lt	<addr>
               	add	x13, x13, #0x1
               	cmp	w13, w14
               	b.lt	<addr>
               	lsl	x9, x6, #2
               	mul	x0, x14, x9
               	add	x17, x0, #0xf
               	and	x17, x17, #0xfffffffffffffff0
               	mov	x22, sp
               	sub	x22, x22, x17
               	lsr	x17, x17, #12
               	cbz	x17, <addr>
               	sub	sp, sp, #0x1, lsl #12   // =0x1000
               	str	xzr, [sp]
               	subs	x17, x17, #0x1
               	b.ne	<addr>
               	mov	sp, x22
               	lsl	x0, x9, #1
               	stur	x0, [x29, #-0x28]
               	add	x17, x0, #0xf
               	and	x17, x17, #0xfffffffffffffff0
               	mov	x16, sp
               	sub	x16, x16, x17
               	lsr	x17, x17, #12
               	cbz	x17, <addr>
               	sub	sp, sp, #0x1, lsl #12   // =0x1000
               	str	xzr, [sp]
               	subs	x17, x17, #0x1
               	b.ne	<addr>
               	mov	sp, x16
               	stur	x16, [x29, #-0x18]
               	add	x0, x9, x9, lsl #1
               	udiv	x0, x0, x9
               	mul	x0, x0, x9
               	stur	x0, [x29, #-0x30]
               	add	x17, x0, #0xf
               	and	x17, x17, #0xfffffffffffffff0
               	mov	x23, sp
               	sub	x23, x23, x17
               	lsr	x17, x17, #12
               	cbz	x17, <addr>
               	sub	sp, sp, #0x1, lsl #12   // =0x1000
               	str	xzr, [sp]
               	subs	x17, x17, #0x1
               	b.ne	<addr>
               	mov	sp, x23
               	mov	x8, #0x0                // =0
               	and	x2, x6, #0xfffffffffffffffc
               	lsl	x10, x2, #2
               	cmp	w8, w14
               	b.ge	<addr>
               	mov	x0, #0x0                // =0
               	madd	x4, x8, x9, x22
               	madd	x5, x8, x12, x11
               	cmp	x6, #0x8
               	b.lt	<addr>
               	madd	x3, x8, x12, x11
               	madd	x13, x8, x9, x22
               	add	x15, x13, x10
               	add	x26, x3, x10
               	cmp	x15, x3
               	cset	x15, ls
               	cmp	x26, x13
               	cset	x26, ls
               	orr	x15, x15, x26
               	cbz	x15, <addr>
               	mov	x0, #0x0                // =0
               	add	x15, x3, x0
               	ldr	q0, [x15]
               	neg	v0.4s, v0.4s
               	add	x15, x13, x0
               	str	q0, [x15]
               	add	x0, x0, #0x10
               	cmp	x0, x10
               	b.ne	<addr>
               	mov	x0, x2
               	cmp	w0, w6
               	b.ge	<addr>
               	ldrsw	x3, [x5, x0, lsl #2]
               	neg	x3, x3
               	str	w3, [x4, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, w6
               	b.lt	<addr>
               	add	x8, x8, #0x1
               	cmp	w8, w14
               	b.lt	<addr>
               	mov	x8, #0x0                // =0
               	and	x2, x6, #0xfffffffffffffffc
               	lsl	x10, x2, #2
               	movi	v0.4s, #0x1
               	mov	x0, #0x0                // =0
               	madd	x4, x8, x9, x23
               	madd	x5, x8, x12, x11
               	cmp	x6, #0x8
               	b.lt	<addr>
               	madd	x3, x8, x12, x11
               	madd	x13, x8, x9, x23
               	add	x15, x13, x10
               	add	x26, x3, x10
               	cmp	x15, x3
               	cset	x15, ls
               	cmp	x26, x13
               	cset	x26, ls
               	orr	x15, x15, x26
               	cbz	x15, <addr>
               	mov	x0, #0x0                // =0
               	add	x15, x3, x0
               	ldr	q1, [x15]
               	add	v1.4s, v1.4s, v0.4s
               	add	x15, x13, x0
               	str	q1, [x15]
               	add	x0, x0, #0x10
               	cmp	x0, x10
               	b.ne	<addr>
               	mov	x0, x2
               	cmp	w0, w6
               	b.ge	<addr>
               	ldrsw	x3, [x5, x0, lsl #2]
               	add	x3, x3, #0x1
               	str	w3, [x4, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, w6
               	b.lt	<addr>
               	add	x8, x8, #0x1
               	cmp	w8, #0x3
               	b.lt	<addr>
               	ldur	x16, [x29, #-0x18]
               	add	x0, x16, x9
               	sub	x2, x6, #0x1
               	mov	x3, #0x4d               // =77
               	str	w3, [x0, w2, sxtw #2]
               	lsl	x0, x6, #2
               	add	x5, x11, x0
               	mul	x2, x14, x6
               	lsl	x3, x2, #2
               	cmp	x27, x3
               	b.ne	<addr>
               	cmp	x12, x0
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	sub	sp, x29, #0x80
               	ldp	x29, x30, [sp, #0x80]
               	ldr	x28, [sp, #0x40]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x90
               	ret
               	add	x3, x6, x6, lsl #1
               	sxtw	x4, w3
               	lsl	x4, x4, #2
               	ldur	x16, [x29, #-0x20]
               	cmp	x16, x4
               	b.ne	<addr>
               	mul	x2, x2, x1
               	lsl	x2, x2, #3
               	cmp	x28, x2
               	b.ne	<addr>
               	lsl	x2, x1, #3
               	cmp	x7, x2
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	sub	sp, x29, #0x80
               	ldp	x29, x30, [sp, #0x80]
               	ldr	x28, [sp, #0x40]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x90
               	ret
               	lsl	x2, x6, #1
               	sxtw	x2, w2
               	lsl	x2, x2, #2
               	ldur	x16, [x29, #-0x28]
               	cmp	x16, x2
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	sub	sp, x29, #0x80
               	ldp	x29, x30, [sp, #0x80]
               	ldr	x28, [sp, #0x40]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x90
               	ret
               	sxtw	x2, w3
               	lsl	x2, x2, #2
               	ldur	x16, [x29, #-0x30]
               	cmp	x16, x2
               	b.ne	<addr>
               	add	x2, x11, x12, lsl #1
               	ldrsw	x2, [x2, #0xc]
               	cmp	w2, #0x17
               	b.ne	<addr>
               	add	x2, x21, x20, lsl #1
               	ldrsw	x2, [x2, #0x4]
               	cmp	w2, #0x2a
               	b.ne	<addr>
               	add	x2, x25, x24, lsl #1
               	add	x3, x7, x7, lsl #1
               	add	x2, x2, x3
               	ldr	x2, [x2, #0x8]
               	cmp	x2, #0xe7
               	b.ne	<addr>
               	add	x0, x5, x0
               	ldrsw	x0, [x0, #0x8]
               	cmp	w0, #0x16
               	b.eq	<addr>
               	mov	x0, #0x6                // =6
               	sub	sp, x29, #0x80
               	ldp	x29, x30, [sp, #0x80]
               	ldr	x28, [sp, #0x40]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x90
               	ret
               	add	x0, x22, x9
               	ldrsw	x0, [x0, #0x4]
               	cmn	w0, #0xb
               	b.ne	<addr>
               	add	x0, x23, x9, lsl #1
               	ldrsw	x0, [x0, #0xc]
               	cmp	w0, #0x18
               	b.eq	<addr>
               	mov	x0, #0x7                // =7
               	sub	sp, x29, #0x80
               	ldp	x29, x30, [sp, #0x80]
               	ldr	x28, [sp, #0x40]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x90
               	ret
               	add	x0, x11, x12
               	add	x0, x0, #0x8
               	sub	x0, x0, x11
               	asr	x0, x0, #2
               	add	x2, x6, #0x2
               	sxtw	x2, w2
               	cmp	x0, x2
               	b.ne	<addr>
               	add	x0, x25, x24
               	sub	x0, x0, x25
               	asr	x0, x0, #3
               	mul	x2, x6, x1
               	sxtw	x2, w2
               	cmp	x0, x2
               	b.eq	<addr>
               	mov	x0, #0x8                // =8
               	sub	sp, x29, #0x80
               	ldp	x29, x30, [sp, #0x80]
               	ldr	x28, [sp, #0x40]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x90
               	ret
               	lsl	x7, x6, #2
               	mov	x3, #0x0                // =0
               	mov	x2, x3
               	cmp	w3, w14
               	b.ge	<addr>
               	madd	x4, x3, x7, x11
               	mov	x0, #0x0                // =0
               	cmp	w0, w6
               	b.ge	<addr>
               	ldrsw	x5, [x4, x0, lsl #2]
               	add	x2, x2, x5
               	add	x0, x0, #0x1
               	cmp	w0, w6
               	b.lt	<addr>
               	add	x3, x3, #0x1
               	cmp	w3, w14
               	b.lt	<addr>
               	cmp	w2, #0x8a
               	b.ne	<addr>
               	lsl	x7, x6, #2
               	mov	x3, #0x0                // =0
               	mov	x2, x3
               	madd	x4, x3, x7, x21
               	mov	x0, #0x0                // =0
               	cmp	w0, w6
               	b.ge	<addr>
               	ldrsw	x5, [x4, x0, lsl #2]
               	add	x2, x2, x5
               	add	x0, x0, #0x1
               	cmp	w0, w6
               	b.lt	<addr>
               	add	x3, x3, #0x1
               	cmp	w3, #0x3
               	b.lt	<addr>
               	cmp	w2, #0x114
               	b.eq	<addr>
               	mov	x0, #0x9                // =9
               	sub	sp, x29, #0x80
               	ldp	x29, x30, [sp, #0x80]
               	ldr	x28, [sp, #0x40]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x90
               	ret
               	lsl	x0, x6, #2
               	mul	x2, x14, x0
               	cmp	x2, x27
               	b.ne	<addr>
               	add	x0, x11, x0, lsl #1
               	ldrsw	x0, [x0, #0xc]
               	cmp	w0, #0x17
               	b.ne	<addr>
               	lsl	x0, x1, #3
               	mul	x0, x6, x0
               	mul	x0, x14, x0
               	cmp	x0, x28
               	b.eq	<addr>
               	mov	x0, #0xb                // =11
               	sub	sp, x29, #0x80
               	ldp	x29, x30, [sp, #0x80]
               	ldr	x28, [sp, #0x40]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x90
               	ret
               	mov	x0, #0x0                // =0
               	sub	sp, x29, #0x80
               	ldp	x29, x30, [sp, #0x80]
               	ldr	x28, [sp, #0x40]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x90
               	ret
               	mov	x0, #0xa                // =10
               	sub	sp, x29, #0x80
               	ldp	x29, x30, [sp, #0x80]
               	ldr	x28, [sp, #0x40]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x90
               	ret
               	mov	x0, #0x5                // =5
               	sub	sp, x29, #0x80
               	ldp	x29, x30, [sp, #0x80]
               	ldr	x28, [sp, #0x40]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x90
               	ret
               	mov	x0, #0x2                // =2
               	sub	sp, x29, #0x80
               	ldp	x29, x30, [sp, #0x80]
               	ldr	x28, [sp, #0x40]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x90
               	ret
