
overaligned_region_storage.aarch64:	file format elf64-littleaarch64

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

<fill>:
               	sxtw	x1, w1
               	mov	x3, #0x0                // =0
               	cmp	w1, #0x20
               	b.lt	<addr>
               	and	x3, x1, #0xfffffffffffffff0
               	mov	x4, #0x0                // =0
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
               	movi	v2.16b, #0x3
               	dup	v3.16b, w2
               	mul	v4.16b, v0.16b, v2.16b
               	add	v4.16b, v3.16b, v4.16b
               	str	q4, [x0, x4]
               	add	v0.16b, v0.16b, v1.16b
               	add	x4, x4, #0x10
               	cmp	x4, x3
               	b.ne	<addr>
               	cmp	w3, w1
               	b.ge	<addr>
               	add	x4, x3, x3, lsl #1
               	add	x4, x2, x4
               	strb	w4, [x0, x3]
               	add	x3, x3, #0x1
               	cmp	w3, w1
               	b.lt	<addr>
               	ret

<check>:
               	sub	x3, x3, #0x1
               	and	x3, x0, x3
               	cbz	x3, <addr>
               	mov	x0, #0x0                // =0
               	ret
               	mov	x3, #0x0                // =0
               	cmp	w3, w1
               	b.ge	<addr>
               	ldrb	w4, [x0, x3]
               	add	x5, x3, x3, lsl #1
               	add	x5, x2, x5
               	and	x5, x5, #0xff
               	cmp	w4, w5
               	b.ne	<addr>
               	add	x3, x3, #0x1
               	cmp	w3, w1
               	b.lt	<addr>
               	mov	x0, #0x1                // =1
               	ret
               	mov	x0, #0x0                // =0
               	ret

<one>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x220
               	str	x20, [sp]
               	mov	x20, x0
               	mov	x2, x20
               	add	x0, sp, #0x10
               	mov	x1, #0x210              // =528
               	bl	<addr>
               	mov	x2, x20
               	add	x0, sp, #0x10
               	mov	x1, #0x210              // =528
               	mov	x3, #0x10               // =16
               	bl	<addr>
               	ldr	x20, [sp]
               	add	sp, sp, #0x220
               	ldp	x29, x30, [sp], #0x10
               	ret

<branches>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x220
               	str	x20, [sp]
               	mov	x20, x1
               	cbz	w0, <addr>
               	mov	x2, x20
               	add	x0, sp, #0x10
               	mov	x1, #0x210              // =528
               	bl	<addr>
               	mov	x2, x20
               	add	x0, sp, #0x10
               	mov	x1, #0x210              // =528
               	mov	x3, #0x10               // =16
               	bl	<addr>
               	ldr	x20, [sp]
               	add	sp, sp, #0x220
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x2, x20, #0x1
               	add	x0, sp, #0x10
               	mov	x1, #0x210              // =528
               	bl	<addr>
               	add	x2, x20, #0x1
               	add	x0, sp, #0x10
               	mov	x1, #0x210              // =528
               	mov	x3, #0x10               // =16
               	bl	<addr>
               	ldr	x20, [sp]
               	add	sp, sp, #0x220
               	ldp	x29, x30, [sp], #0x10
               	ret

<joined>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x220
               	str	x20, [sp]
               	mov	x20, x1
               	cbz	w0, <addr>
               	add	x2, x20, #0x2
               	add	x0, sp, #0x10
               	mov	x1, #0x210              // =528
               	bl	<addr>
               	add	x2, x20, #0x2
               	add	x0, sp, #0x10
               	mov	x1, #0x210              // =528
               	mov	x3, #0x10               // =16
               	bl	<addr>
               	ldr	x20, [sp]
               	add	sp, sp, #0x220
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x2, x20, #0x3
               	add	x0, sp, #0x10
               	mov	x1, #0x210              // =528
               	bl	<addr>
               	add	x2, x20, #0x3
               	add	x0, sp, #0x10
               	mov	x1, #0x210              // =528
               	mov	x3, #0x10               // =16
               	bl	<addr>
               	b	<addr>

<sequence>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x220
               	stp	x20, x21, [sp]
               	mov	x20, x0
               	mov	x2, x20
               	add	x0, sp, #0x10
               	mov	x1, #0x210              // =528
               	bl	<addr>
               	mov	x2, x20
               	add	x0, sp, #0x10
               	mov	x1, #0x210              // =528
               	mov	x3, #0x10               // =16
               	bl	<addr>
               	and	x21, x0, #0x1
               	add	x2, x20, #0x9
               	add	x0, sp, #0x10
               	mov	x1, #0x210              // =528
               	bl	<addr>
               	add	x2, x20, #0x9
               	add	x0, sp, #0x10
               	mov	x1, #0x210              // =528
               	mov	x3, #0x10               // =16
               	bl	<addr>
               	and	x0, x21, x0
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x220
               	ldp	x29, x30, [sp], #0x10
               	ret

