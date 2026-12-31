
subscripts_that_wrap.aarch64:	file format elf64-littleaarch64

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

<add_u>:
               	mov	x5, #0x0                // =0
               	mov	w6, w0
               	cmp	w6, #0x20
               	cset	x10, hs
               	mov	w8, w1
               	mov	x7, #0x100000000        // =4294967296
               	sub	x7, x7, x8
               	cmp	x7, x6
               	csel	x6, x7, x6, lo
               	mov	w9, w2
               	mov	x7, #0x100000000        // =4294967296
               	sub	x7, x7, x9
               	cmp	x7, x6
               	csel	x6, x7, x6, lo
               	cmp	x6, #0x20
               	cset	x7, hs
               	and	x7, x10, x7
               	cbz	x7, <addr>
               	and	x6, x6, #0xfffffffffffffff0
               	add	x8, x3, x8
               	add	x9, x4, x9
               	add	x7, x8, x6
               	add	x10, x9, x6
               	cmp	x7, x9
               	cset	x7, ls
               	cmp	x10, x8
               	cset	x10, ls
               	orr	x7, x7, x10
               	cbz	x7, <addr>
               	mov	x5, #0x0                // =0
               	add	x7, x8, x5
               	ldr	q0, [x7]
               	ldr	q1, [x9, x5]
               	add	v0.16b, v0.16b, v1.16b
               	str	q0, [x7]
               	add	x5, x5, #0x10
               	cmp	x5, x6
               	b.ne	<addr>
               	mov	x5, x6
               	cmp	w5, w0
               	b.hs	<addr>
               	add	x6, x5, x1
               	ldrb	w7, [x3, w6, uxtw]
               	add	x8, x5, x2
               	ldrb	w8, [x4, w8, uxtw]
               	add	x7, x7, x8
               	strb	w7, [x3, w6, uxtw]
               	add	x5, x5, #0x1
               	cmp	w5, w0
               	b.lo	<addr>
               	ret

<add_s>:
               	sxtw	x0, w0
               	mov	x5, #0x0                // =0
               	cmp	w0, #0x20
               	cset	x10, ge
               	sxtw	x8, w1
               	mov	x6, #0x80000000         // =2147483648
               	sub	x6, x6, x8
               	cmp	x6, x0
               	csel	x6, x6, x0, lo
               	sxtw	x9, w2
               	mov	x7, #0x80000000         // =2147483648
               	sub	x7, x7, x9
               	cmp	x7, x6
               	csel	x6, x7, x6, lo
               	cmp	x6, #0x20
               	cset	x7, hs
               	and	x7, x10, x7
               	cbz	x7, <addr>
               	and	x6, x6, #0xfffffffffffffff0
               	add	x8, x3, x8
               	add	x9, x4, x9
               	add	x7, x8, x6
               	add	x10, x9, x6
               	cmp	x7, x9
               	cset	x7, ls
               	cmp	x10, x8
               	cset	x10, ls
               	orr	x7, x7, x10
               	cbz	x7, <addr>
               	mov	x5, #0x0                // =0
               	add	x7, x8, x5
               	ldr	q0, [x7]
               	ldr	q1, [x9, x5]
               	add	v0.16b, v0.16b, v1.16b
               	str	q0, [x7]
               	add	x5, x5, #0x10
               	cmp	x5, x6
               	b.ne	<addr>
               	mov	x5, x6
               	cmp	w5, w0
               	b.ge	<addr>
               	add	x6, x5, x1
               	ldrb	w7, [x3, w6, sxtw]
               	add	x8, x5, x2
               	ldrb	w8, [x4, w8, sxtw]
               	add	x7, x7, x8
               	strb	w7, [x3, w6, sxtw]
               	add	x5, x5, #0x1
               	cmp	w5, w0
               	b.lt	<addr>
               	ret

<add_from>:
               	mov	w0, w0
               	cmp	w0, w1
               	b.hs	<addr>
               	add	x5, x0, x2
               	ldrb	w6, [x3, w5, uxtw]
               	ldrb	w7, [x4, x0]
               	add	x6, x6, x7
               	strb	w6, [x3, w5, uxtw]
               	add	x0, x0, #0x1
               	cmp	w0, w1
               	b.lo	<addr>
               	ret

