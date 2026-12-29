
gcc_vector_compare_ops.aarch64:	file format elf64-littleaarch64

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
               	sub	sp, sp, #0x100
               	mov	x4, sp
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x4]
               	add	x5, sp, #0x10
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x5]
               	add	x1, sp, #0x20
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	add	x1, sp, #0x30
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	add	x1, sp, #0x40
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	add	x1, sp, #0x50
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	add	x1, sp, #0x60
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	add	x1, sp, #0x70
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	add	x1, sp, #0xd8
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	x16, [x0]
               	str	x16, [x1]
               	add	x1, sp, #0xe0
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	x16, [x0]
               	str	x16, [x1]
               	ldr	q2, [sp]
               	cmeq	v0.16b, v2.16b, v2.16b
               	smov	x0, v0.b[0]
               	cmn	x0, #0x1
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret
               	smov	x0, v0.b[1]
               	cmn	x0, #0x1
               	b.ne	<addr>
               	smov	x0, v0.b[2]
               	cmn	x0, #0x1
               	b.ne	<addr>
               	smov	x0, v0.b[3]
               	cmn	x0, #0x1
               	b.ne	<addr>
               	smov	x0, v0.b[4]
               	cmn	x0, #0x1
               	b.ne	<addr>
               	smov	x0, v0.b[5]
               	cmn	x0, #0x1
               	b.ne	<addr>
               	smov	x0, v0.b[6]
               	cmn	x0, #0x1
               	b.ne	<addr>
               	smov	x0, v0.b[7]
               	cmn	x0, #0x1
               	b.ne	<addr>
               	smov	x0, v0.b[8]
               	cmn	x0, #0x1
               	b.ne	<addr>
               	smov	x0, v0.b[9]
               	cmn	x0, #0x1
               	b.ne	<addr>
               	smov	x0, v0.b[10]
               	cmn	x0, #0x1
               	b.ne	<addr>
               	smov	x0, v0.b[11]
               	cmn	x0, #0x1
               	b.ne	<addr>
               	smov	x0, v0.b[12]
               	cmn	x0, #0x1
               	b.ne	<addr>
               	smov	x0, v0.b[13]
               	cmn	x0, #0x1
               	b.ne	<addr>
               	smov	x0, v0.b[14]
               	cmn	x0, #0x1
               	b.ne	<addr>
               	smov	x0, v0.b[15]
               	cmn	x0, #0x1
               	b.ne	<addr>
               	ldp	d0, d1, [sp, #0xd8]
               	cmhi	v0.8b, v1.8b, v0.8b
               	smov	x0, v0.b[0]
               	cmn	x0, #0x1
               	b.ne	<addr>
               	smov	x0, v0.b[1]
               	cbz	x0, <addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	q0, [sp, #0x10]
               	cmeq	v0.16b, v2.16b, v0.16b
               	str	q0, [sp, #0x80]
               	mov	x3, #0x0                // =0
               	add	x6, sp, #0xf0
               	mov	x1, x3
               	ldrb	w2, [x5, x1]
               	ldrb	w0, [x4, x1]
               	cmp	w0, w2
               	mov	x16, #-0x1              // =-1
               	csel	x0, x16, x3, eq
               	strb	w0, [x6, x1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x10
               	b.lt	<addr>
               	add	x16, sp, #0xf0
               	str	x16, [sp, #0x98]
               	ldrb	w1, [sp, #0x80]
               	ldrb	w0, [sp, #0xf0]
               	cmp	w1, w0
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w1, [sp, #0x81]
               	ldrb	w0, [sp, #0xf1]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x82]
               	ldrb	w0, [sp, #0xf2]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x83]
               	ldrb	w0, [sp, #0xf3]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x84]
               	ldrb	w0, [sp, #0xf4]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x85]
               	ldrb	w0, [sp, #0xf5]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x86]
               	ldrb	w0, [sp, #0xf6]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x87]
               	ldrb	w0, [sp, #0xf7]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x88]
               	ldrb	w0, [sp, #0xf8]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x89]
               	ldrb	w0, [sp, #0xf9]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8a]
               	ldrb	w0, [sp, #0xfa]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8b]
               	ldrb	w0, [sp, #0xfb]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8c]
               	ldrb	w0, [sp, #0xfc]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8d]
               	ldrb	w0, [sp, #0xfd]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8e]
               	ldrb	w0, [sp, #0xfe]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8f]
               	ldrb	w0, [sp, #0xff]
               	cmp	w1, w0
               	b.ne	<addr>
               	add	x16, sp, #0x10
               	str	x16, [sp, #0xb8]
               	ldrb	w1, [sp]
               	ldrb	w0, [sp, #0x10]
               	cmp	w1, w0
               	cset	x0, ne
               	mov	x2, #0x0                // =0
               	neg	x11, x0
               	ldrb	w1, [sp, #0x1]
               	ldrb	w0, [sp, #0x11]
               	cmp	w1, w0
               	cset	x0, ne
               	neg	x12, x0
               	ldrb	w1, [sp, #0x2]
               	ldrb	w0, [sp, #0x12]
               	cmp	w1, w0
               	cset	x0, ne
               	neg	x13, x0
               	ldrb	w1, [sp, #0x3]
               	ldrb	w0, [sp, #0x13]
               	cmp	w1, w0
               	cset	x0, ne
               	neg	x14, x0
               	ldrb	w1, [sp, #0x4]
               	ldrb	w0, [sp, #0x14]
               	cmp	w1, w0
               	cset	x0, ne
               	neg	x15, x0
               	ldrb	w1, [sp, #0x5]
               	ldrb	w0, [sp, #0x15]
               	cmp	w1, w0
               	cset	x0, ne
               	neg	x16, x0
               	str	x16, [sp, #0xc8]
               	ldrb	w1, [sp, #0x6]
               	ldrb	w0, [sp, #0x16]
               	cmp	w1, w0
               	cset	x0, ne
               	neg	x16, x0
               	str	x16, [sp, #0xc0]
               	ldrb	w1, [sp, #0x7]
               	ldrb	w0, [sp, #0x17]
               	cmp	w1, w0
               	cset	x0, ne
               	neg	x8, x0
               	ldrb	w1, [sp, #0x8]
               	ldrb	w0, [sp, #0x18]
               	cmp	w1, w0
               	cset	x0, ne
               	neg	x9, x0
               	ldrb	w1, [sp, #0x9]
               	ldrb	w0, [sp, #0x19]
               	cmp	w1, w0
               	cset	x0, ne
               	neg	x10, x0
               	ldrb	w1, [sp, #0xa]
               	ldrb	w0, [sp, #0x1a]
               	cmp	w1, w0
               	cset	x0, ne
               	neg	x6, x0
               	ldrb	w1, [sp, #0xb]
               	ldrb	w0, [sp, #0x1b]
               	cmp	w1, w0
               	cset	x0, ne
               	neg	x7, x0
               	ldrb	w1, [sp, #0xc]
               	ldrb	w0, [sp, #0x1c]
               	cmp	w1, w0
               	cset	x0, ne
               	neg	x4, x0
               	ldrb	w1, [sp, #0xd]
               	ldrb	w0, [sp, #0x1d]
               	cmp	w1, w0
               	cset	x0, ne
               	neg	x5, x0
               	ldrb	w1, [sp, #0xe]
               	ldrb	w0, [sp, #0x1e]
               	cmp	w1, w0
               	cset	x0, ne
               	neg	x3, x0
               	ldrb	w1, [sp, #0xf]
               	ldrb	w0, [sp, #0x1f]
               	cmp	w1, w0
               	cset	x0, ne
               	neg	x0, x0
               	and	x11, x11, #0xff
               	and	x12, x12, #0xff
               	and	x13, x13, #0xff
               	and	x14, x14, #0xff
               	and	x15, x15, #0xff
               	ldr	x16, [sp, #0xc8]
               	and	x16, x16, #0xff
               	str	x16, [sp, #0xc8]
               	ldr	x16, [sp, #0xc0]
               	and	x16, x16, #0xff
               	str	x16, [sp, #0xc0]
               	and	x8, x8, #0xff
               	and	x9, x9, #0xff
               	and	x10, x10, #0xff
               	and	x6, x6, #0xff
               	and	x7, x7, #0xff
               	and	x4, x4, #0xff
               	and	x16, x5, #0xff
               	str	x16, [sp, #0xb0]
               	and	x16, x3, #0xff
               	str	x16, [sp, #0xa8]
               	and	x16, x0, #0xff
               	str	x16, [sp, #0xa0]
               	mov	x3, sp
               	ldr	x16, [sp, #0xb8]
               	ldrb	w1, [x16, x2]
               	ldrb	w0, [x3, x2]
               	cmp	w0, w1
               	mov	x16, #-0x1              // =-1
               	csel	x0, x16, xzr, ne
               	ldr	x16, [sp, #0x98]
               	strb	w0, [x16, x2]
               	add	x2, x2, #0x1
               	cmp	w2, #0x10
               	b.lt	<addr>
               	add	x5, sp, #0xf0
               	ldrb	w0, [sp, #0xf0]
               	cmp	w11, w0
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w0, [sp, #0xf1]
               	cmp	w12, w0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xf2]
               	cmp	w13, w0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xf3]
               	cmp	w14, w0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xf4]
               	cmp	w15, w0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xf5]
               	ldr	x16, [sp, #0xc8]
               	cmp	w16, w0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xf6]
               	ldr	x16, [sp, #0xc0]
               	cmp	w16, w0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xf7]
               	cmp	w8, w0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xf8]
               	cmp	w9, w0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xf9]
               	cmp	w10, w0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xfa]
               	cmp	w6, w0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xfb]
               	cmp	w7, w0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xfc]
               	cmp	w4, w0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xfd]
               	ldr	x16, [sp, #0xb0]
               	cmp	w16, w0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xfe]
               	ldr	x16, [sp, #0xa8]
               	cmp	w16, w0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xff]
               	ldr	x16, [sp, #0xa0]
               	cmp	w16, w0
               	b.ne	<addr>
               	mov	x3, sp
               	add	x4, sp, #0x10
               	ldp	q0, q1, [sp]
               	cmhi	v0.16b, v1.16b, v0.16b
               	str	q0, [sp, #0x80]
               	mov	x1, #0x0                // =0
               	ldrb	w2, [x4, x1]
               	ldrb	w0, [x3, x1]
               	cmp	w0, w2
               	mov	x16, #-0x1              // =-1
               	csel	x0, x16, xzr, lt
               	strb	w0, [x5, x1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x10
               	b.lt	<addr>
               	add	x5, sp, #0xf0
               	ldrb	w1, [sp, #0x80]
               	ldrb	w0, [sp, #0xf0]
               	cmp	w1, w0
               	b.eq	<addr>
               	mov	x0, #0x6                // =6
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w1, [sp, #0x81]
               	ldrb	w0, [sp, #0xf1]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x82]
               	ldrb	w0, [sp, #0xf2]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x83]
               	ldrb	w0, [sp, #0xf3]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x84]
               	ldrb	w0, [sp, #0xf4]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x85]
               	ldrb	w0, [sp, #0xf5]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x86]
               	ldrb	w0, [sp, #0xf6]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x87]
               	ldrb	w0, [sp, #0xf7]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x88]
               	ldrb	w0, [sp, #0xf8]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x89]
               	ldrb	w0, [sp, #0xf9]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8a]
               	ldrb	w0, [sp, #0xfa]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8b]
               	ldrb	w0, [sp, #0xfb]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8c]
               	ldrb	w0, [sp, #0xfc]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8d]
               	ldrb	w0, [sp, #0xfd]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8e]
               	ldrb	w0, [sp, #0xfe]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8f]
               	ldrb	w0, [sp, #0xff]
               	cmp	w1, w0
               	b.ne	<addr>
               	mov	x3, sp
               	add	x4, sp, #0x10
               	ldp	q0, q1, [sp]
               	cmhs	v0.16b, v1.16b, v0.16b
               	str	q0, [sp, #0x80]
               	mov	x1, #0x0                // =0
               	ldrb	w2, [x4, x1]
               	ldrb	w0, [x3, x1]
               	cmp	w0, w2
               	mov	x16, #-0x1              // =-1
               	csel	x0, x16, xzr, le
               	strb	w0, [x5, x1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x10
               	b.lt	<addr>
               	add	x5, sp, #0xf0
               	ldrb	w1, [sp, #0x80]
               	ldrb	w0, [sp, #0xf0]
               	cmp	w1, w0
               	b.eq	<addr>
               	mov	x0, #0x7                // =7
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w1, [sp, #0x81]
               	ldrb	w0, [sp, #0xf1]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x82]
               	ldrb	w0, [sp, #0xf2]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x83]
               	ldrb	w0, [sp, #0xf3]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x84]
               	ldrb	w0, [sp, #0xf4]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x85]
               	ldrb	w0, [sp, #0xf5]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x86]
               	ldrb	w0, [sp, #0xf6]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x87]
               	ldrb	w0, [sp, #0xf7]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x88]
               	ldrb	w0, [sp, #0xf8]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x89]
               	ldrb	w0, [sp, #0xf9]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8a]
               	ldrb	w0, [sp, #0xfa]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8b]
               	ldrb	w0, [sp, #0xfb]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8c]
               	ldrb	w0, [sp, #0xfc]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8d]
               	ldrb	w0, [sp, #0xfd]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8e]
               	ldrb	w0, [sp, #0xfe]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8f]
               	ldrb	w0, [sp, #0xff]
               	cmp	w1, w0
               	b.ne	<addr>
               	mov	x3, sp
               	add	x4, sp, #0x10
               	ldp	q1, q0, [sp]
               	cmhi	v0.16b, v1.16b, v0.16b
               	str	q0, [sp, #0x80]
               	mov	x1, #0x0                // =0
               	ldrb	w2, [x4, x1]
               	ldrb	w0, [x3, x1]
               	cmp	w0, w2
               	mov	x16, #-0x1              // =-1
               	csel	x0, x16, xzr, gt
               	strb	w0, [x5, x1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x10
               	b.lt	<addr>
               	add	x5, sp, #0xf0
               	ldrb	w1, [sp, #0x80]
               	ldrb	w0, [sp, #0xf0]
               	cmp	w1, w0
               	b.eq	<addr>
               	mov	x0, #0x8                // =8
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w1, [sp, #0x81]
               	ldrb	w0, [sp, #0xf1]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x82]
               	ldrb	w0, [sp, #0xf2]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x83]
               	ldrb	w0, [sp, #0xf3]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x84]
               	ldrb	w0, [sp, #0xf4]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x85]
               	ldrb	w0, [sp, #0xf5]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x86]
               	ldrb	w0, [sp, #0xf6]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x87]
               	ldrb	w0, [sp, #0xf7]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x88]
               	ldrb	w0, [sp, #0xf8]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x89]
               	ldrb	w0, [sp, #0xf9]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8a]
               	ldrb	w0, [sp, #0xfa]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8b]
               	ldrb	w0, [sp, #0xfb]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8c]
               	ldrb	w0, [sp, #0xfc]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8d]
               	ldrb	w0, [sp, #0xfd]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8e]
               	ldrb	w0, [sp, #0xfe]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8f]
               	ldrb	w0, [sp, #0xff]
               	cmp	w1, w0
               	b.ne	<addr>
               	mov	x3, sp
               	add	x4, sp, #0x10
               	ldp	q1, q0, [sp]
               	cmhs	v0.16b, v1.16b, v0.16b
               	str	q0, [sp, #0x80]
               	mov	x1, #0x0                // =0
               	ldrb	w2, [x4, x1]
               	ldrb	w0, [x3, x1]
               	cmp	w0, w2
               	mov	x16, #-0x1              // =-1
               	csel	x0, x16, xzr, ge
               	strb	w0, [x5, x1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x10
               	b.lt	<addr>
               	add	x5, sp, #0xf0
               	ldrb	w1, [sp, #0x80]
               	ldrb	w0, [sp, #0xf0]
               	cmp	w1, w0
               	b.eq	<addr>
               	mov	x0, #0x9                // =9
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w1, [sp, #0x81]
               	ldrb	w0, [sp, #0xf1]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x82]
               	ldrb	w0, [sp, #0xf2]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x83]
               	ldrb	w0, [sp, #0xf3]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x84]
               	ldrb	w0, [sp, #0xf4]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x85]
               	ldrb	w0, [sp, #0xf5]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x86]
               	ldrb	w0, [sp, #0xf6]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x87]
               	ldrb	w0, [sp, #0xf7]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x88]
               	ldrb	w0, [sp, #0xf8]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x89]
               	ldrb	w0, [sp, #0xf9]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8a]
               	ldrb	w0, [sp, #0xfa]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8b]
               	ldrb	w0, [sp, #0xfb]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8c]
               	ldrb	w0, [sp, #0xfc]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8d]
               	ldrb	w0, [sp, #0xfd]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8e]
               	ldrb	w0, [sp, #0xfe]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8f]
               	ldrb	w0, [sp, #0xff]
               	cmp	w1, w0
               	b.ne	<addr>
               	add	x3, sp, #0x20
               	add	x4, sp, #0x30
               	ldp	q1, q0, [sp, #0x20]
               	cmeq	v0.16b, v1.16b, v0.16b
               	str	q0, [sp, #0x80]
               	mov	x1, #0x0                // =0
               	ldrsb	x2, [x4, x1]
               	ldrsb	x0, [x3, x1]
               	cmp	w0, w2
               	mov	x16, #-0x1              // =-1
               	csel	x0, x16, xzr, eq
               	strb	w0, [x5, x1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x10
               	b.lt	<addr>
               	add	x16, sp, #0xf0
               	str	x16, [sp, #0x98]
               	ldrb	w1, [sp, #0x80]
               	ldrb	w0, [sp, #0xf0]
               	cmp	w1, w0
               	b.eq	<addr>
               	mov	x0, #0xa                // =10
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w1, [sp, #0x81]
               	ldrb	w0, [sp, #0xf1]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x82]
               	ldrb	w0, [sp, #0xf2]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x83]
               	ldrb	w0, [sp, #0xf3]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x84]
               	ldrb	w0, [sp, #0xf4]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x85]
               	ldrb	w0, [sp, #0xf5]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x86]
               	ldrb	w0, [sp, #0xf6]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x87]
               	ldrb	w0, [sp, #0xf7]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x88]
               	ldrb	w0, [sp, #0xf8]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x89]
               	ldrb	w0, [sp, #0xf9]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8a]
               	ldrb	w0, [sp, #0xfa]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8b]
               	ldrb	w0, [sp, #0xfb]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8c]
               	ldrb	w0, [sp, #0xfc]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8d]
               	ldrb	w0, [sp, #0xfd]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8e]
               	ldrb	w0, [sp, #0xfe]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8f]
               	ldrb	w0, [sp, #0xff]
               	cmp	w1, w0
               	b.ne	<addr>
               	add	x16, sp, #0x30
               	str	x16, [sp, #0xb8]
               	ldrsb	x1, [sp, #0x20]
               	ldrsb	x0, [sp, #0x30]
               	cmp	w1, w0
               	cset	x0, ne
               	mov	x2, #0x0                // =0
               	neg	x11, x0
               	ldrsb	x1, [sp, #0x21]
               	ldrsb	x0, [sp, #0x31]
               	cmp	w1, w0
               	cset	x0, ne
               	neg	x12, x0
               	ldrsb	x1, [sp, #0x22]
               	ldrsb	x0, [sp, #0x32]
               	cmp	w1, w0
               	cset	x0, ne
               	neg	x13, x0
               	ldrsb	x1, [sp, #0x23]
               	ldrsb	x0, [sp, #0x33]
               	cmp	w1, w0
               	cset	x0, ne
               	neg	x14, x0
               	ldrsb	x1, [sp, #0x24]
               	ldrsb	x0, [sp, #0x34]
               	cmp	w1, w0
               	cset	x0, ne
               	neg	x15, x0
               	ldrsb	x1, [sp, #0x25]
               	ldrsb	x0, [sp, #0x35]
               	cmp	w1, w0
               	cset	x0, ne
               	neg	x16, x0
               	str	x16, [sp, #0xc8]
               	ldrsb	x1, [sp, #0x26]
               	ldrsb	x0, [sp, #0x36]
               	cmp	w1, w0
               	cset	x0, ne
               	neg	x16, x0
               	str	x16, [sp, #0xc0]
               	ldrsb	x1, [sp, #0x27]
               	ldrsb	x0, [sp, #0x37]
               	cmp	w1, w0
               	cset	x0, ne
               	neg	x8, x0
               	ldrsb	x1, [sp, #0x28]
               	ldrsb	x0, [sp, #0x38]
               	cmp	w1, w0
               	cset	x0, ne
               	neg	x9, x0
               	ldrsb	x1, [sp, #0x29]
               	ldrsb	x0, [sp, #0x39]
               	cmp	w1, w0
               	cset	x0, ne
               	neg	x10, x0
               	ldrsb	x1, [sp, #0x2a]
               	ldrsb	x0, [sp, #0x3a]
               	cmp	w1, w0
               	cset	x0, ne
               	neg	x6, x0
               	ldrsb	x1, [sp, #0x2b]
               	ldrsb	x0, [sp, #0x3b]
               	cmp	w1, w0
               	cset	x0, ne
               	neg	x7, x0
               	ldrsb	x1, [sp, #0x2c]
               	ldrsb	x0, [sp, #0x3c]
               	cmp	w1, w0
               	cset	x0, ne
               	neg	x4, x0
               	ldrsb	x1, [sp, #0x2d]
               	ldrsb	x0, [sp, #0x3d]
               	cmp	w1, w0
               	cset	x0, ne
               	neg	x5, x0
               	ldrsb	x1, [sp, #0x2e]
               	ldrsb	x0, [sp, #0x3e]
               	cmp	w1, w0
               	cset	x0, ne
               	neg	x3, x0
               	ldrsb	x1, [sp, #0x2f]
               	ldrsb	x0, [sp, #0x3f]
               	cmp	w1, w0
               	cset	x0, ne
               	neg	x0, x0
               	and	x11, x11, #0xff
               	and	x12, x12, #0xff
               	and	x13, x13, #0xff
               	and	x14, x14, #0xff
               	and	x15, x15, #0xff
               	ldr	x16, [sp, #0xc8]
               	and	x16, x16, #0xff
               	str	x16, [sp, #0xc8]
               	ldr	x16, [sp, #0xc0]
               	and	x16, x16, #0xff
               	str	x16, [sp, #0xc0]
               	and	x8, x8, #0xff
               	and	x9, x9, #0xff
               	and	x10, x10, #0xff
               	and	x6, x6, #0xff
               	and	x7, x7, #0xff
               	and	x4, x4, #0xff
               	and	x16, x5, #0xff
               	str	x16, [sp, #0xb0]
               	and	x16, x3, #0xff
               	str	x16, [sp, #0xa8]
               	and	x16, x0, #0xff
               	str	x16, [sp, #0xa0]
               	add	x3, sp, #0x20
               	ldr	x16, [sp, #0xb8]
               	ldrsb	x1, [x16, x2]
               	ldrsb	x0, [x3, x2]
               	cmp	w0, w1
               	mov	x16, #-0x1              // =-1
               	csel	x0, x16, xzr, ne
               	ldr	x16, [sp, #0x98]
               	strb	w0, [x16, x2]
               	add	x2, x2, #0x1
               	cmp	w2, #0x10
               	b.lt	<addr>
               	add	x5, sp, #0xf0
               	ldrb	w0, [sp, #0xf0]
               	cmp	w11, w0
               	b.eq	<addr>
               	mov	x0, #0xb                // =11
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w0, [sp, #0xf1]
               	cmp	w12, w0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xf2]
               	cmp	w13, w0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xf3]
               	cmp	w14, w0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xf4]
               	cmp	w15, w0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xf5]
               	ldr	x16, [sp, #0xc8]
               	cmp	w16, w0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xf6]
               	ldr	x16, [sp, #0xc0]
               	cmp	w16, w0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xf7]
               	cmp	w8, w0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xf8]
               	cmp	w9, w0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xf9]
               	cmp	w10, w0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xfa]
               	cmp	w6, w0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xfb]
               	cmp	w7, w0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xfc]
               	cmp	w4, w0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xfd]
               	ldr	x16, [sp, #0xb0]
               	cmp	w16, w0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xfe]
               	ldr	x16, [sp, #0xa8]
               	cmp	w16, w0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xff]
               	ldr	x16, [sp, #0xa0]
               	cmp	w16, w0
               	b.ne	<addr>
               	add	x3, sp, #0x20
               	add	x4, sp, #0x30
               	ldp	q0, q1, [sp, #0x20]
               	cmgt	v0.16b, v1.16b, v0.16b
               	str	q0, [sp, #0x80]
               	mov	x1, #0x0                // =0
               	ldrsb	x2, [x4, x1]
               	ldrsb	x0, [x3, x1]
               	cmp	w0, w2
               	mov	x16, #-0x1              // =-1
               	csel	x0, x16, xzr, lt
               	strb	w0, [x5, x1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x10
               	b.lt	<addr>
               	add	x5, sp, #0xf0
               	ldrb	w1, [sp, #0x80]
               	ldrb	w0, [sp, #0xf0]
               	cmp	w1, w0
               	b.eq	<addr>
               	mov	x0, #0xc                // =12
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w1, [sp, #0x81]
               	ldrb	w0, [sp, #0xf1]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x82]
               	ldrb	w0, [sp, #0xf2]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x83]
               	ldrb	w0, [sp, #0xf3]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x84]
               	ldrb	w0, [sp, #0xf4]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x85]
               	ldrb	w0, [sp, #0xf5]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x86]
               	ldrb	w0, [sp, #0xf6]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x87]
               	ldrb	w0, [sp, #0xf7]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x88]
               	ldrb	w0, [sp, #0xf8]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x89]
               	ldrb	w0, [sp, #0xf9]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8a]
               	ldrb	w0, [sp, #0xfa]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8b]
               	ldrb	w0, [sp, #0xfb]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8c]
               	ldrb	w0, [sp, #0xfc]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8d]
               	ldrb	w0, [sp, #0xfd]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8e]
               	ldrb	w0, [sp, #0xfe]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8f]
               	ldrb	w0, [sp, #0xff]
               	cmp	w1, w0
               	b.ne	<addr>
               	add	x3, sp, #0x20
               	add	x4, sp, #0x30
               	ldp	q0, q1, [sp, #0x20]
               	cmge	v0.16b, v1.16b, v0.16b
               	str	q0, [sp, #0x80]
               	mov	x1, #0x0                // =0
               	ldrsb	x2, [x4, x1]
               	ldrsb	x0, [x3, x1]
               	cmp	w0, w2
               	mov	x16, #-0x1              // =-1
               	csel	x0, x16, xzr, le
               	strb	w0, [x5, x1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x10
               	b.lt	<addr>
               	add	x5, sp, #0xf0
               	ldrb	w1, [sp, #0x80]
               	ldrb	w0, [sp, #0xf0]
               	cmp	w1, w0
               	b.eq	<addr>
               	mov	x0, #0xd                // =13
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w1, [sp, #0x81]
               	ldrb	w0, [sp, #0xf1]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x82]
               	ldrb	w0, [sp, #0xf2]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x83]
               	ldrb	w0, [sp, #0xf3]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x84]
               	ldrb	w0, [sp, #0xf4]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x85]
               	ldrb	w0, [sp, #0xf5]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x86]
               	ldrb	w0, [sp, #0xf6]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x87]
               	ldrb	w0, [sp, #0xf7]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x88]
               	ldrb	w0, [sp, #0xf8]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x89]
               	ldrb	w0, [sp, #0xf9]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8a]
               	ldrb	w0, [sp, #0xfa]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8b]
               	ldrb	w0, [sp, #0xfb]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8c]
               	ldrb	w0, [sp, #0xfc]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8d]
               	ldrb	w0, [sp, #0xfd]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8e]
               	ldrb	w0, [sp, #0xfe]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8f]
               	ldrb	w0, [sp, #0xff]
               	cmp	w1, w0
               	b.ne	<addr>
               	add	x3, sp, #0x20
               	add	x4, sp, #0x30
               	ldp	q1, q0, [sp, #0x20]
               	cmgt	v0.16b, v1.16b, v0.16b
               	str	q0, [sp, #0x80]
               	mov	x1, #0x0                // =0
               	ldrsb	x2, [x4, x1]
               	ldrsb	x0, [x3, x1]
               	cmp	w0, w2
               	mov	x16, #-0x1              // =-1
               	csel	x0, x16, xzr, gt
               	strb	w0, [x5, x1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x10
               	b.lt	<addr>
               	add	x5, sp, #0xf0
               	ldrb	w1, [sp, #0x80]
               	ldrb	w0, [sp, #0xf0]
               	cmp	w1, w0
               	b.eq	<addr>
               	mov	x0, #0xe                // =14
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w1, [sp, #0x81]
               	ldrb	w0, [sp, #0xf1]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x82]
               	ldrb	w0, [sp, #0xf2]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x83]
               	ldrb	w0, [sp, #0xf3]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x84]
               	ldrb	w0, [sp, #0xf4]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x85]
               	ldrb	w0, [sp, #0xf5]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x86]
               	ldrb	w0, [sp, #0xf6]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x87]
               	ldrb	w0, [sp, #0xf7]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x88]
               	ldrb	w0, [sp, #0xf8]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x89]
               	ldrb	w0, [sp, #0xf9]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8a]
               	ldrb	w0, [sp, #0xfa]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8b]
               	ldrb	w0, [sp, #0xfb]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8c]
               	ldrb	w0, [sp, #0xfc]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8d]
               	ldrb	w0, [sp, #0xfd]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8e]
               	ldrb	w0, [sp, #0xfe]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8f]
               	ldrb	w0, [sp, #0xff]
               	cmp	w1, w0
               	b.ne	<addr>
               	add	x3, sp, #0x20
               	add	x4, sp, #0x30
               	ldp	q1, q0, [sp, #0x20]
               	cmge	v0.16b, v1.16b, v0.16b
               	str	q0, [sp, #0x80]
               	mov	x1, #0x0                // =0
               	ldrsb	x2, [x4, x1]
               	ldrsb	x0, [x3, x1]
               	cmp	w0, w2
               	mov	x16, #-0x1              // =-1
               	csel	x0, x16, xzr, ge
               	strb	w0, [x5, x1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x10
               	b.lt	<addr>
               	add	x5, sp, #0xf0
               	ldrb	w1, [sp, #0x80]
               	ldrb	w0, [sp, #0xf0]
               	cmp	w1, w0
               	b.eq	<addr>
               	mov	x0, #0xf                // =15
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w1, [sp, #0x81]
               	ldrb	w0, [sp, #0xf1]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x82]
               	ldrb	w0, [sp, #0xf2]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x83]
               	ldrb	w0, [sp, #0xf3]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x84]
               	ldrb	w0, [sp, #0xf4]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x85]
               	ldrb	w0, [sp, #0xf5]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x86]
               	ldrb	w0, [sp, #0xf6]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x87]
               	ldrb	w0, [sp, #0xf7]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x88]
               	ldrb	w0, [sp, #0xf8]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x89]
               	ldrb	w0, [sp, #0xf9]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8a]
               	ldrb	w0, [sp, #0xfa]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8b]
               	ldrb	w0, [sp, #0xfb]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8c]
               	ldrb	w0, [sp, #0xfc]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8d]
               	ldrb	w0, [sp, #0xfd]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8e]
               	ldrb	w0, [sp, #0xfe]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8f]
               	ldrb	w0, [sp, #0xff]
               	cmp	w1, w0
               	b.ne	<addr>
               	add	x3, sp, #0x40
               	add	x4, sp, #0x50
               	ldp	q1, q0, [sp, #0x40]
               	cmeq	v0.8h, v1.8h, v0.8h
               	str	q0, [sp, #0x80]
               	mov	x1, #0x0                // =0
               	ldrh	w2, [x4, x1, lsl #1]
               	ldrh	w0, [x3, x1, lsl #1]
               	cmp	w0, w2
               	mov	x16, #-0x1              // =-1
               	csel	x0, x16, xzr, eq
               	strh	w0, [x5, x1, lsl #1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x8
               	b.lt	<addr>
               	add	x5, sp, #0xf0
               	ldrb	w1, [sp, #0x80]
               	ldrb	w0, [sp, #0xf0]
               	cmp	w1, w0
               	b.eq	<addr>
               	mov	x0, #0x10               // =16
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w1, [sp, #0x81]
               	ldrb	w0, [sp, #0xf1]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x82]
               	ldrb	w0, [sp, #0xf2]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x83]
               	ldrb	w0, [sp, #0xf3]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x84]
               	ldrb	w0, [sp, #0xf4]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x85]
               	ldrb	w0, [sp, #0xf5]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x86]
               	ldrb	w0, [sp, #0xf6]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x87]
               	ldrb	w0, [sp, #0xf7]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x88]
               	ldrb	w0, [sp, #0xf8]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x89]
               	ldrb	w0, [sp, #0xf9]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8a]
               	ldrb	w0, [sp, #0xfa]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8b]
               	ldrb	w0, [sp, #0xfb]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8c]
               	ldrb	w0, [sp, #0xfc]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8d]
               	ldrb	w0, [sp, #0xfd]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8e]
               	ldrb	w0, [sp, #0xfe]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8f]
               	ldrb	w0, [sp, #0xff]
               	cmp	w1, w0
               	b.ne	<addr>
               	add	x3, sp, #0x40
               	add	x4, sp, #0x50
               	ldp	q0, q1, [sp, #0x40]
               	cmhi	v0.8h, v1.8h, v0.8h
               	str	q0, [sp, #0x80]
               	mov	x1, #0x0                // =0
               	ldrh	w2, [x4, x1, lsl #1]
               	ldrh	w0, [x3, x1, lsl #1]
               	cmp	w0, w2
               	mov	x16, #-0x1              // =-1
               	csel	x0, x16, xzr, lt
               	strh	w0, [x5, x1, lsl #1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x8
               	b.lt	<addr>
               	add	x5, sp, #0xf0
               	ldrb	w1, [sp, #0x80]
               	ldrb	w0, [sp, #0xf0]
               	cmp	w1, w0
               	b.eq	<addr>
               	mov	x0, #0x11               // =17
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w1, [sp, #0x81]
               	ldrb	w0, [sp, #0xf1]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x82]
               	ldrb	w0, [sp, #0xf2]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x83]
               	ldrb	w0, [sp, #0xf3]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x84]
               	ldrb	w0, [sp, #0xf4]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x85]
               	ldrb	w0, [sp, #0xf5]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x86]
               	ldrb	w0, [sp, #0xf6]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x87]
               	ldrb	w0, [sp, #0xf7]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x88]
               	ldrb	w0, [sp, #0xf8]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x89]
               	ldrb	w0, [sp, #0xf9]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8a]
               	ldrb	w0, [sp, #0xfa]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8b]
               	ldrb	w0, [sp, #0xfb]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8c]
               	ldrb	w0, [sp, #0xfc]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8d]
               	ldrb	w0, [sp, #0xfd]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8e]
               	ldrb	w0, [sp, #0xfe]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8f]
               	ldrb	w0, [sp, #0xff]
               	cmp	w1, w0
               	b.ne	<addr>
               	add	x3, sp, #0x40
               	add	x4, sp, #0x50
               	ldp	q1, q0, [sp, #0x40]
               	cmhs	v0.8h, v1.8h, v0.8h
               	str	q0, [sp, #0x80]
               	mov	x1, #0x0                // =0
               	ldrh	w2, [x4, x1, lsl #1]
               	ldrh	w0, [x3, x1, lsl #1]
               	cmp	w0, w2
               	mov	x16, #-0x1              // =-1
               	csel	x0, x16, xzr, ge
               	strh	w0, [x5, x1, lsl #1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x8
               	b.lt	<addr>
               	add	x16, sp, #0xf0
               	str	x16, [sp, #0x98]
               	ldrb	w1, [sp, #0x80]
               	ldrb	w0, [sp, #0xf0]
               	cmp	w1, w0
               	b.eq	<addr>
               	mov	x0, #0x12               // =18
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w1, [sp, #0x81]
               	ldrb	w0, [sp, #0xf1]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x82]
               	ldrb	w0, [sp, #0xf2]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x83]
               	ldrb	w0, [sp, #0xf3]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x84]
               	ldrb	w0, [sp, #0xf4]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x85]
               	ldrb	w0, [sp, #0xf5]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x86]
               	ldrb	w0, [sp, #0xf6]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x87]
               	ldrb	w0, [sp, #0xf7]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x88]
               	ldrb	w0, [sp, #0xf8]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x89]
               	ldrb	w0, [sp, #0xf9]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8a]
               	ldrb	w0, [sp, #0xfa]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8b]
               	ldrb	w0, [sp, #0xfb]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8c]
               	ldrb	w0, [sp, #0xfc]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8d]
               	ldrb	w0, [sp, #0xfd]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8e]
               	ldrb	w0, [sp, #0xfe]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8f]
               	ldrb	w0, [sp, #0xff]
               	cmp	w1, w0
               	b.ne	<addr>
               	add	x10, sp, #0x60
               	add	x11, sp, #0x70
               	ldrsh	x1, [sp, #0x60]
               	ldrsh	x0, [sp, #0x70]
               	cmp	w1, w0
               	cset	x0, ne
               	mov	x2, #0x0                // =0
               	neg	x6, x0
               	ldrsh	x1, [sp, #0x62]
               	ldrsh	x0, [sp, #0x72]
               	cmp	w1, w0
               	cset	x0, ne
               	neg	x7, x0
               	ldrsh	x1, [sp, #0x64]
               	ldrsh	x0, [sp, #0x74]
               	cmp	w1, w0
               	cset	x0, ne
               	neg	x8, x0
               	ldrsh	x1, [sp, #0x66]
               	ldrsh	x0, [sp, #0x76]
               	cmp	w1, w0
               	cset	x0, ne
               	neg	x9, x0
               	ldrsh	x1, [sp, #0x68]
               	ldrsh	x0, [sp, #0x78]
               	cmp	w1, w0
               	cset	x0, ne
               	neg	x3, x0
               	ldrsh	x1, [sp, #0x6a]
               	ldrsh	x0, [sp, #0x7a]
               	cmp	w1, w0
               	cset	x0, ne
               	neg	x4, x0
               	ldrsh	x1, [sp, #0x6c]
               	ldrsh	x0, [sp, #0x7c]
               	cmp	w1, w0
               	cset	x0, ne
               	neg	x5, x0
               	ldrsh	x1, [sp, #0x6e]
               	ldrsh	x0, [sp, #0x7e]
               	cmp	w1, w0
               	cset	x0, ne
               	neg	x1, x0
               	and	x0, x6, #0xffff
               	and	x6, x0, #0xff
               	lsr	x12, x0, #8
               	and	x0, x7, #0xffff
               	and	x7, x0, #0xff
               	lsr	x13, x0, #8
               	and	x0, x8, #0xffff
               	and	x8, x0, #0xff
               	lsr	x14, x0, #8
               	and	x0, x9, #0xffff
               	and	x9, x0, #0xff
               	lsr	x15, x0, #8
               	and	x0, x3, #0xffff
               	and	x3, x0, #0xff
               	lsr	x16, x0, #8
               	str	x16, [sp, #0xc8]
               	and	x0, x4, #0xffff
               	and	x4, x0, #0xff
               	lsr	x16, x0, #8
               	str	x16, [sp, #0xc0]
               	and	x0, x5, #0xffff
               	and	x16, x0, #0xff
               	str	x16, [sp, #0xb8]
               	lsr	x16, x0, #8
               	str	x16, [sp, #0xb0]
               	and	x0, x1, #0xffff
               	and	x16, x0, #0xff
               	str	x16, [sp, #0xa8]
               	lsr	x16, x0, #8
               	str	x16, [sp, #0xa0]
               	ldrsh	x1, [x11, x2, lsl #1]
               	ldrsh	x0, [x10, x2, lsl #1]
               	cmp	w0, w1
               	mov	x16, #-0x1              // =-1
               	csel	x0, x16, xzr, ne
               	ldr	x16, [sp, #0x98]
               	strh	w0, [x16, x2, lsl #1]
               	add	x2, x2, #0x1
               	cmp	w2, #0x8
               	b.lt	<addr>
               	add	x5, sp, #0xf0
               	ldrb	w0, [sp, #0xf0]
               	cmp	w6, w0
               	b.eq	<addr>
               	mov	x0, #0x13               // =19
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w0, [sp, #0xf1]
               	cmp	w12, w0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xf2]
               	cmp	w7, w0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xf3]
               	cmp	w13, w0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xf4]
               	cmp	w8, w0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xf5]
               	cmp	w14, w0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xf6]
               	cmp	w9, w0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xf7]
               	cmp	w15, w0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xf8]
               	cmp	w3, w0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xf9]
               	ldr	x16, [sp, #0xc8]
               	cmp	w16, w0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xfa]
               	cmp	w4, w0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xfb]
               	ldr	x16, [sp, #0xc0]
               	cmp	w16, w0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xfc]
               	ldr	x16, [sp, #0xb8]
               	cmp	w16, w0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xfd]
               	ldr	x16, [sp, #0xb0]
               	cmp	w16, w0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xfe]
               	ldr	x16, [sp, #0xa8]
               	cmp	w16, w0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xff]
               	ldr	x16, [sp, #0xa0]
               	cmp	w16, w0
               	b.ne	<addr>
               	add	x3, sp, #0x60
               	add	x4, sp, #0x70
               	ldp	q0, q1, [sp, #0x60]
               	cmge	v0.8h, v1.8h, v0.8h
               	str	q0, [sp, #0x80]
               	mov	x1, #0x0                // =0
               	ldrsh	x2, [x4, x1, lsl #1]
               	ldrsh	x0, [x3, x1, lsl #1]
               	cmp	w0, w2
               	mov	x16, #-0x1              // =-1
               	csel	x0, x16, xzr, le
               	strh	w0, [x5, x1, lsl #1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x8
               	b.lt	<addr>
               	add	x5, sp, #0xf0
               	ldrb	w1, [sp, #0x80]
               	ldrb	w0, [sp, #0xf0]
               	cmp	w1, w0
               	b.eq	<addr>
               	mov	x0, #0x14               // =20
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w1, [sp, #0x81]
               	ldrb	w0, [sp, #0xf1]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x82]
               	ldrb	w0, [sp, #0xf2]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x83]
               	ldrb	w0, [sp, #0xf3]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x84]
               	ldrb	w0, [sp, #0xf4]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x85]
               	ldrb	w0, [sp, #0xf5]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x86]
               	ldrb	w0, [sp, #0xf6]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x87]
               	ldrb	w0, [sp, #0xf7]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x88]
               	ldrb	w0, [sp, #0xf8]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x89]
               	ldrb	w0, [sp, #0xf9]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8a]
               	ldrb	w0, [sp, #0xfa]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8b]
               	ldrb	w0, [sp, #0xfb]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8c]
               	ldrb	w0, [sp, #0xfc]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8d]
               	ldrb	w0, [sp, #0xfd]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8e]
               	ldrb	w0, [sp, #0xfe]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x8f]
               	ldrb	w0, [sp, #0xff]
               	cmp	w1, w0
               	b.ne	<addr>
               	add	x3, sp, #0x60
               	add	x4, sp, #0x70
               	ldp	q1, q0, [sp, #0x60]
               	cmgt	v0.8h, v1.8h, v0.8h
               	str	q0, [sp, #0x80]
               	mov	x1, #0x0                // =0
               	ldrsh	x2, [x4, x1, lsl #1]
               	ldrsh	x0, [x3, x1, lsl #1]
               	cmp	w0, w2
               	mov	x16, #-0x1              // =-1
               	csel	x0, x16, xzr, gt
               	strh	w0, [x5, x1, lsl #1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x8
               	b.lt	<addr>
               	add	x4, sp, #0x80
               	add	x3, sp, #0xf0
               	mov	x0, #0x0                // =0
               	ldrb	w2, [x4, x0]
               	ldrb	w1, [x3, x0]
               	cmp	w2, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	movi	d0, #0x000000ffffffff
               	add	x4, sp, #0x80
               	str	q0, [sp, #0x80]
               	add	x3, sp, #0xf0
               	mov	x0, #0xffffffff         // =4294967295
               	mov	x1, #0x0                // =0
               	str	x0, [sp, #0xf0]
               	str	xzr, [sp, #0xf8]
               	ldrb	w2, [x4, x1]
               	ldrb	w0, [x3, x1]
               	cmp	w2, w0
               	b.ne	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, #0x10
               	b.lt	<addr>
               	movi	d0, #0xffffffff00000000
               	add	x4, sp, #0x80
               	str	q0, [sp, #0x80]
               	add	x3, sp, #0xf0
               	mov	x2, #0x0                // =0
               	mov	x0, #-0x100000000       // =-4294967296
               	str	x0, [sp, #0xf0]
               	str	xzr, [sp, #0xf8]
               	ldrb	w1, [x4, x2]
               	ldrb	w0, [x3, x2]
               	cmp	w1, w0
               	b.ne	<addr>
               	add	x2, x2, #0x1
               	cmp	w2, #0x10
               	b.lt	<addr>
               	movi	v0.2d, #0x000000ffffffff
               	add	x4, sp, #0x80
               	str	q0, [sp, #0x80]
               	add	x3, sp, #0xf0
               	mov	x0, #0xffffffff         // =4294967295
               	mov	x1, #0x0                // =0
               	str	x0, [sp, #0xf0]
               	str	x0, [sp, #0xf8]
               	ldrb	w2, [x4, x1]
               	ldrb	w0, [x3, x1]
               	cmp	w2, w0
               	b.ne	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, #0x10
               	b.lt	<addr>
               	movi	v0.2d, #0xffffffff00000000
               	add	x4, sp, #0x80
               	str	q0, [sp, #0x80]
               	add	x3, sp, #0xf0
               	mov	x2, #0x0                // =0
               	mov	x0, #-0x100000000       // =-4294967296
               	str	x0, [sp, #0xf0]
               	str	x0, [sp, #0xf8]
               	ldrb	w1, [x4, x2]
               	ldrb	w0, [x3, x2]
               	cmp	w1, w0
               	b.ne	<addr>
               	add	x2, x2, #0x1
               	cmp	w2, #0x10
               	b.lt	<addr>
               	add	x1, sp, #0x80
               	mov	x0, #-0x1               // =-1
               	str	x0, [sp, #0x80]
               	mov	x0, #0xffffffff         // =4294967295
               	mov	x2, #0x0                // =0
               	str	x0, [sp, #0x88]
               	add	x3, sp, #0x70
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x3]
               	add	x4, sp, #0xf0
               	mov	x0, #-0x1               // =-1
               	str	x0, [sp, #0xf0]
               	mov	x0, #0xffffffff         // =4294967295
               	str	x0, [sp, #0xf8]
               	ldrb	w1, [x3, x2]
               	ldrb	w0, [x4, x2]
               	cmp	w1, w0
               	b.ne	<addr>
               	add	x2, x2, #0x1
               	cmp	w2, #0x10
               	b.lt	<addr>
               	movi	d0, #0xffffffffffffffff
               	add	x4, sp, #0x80
               	str	q0, [sp, #0x80]
               	add	x3, sp, #0xf0
               	mov	x0, #-0x1               // =-1
               	str	x0, [sp, #0xf0]
               	mov	x1, #0x0                // =0
               	str	x1, [sp, #0xf8]
               	ldrb	w2, [x4, x1]
               	ldrb	w0, [x3, x1]
               	cmp	w2, w0
               	b.ne	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, #0x10
               	b.lt	<addr>
               	movi	v0.2d, #0000000000000000
               	add	x4, sp, #0x80
               	str	q0, [sp, #0x80]
               	add	x3, sp, #0xf0
               	mov	x1, #0x0                // =0
               	str	x1, [sp, #0xf0]
               	str	x1, [sp, #0xf8]
               	ldrb	w2, [x4, x1]
               	ldrb	w0, [x3, x1]
               	cmp	w2, w0
               	b.ne	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, #0x10
               	b.lt	<addr>
               	movi	d0, #0xffffffffffffffff
               	add	x4, sp, #0x80
               	str	q0, [sp, #0x80]
               	add	x3, sp, #0xf0
               	mov	x0, #-0x1               // =-1
               	str	x0, [sp, #0xf0]
               	mov	x1, #0x0                // =0
               	str	x1, [sp, #0xf8]
               	ldrb	w2, [x4, x1]
               	ldrb	w0, [x3, x1]
               	cmp	w2, w0
               	b.ne	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, #0x10
               	b.lt	<addr>
               	adrp	x16, <page>
               	ldr	q0, [x16, #0x100]
               	add	x4, sp, #0x80
               	str	q0, [sp, #0x80]
               	add	x3, sp, #0xf0
               	mov	x1, #0x0                // =0
               	str	x1, [sp, #0xf0]
               	mov	x0, #-0x1               // =-1
               	str	x0, [sp, #0xf8]
               	ldrb	w2, [x4, x1]
               	ldrb	w0, [x3, x1]
               	cmp	w2, w0
               	b.ne	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, #0x10
               	b.lt	<addr>
               	add	x4, sp, #0xd8
               	add	x5, sp, #0xe0
               	ldp	d0, d1, [sp, #0xd8]
               	cmhi	v0.8b, v1.8b, v0.8b
               	str	d0, [sp, #0xe8]
               	mov	x1, #0x0                // =0
               	add	x3, sp, #0xf8
               	ldrb	w2, [x5, x1]
               	ldrb	w0, [x4, x1]
               	cmp	w0, w2
               	mov	x16, #-0x1              // =-1
               	csel	x0, x16, xzr, lt
               	strb	w0, [x3, x1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x8
               	b.lt	<addr>
               	add	x4, sp, #0xe8
               	add	x3, sp, #0xf8
               	mov	x0, #0x0                // =0
               	ldrb	w2, [x4, x0]
               	ldrb	w1, [x3, x0]
               	cmp	w2, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lt	<addr>
               	add	x0, sp, #0xf8
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldr	w16, [x1]
               	str	w16, [x0]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	q2, [x0]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	q1, [x0]
               	ldr	s4, [x1]
               	add	x1, sp, #0x80
               	fmov	s3, s2
               	fmov	s0, s1
               	fcmp	s3, s0
               	cset	x0, eq
               	neg	x0, x0
               	str	w0, [sp, #0x80]
               	mov	s3, v2.s[1]
               	mov	s0, v1.s[1]
               	fcmp	s3, s0
               	cset	x0, eq
               	neg	x0, x0
               	str	w0, [sp, #0x84]
               	fmov	d3, d4
               	mov	s0, v1.s[2]
               	fcmp	s3, s0
               	cset	x0, eq
               	neg	x0, x0
               	str	w0, [sp, #0x88]
               	mov	s3, v2.s[3]
               	mov	s0, v1.s[3]
               	fcmp	s3, s0
               	cset	x0, eq
               	neg	x0, x0
               	str	w0, [sp, #0x8c]
               	add	x0, sp, #0x70
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	fmov	s3, s2
               	fmov	s0, s1
               	fcmp	s3, s0
               	mov	x16, #-0x1              // =-1
               	csel	x0, x16, xzr, eq
               	str	w0, [sp, #0xf0]
               	add	x4, sp, #0xf0
               	mov	s3, v2.s[1]
               	mov	s0, v1.s[1]
               	fcmp	s3, s0
               	mov	x16, #-0x1              // =-1
               	csel	x0, x16, xzr, eq
               	str	w0, [sp, #0xf4]
               	fmov	d3, d4
               	mov	s0, v1.s[2]
               	fcmp	s3, s0
               	mov	x16, #-0x1              // =-1
               	csel	x0, x16, xzr, eq
               	str	w0, [sp, #0xf8]
               	mov	s3, v2.s[3]
               	mov	s0, v1.s[3]
               	fcmp	s3, s0
               	mov	x16, #-0x1              // =-1
               	csel	x0, x16, xzr, eq
               	str	w0, [sp, #0xfc]
               	add	x3, sp, #0x70
               	mov	x0, #0x0                // =0
               	ldrb	w2, [x3, x0]
               	ldrb	w1, [x4, x0]
               	cmp	w2, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x1, sp, #0x80
               	fmov	s3, s2
               	fmov	s0, s1
               	fcmp	s3, s0
               	cset	x0, ne
               	neg	x0, x0
               	str	w0, [sp, #0x80]
               	mov	s3, v2.s[1]
               	mov	s0, v1.s[1]
               	fcmp	s3, s0
               	cset	x0, ne
               	neg	x0, x0
               	str	w0, [sp, #0x84]
               	fmov	d3, d4
               	mov	s0, v1.s[2]
               	fcmp	s3, s0
               	cset	x0, ne
               	neg	x0, x0
               	str	w0, [sp, #0x88]
               	mov	s3, v2.s[3]
               	mov	s0, v1.s[3]
               	fcmp	s3, s0
               	cset	x0, ne
               	neg	x0, x0
               	str	w0, [sp, #0x8c]
               	add	x0, sp, #0x70
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	fmov	s3, s2
               	fmov	s0, s1
               	fcmp	s3, s0
               	mov	x16, #-0x1              // =-1
               	csel	x0, x16, xzr, ne
               	str	w0, [sp, #0xf0]
               	add	x4, sp, #0xf0
               	mov	s3, v2.s[1]
               	mov	s0, v1.s[1]
               	fcmp	s3, s0
               	mov	x16, #-0x1              // =-1
               	csel	x0, x16, xzr, ne
               	str	w0, [sp, #0xf4]
               	fmov	d3, d4
               	mov	s0, v1.s[2]
               	fcmp	s3, s0
               	mov	x16, #-0x1              // =-1
               	csel	x0, x16, xzr, ne
               	str	w0, [sp, #0xf8]
               	mov	s3, v2.s[3]
               	mov	s0, v1.s[3]
               	fcmp	s3, s0
               	mov	x16, #-0x1              // =-1
               	csel	x0, x16, xzr, ne
               	str	w0, [sp, #0xfc]
               	add	x3, sp, #0x70
               	mov	x0, #0x0                // =0
               	ldrb	w2, [x3, x0]
               	ldrb	w1, [x4, x0]
               	cmp	w2, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x1, sp, #0x80
               	fmov	s3, s2
               	fmov	s0, s1
               	fcmpe	s3, s0
               	cset	x0, mi
               	neg	x0, x0
               	str	w0, [sp, #0x80]
               	mov	s3, v2.s[1]
               	mov	s0, v1.s[1]
               	fcmpe	s3, s0
               	cset	x0, mi
               	neg	x0, x0
               	str	w0, [sp, #0x84]
               	fmov	d3, d4
               	mov	s0, v1.s[2]
               	fcmpe	s3, s0
               	cset	x0, mi
               	neg	x0, x0
               	str	w0, [sp, #0x88]
               	mov	s3, v2.s[3]
               	mov	s0, v1.s[3]
               	fcmpe	s3, s0
               	cset	x0, mi
               	neg	x0, x0
               	str	w0, [sp, #0x8c]
               	add	x0, sp, #0x70
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	fmov	s3, s2
               	fmov	s0, s1
               	fcmpe	s3, s0
               	mov	x16, #-0x1              // =-1
               	csel	x0, x16, xzr, mi
               	str	w0, [sp, #0xf0]
               	add	x4, sp, #0xf0
               	mov	s3, v2.s[1]
               	mov	s0, v1.s[1]
               	fcmpe	s3, s0
               	mov	x16, #-0x1              // =-1
               	csel	x0, x16, xzr, mi
               	str	w0, [sp, #0xf4]
               	fmov	d3, d4
               	mov	s0, v1.s[2]
               	fcmpe	s3, s0
               	mov	x16, #-0x1              // =-1
               	csel	x0, x16, xzr, mi
               	str	w0, [sp, #0xf8]
               	mov	s3, v2.s[3]
               	mov	s0, v1.s[3]
               	fcmpe	s3, s0
               	mov	x16, #-0x1              // =-1
               	csel	x0, x16, xzr, mi
               	str	w0, [sp, #0xfc]
               	add	x3, sp, #0x70
               	mov	x0, #0x0                // =0
               	ldrb	w2, [x3, x0]
               	ldrb	w1, [x4, x0]
               	cmp	w2, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x1, sp, #0x80
               	fmov	s3, s2
               	fmov	s0, s1
               	fcmpe	s3, s0
               	cset	x0, ls
               	neg	x0, x0
               	str	w0, [sp, #0x80]
               	mov	s3, v2.s[1]
               	mov	s0, v1.s[1]
               	fcmpe	s3, s0
               	cset	x0, ls
               	neg	x0, x0
               	str	w0, [sp, #0x84]
               	fmov	d3, d4
               	mov	s0, v1.s[2]
               	fcmpe	s3, s0
               	cset	x0, ls
               	neg	x0, x0
               	str	w0, [sp, #0x88]
               	mov	s3, v2.s[3]
               	mov	s0, v1.s[3]
               	fcmpe	s3, s0
               	cset	x0, ls
               	neg	x0, x0
               	str	w0, [sp, #0x8c]
               	add	x0, sp, #0x70
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	fmov	s3, s2
               	fmov	s0, s1
               	fcmpe	s3, s0
               	mov	x16, #-0x1              // =-1
               	csel	x0, x16, xzr, ls
               	str	w0, [sp, #0xf0]
               	add	x4, sp, #0xf0
               	mov	s3, v2.s[1]
               	mov	s0, v1.s[1]
               	fcmpe	s3, s0
               	mov	x16, #-0x1              // =-1
               	csel	x0, x16, xzr, ls
               	str	w0, [sp, #0xf4]
               	fmov	d3, d4
               	mov	s0, v1.s[2]
               	fcmpe	s3, s0
               	mov	x16, #-0x1              // =-1
               	csel	x0, x16, xzr, ls
               	str	w0, [sp, #0xf8]
               	mov	s3, v2.s[3]
               	mov	s0, v1.s[3]
               	fcmpe	s3, s0
               	mov	x16, #-0x1              // =-1
               	csel	x0, x16, xzr, ls
               	str	w0, [sp, #0xfc]
               	add	x3, sp, #0x70
               	mov	x0, #0x0                // =0
               	ldrb	w2, [x3, x0]
               	ldrb	w1, [x4, x0]
               	cmp	w2, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x1, sp, #0x80
               	fmov	s3, s2
               	fmov	s0, s1
               	fcmpe	s3, s0
               	cset	x0, gt
               	neg	x0, x0
               	str	w0, [sp, #0x80]
               	mov	s3, v2.s[1]
               	mov	s0, v1.s[1]
               	fcmpe	s3, s0
               	cset	x0, gt
               	neg	x0, x0
               	str	w0, [sp, #0x84]
               	fmov	d3, d4
               	mov	s0, v1.s[2]
               	fcmpe	s3, s0
               	cset	x0, gt
               	neg	x0, x0
               	str	w0, [sp, #0x88]
               	mov	s3, v2.s[3]
               	mov	s0, v1.s[3]
               	fcmpe	s3, s0
               	cset	x0, gt
               	neg	x0, x0
               	str	w0, [sp, #0x8c]
               	add	x0, sp, #0x70
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	fmov	s3, s2
               	fmov	s0, s1
               	fcmpe	s3, s0
               	mov	x16, #-0x1              // =-1
               	csel	x0, x16, xzr, gt
               	str	w0, [sp, #0xf0]
               	add	x4, sp, #0xf0
               	mov	s3, v2.s[1]
               	mov	s0, v1.s[1]
               	fcmpe	s3, s0
               	mov	x16, #-0x1              // =-1
               	csel	x0, x16, xzr, gt
               	str	w0, [sp, #0xf4]
               	fmov	d3, d4
               	mov	s0, v1.s[2]
               	fcmpe	s3, s0
               	mov	x16, #-0x1              // =-1
               	csel	x0, x16, xzr, gt
               	str	w0, [sp, #0xf8]
               	mov	s3, v2.s[3]
               	mov	s0, v1.s[3]
               	fcmpe	s3, s0
               	mov	x16, #-0x1              // =-1
               	csel	x0, x16, xzr, gt
               	str	w0, [sp, #0xfc]
               	add	x3, sp, #0x70
               	mov	x0, #0x0                // =0
               	ldrb	w2, [x3, x0]
               	ldrb	w1, [x4, x0]
               	cmp	w2, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x1, sp, #0x80
               	fmov	s3, s2
               	fmov	s0, s1
               	fcmpe	s3, s0
               	cset	x0, ge
               	neg	x0, x0
               	str	w0, [sp, #0x80]
               	mov	s3, v2.s[1]
               	mov	s0, v1.s[1]
               	fcmpe	s3, s0
               	cset	x0, ge
               	neg	x0, x0
               	str	w0, [sp, #0x84]
               	fmov	d3, d4
               	mov	s0, v1.s[2]
               	fcmpe	s3, s0
               	cset	x0, ge
               	neg	x0, x0
               	str	w0, [sp, #0x88]
               	mov	s3, v2.s[3]
               	mov	s0, v1.s[3]
               	fcmpe	s3, s0
               	cset	x0, ge
               	neg	x0, x0
               	str	w0, [sp, #0x8c]
               	add	x0, sp, #0x70
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	fmov	s3, s2
               	fmov	s0, s1
               	fcmpe	s3, s0
               	mov	x16, #-0x1              // =-1
               	csel	x0, x16, xzr, ge
               	str	w0, [sp, #0xf0]
               	add	x4, sp, #0xf0
               	mov	s3, v2.s[1]
               	mov	s0, v1.s[1]
               	fcmpe	s3, s0
               	mov	x16, #-0x1              // =-1
               	csel	x0, x16, xzr, ge
               	str	w0, [sp, #0xf4]
               	fmov	d3, d4
               	mov	s0, v1.s[2]
               	fcmpe	s3, s0
               	mov	x16, #-0x1              // =-1
               	csel	x0, x16, xzr, ge
               	str	w0, [sp, #0xf8]
               	mov	s3, v2.s[3]
               	mov	s0, v1.s[3]
               	fcmpe	s3, s0
               	mov	x16, #-0x1              // =-1
               	csel	x0, x16, xzr, ge
               	str	w0, [sp, #0xfc]
               	add	x3, sp, #0x70
               	mov	x0, #0x0                // =0
               	ldrb	w2, [x3, x0]
               	ldrb	w1, [x4, x0]
               	cmp	w2, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	fmov	s1, #2.00000000
               	add	x1, sp, #0x80
               	fmov	s0, s2
               	fcmpe	s0, s1
               	cset	x0, gt
               	neg	x0, x0
               	str	w0, [sp, #0x80]
               	mov	s0, v2.s[1]
               	fcmpe	s0, s1
               	cset	x0, gt
               	neg	x0, x0
               	str	w0, [sp, #0x84]
               	fmov	d0, d4
               	fcmpe	s0, s1
               	cset	x0, gt
               	neg	x0, x0
               	str	w0, [sp, #0x88]
               	mov	s0, v2.s[3]
               	fcmpe	s0, s1
               	cset	x0, gt
               	neg	x0, x0
               	str	w0, [sp, #0x8c]
               	add	x0, sp, #0x70
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	fmov	s0, s2
               	fcmpe	s0, s1
               	mov	x16, #-0x1              // =-1
               	csel	x0, x16, xzr, gt
               	str	w0, [sp, #0xf0]
               	add	x4, sp, #0xf0
               	mov	s0, v2.s[1]
               	fmov	s1, #2.00000000
               	fcmpe	s0, s1
               	mov	x16, #-0x1              // =-1
               	csel	x0, x16, xzr, gt
               	str	w0, [sp, #0xf4]
               	fmov	d0, d4
               	fcmpe	s0, s1
               	mov	x16, #-0x1              // =-1
               	csel	x0, x16, xzr, gt
               	str	w0, [sp, #0xf8]
               	mov	s0, v2.s[3]
               	fcmpe	s0, s1
               	mov	x16, #-0x1              // =-1
               	csel	x0, x16, xzr, gt
               	str	w0, [sp, #0xfc]
               	add	x3, sp, #0x70
               	mov	x0, #0x0                // =0
               	ldrb	w2, [x3, x0]
               	ldrb	w1, [x4, x0]
               	cmp	w2, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x0, sp, #0xf8
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldr	x16, [x1]
               	str	x16, [x0]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	q3, [x0]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	q2, [x0]
               	ldr	d4, [x1]
               	add	x1, sp, #0x80
               	fmov	d1, d3
               	fmov	d0, d2
               	fcmp	d1, d0
               	cset	x0, eq
               	neg	x0, x0
               	str	x0, [sp, #0x80]
               	fmov	d1, d4
               	mov	d0, v2.d[1]
               	fcmp	d1, d0
               	cset	x0, eq
               	neg	x0, x0
               	str	x0, [sp, #0x88]
               	add	x0, sp, #0x70
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	fmov	d1, d3
               	fmov	d0, d2
               	fcmp	d1, d0
               	mov	x16, #-0x1              // =-1
               	csel	x0, x16, xzr, eq
               	str	x0, [sp, #0xf0]
               	add	x4, sp, #0xf0
               	fmov	d1, d4
               	mov	d0, v2.d[1]
               	fcmp	d1, d0
               	mov	x16, #-0x1              // =-1
               	csel	x0, x16, xzr, eq
               	str	x0, [sp, #0xf8]
               	add	x3, sp, #0x70
               	mov	x0, #0x0                // =0
               	ldrb	w2, [x3, x0]
               	ldrb	w1, [x4, x0]
               	cmp	w2, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x1, sp, #0x80
               	fmov	d1, d3
               	fmov	d0, d2
               	fcmp	d1, d0
               	cset	x0, ne
               	neg	x0, x0
               	str	x0, [sp, #0x80]
               	fmov	d1, d4
               	mov	d0, v2.d[1]
               	fcmp	d1, d0
               	cset	x0, ne
               	neg	x0, x0
               	str	x0, [sp, #0x88]
               	add	x0, sp, #0x70
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	fmov	d1, d3
               	fmov	d0, d2
               	fcmp	d1, d0
               	mov	x16, #-0x1              // =-1
               	csel	x0, x16, xzr, ne
               	str	x0, [sp, #0xf0]
               	add	x4, sp, #0xf0
               	fmov	d1, d4
               	mov	d0, v2.d[1]
               	fcmp	d1, d0
               	mov	x16, #-0x1              // =-1
               	csel	x0, x16, xzr, ne
               	str	x0, [sp, #0xf8]
               	add	x3, sp, #0x70
               	mov	x0, #0x0                // =0
               	ldrb	w2, [x3, x0]
               	ldrb	w1, [x4, x0]
               	cmp	w2, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x1, sp, #0x80
               	fmov	d1, d3
               	fmov	d0, d2
               	fcmpe	d1, d0
               	cset	x0, mi
               	neg	x0, x0
               	str	x0, [sp, #0x80]
               	fmov	d1, d4
               	mov	d0, v2.d[1]
               	fcmpe	d1, d0
               	cset	x0, mi
               	neg	x0, x0
               	str	x0, [sp, #0x88]
               	add	x0, sp, #0x70
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	fmov	d1, d3
               	fmov	d0, d2
               	fcmpe	d1, d0
               	mov	x16, #-0x1              // =-1
               	csel	x0, x16, xzr, mi
               	str	x0, [sp, #0xf0]
               	add	x4, sp, #0xf0
               	fmov	d1, d4
               	mov	d0, v2.d[1]
               	fcmpe	d1, d0
               	mov	x16, #-0x1              // =-1
               	csel	x0, x16, xzr, mi
               	str	x0, [sp, #0xf8]
               	add	x3, sp, #0x70
               	mov	x0, #0x0                // =0
               	ldrb	w2, [x3, x0]
               	ldrb	w1, [x4, x0]
               	cmp	w2, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x2, sp
               	add	x3, sp, #0x80
               	ldrb	w0, [sp]
               	cmp	w0, #0x64
               	cset	x0, hi
               	mov	x1, #0x0                // =0
               	neg	x0, x0
               	strb	w0, [sp, #0x80]
               	ldrb	w0, [sp, #0x1]
               	cmp	w0, #0x64
               	cset	x0, hi
               	neg	x0, x0
               	strb	w0, [sp, #0x81]
               	ldrb	w0, [sp, #0x2]
               	cmp	w0, #0x64
               	cset	x0, hi
               	neg	x0, x0
               	strb	w0, [sp, #0x82]
               	ldrb	w0, [sp, #0x3]
               	cmp	w0, #0x64
               	cset	x0, hi
               	neg	x0, x0
               	strb	w0, [sp, #0x83]
               	ldrb	w0, [sp, #0x4]
               	cmp	w0, #0x64
               	cset	x0, hi
               	neg	x0, x0
               	strb	w0, [sp, #0x84]
               	ldrb	w0, [sp, #0x5]
               	cmp	w0, #0x64
               	cset	x0, hi
               	neg	x0, x0
               	strb	w0, [sp, #0x85]
               	ldrb	w0, [sp, #0x6]
               	cmp	w0, #0x64
               	cset	x0, hi
               	neg	x0, x0
               	strb	w0, [sp, #0x86]
               	ldrb	w0, [sp, #0x7]
               	cmp	w0, #0x64
               	cset	x0, hi
               	neg	x0, x0
               	strb	w0, [sp, #0x87]
               	ldrb	w0, [sp, #0x8]
               	cmp	w0, #0x64
               	cset	x0, hi
               	neg	x0, x0
               	strb	w0, [sp, #0x88]
               	ldrb	w0, [sp, #0x9]
               	cmp	w0, #0x64
               	cset	x0, hi
               	neg	x0, x0
               	strb	w0, [sp, #0x89]
               	ldrb	w0, [sp, #0xa]
               	cmp	w0, #0x64
               	cset	x0, hi
               	neg	x0, x0
               	strb	w0, [sp, #0x8a]
               	ldrb	w0, [sp, #0xb]
               	cmp	w0, #0x64
               	cset	x0, hi
               	neg	x0, x0
               	strb	w0, [sp, #0x8b]
               	ldrb	w0, [sp, #0xc]
               	cmp	w0, #0x64
               	cset	x0, hi
               	neg	x0, x0
               	strb	w0, [sp, #0x8c]
               	ldrb	w0, [sp, #0xd]
               	cmp	w0, #0x64
               	cset	x0, hi
               	neg	x0, x0
               	strb	w0, [sp, #0x8d]
               	ldrb	w0, [sp, #0xe]
               	cmp	w0, #0x64
               	cset	x0, hi
               	neg	x0, x0
               	strb	w0, [sp, #0x8e]
               	ldrb	w0, [sp, #0xf]
               	cmp	w0, #0x64
               	cset	x0, hi
               	neg	x0, x0
               	strb	w0, [sp, #0x8f]
               	add	x0, sp, #0x70
               	ldp	x16, x17, [x3]
               	stp	x16, x17, [x0]
               	ldrb	w0, [x2, x1]
               	cmp	w0, #0x64
               	mov	x16, #-0x1              // =-1
               	csel	x0, x16, xzr, gt
               	strb	w0, [x4, x1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x10
               	b.lt	<addr>
               	add	x3, sp, #0x70
               	add	x4, sp, #0xf0
               	mov	x0, #0x0                // =0
               	ldrb	w2, [x3, x0]
               	ldrb	w1, [x4, x0]
               	cmp	w2, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x2, sp
               	add	x3, sp, #0x80
               	ldrb	w0, [sp]
               	cmp	w0, #0x3
               	cset	x0, eq
               	mov	x1, #0x0                // =0
               	neg	x0, x0
               	strb	w0, [sp, #0x80]
               	ldrb	w0, [sp, #0x1]
               	cmp	w0, #0x3
               	cset	x0, eq
               	neg	x0, x0
               	strb	w0, [sp, #0x81]
               	ldrb	w0, [sp, #0x2]
               	cmp	w0, #0x3
               	cset	x0, eq
               	neg	x0, x0
               	strb	w0, [sp, #0x82]
               	ldrb	w0, [sp, #0x3]
               	cmp	w0, #0x3
               	cset	x0, eq
               	neg	x0, x0
               	strb	w0, [sp, #0x83]
               	ldrb	w0, [sp, #0x4]
               	cmp	w0, #0x3
               	cset	x0, eq
               	neg	x0, x0
               	strb	w0, [sp, #0x84]
               	ldrb	w0, [sp, #0x5]
               	cmp	w0, #0x3
               	cset	x0, eq
               	neg	x0, x0
               	strb	w0, [sp, #0x85]
               	ldrb	w0, [sp, #0x6]
               	cmp	w0, #0x3
               	cset	x0, eq
               	neg	x0, x0
               	strb	w0, [sp, #0x86]
               	ldrb	w0, [sp, #0x7]
               	cmp	w0, #0x3
               	cset	x0, eq
               	neg	x0, x0
               	strb	w0, [sp, #0x87]
               	ldrb	w0, [sp, #0x8]
               	cmp	w0, #0x3
               	cset	x0, eq
               	neg	x0, x0
               	strb	w0, [sp, #0x88]
               	ldrb	w0, [sp, #0x9]
               	cmp	w0, #0x3
               	cset	x0, eq
               	neg	x0, x0
               	strb	w0, [sp, #0x89]
               	ldrb	w0, [sp, #0xa]
               	cmp	w0, #0x3
               	cset	x0, eq
               	neg	x0, x0
               	strb	w0, [sp, #0x8a]
               	ldrb	w0, [sp, #0xb]
               	cmp	w0, #0x3
               	cset	x0, eq
               	neg	x0, x0
               	strb	w0, [sp, #0x8b]
               	ldrb	w0, [sp, #0xc]
               	cmp	w0, #0x3
               	cset	x0, eq
               	neg	x0, x0
               	strb	w0, [sp, #0x8c]
               	ldrb	w0, [sp, #0xd]
               	cmp	w0, #0x3
               	cset	x0, eq
               	neg	x0, x0
               	strb	w0, [sp, #0x8d]
               	ldrb	w0, [sp, #0xe]
               	cmp	w0, #0x3
               	cset	x0, eq
               	neg	x0, x0
               	strb	w0, [sp, #0x8e]
               	ldrb	w0, [sp, #0xf]
               	cmp	w0, #0x3
               	cset	x0, eq
               	neg	x0, x0
               	strb	w0, [sp, #0x8f]
               	add	x0, sp, #0x70
               	ldp	x16, x17, [x3]
               	stp	x16, x17, [x0]
               	ldrb	w0, [x2, x1]
               	cmp	w0, #0x3
               	mov	x16, #-0x1              // =-1
               	csel	x0, x16, xzr, eq
               	strb	w0, [x4, x1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x10
               	b.lt	<addr>
               	add	x3, sp, #0x70
               	add	x4, sp, #0xf0
               	mov	x0, #0x0                // =0
               	ldrb	w2, [x3, x0]
               	ldrb	w1, [x4, x0]
               	cmp	w2, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x2, sp
               	add	x3, sp, #0x80
               	ldrb	w0, [sp]
               	cmp	w0, #0xff
               	cset	x0, lo
               	mov	x1, #0x0                // =0
               	neg	x0, x0
               	strb	w0, [sp, #0x80]
               	ldrb	w0, [sp, #0x1]
               	cmp	w0, #0xff
               	cset	x0, lo
               	neg	x0, x0
               	strb	w0, [sp, #0x81]
               	ldrb	w0, [sp, #0x2]
               	cmp	w0, #0xff
               	cset	x0, lo
               	neg	x0, x0
               	strb	w0, [sp, #0x82]
               	ldrb	w0, [sp, #0x3]
               	cmp	w0, #0xff
               	cset	x0, lo
               	neg	x0, x0
               	strb	w0, [sp, #0x83]
               	ldrb	w0, [sp, #0x4]
               	cmp	w0, #0xff
               	cset	x0, lo
               	neg	x0, x0
               	strb	w0, [sp, #0x84]
               	ldrb	w0, [sp, #0x5]
               	cmp	w0, #0xff
               	cset	x0, lo
               	neg	x0, x0
               	strb	w0, [sp, #0x85]
               	ldrb	w0, [sp, #0x6]
               	cmp	w0, #0xff
               	cset	x0, lo
               	neg	x0, x0
               	strb	w0, [sp, #0x86]
               	ldrb	w0, [sp, #0x7]
               	cmp	w0, #0xff
               	cset	x0, lo
               	neg	x0, x0
               	strb	w0, [sp, #0x87]
               	ldrb	w0, [sp, #0x8]
               	cmp	w0, #0xff
               	cset	x0, lo
               	neg	x0, x0
               	strb	w0, [sp, #0x88]
               	ldrb	w0, [sp, #0x9]
               	cmp	w0, #0xff
               	cset	x0, lo
               	neg	x0, x0
               	strb	w0, [sp, #0x89]
               	ldrb	w0, [sp, #0xa]
               	cmp	w0, #0xff
               	cset	x0, lo
               	neg	x0, x0
               	strb	w0, [sp, #0x8a]
               	ldrb	w0, [sp, #0xb]
               	cmp	w0, #0xff
               	cset	x0, lo
               	neg	x0, x0
               	strb	w0, [sp, #0x8b]
               	ldrb	w0, [sp, #0xc]
               	cmp	w0, #0xff
               	cset	x0, lo
               	neg	x0, x0
               	strb	w0, [sp, #0x8c]
               	ldrb	w0, [sp, #0xd]
               	cmp	w0, #0xff
               	cset	x0, lo
               	neg	x0, x0
               	strb	w0, [sp, #0x8d]
               	ldrb	w0, [sp, #0xe]
               	cmp	w0, #0xff
               	cset	x0, lo
               	neg	x0, x0
               	strb	w0, [sp, #0x8e]
               	ldrb	w0, [sp, #0xf]
               	cmp	w0, #0xff
               	cset	x0, lo
               	neg	x0, x0
               	strb	w0, [sp, #0x8f]
               	add	x0, sp, #0x70
               	ldp	x16, x17, [x3]
               	stp	x16, x17, [x0]
               	ldrb	w0, [x2, x1]
               	cmp	w0, #0xff
               	mov	x16, #-0x1              // =-1
               	csel	x0, x16, xzr, lt
               	strb	w0, [x4, x1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x10
               	b.lt	<addr>
               	add	x3, sp, #0x70
               	add	x4, sp, #0xf0
               	mov	x0, #0x0                // =0
               	ldrb	w2, [x3, x0]
               	ldrb	w1, [x4, x0]
               	cmp	w2, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x3, sp, #0x20
               	mov	x1, #-0x5               // =-5
               	add	x5, sp, #0x80
               	ldrsb	x0, [sp, #0x20]
               	cmp	w0, w1
               	cset	x0, gt
               	mov	x2, #0x0                // =0
               	neg	x0, x0
               	strb	w0, [sp, #0x80]
               	ldrsb	x0, [sp, #0x21]
               	cmp	w0, w1
               	cset	x0, gt
               	neg	x0, x0
               	strb	w0, [sp, #0x81]
               	ldrsb	x0, [sp, #0x22]
               	cmp	w0, w1
               	cset	x0, gt
               	neg	x0, x0
               	strb	w0, [sp, #0x82]
               	ldrsb	x0, [sp, #0x23]
               	cmp	w0, w1
               	cset	x0, gt
               	neg	x0, x0
               	strb	w0, [sp, #0x83]
               	ldrsb	x0, [sp, #0x24]
               	cmp	w0, w1
               	cset	x0, gt
               	neg	x0, x0
               	strb	w0, [sp, #0x84]
               	ldrsb	x0, [sp, #0x25]
               	cmp	w0, w1
               	cset	x0, gt
               	neg	x0, x0
               	strb	w0, [sp, #0x85]
               	ldrsb	x0, [sp, #0x26]
               	cmp	w0, w1
               	cset	x0, gt
               	neg	x0, x0
               	strb	w0, [sp, #0x86]
               	ldrsb	x0, [sp, #0x27]
               	cmp	w0, w1
               	cset	x0, gt
               	neg	x0, x0
               	strb	w0, [sp, #0x87]
               	ldrsb	x0, [sp, #0x28]
               	cmp	w0, w1
               	cset	x0, gt
               	neg	x0, x0
               	strb	w0, [sp, #0x88]
               	ldrsb	x0, [sp, #0x29]
               	cmp	w0, w1
               	cset	x0, gt
               	neg	x0, x0
               	strb	w0, [sp, #0x89]
               	ldrsb	x0, [sp, #0x2a]
               	cmp	w0, w1
               	cset	x0, gt
               	neg	x0, x0
               	strb	w0, [sp, #0x8a]
               	ldrsb	x0, [sp, #0x2b]
               	cmp	w0, w1
               	cset	x0, gt
               	neg	x0, x0
               	strb	w0, [sp, #0x8b]
               	ldrsb	x0, [sp, #0x2c]
               	cmp	w0, w1
               	cset	x0, gt
               	neg	x0, x0
               	strb	w0, [sp, #0x8c]
               	ldrsb	x0, [sp, #0x2d]
               	cmp	w0, w1
               	cset	x0, gt
               	neg	x0, x0
               	strb	w0, [sp, #0x8d]
               	ldrsb	x0, [sp, #0x2e]
               	cmp	w0, w1
               	cset	x0, gt
               	neg	x0, x0
               	strb	w0, [sp, #0x8e]
               	ldrsb	x0, [sp, #0x2f]
               	cmp	w0, w1
               	cset	x0, gt
               	neg	x0, x0
               	strb	w0, [sp, #0x8f]
               	add	x0, sp, #0x70
               	ldp	x16, x17, [x5]
               	stp	x16, x17, [x0]
               	ldrsb	x0, [x3, x2]
               	cmn	w0, #0x5
               	mov	x16, #-0x1              // =-1
               	csel	x0, x16, xzr, gt
               	strb	w0, [x4, x2]
               	add	x2, x2, #0x1
               	cmp	w2, #0x10
               	b.lt	<addr>
               	add	x4, sp, #0x70
               	add	x3, sp, #0xf0
               	mov	x0, #0x0                // =0
               	ldrb	w2, [x4, x0]
               	ldrb	w1, [x3, x0]
               	cmp	w2, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x1, sp, #0x80
               	mov	x2, #0x0                // =0
               	str	xzr, [sp, #0x80]
               	mov	x0, #-0x1               // =-1
               	str	x0, [sp, #0x88]
               	add	x3, sp, #0x70
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x3]
               	add	x4, sp, #0xf0
               	str	xzr, [sp, #0xf0]
               	mov	x0, #-0x1               // =-1
               	str	x0, [sp, #0xf8]
               	ldrb	w1, [x3, x2]
               	ldrb	w0, [x4, x2]
               	cmp	w1, w0
               	b.ne	<addr>
               	add	x2, x2, #0x1
               	cmp	w2, #0x10
               	b.lt	<addr>
               	add	x2, sp, #0x80
               	mov	x1, #-0x1               // =-1
               	str	x1, [sp, #0x80]
               	str	x1, [sp, #0x88]
               	add	x3, sp, #0x70
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x3]
               	add	x4, sp, #0xf0
               	str	x1, [sp, #0xf0]
               	str	x1, [sp, #0xf8]
               	mov	x0, #0x0                // =0
               	ldrb	w2, [x3, x0]
               	ldrb	w1, [x4, x0]
               	cmp	w2, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x3, sp
               	add	x2, sp, #0x80
               	ldrb	w0, [sp]
               	cmp	w0, #0x64
               	cset	x0, lo
               	mov	x1, #0x0                // =0
               	neg	x0, x0
               	strb	w0, [sp, #0x80]
               	ldrb	w0, [sp, #0x1]
               	cmp	w0, #0x64
               	cset	x0, lo
               	neg	x0, x0
               	strb	w0, [sp, #0x81]
               	ldrb	w0, [sp, #0x2]
               	cmp	w0, #0x64
               	cset	x0, lo
               	neg	x0, x0
               	strb	w0, [sp, #0x82]
               	ldrb	w0, [sp, #0x3]
               	cmp	w0, #0x64
               	cset	x0, lo
               	neg	x0, x0
               	strb	w0, [sp, #0x83]
               	ldrb	w0, [sp, #0x4]
               	cmp	w0, #0x64
               	cset	x0, lo
               	neg	x0, x0
               	strb	w0, [sp, #0x84]
               	ldrb	w0, [sp, #0x5]
               	cmp	w0, #0x64
               	cset	x0, lo
               	neg	x0, x0
               	strb	w0, [sp, #0x85]
               	ldrb	w0, [sp, #0x6]
               	cmp	w0, #0x64
               	cset	x0, lo
               	neg	x0, x0
               	strb	w0, [sp, #0x86]
               	ldrb	w0, [sp, #0x7]
               	cmp	w0, #0x64
               	cset	x0, lo
               	neg	x0, x0
               	strb	w0, [sp, #0x87]
               	ldrb	w0, [sp, #0x8]
               	cmp	w0, #0x64
               	cset	x0, lo
               	neg	x0, x0
               	strb	w0, [sp, #0x88]
               	ldrb	w0, [sp, #0x9]
               	cmp	w0, #0x64
               	cset	x0, lo
               	neg	x0, x0
               	strb	w0, [sp, #0x89]
               	ldrb	w0, [sp, #0xa]
               	cmp	w0, #0x64
               	cset	x0, lo
               	neg	x0, x0
               	strb	w0, [sp, #0x8a]
               	ldrb	w0, [sp, #0xb]
               	cmp	w0, #0x64
               	cset	x0, lo
               	neg	x0, x0
               	strb	w0, [sp, #0x8b]
               	ldrb	w0, [sp, #0xc]
               	cmp	w0, #0x64
               	cset	x0, lo
               	neg	x0, x0
               	strb	w0, [sp, #0x8c]
               	ldrb	w0, [sp, #0xd]
               	cmp	w0, #0x64
               	cset	x0, lo
               	neg	x0, x0
               	strb	w0, [sp, #0x8d]
               	ldrb	w0, [sp, #0xe]
               	cmp	w0, #0x64
               	cset	x0, lo
               	neg	x0, x0
               	strb	w0, [sp, #0x8e]
               	ldrb	w0, [sp, #0xf]
               	cmp	w0, #0x64
               	cset	x0, lo
               	neg	x0, x0
               	strb	w0, [sp, #0x8f]
               	add	x0, sp, #0x70
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	add	x2, sp, #0xf0
               	ldrb	w0, [x3, x1]
               	cmp	w0, #0x64
               	mov	x16, #-0x1              // =-1
               	csel	x0, x16, xzr, lt
               	strb	w0, [x2, x1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x10
               	b.lt	<addr>
               	add	x4, sp, #0x70
               	add	x3, sp, #0xf0
               	mov	x0, #0x0                // =0
               	ldrb	w2, [x4, x0]
               	ldrb	w1, [x3, x0]
               	cmp	w2, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x1, sp, #0x80
               	mov	x0, #-0x1               // =-1
               	str	x0, [sp, #0x80]
               	mov	x2, #0x0                // =0
               	str	xzr, [sp, #0x88]
               	add	x3, sp, #0x70
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x3]
               	add	x4, sp, #0xf0
               	mov	x0, #-0x1               // =-1
               	str	x0, [sp, #0xf0]
               	str	xzr, [sp, #0xf8]
               	ldrb	w1, [x3, x2]
               	ldrb	w0, [x4, x2]
               	cmp	w1, w0
               	b.ne	<addr>
               	add	x2, x2, #0x1
               	cmp	w2, #0x10
               	b.lt	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	q1, [x0]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	q2, [x0]
               	movi	v0.2d, #0x000000ffffffff
               	and	v1.16b, v0.16b, v1.16b
               	movi	v0.2d, #0xffffffff00000000
               	and	v0.16b, v0.16b, v2.16b
               	orr	v0.16b, v1.16b, v0.16b
               	smov	x0, v0.s[0]
               	cmp	x0, #0x1
               	b.ne	<addr>
               	smov	x0, v0.s[1]
               	cmp	x0, #0x4
               	b.ne	<addr>
               	smov	x0, v0.s[2]
               	cmp	x0, #0x3
               	b.ne	<addr>
               	smov	x0, v0.s[3]
               	cmp	x0, #0x8
               	b.eq	<addr>
               	mov	x0, #0x33               // =51
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x31               // =49
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x30               // =48
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x2f               // =47
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x2e               // =46
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x2d               // =45
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x2c               // =44
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x2b               // =43
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x2a               // =42
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x29               // =41
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x28               // =40
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x27               // =39
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x26               // =38
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x25               // =37
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x24               // =36
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x23               // =35
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x22               // =34
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x21               // =33
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x20               // =32
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1f               // =31
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1e               // =30
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1d               // =29
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1c               // =28
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1b               // =27
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1a               // =26
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x19               // =25
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x18               // =24
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x17               // =23
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x16               // =22
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x15               // =21
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret
