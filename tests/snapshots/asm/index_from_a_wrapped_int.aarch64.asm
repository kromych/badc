
index_from_a_wrapped_int.aarch64:	file format elf64-littleaarch64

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

<quotient>:
               	sdiv	w2, w2, w3
               	sxtw	x4, w2
               	mov	x2, #0x0                // =0
               	mov	x3, #0x40               // =64
               	add	x5, x1, x4, lsl #2
               	add	x6, x0, x4, lsl #2
               	add	x7, x6, #0x100
               	add	x8, x5, #0x100
               	cmp	x7, x5
               	cset	x7, ls
               	cmp	x8, x6
               	cset	x8, ls
               	orr	x7, x7, x8
               	cbz	x7, <addr>
               	mov	x2, #0x0                // =0
               	movi	v0.4s, #0x1
               	ldr	q1, [x5, x2]
               	add	v1.4s, v1.4s, v0.4s
               	str	q1, [x6, x2]
               	add	x2, x2, #0x10
               	cmp	x2, #0x100
               	b.ne	<addr>
               	mov	x2, x3
               	b	<addr>
               	add	x3, x4, x2
               	ldrsw	x5, [x1, w3, sxtw #2]
               	add	x5, x5, #0x1
               	str	w5, [x0, w3, sxtw #2]
               	add	x2, x2, #0x1
               	cmp	w2, #0x40
               	b.lt	<addr>
               	ret

<remainder_>:
               	sdiv	w17, w2, w3
               	msub	w2, w17, w3, w2
               	sxtw	x4, w2
               	mov	x2, #0x0                // =0
               	mov	x3, #0x40               // =64
               	add	x5, x1, x4, lsl #2
               	add	x6, x0, x4, lsl #2
               	add	x7, x6, #0x100
               	add	x8, x5, #0x100
               	cmp	x7, x5
               	cset	x7, ls
               	cmp	x8, x6
               	cset	x8, ls
               	orr	x7, x7, x8
               	cbz	x7, <addr>
               	mov	x2, #0x0                // =0
               	movi	v0.4s, #0x1
               	ldr	q1, [x5, x2]
               	add	v1.4s, v1.4s, v0.4s
               	str	q1, [x6, x2]
               	add	x2, x2, #0x10
               	cmp	x2, #0x100
               	b.ne	<addr>
               	mov	x2, x3
               	b	<addr>
               	add	x3, x4, x2
               	ldrsw	x5, [x1, w3, sxtw #2]
               	add	x5, x5, #0x1
               	str	w5, [x0, w3, sxtw #2]
               	add	x2, x2, #0x1
               	cmp	w2, #0x40
               	b.lt	<addr>
               	ret

<loaded>:
               	ldr	w2, [x2]
               	sxtw	x4, w2
               	mov	x2, #0x0                // =0
               	mov	x3, #0x40               // =64
               	add	x5, x1, x4, lsl #2
               	add	x6, x0, x4, lsl #2
               	add	x7, x6, #0x100
               	add	x8, x5, #0x100
               	cmp	x7, x5
               	cset	x7, ls
               	cmp	x8, x6
               	cset	x8, ls
               	orr	x7, x7, x8
               	cbz	x7, <addr>
               	mov	x2, #0x0                // =0
               	movi	v0.4s, #0x1
               	ldr	q1, [x5, x2]
               	add	v1.4s, v1.4s, v0.4s
               	str	q1, [x6, x2]
               	add	x2, x2, #0x10
               	cmp	x2, #0x100
               	b.ne	<addr>
               	mov	x2, x3
               	b	<addr>
               	add	x3, x4, x2
               	ldrsw	x5, [x1, w3, sxtw #2]
               	add	x5, x5, #0x1
               	str	w5, [x0, w3, sxtw #2]
               	add	x2, x2, #0x1
               	cmp	w2, #0x40
               	b.lt	<addr>
               	ret

<product>:
               	mul	x2, x2, x3
               	sxtw	x4, w2
               	mov	x2, #0x0                // =0
               	mov	x3, #0x40               // =64
               	add	x5, x1, x4, lsl #2
               	add	x6, x0, x4, lsl #2
               	add	x7, x6, #0x100
               	add	x8, x5, #0x100
               	cmp	x7, x5
               	cset	x7, ls
               	cmp	x8, x6
               	cset	x8, ls
               	orr	x7, x7, x8
               	cbz	x7, <addr>
               	mov	x2, #0x0                // =0
               	movi	v0.4s, #0x1
               	ldr	q1, [x5, x2]
               	add	v1.4s, v1.4s, v0.4s
               	str	q1, [x6, x2]
               	add	x2, x2, #0x10
               	cmp	x2, #0x100
               	b.ne	<addr>
               	mov	x2, x3
               	b	<addr>
               	add	x3, x4, x2
               	ldrsw	x5, [x1, w3, sxtw #2]
               	add	x5, x5, #0x1
               	str	w5, [x0, w3, sxtw #2]
               	add	x2, x2, #0x1
               	cmp	w2, #0x40
               	b.lt	<addr>
               	ret

<truncated>:
               	sxtw	x4, w2
               	mov	x2, #0x0                // =0
               	mov	x3, #0x40               // =64
               	add	x5, x1, x4, lsl #2
               	add	x6, x0, x4, lsl #2
               	add	x7, x6, #0x100
               	add	x8, x5, #0x100
               	cmp	x7, x5
               	cset	x7, ls
               	cmp	x8, x6
               	cset	x8, ls
               	orr	x7, x7, x8
               	cbz	x7, <addr>
               	mov	x2, #0x0                // =0
               	movi	v0.4s, #0x1
               	ldr	q1, [x5, x2]
               	add	v1.4s, v1.4s, v0.4s
               	str	q1, [x6, x2]
               	add	x2, x2, #0x10
               	cmp	x2, #0x100
               	b.ne	<addr>
               	mov	x2, x3
               	b	<addr>
               	add	x3, x4, x2
               	ldrsw	x5, [x1, w3, sxtw #2]
               	add	x5, x5, #0x1
               	str	w5, [x0, w3, sxtw #2]
               	add	x2, x2, #0x1
               	cmp	w2, #0x40
               	b.lt	<addr>
               	ret

<next>:
               	mul	x2, x2, x3
               	add	x2, x2, #0x1
               	sxtw	x3, w2
               	mov	x2, #0x0                // =0
               	mov	x4, #0x40               // =64
               	add	x5, x1, x3, lsl #2
               	sub	x5, x5, #0x4
               	add	x7, x0, x3, lsl #2
               	add	x6, x7, #0x100
               	add	x8, x5, #0x100
               	cmp	x6, x5
               	cset	x9, ls
               	cmp	x8, x7
               	cset	x8, ls
               	sub	x6, x3, #0x1
               	orr	x8, x9, x8
               	cbz	x8, <addr>
               	mov	x2, #0x0                // =0
               	movi	v0.4s, #0x1
               	ldr	q1, [x5, x2]
               	add	v1.4s, v1.4s, v0.4s
               	str	q1, [x7, x2]
               	add	x2, x2, #0x10
               	cmp	x2, #0x100
               	b.ne	<addr>
               	mov	x2, x4
               	b	<addr>
               	add	x4, x3, x2
               	add	x5, x6, x2
               	ldrsw	x5, [x1, w5, sxtw #2]
               	add	x5, x5, #0x1
               	str	w5, [x0, w4, sxtw #2]
               	add	x2, x2, #0x1
               	cmp	w2, #0x40
               	b.lt	<addr>
               	ret

<scaled>:
               	mul	x2, x2, x3
               	neg	x2, x2, lsl #1
               	sxtw	x4, w2
               	mov	x2, #0x0                // =0
               	mov	x3, #0x40               // =64
               	add	x5, x1, x4, lsl #2
               	add	x6, x0, x4, lsl #2
               	add	x7, x6, #0x100
               	add	x8, x5, #0x100
               	cmp	x7, x5
               	cset	x7, ls
               	cmp	x8, x6
               	cset	x8, ls
               	orr	x7, x7, x8
               	cbz	x7, <addr>
               	mov	x2, #0x0                // =0
               	movi	v0.4s, #0x1
               	ldr	q1, [x5, x2]
               	add	v1.4s, v1.4s, v0.4s
               	str	q1, [x6, x2]
               	add	x2, x2, #0x10
               	cmp	x2, #0x100
               	b.ne	<addr>
               	mov	x2, x3
               	b	<addr>
               	add	x3, x4, x2
               	ldrsw	x5, [x1, w3, sxtw #2]
               	add	x5, x5, #0x1
               	str	w5, [x0, w3, sxtw #2]
               	add	x2, x2, #0x1
               	cmp	w2, #0x40
               	b.lt	<addr>
               	ret

<masked>:
               	mul	x2, x2, x3
               	and	x5, x2, #0xff
               	mov	x2, #0x0                // =0
               	mov	x3, #0x40               // =64
               	add	x4, x1, x5, lsl #2
               	sub	x4, x4, #0x400
               	add	x6, x0, x5, lsl #2
               	sub	x6, x6, #0x400
               	add	x7, x6, #0x100
               	add	x8, x4, #0x100
               	cmp	x7, x4
               	cset	x7, ls
               	cmp	x8, x6
               	cset	x8, ls
               	sub	x5, x5, #0x100
               	orr	x7, x7, x8
               	cbz	x7, <addr>
               	mov	x2, #0x0                // =0
               	movi	v0.4s, #0x1
               	ldr	q1, [x4, x2]
               	add	v1.4s, v1.4s, v0.4s
               	str	q1, [x6, x2]
               	add	x2, x2, #0x10
               	cmp	x2, #0x100
               	b.ne	<addr>
               	mov	x2, x3
               	b	<addr>
               	add	x3, x5, x2
               	ldrsw	x4, [x1, x3, lsl #2]
               	add	x4, x4, #0x1
               	str	w4, [x0, x3, lsl #2]
               	add	x2, x2, #0x1
               	cmp	w2, #0x40
               	b.lt	<addr>
               	ret

<started>:
               	mul	x2, x2, x3
               	sxtw	x2, w2
               	mov	x3, #0x3d               // =61
               	cmp	w2, #0x3d
               	cset	x4, lt
               	sub	x3, x3, x2
               	cmp	x3, #0x8
               	cset	x5, hs
               	and	x4, x4, x5
               	cbz	x4, <addr>
               	and	x7, x3, #0xfffffffffffffffc
               	lsl	x4, x7, #2
               	lsl	x3, x2, #2
               	add	x5, x1, x3
               	add	x6, x0, x3
               	add	x3, x6, x4
               	add	x8, x5, x4
               	cmp	x3, x5
               	cset	x3, ls
               	cmp	x8, x6
               	cset	x8, ls
               	orr	x3, x3, x8
               	cbz	x3, <addr>
               	add	x2, x2, x7
               	mov	x3, #0x0                // =0
               	movi	v0.4s, #0x1
               	ldr	q1, [x5, x3]
               	add	v1.4s, v1.4s, v0.4s
               	str	q1, [x6, x3]
               	add	x3, x3, #0x10
               	cmp	x3, x4
               	b.ne	<addr>
               	cmp	w2, #0x3d
               	b.ge	<addr>
               	ldrsw	x3, [x1, x2, lsl #2]
               	add	x3, x3, #0x1
               	str	w3, [x0, x2, lsl #2]
               	add	x2, x2, #0x1
               	cmp	w2, #0x3d
               	b.lt	<addr>
               	ret

<bounded>:
               	mov	x4, #-0x43              // =-67
               	mul	x2, x2, x3
               	cmp	w4, w2
               	b.ge	<addr>
               	ldrsw	x3, [x1, x4, lsl #2]
               	add	x3, x3, #0x1
               	str	w3, [x0, x4, lsl #2]
               	add	x4, x4, #0x1
               	cmp	w4, w2
               	b.lt	<addr>
               	ret

<narrow>:
               	mul	x1, x1, x1
               	sxth	x1, w1
               	add	x1, x0, x1, lsl #1
               	mov	x0, #0x0                // =0
               	mov	x16, #0x10000           // =65536
               	movk	x16, #0x2, lsl #32
               	movk	x16, #0x3, lsl #48
               	dup	v0.2d, x16
               	mov	x16, #0x4               // =4
               	movk	x16, #0x5, lsl #16
               	movk	x16, #0x6, lsl #32
               	movk	x16, #0x7, lsl #48
               	fmov	d1, x16
               	mov	v0.d[1], v1.d[0]
               	movi	v1.8h, #0x8
               	str	q0, [x1, x0]
               	add	v0.8h, v0.8h, v1.8h
               	add	x0, x0, #0x10
               	cmp	x0, #0x80
               	b.ne	<addr>
               	ret

<widened>:
               	mul	x0, x0, x1
               	sub	x0, x0, #0xa
               	sxtw	x0, w0
               	add	x0, x0, #0x1
               	mov	x1, #0x0                // =0
               	mov	x3, #0x1b3              // =435
               	movk	x3, #0x100, lsl #32
               	ldrb	w4, [x2, x1]
               	eor	x0, x0, x4
               	mul	x0, x0, x3
               	add	x4, x1, #0x1
               	ldrb	w4, [x2, x4]
               	eor	x0, x0, x4
               	mul	x0, x0, x3
               	add	x4, x1, #0x2
               	ldrb	w4, [x2, x4]
               	eor	x0, x0, x4
               	mul	x0, x0, x3
               	add	x4, x1, #0x3
               	ldrb	w4, [x2, x4]
               	eor	x0, x0, x4
               	mul	x0, x0, x3
               	add	x1, x1, #0x4
               	cmp	w1, #0x40
               	b.lt	<addr>
               	ret

<filled>:
               	mov	x2, #0x0                // =0
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	adrp	x10, <page>
               	add	x10, x10, <lo12>
               	add	x7, x0, #0x40
               	mov	x1, x2
               	mov	x4, x2
               	mov	x3, x2
               	cmp	w1, w0
               	b.lt	<addr>
               	cmp	w1, w7
               	b.ge	<addr>
               	ldrsw	x6, [x10, x1, lsl #2]
               	add	x6, x6, #0x1
               	add	x3, x3, x6
               	ldrsw	x6, [x5, x1, lsl #2]
               	add	x4, x4, x6
               	cmp	w6, #0x0
               	cset	x6, ne
               	cmp	w1, w7
               	cset	x8, lt
               	cmp	w1, w0
               	csel	x8, x8, x2, ge
               	cmp	w6, w8
               	b.eq	<addr>
               	b	<addr>
               	mov	x6, x2
               	b	<addr>
               	str	w2, [x5, x1, lsl #2]
               	add	x1, x1, #0x1
               	cmp	w1, #0x100
               	b.lt	<addr>
               	cmp	w4, w3
               	cset	x0, eq
               	ret
               	mov	x0, #0x0                // =0
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x20
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x3, x0, #0x190
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	add	x4, x1, #0x190
               	mov	x0, #0xfffd             // =65533
               	movk	x0, #0xffff, lsl #16
               	str	w0, [sp, #0x18]
               	mov	x0, #0x0                // =0
               	mov	x16, #0x100000000       // =4294967296
               	dup	v0.2d, x16
               	mov	x2, #0x2                // =2
               	movk	x2, #0x3, lsl #32
               	mov	v0.d[1], x2
               	movi	v1.4s, #0x4
               	mov	x16, #0x3e8             // =1000
               	dup	v2.4s, w16
               	add	v3.4s, v0.4s, v2.4s
               	str	q3, [x1, x0]
               	add	v0.4s, v0.4s, v1.4s
               	add	x0, x0, #0x10
               	cmp	x0, #0x400
               	b.ne	<addr>
               	mov	x0, x3
               	mov	x1, x4
               	mov	x2, #-0x6               // =-6
               	mov	x3, #0x2                // =2
               	bl	<addr>
               	mov	x0, #0x61               // =97
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x0, x0, #0x190
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	add	x1, x1, #0x190
               	mov	x2, #-0x7               // =-7
               	mov	x3, #0x4                // =4
               	bl	<addr>
               	mov	x0, #0x61               // =97
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x0, x0, #0x190
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	add	x1, x1, #0x190
               	add	x2, sp, #0x18
               	bl	<addr>
               	mov	x0, #0x61               // =97
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x0, x0, #0x190
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	add	x1, x1, #0x190
               	mov	x2, #0x3                // =3
               	mov	x3, #0xffffffff         // =4294967295
               	bl	<addr>
               	mov	x0, #0x61               // =97
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x0, x0, #0x190
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	add	x1, x1, #0x190
               	mov	x2, #0xfffd             // =65533
               	movk	x2, #0xffff, lsl #16
               	movk	x2, #0x2, lsl #32
               	bl	<addr>
               	mov	x0, #0x61               // =97
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x1, x0, #0x194
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x0, x0, #0x190
               	mov	x2, #0x3                // =3
               	mov	x3, #0xffffffff         // =4294967295
               	bl	<addr>
               	mov	x0, #0x62               // =98
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x0, #0x6                // =6
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x0, x0, #0x190
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	add	x1, x1, #0x190
               	mov	x2, #0x3                // =3
               	mov	x3, #0xffffffff         // =4294967295
               	bl	<addr>
               	mov	x0, #0x6a               // =106
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x0, #0x7                // =7
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x0, x0, #0x190
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	add	x1, x1, #0x190
               	mov	x2, #0x3                // =3
               	mov	x3, #0xffffffff         // =4294967295
               	bl	<addr>
               	mov	x0, #0x61               // =97
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x0, #0x8                // =8
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x0, x0, #0x190
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	add	x1, x1, #0x190
               	mov	x2, #0x3                // =3
               	mov	x3, #0xffffffff         // =4294967295
               	bl	<addr>
               	mov	x0, #0x61               // =97
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x0, #0x9                // =9
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x0, x0, #0x190
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	add	x1, x1, #0x190
               	mov	x2, #0x3                // =3
               	mov	x3, #0xffffffff         // =4294967295
               	bl	<addr>
               	mov	x0, #0x21               // =33
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x0, #0xa                // =10
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	add	x0, x3, #0xc8
               	str	x3, [sp, #0x8]
               	mov	x1, #0xffff             // =65535
               	bl	<addr>
               	ldr	x3, [sp, #0x8]
               	mov	x1, #0x0                // =0
               	mov	x0, x1
               	ldrsh	x4, [x3, x0, lsl #1]
               	cmp	w0, #0x65
               	b.lt	<addr>
               	cmp	w0, #0xa5
               	b.ge	<addr>
               	sub	x2, x0, #0x65
               	cmp	w4, w2
               	b.eq	<addr>
               	b	<addr>
               	mov	x2, x1
               	cmp	w4, w2
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x100
               	b.lt	<addr>
               	mov	x3, #-0xc               // =-12
               	mov	x0, #0x0                // =0
               	mov	x1, #0x1b3              // =435
               	movk	x1, #0x100, lsl #32
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mul	x3, x3, x1
               	add	x4, x0, #0x1
               	ldrb	w4, [x2, x4]
               	eor	x3, x3, x4
               	mul	x3, x3, x1
               	add	x4, x0, #0x2
               	ldrb	w4, [x2, x4]
               	eor	x3, x3, x4
               	mul	x3, x3, x1
               	add	x4, x0, #0x3
               	ldrb	w4, [x2, x4]
               	eor	x3, x3, x4
               	mul	x3, x3, x1
               	add	x0, x0, #0x4
               	cmp	w0, #0x40
               	b.lt	<addr>
               	str	x3, [sp, #0x8]
               	mov	x0, #0x3                // =3
               	mov	x1, #0xffffffff         // =4294967295
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	mov	x3, #0x0                // =0
               	bl	<addr>
               	ldr	x3, [sp, #0x8]
               	cmp	x0, x3
               	b.eq	<addr>
               	mov	x0, #0xc                // =12
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0xb                // =11
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