<sum_long>:
               	mov	x4, x0
               	mov	x0, #0x0                // =0
               	cmp	x4, #0x20
               	cset	x6, ge
               	mov	w5, w1
               	mov	x3, #0x100000000        // =4294967296
               	sub	x3, x3, x5
               	cmp	x3, x4
               	csel	x3, x3, x4, lo
               	cmp	x3, #0x20
               	cset	x7, hs
               	and	x6, x6, x7
               	cbz	x6, <addr>
               	and	x0, x3, #0xfffffffffffffff0
               	add	x5, x2, x5
               	mov	x3, #0x0                // =0
               	movi	v0.2d, #0000000000000000
               	ldr	q1, [x5, x3]
               	uaddlp	v1.8h, v1.16b
               	uaddlp	v1.4s, v1.8h
               	uadalp	v0.2d, v1.4s
               	add	x3, x3, #0x10
               	cmp	x3, x0
               	b.ne	<addr>
               	ext	v1.16b, v0.16b, v0.16b, #0x8
               	add	v0.2d, v0.2d, v1.2d
               	mov	x3, v0.d[0]
               	cmp	x0, x4
               	b.ge	<addr>
               	add	x5, x0, x1
               	ldrb	w5, [x2, w5, uxtw]
               	add	x3, x3, x5
               	add	x0, x0, #0x1
               	cmp	x0, x4
               	b.lt	<addr>
               	mov	x0, x3
               	ret
               	mov	x3, x0
               	b	<addr>

<down_one>:
               	mov	x3, #0x0                // =0
               	cmp	w3, w0
               	b.hs	<addr>
               	add	w4, w3, w1
               	add	x5, x4, #0x1
               	ldrb	w5, [x2, w5, uxtw]
               	strb	w5, [x2, x4]
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lo	<addr>
               	ret

<up_one>:
               	mov	x3, #0x0                // =0
               	cmp	w3, w0
               	b.hs	<addr>
               	add	w4, w3, w1
               	add	x5, x4, #0x1
               	ldrb	w4, [x2, x4]
               	strb	w4, [x2, w5, uxtw]
               	add	x3, x3, #0x1
               	cmp	w3, w0
               	b.lo	<addr>
               	ret

