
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
               	stp	x20, x21, [sp, #-0x80]!
               	stp	x22, x23, [sp, #0x10]
               	stp	x24, x25, [sp, #0x20]
               	stp	x26, x27, [sp, #0x30]
               	str	x28, [sp, #0x40]
               	stp	x29, x30, [sp, #0x70]
               	add	x29, sp, #0x70
               	adrp	x0, <page>
               	ldrsw	x21, [x0, #0xc]
               	ldrsw	x1, [x0, #0xc]
               	add	x1, x1, #0x1
               	sxtw	x11, w1
               	ldrsw	x0, [x0, #0xc]
               	sub	x0, x0, #0x1
               	sxtw	x3, w0
               	lsl	x13, x11, #2
               	mul	x25, x21, x13
               	add	x17, x25, #0xf
               	and	x17, x17, #0xfffffffffffffff0
               	mov	x12, sp
               	sub	x12, x12, x17
               	lsr	x17, x17, #12
               	cbz	x17, <addr>
               	sub	sp, sp, #0x1, lsl #12   // =0x1000
               	str	xzr, [sp]
               	subs	x17, x17, #0x1
               	b.ne	<addr>
               	mov	sp, x12
               	mov	x1, #0x0                // =0
               	mov	x8, #0xa                // =10
               	mov	x9, #0x2                // =2
               	movk	x9, #0x3, lsl #32
               	and	x2, x11, #0xfffffffffffffffc
               	lsl	x7, x2, #2
               	mov	x16, #0x100000000       // =4294967296
               	dup	v4.2d, x16
               	movi	v1.4s, #0x4
               	cmp	w1, w21
               	b.ge	<addr>
               	mov	x0, #0x0                // =0
               	mul	x6, x1, x8
               	cmp	x11, #0x8
               	b.lt	<addr>
               	madd	x4, x1, x13, x12
               	mov	x0, #0x0                // =0
               	mov	v0.16b, v4.16b
               	mov	v0.d[1], x9
               	mul	x5, x1, x8
               	dup	v2.4s, w5
               	add	v3.4s, v2.4s, v0.4s
               	add	x5, x4, x0
               	str	q3, [x5]
               	add	v0.4s, v0.4s, v1.4s
               	add	x0, x0, #0x10
               	cmp	x0, x7
               	b.ne	<addr>
               	mov	x0, x2
               	cmp	w0, w11
               	b.ge	<addr>
               	madd	x4, x1, x13, x12
               	add	x5, x6, x0
               	str	w5, [x4, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, w11
               	b.lt	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, w21
               	b.lt	<addr>
               	lsl	x14, x11, #2
               	add	x27, x14, x14, lsl #1
               	add	x17, x27, #0xf
               	and	x17, x17, #0xfffffffffffffff0
               	mov	x15, sp
               	sub	x15, x15, x17
               	lsr	x17, x17, #12
               	cbz	x17, <addr>
               	sub	sp, sp, #0x1, lsl #12   // =0x1000
               	str	xzr, [sp]
               	subs	x17, x17, #0x1
               	b.ne	<addr>
               	mov	sp, x15
               	mov	x1, #0x0                // =0
               	and	x2, x11, #0xfffffffffffffffc
               	lsl	x6, x2, #2
               	mov	x0, #0x0                // =0
               	cmp	x11, #0x8
               	b.lt	<addr>
               	madd	x4, x1, x13, x12
               	madd	x5, x1, x14, x15
               	add	x7, x5, x6
               	add	x8, x4, x6
               	cmp	x7, x4
               	cset	x7, ls
               	cmp	x8, x5
               	cset	x8, ls
               	orr	x7, x7, x8
               	cbz	x7, <addr>
               	mov	x0, #0x0                // =0
               	add	x7, x4, x0
               	ldr	q0, [x7]
               	shl	v0.4s, v0.4s, #0x1
               	add	x7, x5, x0
               	str	q0, [x7]
               	add	x0, x0, #0x10
               	cmp	x0, x6
               	b.ne	<addr>
               	mov	x0, x2
               	cmp	w0, w11
               	b.ge	<addr>
               	madd	x4, x1, x14, x15
               	madd	x5, x1, x13, x12
               	ldrsw	x5, [x5, x0, lsl #2]
               	lsl	x5, x5, #1
               	str	w5, [x4, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, w11
               	b.lt	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, #0x3
               	b.lt	<addr>
               	lsl	x4, x3, #3
               	mul	x5, x11, x4
               	mul	x26, x21, x5
               	add	x17, x26, #0xf
               	and	x17, x17, #0xfffffffffffffff0
               	mov	x6, sp
               	sub	x6, x6, x17
               	lsr	x17, x17, #12
               	cbz	x17, <addr>
               	sub	sp, sp, #0x1, lsl #12   // =0x1000
               	str	xzr, [sp]
               	subs	x17, x17, #0x1
               	b.ne	<addr>
               	mov	sp, x6
               	mov	x2, #0x0                // =0
               	mov	x7, #0xa                // =10
               	mov	x20, #0x64              // =100
               	cmp	w2, w21
               	b.ge	<addr>
               	mov	x1, #0x0                // =0
               	mul	x8, x2, x20
               	cmp	w1, w11
               	b.ge	<addr>
               	mov	x0, #0x0                // =0
               	cmp	w0, w3
               	b.ge	<addr>
               	madd	x9, x2, x5, x6
               	madd	x9, x1, x4, x9
               	madd	x10, x1, x7, x8
               	add	x10, x10, x0
               	sxtw	x10, w10
               	str	x10, [x9, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, w3
               	b.lt	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, w11
               	b.lt	<addr>
               	add	x2, x2, #0x1
               	cmp	w2, w21
               	b.lt	<addr>
               	lsl	x2, x11, #2
               	mul	x0, x21, x2
               	add	x17, x0, #0xf
               	and	x17, x17, #0xfffffffffffffff0
               	mov	x7, sp
               	sub	x7, x7, x17
               	lsr	x17, x17, #12
               	cbz	x17, <addr>
               	sub	sp, sp, #0x1, lsl #12   // =0x1000
               	str	xzr, [sp]
               	subs	x17, x17, #0x1
               	b.ne	<addr>
               	mov	sp, x7
               	lsl	x28, x2, #1
               	add	x17, x28, #0xf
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
               	add	x0, x2, x2, lsl #1
               	udiv	x0, x0, x2
               	mul	x0, x0, x2
               	stur	x0, [x29, #-0x20]
               	add	x17, x0, #0xf
               	and	x17, x17, #0xfffffffffffffff0
               	mov	x8, sp
               	sub	x8, x8, x17
               	lsr	x17, x17, #12
               	cbz	x17, <addr>
               	sub	sp, sp, #0x1, lsl #12   // =0x1000
               	str	xzr, [sp]
               	subs	x17, x17, #0x1
               	b.ne	<addr>
               	mov	sp, x8
               	mov	x1, #0x0                // =0
               	and	x9, x11, #0xfffffffffffffffc
               	lsl	x22, x9, #2
               	cmp	w1, w21
               	b.ge	<addr>
               	mov	x0, #0x0                // =0
               	cmp	x11, #0x8
               	b.lt	<addr>
               	madd	x10, x1, x13, x12
               	madd	x20, x1, x2, x7
               	add	x23, x20, x22
               	add	x24, x10, x22
               	cmp	x23, x10
               	cset	x23, ls
               	cmp	x24, x20
               	cset	x24, ls
               	orr	x23, x23, x24
               	cbz	x23, <addr>
               	mov	x0, #0x0                // =0
               	add	x23, x10, x0
               	ldr	q0, [x23]
               	neg	v0.4s, v0.4s
               	add	x23, x20, x0
               	str	q0, [x23]
               	add	x0, x0, #0x10
               	cmp	x0, x22
               	b.ne	<addr>
               	mov	x0, x9
               	cmp	w0, w11
               	b.ge	<addr>
               	madd	x10, x1, x2, x7
               	madd	x20, x1, x13, x12
               	ldrsw	x20, [x20, x0, lsl #2]
               	neg	x20, x20
               	str	w20, [x10, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, w11
               	b.lt	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, w21
               	b.lt	<addr>
               	mov	x1, #0x0                // =0
               	and	x9, x11, #0xfffffffffffffffc
               	lsl	x22, x9, #2
               	movi	v0.4s, #0x1
               	mov	x0, #0x0                // =0
               	cmp	x11, #0x8
               	b.lt	<addr>
               	madd	x10, x1, x13, x12
               	madd	x20, x1, x2, x8
               	add	x23, x20, x22
               	add	x24, x10, x22
               	cmp	x23, x10
               	cset	x23, ls
               	cmp	x24, x20
               	cset	x24, ls
               	orr	x23, x23, x24
               	cbz	x23, <addr>
               	mov	x0, #0x0                // =0
               	add	x23, x10, x0
               	ldr	q1, [x23]
               	add	v1.4s, v1.4s, v0.4s
               	add	x23, x20, x0
               	str	q1, [x23]
               	add	x0, x0, #0x10
               	cmp	x0, x22
               	b.ne	<addr>
               	mov	x0, x9
               	cmp	w0, w11
               	b.ge	<addr>
               	madd	x10, x1, x2, x8
               	madd	x20, x1, x13, x12
               	ldrsw	x20, [x20, x0, lsl #2]
               	add	x20, x20, #0x1
               	str	w20, [x10, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, w11
               	b.lt	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, #0x3
               	b.lt	<addr>
               	ldur	x16, [x29, #-0x18]
               	add	x0, x16, x2
               	sub	x1, x11, #0x1
               	mov	x9, #0x4d               // =77
               	str	w9, [x0, w1, sxtw #2]
               	lsl	x0, x11, #2
               	add	x20, x12, x0
               	mul	x1, x21, x11
               	lsl	x9, x1, #2
               	cmp	x25, x9
               	b.ne	<addr>
               	cmp	x13, x0
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	sub	sp, x29, #0x70
               	ldp	x29, x30, [sp, #0x70]
               	ldr	x28, [sp, #0x40]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x80
               	ret
               	add	x9, x11, x11, lsl #1
               	sxtw	x10, w9
               	lsl	x10, x10, #2
               	cmp	x27, x10
               	b.ne	<addr>
               	mul	x1, x1, x3
               	lsl	x1, x1, #3
               	cmp	x26, x1
               	b.ne	<addr>
               	lsl	x1, x3, #3
               	cmp	x4, x1
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	sub	sp, x29, #0x70
               	ldp	x29, x30, [sp, #0x70]
               	ldr	x28, [sp, #0x40]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x80
               	ret
               	lsl	x1, x11, #1
               	sxtw	x1, w1
               	lsl	x1, x1, #2
               	cmp	x28, x1
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	sub	sp, x29, #0x70
               	ldp	x29, x30, [sp, #0x70]
               	ldr	x28, [sp, #0x40]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x80
               	ret
               	sxtw	x1, w9
               	lsl	x1, x1, #2
               	ldur	x16, [x29, #-0x20]
               	cmp	x16, x1
               	b.ne	<addr>
               	add	x1, x12, x13, lsl #1
               	ldrsw	x1, [x1, #0xc]
               	cmp	w1, #0x17
               	b.ne	<addr>
               	add	x1, x15, x14, lsl #1
               	ldrsw	x1, [x1, #0x4]
               	cmp	w1, #0x2a
               	b.ne	<addr>
               	add	x1, x6, x5, lsl #1
               	add	x4, x4, x4, lsl #1
               	add	x1, x1, x4
               	ldr	x1, [x1, #0x8]
               	cmp	x1, #0xe7
               	b.ne	<addr>
               	add	x0, x20, x0
               	ldrsw	x0, [x0, #0x8]
               	cmp	w0, #0x16
               	b.eq	<addr>
               	mov	x0, #0x6                // =6
               	sub	sp, x29, #0x70
               	ldp	x29, x30, [sp, #0x70]
               	ldr	x28, [sp, #0x40]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x80
               	ret
               	add	x0, x7, x2
               	ldrsw	x0, [x0, #0x4]
               	cmn	w0, #0xb
               	b.ne	<addr>
               	add	x0, x8, x2, lsl #1
               	ldrsw	x0, [x0, #0xc]
               	cmp	w0, #0x18
               	b.eq	<addr>
               	mov	x0, #0x7                // =7
               	sub	sp, x29, #0x70
               	ldp	x29, x30, [sp, #0x70]
               	ldr	x28, [sp, #0x40]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x80
               	ret
               	add	x0, x12, x13
               	add	x0, x0, #0x8
               	sub	x0, x0, x12
               	asr	x1, x0, #63
               	add	x0, x0, x1, lsr #62
               	asr	x0, x0, #2
               	add	x1, x11, #0x2
               	sxtw	x1, w1
               	cmp	x0, x1
               	b.ne	<addr>
               	add	x0, x6, x5
               	sub	x0, x0, x6
               	asr	x1, x0, #63
               	add	x0, x0, x1, lsr #61
               	asr	x0, x0, #3
               	mul	x1, x11, x3
               	sxtw	x1, w1
               	cmp	x0, x1
               	b.eq	<addr>
               	mov	x0, #0x8                // =8
               	sub	sp, x29, #0x70
               	ldp	x29, x30, [sp, #0x70]
               	ldr	x28, [sp, #0x40]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x80
               	ret
               	lsl	x4, x11, #2
               	mov	x2, #0x0                // =0
               	mov	x1, x2
               	cmp	w2, w21
               	b.ge	<addr>
               	mov	x0, #0x0                // =0
               	cmp	w0, w11
               	b.ge	<addr>
               	madd	x5, x2, x4, x12
               	ldrsw	x5, [x5, x0, lsl #2]
               	add	x1, x1, x5
               	add	x0, x0, #0x1
               	cmp	w0, w11
               	b.lt	<addr>
               	add	x2, x2, #0x1
               	cmp	w2, w21
               	b.lt	<addr>
               	cmp	w1, #0x8a
               	b.ne	<addr>
               	lsl	x4, x11, #2
               	mov	x2, #0x0                // =0
               	mov	x1, x2
               	mov	x0, #0x0                // =0
               	cmp	w0, w11
               	b.ge	<addr>
               	madd	x5, x2, x4, x15
               	ldrsw	x5, [x5, x0, lsl #2]
               	add	x1, x1, x5
               	add	x0, x0, #0x1
               	cmp	w0, w11
               	b.lt	<addr>
               	add	x2, x2, #0x1
               	cmp	w2, #0x3
               	b.lt	<addr>
               	cmp	w1, #0x114
               	b.eq	<addr>
               	mov	x0, #0x9                // =9
               	sub	sp, x29, #0x70
               	ldp	x29, x30, [sp, #0x70]
               	ldr	x28, [sp, #0x40]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x80
               	ret
               	lsl	x0, x11, #2
               	mul	x1, x21, x0
               	cmp	x1, x25
               	b.ne	<addr>
               	add	x0, x12, x0, lsl #1
               	ldrsw	x0, [x0, #0xc]
               	cmp	w0, #0x17
               	b.ne	<addr>
               	lsl	x0, x3, #3
               	mul	x0, x11, x0
               	mul	x0, x21, x0
               	cmp	x0, x26
               	b.eq	<addr>
               	mov	x0, #0xb                // =11
               	sub	sp, x29, #0x70
               	ldp	x29, x30, [sp, #0x70]
               	ldr	x28, [sp, #0x40]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x80
               	ret
               	mov	x0, #0x0                // =0
               	sub	sp, x29, #0x70
               	ldp	x29, x30, [sp, #0x70]
               	ldr	x28, [sp, #0x40]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x80
               	ret
               	mov	x0, #0xa                // =10
               	sub	sp, x29, #0x70
               	ldp	x29, x30, [sp, #0x70]
               	ldr	x28, [sp, #0x40]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x80
               	ret
               	mov	x0, #0x5                // =5
               	sub	sp, x29, #0x70
               	ldp	x29, x30, [sp, #0x70]
               	ldr	x28, [sp, #0x40]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x80
               	ret
               	mov	x0, #0x2                // =2
               	sub	sp, x29, #0x70
               	ldp	x29, x30, [sp, #0x70]
               	ldr	x28, [sp, #0x40]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x80
               	ret
