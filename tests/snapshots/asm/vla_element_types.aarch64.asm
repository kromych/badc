
vla_element_types.aarch64:	file format elf64-littleaarch64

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
               	stp	x20, x21, [sp, #-0x90]!
               	stp	x22, x23, [sp, #0x10]
               	stp	x24, x25, [sp, #0x20]
               	stp	x26, x27, [sp, #0x30]
               	str	x28, [sp, #0x40]
               	stp	x29, x30, [sp, #0x80]
               	add	x29, sp, #0x80
               	adrp	x0, <page>
               	ldrsw	x13, [x0, #0xc]
               	ldrsw	x1, [x0, #0xc]
               	add	x1, x1, #0x1
               	sxtw	x6, w1
               	ldrsw	x0, [x0, #0xc]
               	sub	x0, x0, #0x1
               	sxtw	x1, w0
               	lsl	x15, x6, #2
               	mul	x26, x13, x15
               	add	x17, x26, #0xf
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
               	and	x2, x6, #0xfffffffffffffffc
               	lsl	x8, x2, #2
               	adrp	x16, <page>
               	ldr	q1, [x16]
               	movi	v2.4s, #0x4
               	cmp	w7, w13
               	b.ge	<addr>
               	mov	x0, #0x0                // =0
               	madd	x4, x7, x15, x11
               	mul	x5, x7, x10
               	cmp	w6, #0x8
               	b.lt	<addr>
               	madd	x3, x7, x15, x11
               	mov	x0, #0x0                // =0
               	mul	x9, x7, x10
               	dup	v3.4s, w9
               	mov	v0.16b, v1.16b
               	add	v4.4s, v3.4s, v0.4s
               	str	q4, [x3, x0]
               	add	v0.4s, v0.4s, v2.4s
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
               	cmp	w7, w13
               	b.lt	<addr>
               	lsl	x12, x6, #2
               	add	x28, x12, x12, lsl #1
               	add	x17, x28, #0xf
               	and	x17, x17, #0xfffffffffffffff0
               	mov	x20, sp
               	sub	x20, x20, x17
               	lsr	x17, x17, #12
               	cbz	x17, <addr>
               	sub	sp, sp, #0x1, lsl #12   // =0x1000
               	str	xzr, [sp]
               	subs	x17, x17, #0x1
               	b.ne	<addr>
               	mov	sp, x20
               	mov	x7, #0x0                // =0
               	and	x2, x6, #0xfffffffffffffffc
               	lsl	x8, x2, #2
               	mov	x0, #0x0                // =0
               	mul	x3, x7, x12
               	add	x4, x20, x3
               	add	x5, x11, x3
               	cmp	w6, #0x8
               	b.lt	<addr>
               	mul	x9, x7, x12
               	add	x3, x11, x9
               	add	x9, x20, x9
               	add	x10, x9, x8
               	add	x14, x3, x8
               	cmp	x10, x3
               	cset	x10, ls
               	cmp	x14, x9
               	cset	x14, ls
               	orr	x10, x10, x14
               	cbz	x10, <addr>
               	mov	x0, #0x0                // =0
               	ldr	q0, [x3, x0]
               	shl	v0.4s, v0.4s, #0x1
               	str	q0, [x9, x0]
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
               	mul	x23, x6, x7
               	mul	x27, x13, x23
               	add	x17, x27, #0xf
               	and	x17, x17, #0xfffffffffffffff0
               	mov	x24, sp
               	sub	x24, x24, x17
               	lsr	x17, x17, #12
               	cbz	x17, <addr>
               	sub	sp, sp, #0x1, lsl #12   // =0x1000
               	str	xzr, [sp]
               	subs	x17, x17, #0x1
               	b.ne	<addr>
               	mov	sp, x24
               	mov	x12, #0x0               // =0
               	mov	x8, #0xa                // =10
               	mov	x14, #0x64              // =100
               	cmp	w12, w13
               	b.ge	<addr>
               	mov	x5, #0x0                // =0
               	madd	x9, x12, x23, x24
               	mul	x10, x12, x14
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
               	add	x12, x12, #0x1
               	cmp	w12, w13
               	b.lt	<addr>
               	lsl	x9, x6, #2
               	mul	x0, x13, x9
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
               	lsl	x0, x9, #1
               	stur	x0, [x29, #-0x20]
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
               	stur	x0, [x29, #-0x28]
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
               	mov	x8, #0x0                // =0
               	and	x2, x6, #0xfffffffffffffffc
               	lsl	x10, x2, #2
               	cmp	w8, w13
               	b.ge	<addr>
               	mov	x0, #0x0                // =0
               	mul	x3, x8, x9
               	add	x4, x21, x3
               	add	x5, x11, x3
               	cmp	w6, #0x8
               	b.lt	<addr>
               	mul	x12, x8, x9
               	add	x3, x11, x12
               	add	x12, x21, x12
               	add	x14, x12, x10
               	add	x25, x3, x10
               	cmp	x14, x3
               	cset	x14, ls
               	cmp	x25, x12
               	cset	x25, ls
               	orr	x14, x14, x25
               	cbz	x14, <addr>
               	mov	x0, #0x0                // =0
               	ldr	q0, [x3, x0]
               	neg	v0.4s, v0.4s
               	str	q0, [x12, x0]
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
               	cmp	w8, w13
               	b.lt	<addr>
               	mov	x8, #0x0                // =0
               	and	x2, x6, #0xfffffffffffffffc
               	lsl	x10, x2, #2
               	movi	v0.4s, #0x1
               	mov	x0, #0x0                // =0
               	mul	x3, x8, x9
               	add	x4, x22, x3
               	add	x5, x11, x3
               	cmp	w6, #0x8
               	b.lt	<addr>
               	mul	x12, x8, x9
               	add	x3, x11, x12
               	add	x12, x22, x12
               	add	x14, x12, x10
               	add	x25, x3, x10
               	cmp	x14, x3
               	cset	x14, ls
               	cmp	x25, x12
               	cset	x25, ls
               	orr	x14, x14, x25
               	cbz	x14, <addr>
               	mov	x0, #0x0                // =0
               	ldr	q1, [x3, x0]
               	add	v1.4s, v1.4s, v0.4s
               	str	q1, [x12, x0]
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
               	add	x3, x11, x0
               	mul	x2, x13, x6
               	lsl	x2, x2, #2
               	cmp	x26, x2
               	b.ne	<addr>
               	lsl	x4, x6, #2
               	cmp	x15, x4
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
               	add	x2, x6, x6, lsl #1
               	sxtw	x2, w2
               	lsl	x2, x2, #2
               	cmp	x28, x2
               	b.ne	<addr>
               	mul	x5, x13, x6
               	mul	x5, x5, x1
               	lsl	x5, x5, #3
               	cmp	x27, x5
               	b.ne	<addr>
               	lsl	x5, x1, #3
               	cmp	x7, x5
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
               	lsl	x5, x6, #1
               	sxtw	x5, w5
               	lsl	x5, x5, #2
               	ldur	x16, [x29, #-0x20]
               	cmp	x16, x5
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
               	ldur	x16, [x29, #-0x28]
               	cmp	x16, x2
               	b.ne	<addr>
               	lsl	x2, x15, #1
               	add	x5, x11, x2
               	ldrsw	x5, [x5, #0xc]
               	cmp	w5, #0x17
               	b.ne	<addr>
               	add	x5, x20, x2
               	ldrsw	x5, [x5, #0x4]
               	cmp	w5, #0x2a
               	b.ne	<addr>
               	add	x5, x24, x23, lsl #1
               	add	x7, x7, x7, lsl #1
               	add	x5, x5, x7
               	ldr	x5, [x5, #0x8]
               	cmp	x5, #0xe7
               	b.ne	<addr>
               	add	x0, x3, x0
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
               	add	x0, x21, x9
               	ldrsw	x0, [x0, #0x4]
               	cmn	w0, #0xb
               	b.ne	<addr>
               	add	x0, x22, x2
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
               	add	x0, x3, #0x8
               	sub	x0, x0, x11
               	asr	x0, x0, #2
               	add	x2, x6, #0x2
               	sxtw	x2, w2
               	cmp	x0, x2
               	b.ne	<addr>
               	add	x0, x24, x23
               	sub	x0, x0, x24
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
               	and	x5, x6, #0xfffffffffffffffc
               	lsl	x7, x5, #2
               	movi	v1.2d, #0000000000000000
               	mov	x3, #0x0                // =0
               	mov	x0, x3
               	cmp	w3, w13
               	b.ge	<addr>
               	mov	x2, #0x0                // =0
               	madd	x9, x3, x4, x11
               	cmp	w6, #0x8
               	b.lt	<addr>
               	madd	x8, x3, x4, x11
               	mov	x2, #0x0                // =0
               	mov	v0.16b, v1.16b
               	ldr	q2, [x8, x2]
               	add	v0.4s, v0.4s, v2.4s
               	add	x2, x2, #0x10
               	cmp	x2, x7
               	b.ne	<addr>
               	addv	s0, v0.4s
               	smov	x2, v0.s[0]
               	add	x0, x0, x2
               	mov	x2, x5
               	cmp	w2, w6
               	b.ge	<addr>
               	ldrsw	x8, [x9, x2, lsl #2]
               	add	x0, x0, x8
               	add	x2, x2, #0x1
               	cmp	w2, w6
               	b.lt	<addr>
               	add	x3, x3, #0x1
               	cmp	w3, w13
               	b.lt	<addr>
               	cmp	w0, #0x8a
               	b.ne	<addr>
               	lsl	x10, x6, #2
               	and	x4, x6, #0xfffffffffffffffc
               	lsl	x5, x4, #2
               	movi	v1.2d, #0000000000000000
               	mov	x3, #0x0                // =0
               	mov	x0, x3
               	mov	x2, #0x0                // =0
               	madd	x8, x3, x10, x20
               	cmp	w6, #0x8
               	b.lt	<addr>
               	madd	x7, x3, x10, x20
               	mov	x2, #0x0                // =0
               	mov	v0.16b, v1.16b
               	ldr	q2, [x7, x2]
               	add	v0.4s, v0.4s, v2.4s
               	add	x2, x2, #0x10
               	cmp	x2, x5
               	b.ne	<addr>
               	addv	s0, v0.4s
               	smov	x2, v0.s[0]
               	add	x0, x0, x2
               	mov	x2, x4
               	cmp	w2, w6
               	b.ge	<addr>
               	ldrsw	x7, [x8, x2, lsl #2]
               	add	x0, x0, x7
               	add	x2, x2, #0x1
               	cmp	w2, w6
               	b.lt	<addr>
               	add	x3, x3, #0x1
               	cmp	w3, #0x3
               	b.lt	<addr>
               	cmp	w0, #0x114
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
               	mul	x2, x13, x0
               	cmp	x2, x26
               	b.ne	<addr>
               	add	x0, x11, x0, lsl #1
               	ldrsw	x0, [x0, #0xc]
               	cmp	w0, #0x17
               	b.ne	<addr>
               	lsl	x0, x1, #3
               	mul	x0, x6, x0
               	mul	x0, x13, x0
               	cmp	x0, x27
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