<check>:
               	stp	x20, x21, [sp, #-0x50]!
               	stp	x22, x23, [sp, #0x10]
               	str	x24, [sp, #0x20]
               	stp	x29, x30, [sp, #0x40]
               	add	x29, sp, #0x40
               	mov	x20, x0
               	mov	x24, x2
               	mov	x21, x1
               	mov	x3, #0x0                // =0
               	neg	x22, x20
               	add	x23, x22, #0x190
               	mov	x5, #0x7                // =7
               	mov	x6, #0x80000000         // =2147483648
               	adrp	x1, <page>
               	adrp	x8, <page>
               	adrp	x7, <page>
               	add	x7, x7, <lo12>
               	b	<addr>
               	lsr	x4, x3, #3
               	madd	x4, x3, x5, x4
               	and	x4, x4, #0xff
               	strb	w4, [x0]
               	strb	w4, [x7, x3]
               	add	x3, x3, #0x1
               	cmp	w3, #0x320
               	b.hs	<addr>
               	sub	x0, x3, x20
               	cmp	w0, w6
               	b.hs	<addr>
               	ldr	x4, [x1, #0x20]
               	add	x0, x4, w0, uxtw
               	b	<addr>
               	ldr	x4, [x8, #0x28]
               	add	x0, x4, w0, uxtw
               	b	<addr>
               	mov	x1, x22
               	mov	x4, x21
               	mov	x3, x21
               	mov	x2, x23
               	mov	x0, #0xc8               // =200
               	bl	<addr>
               	mov	x3, #0xc0               // =192
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	add	x6, x5, #0x190
               	mov	x4, #0x0                // =0
               	add	x0, x5, x4
               	ldr	q0, [x0]
               	ldr	q1, [x6, x4]
               	add	v0.16b, v0.16b, v1.16b
               	str	q0, [x0]
               	add	x4, x4, #0x10
               	cmp	x4, #0xc0
               	b.ne	<addr>
               	cmp	w3, #0xc8
               	b.ge	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldrb	w4, [x0, x3]
               	add	x5, x3, #0x190
               	ldrb	w5, [x0, x5]
               	add	x4, x4, x5
               	strb	w4, [x0, x3]
               	add	x3, x3, #0x1
               	cmp	w3, #0xc8
               	b.lt	<addr>
               	mov	x4, #0x80000000         // =2147483648
               	adrp	x1, <page>
               	adrp	x7, <page>
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	mov	x3, #0x0                // =0
               	b	<addr>
               	ldrb	w0, [x0]
               	strb	w0, [x5, x3]
               	add	x3, x3, #0x1
               	cmp	w3, #0x320
               	b.hs	<addr>
               	sub	x0, x3, x20
               	cmp	w0, w4
               	b.hs	<addr>
               	ldr	x6, [x1, #0x20]
               	add	x0, x6, w0, uxtw
               	b	<addr>
               	ldr	x6, [x7, #0x28]
               	add	x0, x6, w0, uxtw
               	b	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x320              // =800
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp, #0x40]
               	ldr	x24, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x50
               	ret
               	mov	x1, x23
               	mov	x4, x21
               	mov	x3, x21
               	mov	x2, x22
               	mov	x0, #0xc8               // =200
               	bl	<addr>
               	mov	x0, #0xc0               // =192
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	add	x1, x5, #0x190
               	mov	x3, #0x0                // =0
               	add	x4, x1, x3
               	ldr	q0, [x4]
               	ldr	q1, [x5, x3]
               	add	v0.16b, v0.16b, v1.16b
               	str	q0, [x4]
               	add	x3, x3, #0x10
               	cmp	x3, #0xc0
               	b.ne	<addr>
               	cmp	w0, #0xc8
               	b.ge	<addr>
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	add	x4, x0, #0x190
               	ldrb	w1, [x3, x4]
               	ldrb	w5, [x3, x0]
               	add	x1, x1, x5
               	strb	w1, [x3, x4]
               	add	x0, x0, #0x1
               	cmp	w0, #0xc8
               	b.lt	<addr>
               	mov	x1, #0x80000000         // =2147483648
               	adrp	x6, <page>
               	adrp	x7, <page>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x0, #0x0                // =0
               	b	<addr>
               	ldrb	w3, [x3]
               	strb	w3, [x4, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x320
               	b.hs	<addr>
               	sub	x3, x0, x20
               	cmp	w3, w1
               	b.hs	<addr>
               	ldr	x5, [x6, #0x20]
               	add	x3, x5, w3, uxtw
               	b	<addr>
               	ldr	x5, [x7, #0x28]
               	add	x3, x5, w3, uxtw
               	b	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x320              // =800
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x2                // =2
               	ldp	x29, x30, [sp, #0x40]
               	ldr	x24, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x50
               	ret
               	cmp	w20, #0x3
               	b.lo	<addr>
               	mov	x2, x23
               	mov	x4, x21
               	mov	x3, x21
               	mov	x0, #0x3                // =3
               	mov	x1, #0xc8               // =200
               	bl	<addr>
               	mov	x0, #0x3                // =3
               	add	x1, x20, #0x3
               	mov	w3, w1
               	mov	x1, #0x100000000        // =4294967296
               	sub	x1, x1, x3
               	cmp	x1, #0xc5
               	mov	x17, #0xc5              // =197
               	csel	x4, x1, x17, lo
               	cmp	x4, #0x20
               	cset	x2, hs
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	tbz	w2, #0x0, <addr>
               	and	x4, x4, #0xfffffffffffffff0
               	adrp	x6, <page>
               	add	x6, x6, <lo12>
               	add	x2, x6, #0x3
               	add	x5, x2, #0x190
               	add	x6, x6, x3
               	add	x2, x5, x4
               	add	x3, x6, x4
               	cmp	x2, x6
               	cset	x2, ls
               	cmp	x3, x5
               	cset	x3, ls
               	orr	x2, x2, x3
               	cbz	x2, <addr>
               	add	x0, x4, #0x3
               	mov	x3, #0x0                // =0
               	add	x7, x5, x3
               	ldr	q0, [x7]
               	ldr	q1, [x6, x3]
               	add	v0.16b, v0.16b, v1.16b
               	str	q0, [x7]
               	add	x3, x3, #0x10
               	cmp	x3, x4
               	b.ne	<addr>
               	cmp	w0, #0xc8
               	b.ge	<addr>
               	add	x3, x0, #0x190
               	ldrb	w4, [x1, x3]
               	add	x5, x0, x20
               	ldrb	w5, [x1, w5, uxtw]
               	add	x4, x4, x5
               	strb	w4, [x1, x3]
               	add	x0, x0, #0x1
               	cmp	w0, #0xc8
               	b.lt	<addr>
               	mov	x3, #0x80000000         // =2147483648
               	adrp	x6, <page>
               	adrp	x7, <page>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x0, #0x0                // =0
               	b	<addr>
               	ldrb	w1, [x1]
               	strb	w1, [x4, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x320
               	b.hs	<addr>
               	sub	x1, x0, x20
               	cmp	w1, w3
               	b.hs	<addr>
               	ldr	x5, [x6, #0x20]
               	add	x1, x5, w1, uxtw
               	b	<addr>
               	ldr	x5, [x7, #0x28]
               	add	x1, x5, w1, uxtw
               	b	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x320              // =800
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x3                // =3
               	ldp	x29, x30, [sp, #0x40]
               	ldr	x24, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x50
               	ret
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x0, #0x0                // =0
               	movi	v0.2d, #0000000000000000
               	ldr	q1, [x1, x0]
               	uaddlp	v1.8h, v1.16b
               	uaddlp	v1.4s, v1.8h
               	uadalp	v0.2d, v1.4s
               	add	x0, x0, #0x10
               	cmp	x0, #0x320
               	b.ne	<addr>
               	ext	v1.16b, v0.16b, v0.16b, #0x8
               	add	v0.2d, v0.2d, v1.2d
               	mov	x1, v0.d[0]
               	str	x1, [sp, #0x38]
               	mov	x1, x22
               	mov	x2, x21
               	mov	x0, #0x320              // =800
               	bl	<addr>
               	ldr	x1, [sp, #0x38]
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	ldp	x29, x30, [sp, #0x40]
               	ldr	x24, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x50
               	ret
               	mov	x1, x22
               	mov	x2, x21
               	mov	x0, #0xc8               // =200
               	bl	<addr>
               	mov	x0, #0x0                // =0
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	add	x1, x0, #0x1
               	ldrb	w4, [x3, x1]
               	strb	w4, [x3, x0]
               	add	x4, x0, #0x2
               	ldrb	w5, [x3, x4]
               	strb	w5, [x3, x1]
               	add	x1, x0, #0x3
               	ldrb	w5, [x3, x1]
               	strb	w5, [x3, x4]
               	add	x0, x0, #0x4
               	ldrb	w4, [x3, x0]
               	strb	w4, [x3, x1]
               	cmp	w0, #0xc8
               	b.lt	<addr>
               	mov	x3, #0x80000000         // =2147483648
               	adrp	x6, <page>
               	adrp	x7, <page>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x0, #0x0                // =0
               	b	<addr>
               	ldrb	w1, [x1]
               	strb	w1, [x4, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x320
               	b.hs	<addr>
               	sub	x1, x0, x20
               	cmp	w1, w3
               	b.hs	<addr>
               	ldr	x5, [x6, #0x20]
               	add	x1, x5, w1, uxtw
               	b	<addr>
               	ldr	x5, [x7, #0x28]
               	add	x1, x5, w1, uxtw
               	b	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x320              // =800
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x5                // =5
               	ldp	x29, x30, [sp, #0x40]
               	ldr	x24, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x50
               	ret
               	mov	x1, x22
               	mov	x2, x21
               	mov	x0, #0xc8               // =200
               	bl	<addr>
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	add	x4, x0, #0x1
               	ldrb	w3, [x1, x0]
               	strb	w3, [x1, x4]
               	add	x4, x0, #0x2
               	strb	w3, [x1, x4]
               	add	x4, x0, #0x3
               	strb	w3, [x1, x4]
               	add	x0, x0, #0x4
               	strb	w3, [x1, x0]
               	cmp	w0, #0xc8
               	b.lt	<addr>
               	mov	x3, #0x80000000         // =2147483648
               	adrp	x2, <page>
               	adrp	x6, <page>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x0, #0x0                // =0
               	b	<addr>
               	ldrb	w1, [x1]
               	strb	w1, [x4, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x320
               	b.hs	<addr>
               	sub	x1, x0, x20
               	cmp	w1, w3
               	b.hs	<addr>
               	ldr	x5, [x2, #0x20]
               	add	x1, x5, w1, uxtw
               	b	<addr>
               	ldr	x5, [x6, #0x28]
               	add	x1, x5, w1, uxtw
               	b	<addr>
               	adrp	x21, <page>
               	add	x21, x21, <lo12>
               	mov	x1, x21
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x2, #0x320              // =800
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x6                // =6
               	ldp	x29, x30, [sp, #0x40]
               	ldr	x24, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x50
               	ret
               	mov	x3, #0x80000000         // =2147483648
               	mov	x2, #0x7                // =7
               	adrp	x6, <page>
               	adrp	x7, <page>
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	mov	x0, #0x0                // =0
               	b	<addr>
               	lsr	x4, x0, #3
               	madd	x4, x0, x2, x4
               	and	x4, x4, #0xff
               	strb	w4, [x1]
               	strb	w4, [x5, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x320
               	b.hs	<addr>
               	sub	x1, x0, x20
               	cmp	w1, w3
               	b.hs	<addr>
               	ldr	x4, [x6, #0x20]
               	add	x1, x4, w1, uxtw
               	b	<addr>
               	ldr	x4, [x7, #0x28]
               	add	x1, x4, w1, uxtw
               	b	<addr>
               	sub	x1, x3, x20
               	add	x2, x3, x23
               	mov	x3, x24
               	mov	x4, x24
               	mov	x0, #0xc8               // =200
               	bl	<addr>
               	mov	x0, #0xc0               // =192
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	add	x4, x3, #0x190
               	mov	x1, #0x0                // =0
               	add	x2, x3, x1
               	ldr	q0, [x2]
               	ldr	q1, [x4, x1]
               	add	v0.16b, v0.16b, v1.16b
               	str	q0, [x2]
               	add	x1, x1, #0x10
               	cmp	x1, #0xc0
               	b.ne	<addr>
               	cmp	w0, #0xc8
               	b.ge	<addr>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldrb	w2, [x1, x0]
               	add	x3, x0, #0x190
               	ldrb	w3, [x1, x3]
               	add	x2, x2, x3
               	strb	w2, [x1, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0xc8
               	b.lt	<addr>
               	mov	x2, #0x80000000         // =2147483648
               	adrp	x4, <page>
               	adrp	x5, <page>
               	mov	x0, #0x0                // =0
               	b	<addr>
               	ldrb	w1, [x1]
               	strb	w1, [x21, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x320
               	b.hs	<addr>
               	sub	x1, x0, x20
               	cmp	w1, w2
               	b.hs	<addr>
               	ldr	x3, [x4, #0x20]
               	add	x1, x3, w1, uxtw
               	b	<addr>
               	ldr	x3, [x5, #0x28]
               	add	x1, x3, w1, uxtw
               	b	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x320              // =800
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x7                // =7
               	ldp	x29, x30, [sp, #0x40]
               	ldr	x24, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x50
               	ret
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0x40]
               	ldr	x24, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x50
               	ret

<main>:
               	str	x20, [sp, #-0x30]!
               	stp	x29, x30, [sp, #0x20]
               	add	x29, sp, #0x20
               	mov	x0, #0x0                // =0
               	mov	x1, #0x10000            // =65536
               	movk	x1, #0x1, lsl #32
               	mov	x2, #0x0                // =0
               	mov	x3, #0x4022             // =16418
               	mov	x4, #-0x1               // =-1
               	mov	x5, #0x0                // =0
               	bl	<addr>
               	mov	x20, x0
               	cmn	x20, #0x1
               	b.ne	<addr>
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0x20]
               	ldr	x20, [sp], #0x30
               	ret
               	mov	x0, x20
               	mov	x1, #0x10000            // =65536
               	mov	x2, #0x3                // =3
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0xb                // =11
               	ldp	x29, x30, [sp, #0x20]
               	ldr	x20, [sp], #0x30
               	ret
               	mov	x17, #0x100000000       // =4294967296
               	add	x0, x20, x17
               	mov	x1, #0x10000            // =65536
               	sub	x0, x0, x1
               	mov	x1, #0x20000            // =131072
               	mov	x2, #0x3                // =3
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0xc                // =12
               	ldp	x29, x30, [sp, #0x20]
               	ldr	x20, [sp], #0x30
               	ret
               	adrp	x0, <page>
               	adrp	x1, <page>
               	str	x20, [x1, #0x28]
               	str	x20, [x0, #0x20]
               	mov	x17, #0x80000000        // =2147483648
               	add	x2, x20, x17
               	mov	x1, x20
               	mov	x0, #0x0                // =0
               	bl	<addr>
               	sxtw	x2, w0
               	cbz	x2, <addr>
               	mov	x0, #0x0                // =0
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	ldr	w1, [x1, x0, lsl #2]
               	str	x2, [sp, #0x18]
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	ldr	x2, [sp, #0x18]
               	mov	x0, x2
               	ldp	x29, x30, [sp, #0x20]
               	ldr	x20, [sp], #0x30
               	ret
               	mov	x17, #0x80000000        // =2147483648
               	add	x2, x20, x17
               	mov	x1, x20
               	mov	x0, #0x1                // =1
               	bl	<addr>
               	sxtw	x2, w0
               	cbz	x2, <addr>
               	mov	x0, #0x1                // =1
               	b	<addr>
               	mov	x17, #0x80000000        // =2147483648
               	add	x2, x20, x17
               	mov	x1, x20
               	mov	x0, #0x3                // =3
               	bl	<addr>
               	sxtw	x2, w0
               	cbz	x2, <addr>
               	mov	x0, #0x2                // =2
               	b	<addr>
               	mov	x17, #0x80000000        // =2147483648
               	add	x2, x20, x17
               	mov	x1, x20
               	mov	x0, #0xf                // =15
               	bl	<addr>
               	sxtw	x2, w0
               	cbz	x2, <addr>
               	mov	x0, #0x3                // =3
               	b	<addr>
               	mov	x17, #0x80000000        // =2147483648
               	add	x2, x20, x17
               	mov	x1, x20
               	mov	x0, #0x10               // =16
               	bl	<addr>
               	sxtw	x2, w0
               	cbz	x2, <addr>
               	mov	x0, #0x4                // =4
               	b	<addr>
               	mov	x17, #0x80000000        // =2147483648
               	add	x2, x20, x17
               	mov	x1, x20
               	mov	x0, #0x1f               // =31
               	bl	<addr>
               	sxtw	x2, w0
               	cbz	x2, <addr>
               	mov	x0, #0x5                // =5
               	b	<addr>
               	mov	x17, #0x80000000        // =2147483648
               	add	x2, x20, x17
               	mov	x1, x20
               	mov	x0, #0x21               // =33
               	bl	<addr>
               	sxtw	x2, w0
               	cbz	x2, <addr>
               	mov	x0, #0x6                // =6
               	b	<addr>
               	mov	x17, #0x80000000        // =2147483648
               	add	x2, x20, x17
               	mov	x1, x20
               	mov	x0, #0x40               // =64
               	bl	<addr>
               	sxtw	x2, w0
               	cbz	x2, <addr>
               	mov	x0, #0x7                // =7
               	b	<addr>
               	mov	x17, #0x80000000        // =2147483648
               	add	x2, x20, x17
               	mov	x1, x20
               	mov	x0, #0x41               // =65
               	bl	<addr>
               	sxtw	x2, w0
               	cbz	x2, <addr>
               	mov	x0, #0x8                // =8
               	b	<addr>
               	mov	x17, #0x80000000        // =2147483648
               	add	x2, x20, x17
               	mov	x1, x20
               	mov	x0, #0x64               // =100
               	bl	<addr>
               	sxtw	x2, w0
               	cbz	x2, <addr>
               	mov	x0, #0x9                // =9
               	b	<addr>
               	mov	x17, #0x80000000        // =2147483648
               	add	x2, x20, x17
               	mov	x1, x20
               	mov	x0, #0x7f               // =127
               	bl	<addr>
               	sxtw	x2, w0
               	cbz	x2, <addr>
               	mov	x0, #0xa                // =10
               	b	<addr>
               	mov	x17, #0x80000000        // =2147483648
               	add	x2, x20, x17
               	mov	x1, x20
               	mov	x0, #0x80               // =128
               	bl	<addr>
               	sxtw	x2, w0
               	cbz	x2, <addr>
               	mov	x0, #0xb                // =11
               	b	<addr>
               	mov	x17, #0x80000000        // =2147483648
               	add	x2, x20, x17
               	mov	x1, x20
               	mov	x0, #0xc7               // =199
               	bl	<addr>
               	sxtw	x2, w0
               	cbz	x2, <addr>
               	mov	x0, #0xc                // =12
               	b	<addr>
               	mov	x17, #0x80000000        // =2147483648
               	add	x2, x20, x17
               	mov	x1, x20
               	mov	x0, #0xc8               // =200
               	bl	<addr>
               	sxtw	x2, w0
               	cbz	x2, <addr>
               	mov	x0, #0xd                // =13
               	b	<addr>
               	mov	x17, #0x80000000        // =2147483648
               	add	x2, x20, x17
               	mov	x1, x20
               	mov	x0, #0x1f4              // =500
               	bl	<addr>
               	sxtw	x2, w0
               	cbz	x2, <addr>
               	mov	x0, #0xe                // =14
               	b	<addr>
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0x20]
               	ldr	x20, [sp], #0x30
               	ret
