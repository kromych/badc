
loop_from_a_quotient.aarch64:	file format elf64-littleaarch64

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

<from_quotient>:
               	sdiv	w2, w2, w3
               	sxtw	x2, w2
               	mov	x3, #0x28               // =40
               	cmp	w2, #0x28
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
               	cmp	w2, #0x28
               	b.ge	<addr>
               	ldrsw	x3, [x1, x2, lsl #2]
               	add	x3, x3, #0x1
               	str	w3, [x0, x2, lsl #2]
               	add	x2, x2, #0x1
               	cmp	w2, #0x28
               	b.lt	<addr>
               	ret

<from_remainder>:
               	sdiv	w17, w2, w3
               	msub	w2, w17, w3, w2
               	sxtw	x2, w2
               	mov	x3, #0x28               // =40
               	cmp	w2, #0x28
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
               	cmp	w2, #0x28
               	b.ge	<addr>
               	ldrsw	x3, [x1, x2, lsl #2]
               	add	x3, x3, #0x1
               	str	w3, [x0, x2, lsl #2]
               	add	x2, x2, #0x1
               	cmp	w2, #0x28
               	b.lt	<addr>
               	ret

<to_quotient>:
               	mov	x4, #-0x28              // =-40
               	sdiv	w5, w2, w3
               	cmp	w4, w5
               	b.ge	<addr>
               	ldrsw	x5, [x1, x4, lsl #2]
               	add	x5, x5, #0x1
               	str	w5, [x0, x4, lsl #2]
               	add	x4, x4, #0x1
               	sdiv	w5, w2, w3
               	cmp	w4, w5
               	b.lt	<addr>
               	ret

<down_from_quotient>:
               	sdiv	w2, w2, w3
               	sxtw	x2, w2
               	cmn	w2, #0x28
               	b.lt	<addr>
               	ldrsw	x3, [x1, x2, lsl #2]
               	add	x3, x3, #0x1
               	str	w3, [x0, x2, lsl #2]
               	sub	x2, x2, #0x1
               	cmn	w2, #0x28
               	b.ge	<addr>
               	ret

<sum_from_quotient>:
               	mov	x3, x0
               	mov	x0, #0x0                // =0
               	sdiv	w1, w1, w2
               	sxtw	x1, w1
               	cmp	w1, #0x14
               	b.gt	<addr>
               	ldrsb	x2, [x3, x1]
               	add	x0, x0, x2
               	add	x1, x1, #0x2
               	cmp	w1, #0x14
               	b.le	<addr>
               	ret

<main>:
               	stp	x20, x21, [sp, #-0x20]!
               	stp	x29, x30, [sp, #0x10]
               	add	x29, sp, #0x10
               	adrp	x21, <page>
               	add	x21, x21, <lo12>
               	add	x3, x21, #0x190
               	adrp	x20, <page>
               	add	x20, x20, <lo12>
               	add	x4, x20, #0x190
               	mov	x0, #0x0                // =0
               	mov	x16, #0x100000000       // =4294967296
               	dup	v0.2d, x16
               	mov	x1, #0x2                // =2
               	movk	x1, #0x3, lsl #32
               	mov	v0.d[1], x1
               	movi	v1.4s, #0x4
               	mov	x16, #0x3e8             // =1000
               	dup	v2.4s, w16
               	add	v3.4s, v0.4s, v2.4s
               	str	q3, [x20, x0]
               	add	v0.4s, v0.4s, v1.4s
               	add	x0, x0, #0x10
               	cmp	x0, #0x400
               	b.ne	<addr>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x0, #0x0                // =0
               	mov	x16, #0x100             // =256
               	movk	x16, #0x302, lsl #16
               	movk	x16, #0x504, lsl #32
               	movk	x16, #0x706, lsl #48
               	dup	v0.2d, x16
               	mov	x16, #0x908             // =2312
               	movk	x16, #0xb0a, lsl #16
               	movk	x16, #0xd0c, lsl #32
               	movk	x16, #0xf0e, lsl #48
               	fmov	d1, x16
               	mov	v0.d[1], v1.d[0]
               	movi	v1.16b, #0x10
               	movi	v2.16b, #0x20
               	sub	v3.16b, v0.16b, v2.16b
               	str	q3, [x1, x0]
               	add	v0.16b, v0.16b, v1.16b
               	add	x0, x0, #0x10
               	cmp	x0, #0x40
               	b.ne	<addr>
               	mov	x0, x3
               	mov	x1, x4
               	mov	x2, #-0xa2              // =-162
               	mov	x3, #0x5                // =5
               	bl	<addr>
               	mov	x1, #0x1                // =1
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x2, #0x0                // =0
               	mov	x0, x2
               	b	<addr>
               	cmp	w5, w3
               	cset	x3, eq
               	and	x1, x1, x3
               	str	w2, [x4, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x100
               	b.ge	<addr>
               	ldrsw	x5, [x21, x0, lsl #2]
               	cmp	w0, #0x44
               	b.lt	<addr>
               	cmp	w0, #0x8b
               	b.gt	<addr>
               	ldrsw	x3, [x20, x0, lsl #2]
               	add	x3, x3, #0x1
               	b	<addr>
               	mov	x3, x2
               	b	<addr>
               	cbnz	w1, <addr>
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x20
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x0, x0, #0x190
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	add	x1, x1, #0x190
               	mov	x2, #0xa2               // =162
               	mov	x3, #0x5                // =5
               	bl	<addr>
               	mov	x1, #0x1                // =1
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	adrp	x6, <page>
               	add	x6, x6, <lo12>
               	mov	x2, #0x0                // =0
               	mov	x0, x2
               	b	<addr>
               	cmp	w5, w4
               	cset	x4, eq
               	and	x1, x1, x4
               	str	w2, [x3, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x100
               	b.ge	<addr>
               	ldrsw	x5, [x3, x0, lsl #2]
               	cmp	w0, #0x84
               	b.lt	<addr>
               	cmp	w0, #0x8b
               	b.gt	<addr>
               	ldrsw	x4, [x6, x0, lsl #2]
               	add	x4, x4, #0x1
               	b	<addr>
               	mov	x4, x2
               	b	<addr>
               	cbnz	w1, <addr>
               	mov	x0, #0x2                // =2
               	ldp	x29, x30, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x20
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x0, x0, #0x190
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	add	x1, x1, #0x190
               	mov	x2, #-0xa2              // =-162
               	mov	x3, #0x32               // =50
               	bl	<addr>
               	mov	x1, #0x1                // =1
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	adrp	x6, <page>
               	add	x6, x6, <lo12>
               	mov	x2, #0x0                // =0
               	mov	x0, x2
               	b	<addr>
               	cmp	w5, w4
               	cset	x4, eq
               	and	x1, x1, x4
               	str	w2, [x3, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x100
               	b.ge	<addr>
               	ldrsw	x5, [x3, x0, lsl #2]
               	cmp	w0, #0x58
               	b.lt	<addr>
               	cmp	w0, #0x8b
               	b.gt	<addr>
               	ldrsw	x4, [x6, x0, lsl #2]
               	add	x4, x4, #0x1
               	b	<addr>
               	mov	x4, x2
               	b	<addr>
               	cbnz	w1, <addr>
               	mov	x0, #0x3                // =3
               	ldp	x29, x30, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x20
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x0, x0, #0x190
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	add	x1, x1, #0x190
               	mov	x2, #-0xa2              // =-162
               	mov	x3, #0x5                // =5
               	bl	<addr>
               	mov	x1, #0x1                // =1
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	adrp	x6, <page>
               	add	x6, x6, <lo12>
               	mov	x2, #0x0                // =0
               	mov	x0, x2
               	b	<addr>
               	cmp	w5, w4
               	cset	x4, eq
               	and	x1, x1, x4
               	str	w2, [x3, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x100
               	b.ge	<addr>
               	ldrsw	x5, [x3, x0, lsl #2]
               	cmp	w0, #0x3c
               	b.lt	<addr>
               	cmp	w0, #0x43
               	b.gt	<addr>
               	ldrsw	x4, [x6, x0, lsl #2]
               	add	x4, x4, #0x1
               	b	<addr>
               	mov	x4, x2
               	b	<addr>
               	cbnz	w1, <addr>
               	mov	x0, #0x4                // =4
               	ldp	x29, x30, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x20
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x0, x0, #0x190
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	add	x1, x1, #0x190
               	mov	x2, #-0xa2              // =-162
               	mov	x3, #0x5                // =5
               	bl	<addr>
               	mov	x1, #0x1                // =1
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	adrp	x6, <page>
               	add	x6, x6, <lo12>
               	mov	x2, #0x0                // =0
               	mov	x0, x2
               	b	<addr>
               	cmp	w5, w4
               	cset	x4, eq
               	and	x1, x1, x4
               	str	w2, [x3, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x100
               	b.ge	<addr>
               	ldrsw	x5, [x3, x0, lsl #2]
               	cmp	w0, #0x3c
               	b.lt	<addr>
               	cmp	w0, #0x44
               	b.gt	<addr>
               	ldrsw	x4, [x6, x0, lsl #2]
               	add	x4, x4, #0x1
               	b	<addr>
               	mov	x4, x2
               	b	<addr>
               	cbnz	w1, <addr>
               	mov	x0, #0x5                // =5
               	ldp	x29, x30, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x20
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x0, x0, #0x20
               	mov	x1, #-0x64              // =-100
               	mov	x2, #0xa                // =10
               	bl	<addr>
               	cmp	x0, #0x50
               	b.eq	<addr>
               	mov	x0, #0x6                // =6
               	ldp	x29, x30, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x20
               	ret
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x20
               	ret