<nested>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x430
               	stp	x20, x21, [sp]
               	mov	x20, x0
               	mov	x2, x20
               	add	x0, sp, #0x10
               	mov	x1, #0x210              // =528
               	bl	<addr>
               	add	x2, x20, #0x14
               	add	x0, sp, #0x220
               	mov	x1, #0x210              // =528
               	bl	<addr>
               	add	x2, x20, #0x14
               	add	x0, sp, #0x220
               	mov	x1, #0x210              // =528
               	mov	x3, #0x10               // =16
               	bl	<addr>
               	and	x21, x0, #0x1
               	mov	x2, x20
               	add	x0, sp, #0x10
               	mov	x1, #0x210              // =528
               	mov	x3, #0x10               // =16
               	bl	<addr>
               	and	x21, x21, x0
               	add	x0, x20, #0x14
               	add	x2, x0, #0x1
               	add	x0, sp, #0x220
               	mov	x1, #0x210              // =528
               	bl	<addr>
               	add	x0, x20, #0x14
               	add	x2, x0, #0x1
               	add	x0, sp, #0x220
               	mov	x1, #0x210              // =528
               	mov	x3, #0x10               // =16
               	bl	<addr>
               	and	x21, x21, x0
               	mov	x2, x20
               	add	x0, sp, #0x10
               	mov	x1, #0x210              // =528
               	mov	x3, #0x10               // =16
               	bl	<addr>
               	and	x1, x21, x0
               	mov	x0, #0x0                // =0
               	cbz	x1, <addr>
               	mov	x2, x20
               	add	x0, sp, #0x10
               	mov	x1, #0x210              // =528
               	mov	x3, #0x10               // =16
               	bl	<addr>
               	cmp	w0, #0x0
               	cset	x0, ne
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x430
               	ldp	x29, x30, [sp], #0x10
               	ret

<wide>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x30
               	str	x20, [sp]
               	sub	sp, sp, #0x140
               	mov	x16, sp
               	and	sp, x16, #0xffffffffffffffc0
               	mov	x20, x0
               	mov	x2, x20
               	mov	x0, sp
               	mov	x1, #0x100              // =256
               	bl	<addr>
               	add	x2, x20, #0x1
               	add	x0, sp, #0x100
               	mov	x1, #0x30               // =48
               	bl	<addr>
               	add	x2, x20, #0x2
               	sub	x0, x29, #0x20
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	mov	x2, x20
               	mov	x0, sp
               	mov	x1, #0x100              // =256
               	mov	x3, #0x40               // =64
               	bl	<addr>
               	mov	x1, #0x0                // =0
               	cbz	w0, <addr>
               	add	x2, x20, #0x1
               	add	x0, sp, #0x100
               	mov	x1, #0x30               // =48
               	mov	x3, #0x10               // =16
               	bl	<addr>
               	cmp	w0, #0x0
               	cset	x1, ne
               	mov	x0, #0x0                // =0
               	cbz	x1, <addr>
               	add	x2, x20, #0x2
               	sub	x0, x29, #0x20
               	mov	x1, #0x20               // =32
               	mov	x3, #0x8                // =8
               	bl	<addr>
               	cmp	w0, #0x0
               	cset	x0, ne
               	sub	sp, x29, #0x30
               	ldr	x20, [sp]
               	mov	sp, x29
               	ldp	x29, x30, [sp], #0x10
               	ret

<sum_pair>:
               	and	x1, x0, #0xf
               	cbnz	w1, <addr>
               	ldp	x1, x0, [x0]
               	add	x0, x1, x0
               	ret
               	mov	x0, #0x0                // =0
               	b	<addr>

<by_value>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	stp	x0, x1, [sp]
               	mov	x0, sp
               	bl	<addr>
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<main>:
               	str	x20, [sp, #-0x20]!
               	stp	x29, x30, [sp, #0x10]
               	add	x29, sp, #0x10
               	adrp	x0, <page>
               	ldr	w20, [x0, #0xc]
               	mov	x0, x20
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp, #0x10]
               	ldr	x20, [sp], #0x20
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	w0, [x0, #0x4]
               	cmp	w0, #0x0
               	cset	x0, hi
               	mov	x1, x20
               	bl	<addr>
               	cbz	w0, <addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	w0, [x0, #0x4]
               	cmp	w0, #0x0
               	cset	x0, eq
               	mov	x1, x20
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x0, #0x2                // =2
               	ldp	x29, x30, [sp, #0x10]
               	ldr	x20, [sp], #0x20
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	w0, [x0, #0x4]
               	cmp	w0, #0x0
               	cset	x0, hi
               	mov	x1, x20
               	bl	<addr>
               	cbz	w0, <addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	w0, [x0, #0x4]
               	cmp	w0, #0x0
               	cset	x0, eq
               	mov	x1, x20
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x0, #0x7                // =7
               	ldp	x29, x30, [sp, #0x10]
               	ldr	x20, [sp], #0x20
               	ret
               	mov	x0, x20
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x0, #0x3                // =3
               	ldp	x29, x30, [sp, #0x10]
               	ldr	x20, [sp], #0x20
               	ret
               	mov	x0, x20
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x0, #0x4                // =4
               	ldp	x29, x30, [sp, #0x10]
               	ldr	x20, [sp], #0x20
               	ret
               	mov	x0, x20
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x0, #0x5                // =5
               	ldp	x29, x30, [sp, #0x10]
               	ldr	x20, [sp], #0x20
               	ret
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldr	w0, [x1, #0x4]
               	ldr	w1, [x1, #0x8]
               	bl	<addr>
               	cmp	x0, #0xc
               	b.eq	<addr>
               	mov	x0, #0x6                // =6
               	ldp	x29, x30, [sp, #0x10]
               	ldr	x20, [sp], #0x20
               	ret
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0x10]
               	ldr	x20, [sp], #0x20
               	ret
