
stepped_pointer_accesses.aarch64:	file format elf64-littleaarch64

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

<sum_u8>:
               	mov	x2, #0x0                // =0
               	subs	x1, x1, #0x1
               	b.lo	<addr>
               	add	x2, x2, x2, lsl #1
               	ldrb	w3, [x0], #0x1
               	add	x2, x2, x3
               	subs	x1, x1, #0x1
               	b.hs	<addr>
               	mov	x0, x2
               	ret

<sum_u8_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	mov	x2, x0
               	mov	x0, #0x0                // =0
               	str	x0, [sp, #0x8]
               	b	<addr>
               	add	x0, x0, x0, lsl #1
               	ldr	x3, [sp, #0x8]
               	ldrb	w3, [x2, x3]
               	add	x0, x0, x3
               	ldr	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	x3, [sp, #0x8]
               	ldr	x3, [sp, #0x8]
               	cmp	x3, x1
               	b.lt	<addr>
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<sum_i8>:
               	mov	x2, #0x0                // =0
               	subs	x1, x1, #0x1
               	b.lo	<addr>
               	add	x2, x2, x2, lsl #1
               	ldrsb	x3, [x0], #0x1
               	add	x2, x2, x3
               	subs	x1, x1, #0x1
               	b.hs	<addr>
               	mov	x0, x2
               	ret

<sum_i8_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	mov	x2, x0
               	mov	x0, #0x0                // =0
               	str	x0, [sp, #0x8]
               	b	<addr>
               	add	x0, x0, x0, lsl #1
               	ldr	x3, [sp, #0x8]
               	ldrsb	x3, [x2, x3]
               	add	x0, x0, x3
               	ldr	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	x3, [sp, #0x8]
               	ldr	x3, [sp, #0x8]
               	cmp	x3, x1
               	b.lt	<addr>
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<sum_u16>:
               	mov	x2, #0x0                // =0
               	subs	x1, x1, #0x1
               	b.lo	<addr>
               	add	x2, x2, x2, lsl #1
               	ldrh	w3, [x0], #0x2
               	add	x2, x2, x3
               	subs	x1, x1, #0x1
               	b.hs	<addr>
               	mov	x0, x2
               	ret

<sum_u16_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	mov	x2, x0
               	mov	x0, #0x0                // =0
               	str	x0, [sp, #0x8]
               	b	<addr>
               	add	x0, x0, x0, lsl #1
               	ldr	x3, [sp, #0x8]
               	ldrh	w3, [x2, x3, lsl #1]
               	add	x0, x0, x3
               	ldr	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	x3, [sp, #0x8]
               	ldr	x3, [sp, #0x8]
               	cmp	x3, x1
               	b.lt	<addr>
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<sum_i16>:
               	mov	x2, #0x0                // =0
               	subs	x1, x1, #0x1
               	b.lo	<addr>
               	add	x2, x2, x2, lsl #1
               	ldrsh	x3, [x0], #0x2
               	add	x2, x2, x3
               	subs	x1, x1, #0x1
               	b.hs	<addr>
               	mov	x0, x2
               	ret

<sum_i16_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	mov	x2, x0
               	mov	x0, #0x0                // =0
               	str	x0, [sp, #0x8]
               	b	<addr>
               	add	x0, x0, x0, lsl #1
               	ldr	x3, [sp, #0x8]
               	ldrsh	x3, [x2, x3, lsl #1]
               	add	x0, x0, x3
               	ldr	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	x3, [sp, #0x8]
               	ldr	x3, [sp, #0x8]
               	cmp	x3, x1
               	b.lt	<addr>
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<sum_u32>:
               	mov	x2, #0x0                // =0
               	subs	x1, x1, #0x1
               	b.lo	<addr>
               	add	x2, x2, x2, lsl #1
               	ldr	w3, [x0], #0x4
               	add	x2, x2, x3
               	subs	x1, x1, #0x1
               	b.hs	<addr>
               	mov	x0, x2
               	ret

<sum_u32_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	mov	x2, x0
               	mov	x0, #0x0                // =0
               	str	x0, [sp, #0x8]
               	b	<addr>
               	add	x0, x0, x0, lsl #1
               	ldr	x3, [sp, #0x8]
               	ldr	w3, [x2, x3, lsl #2]
               	add	x0, x0, x3
               	ldr	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	x3, [sp, #0x8]
               	ldr	x3, [sp, #0x8]
               	cmp	x3, x1
               	b.lt	<addr>
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<sum_i32>:
               	mov	x2, #0x0                // =0
               	subs	x1, x1, #0x1
               	b.lo	<addr>
               	add	x2, x2, x2, lsl #1
               	ldrsw	x3, [x0], #0x4
               	add	x2, x2, x3
               	subs	x1, x1, #0x1
               	b.hs	<addr>
               	mov	x0, x2
               	ret

<sum_i32_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	mov	x2, x0
               	mov	x0, #0x0                // =0
               	str	x0, [sp, #0x8]
               	b	<addr>
               	add	x0, x0, x0, lsl #1
               	ldr	x3, [sp, #0x8]
               	ldrsw	x3, [x2, x3, lsl #2]
               	add	x0, x0, x3
               	ldr	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	x3, [sp, #0x8]
               	ldr	x3, [sp, #0x8]
               	cmp	x3, x1
               	b.lt	<addr>
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<sum_u64>:
               	mov	x2, #0x0                // =0
               	subs	x1, x1, #0x1
               	b.lo	<addr>
               	add	x2, x2, x2, lsl #1
               	ldr	x3, [x0], #0x8
               	add	x2, x2, x3
               	subs	x1, x1, #0x1
               	b.hs	<addr>
               	mov	x0, x2
               	ret

<sum_u64_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	mov	x2, x0
               	mov	x0, #0x0                // =0
               	str	x0, [sp, #0x8]
               	b	<addr>
               	add	x0, x0, x0, lsl #1
               	ldr	x3, [sp, #0x8]
               	ldr	x3, [x2, x3, lsl #3]
               	add	x0, x0, x3
               	ldr	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	x3, [sp, #0x8]
               	ldr	x3, [sp, #0x8]
               	cmp	x3, x1
               	b.lt	<addr>
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<dot>:
               	movi	d0, #0000000000000000
               	subs	x2, x2, #0x1
               	b.lo	<addr>
               	ldr	d1, [x0], #0x8
               	ldr	s2, [x1], #0x4
               	fcvt	d2, s2
               	fmul	d1, d1, d2
               	fadd	d0, d0, d1
               	subs	x2, x2, #0x1
               	b.hs	<addr>
               	ret

<dot_ref>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	xzr, [sp, #0x8]
               	movi	d0, #0000000000000000
               	b	<addr>
               	ldr	x3, [sp, #0x8]
               	ldr	d1, [x0, x3, lsl #3]
               	ldr	x3, [sp, #0x8]
               	ldr	s2, [x1, x3, lsl #2]
               	fcvt	d2, s2
               	fmul	d1, d1, d2
               	fadd	d0, d0, d1
               	ldr	x3, [sp, #0x8]
               	add	x3, x3, #0x1
               	str	x3, [sp, #0x8]
               	ldr	x3, [sp, #0x8]
               	cmp	x3, x2
               	b.lt	<addr>
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<fill>:
               	mov	x4, #0x7                // =7
               	subs	x2, x2, #0x1
               	b.lo	<addr>
               	strh	w3, [x0], #0x2
               	str	w3, [x1], #0x4
               	mul	x3, x3, x4
               	add	x3, x3, #0x1
               	subs	x2, x2, #0x1
               	b.hs	<addr>
               	ret

<clear>:
               	mov	x2, #0x0                // =0
               	sub	x3, x1, #0x10
               	mov	x17, #0xffef            // =65519
               	movk	x17, #0x7fff, lsl #16
               	cmp	x3, x17
               	b.hi	<addr>
               	and	x2, x1, #0xfffffffffffffff8
               	lsl	x4, x2, #1
               	mov	x3, #0x0                // =0
               	movi	v0.2d, #0000000000000000
               	str	q0, [x0, x3]
               	add	x3, x3, #0x10
               	cmp	x3, x4
               	b.ne	<addr>
               	and	x1, x1, #0x7
               	add	x3, x0, x2, lsl #1
               	subs	x1, x1, #0x1
               	b.lo	<addr>
               	strh	wzr, [x3]
               	add	x2, x2, #0x1
               	add	x3, x0, x2, lsl #1
               	subs	x1, x1, #0x1
               	b.hs	<addr>
               	ret

<cut>:
               	ldrh	w1, [x0]
               	cbz	x1, <addr>
               	strh	wzr, [x0], #0x2
               	ret

<reverse>:
               	add	x2, x1, x2
               	cmp	x2, x1
               	b.eq	<addr>
               	add	x0, x0, #0x1
               	sub	x2, x2, #0x1
               	ldrb	w3, [x2]
               	sturb	w3, [x0, #-0x1]
               	cmp	x2, x1
               	b.ne	<addr>
               	ret

<first_two>:
               	cmp	x1, #0x1
               	b.eq	<addr>
               	mov	x0, #-0x1               // =-1
               	ret
               	ldr	x1, [x0], #0x8
               	cbz	x0, <addr>
               	ldr	x0, [x0]
               	add	x0, x1, x0
               	ret
               	mov	x0, #0x0                // =0
               	ret

<put_back>:
               	cmp	w1, #0x3
               	b.ge	<addr>
               	mov	x0, #-0x1               // =-1
               	ret
               	subs	x0, x0, #0x4
               	str	w1, [x0]
               	b.ne	<addr>
               	mov	x0, #0x0                // =0
               	ret
               	ldrsw	x0, [x0, #0x4]
               	add	x0, x1, x0
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x190
               	str	x20, [sp]
               	mov	x0, #0x0                // =0
               	mov	x2, #0x7c15             // =31765
               	movk	x2, #0x7f4a, lsl #16
               	movk	x2, #0x79b9, lsl #32
               	movk	x2, #0x9e37, lsl #48
               	mov	x3, #0x25               // =37
               	mov	x4, #0x1003             // =4099
               	mov	x5, #0x9c40             // =40000
               	mov	x6, #0x79b9             // =31161
               	movk	x6, #0x9e37, lsl #16
               	adrp	x7, <page>
               	add	x7, x7, <lo12>
               	adrp	x8, <page>
               	add	x8, x8, <lo12>
               	adrp	x9, <page>
               	add	x9, x9, <lo12>
               	adrp	x10, <page>
               	add	x10, x10, <lo12>
               	adrp	x11, <page>
               	add	x11, x11, <lo12>
               	adrp	x12, <page>
               	add	x12, x12, <lo12>
               	fmov	d1, #0.25000000
               	fmov	d2, #1.50000000
               	fmov	d3, #3.00000000
               	fmov	d4, #20.00000000
               	mul	x1, x0, x3
               	add	x1, x1, #0xc8
               	strb	w1, [x7, x0]
               	mul	x1, x0, x4
               	add	x1, x1, x5
               	strh	w1, [x8, x0, lsl #1]
               	add	x1, x0, #0x1
               	mul	x13, x1, x6
               	str	w13, [x9, x0, lsl #2]
               	add	x13, x0, #0x3
               	mul	x13, x13, x2
               	str	x13, [x10, x0, lsl #3]
               	scvtf	d0, x0
               	fnmsub	d5, d0, d1, d3
               	str	d5, [x11, x0, lsl #3]
               	fnmsub	d0, d0, d2, d4
               	fcvt	s0, d0
               	str	s0, [x12, x0, lsl #2]
               	mov	x0, x1
               	cmp	w0, #0x40
               	b.lt	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x40               // =64
               	bl	<addr>
               	mov	x20, x0
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x40               // =64
               	bl	<addr>
               	cmp	x20, x0
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	ldr	x20, [sp]
               	add	sp, sp, #0x190
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x40               // =64
               	bl	<addr>
               	mov	x20, x0
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x40               // =64
               	bl	<addr>
               	cmp	x20, x0
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	ldr	x20, [sp]
               	add	sp, sp, #0x190
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x40               // =64
               	bl	<addr>
               	mov	x20, x0
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x40               // =64
               	bl	<addr>
               	cmp	x20, x0
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	ldr	x20, [sp]
               	add	sp, sp, #0x190
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x40               // =64
               	bl	<addr>
               	mov	x20, x0
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x40               // =64
               	bl	<addr>
               	cmp	x20, x0
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	ldr	x20, [sp]
               	add	sp, sp, #0x190
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x40               // =64
               	bl	<addr>
               	mov	x20, x0
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x40               // =64
               	bl	<addr>
               	cmp	x20, x0
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	ldr	x20, [sp]
               	add	sp, sp, #0x190
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x40               // =64
               	bl	<addr>
               	mov	x20, x0
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x40               // =64
               	bl	<addr>
               	cmp	x20, x0
               	b.eq	<addr>
               	mov	x0, #0x6                // =6
               	ldr	x20, [sp]
               	add	sp, sp, #0x190
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x40               // =64
               	bl	<addr>
               	mov	x20, x0
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x40               // =64
               	bl	<addr>
               	cmp	x20, x0
               	b.eq	<addr>
               	mov	x0, #0x7                // =7
               	ldr	x20, [sp]
               	add	sp, sp, #0x190
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x40               // =64
               	bl	<addr>
               	str	d0, [sp, #0x18]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x40               // =64
               	bl	<addr>
               	ldr	d16, [sp, #0x18]
               	fcmp	d16, d0
               	b.eq	<addr>
               	mov	x0, #0x8                // =8
               	ldr	x20, [sp]
               	add	sp, sp, #0x190
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x0                // =0
               	bl	<addr>
               	cbz	x0, <addr>
               	mov	x0, #0x9                // =9
               	ldr	x20, [sp]
               	add	sp, sp, #0x190
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x20, sp, #0xa0
               	add	x2, sp, #0xf0
               	str	x2, [sp, #0x10]
               	mov	x0, x20
               	mov	x1, x2
               	mov	x2, #0x28               // =40
               	mov	x3, #0x5                // =5
               	bl	<addr>
               	ldr	x2, [sp, #0x10]
               	mov	x1, #0x5                // =5
               	mov	x0, #0x0                // =0
               	mov	x3, #0x7                // =7
               	ldrh	w4, [x20, x0, lsl #1]
               	and	x5, x1, #0xffff
               	cmp	w4, w5
               	b.ne	<addr>
               	ldr	w4, [x2, x0, lsl #2]
               	cmp	w4, w1
               	b.ne	<addr>
               	mul	x1, x1, x3
               	add	x1, x1, #0x1
               	add	x0, x0, #0x1
               	cmp	w0, #0x28
               	b.lt	<addr>
               	add	x0, sp, #0x40
               	mov	x1, #0x8000             // =32768
               	movk	x1, #0x8001, lsl #16
               	str	w1, [sp, #0x40]
               	mov	x1, #0x8002             // =32770
               	movk	x1, #0x8003, lsl #16
               	str	w1, [sp, #0x44]
               	mov	x1, #0x8004             // =32772
               	movk	x1, #0x8005, lsl #16
               	str	w1, [sp, #0x48]
               	mov	x1, #0x8006             // =32774
               	movk	x1, #0x8007, lsl #16
               	str	w1, [sp, #0x4c]
               	mov	x1, #0x8008             // =32776
               	movk	x1, #0x8009, lsl #16
               	str	w1, [sp, #0x50]
               	mov	x1, #0x800a             // =32778
               	movk	x1, #0x800b, lsl #16
               	str	w1, [sp, #0x54]
               	add	x0, x0, #0x2
               	mov	x1, #0xa                // =10
               	bl	<addr>
               	add	x0, sp, #0x40
               	ldrh	w1, [sp, #0x42]
               	cbz	w1, <addr>
               	mov	x0, #0xc                // =12
               	ldr	x20, [sp]
               	add	sp, sp, #0x190
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrh	w1, [sp, #0x44]
               	cbnz	w1, <addr>
               	ldrh	w1, [sp, #0x46]
               	cbnz	w1, <addr>
               	ldrh	w1, [sp, #0x48]
               	cbnz	w1, <addr>
               	ldrh	w1, [sp, #0x4a]
               	cbnz	w1, <addr>
               	ldrh	w1, [sp, #0x4c]
               	cbnz	w1, <addr>
               	ldrh	w1, [sp, #0x4e]
               	cbnz	w1, <addr>
               	ldrh	w1, [sp, #0x50]
               	cbnz	w1, <addr>
               	ldrh	w1, [sp, #0x52]
               	cbnz	w1, <addr>
               	ldrh	w1, [sp, #0x54]
               	cbnz	w1, <addr>
               	ldrh	w1, [sp, #0x40]
               	cmp	w1, #0x8, lsl #12       // =0x8000
               	b.ne	<addr>
               	ldrh	w1, [sp, #0x56]
               	mov	x17, #0x800b            // =32779
               	cmp	w1, w17
               	b.eq	<addr>
               	mov	x0, #0xd                // =13
               	ldr	x20, [sp]
               	add	sp, sp, #0x190
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, #0x7                // =7
               	strh	w1, [sp, #0x46]
               	add	x0, x0, #0x6
               	bl	<addr>
               	add	x1, sp, #0x40
               	add	x2, x1, #0x8
               	cmp	x0, x2
               	b.ne	<addr>
               	ldrh	w0, [sp, #0x46]
               	cbnz	w0, <addr>
               	add	x0, x1, #0x6
               	bl	<addr>
               	add	x1, sp, #0x40
               	add	x1, x1, #0x6
               	cmp	x0, x1
               	b.eq	<addr>
               	mov	x0, #0xe                // =14
               	ldr	x20, [sp]
               	add	sp, sp, #0x190
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, sp, #0x30
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	mov	x1, #0x1                // =1
               	bl	<addr>
               	cmp	x0, #0x2a
               	b.ne	<addr>
               	add	x0, sp, #0x30
               	mov	x1, #0x2                // =2
               	bl	<addr>
               	cmn	x0, #0x1
               	b.eq	<addr>
               	mov	x0, #0xf                // =15
               	ldr	x20, [sp]
               	add	sp, sp, #0x190
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, sp, #0x28
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldr	x16, [x1]
               	str	x16, [x0]
               	add	x0, x0, #0x4
               	mov	x1, #0xc                // =12
               	bl	<addr>
               	cmp	w0, #0x2a
               	b.ne	<addr>
               	add	x0, sp, #0x28
               	add	x0, x0, #0x4
               	mov	x1, #0x2                // =2
               	bl	<addr>
               	cmn	w0, #0x1
               	b.eq	<addr>
               	mov	x0, #0x10               // =16
               	ldr	x20, [sp]
               	add	sp, sp, #0x190
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x20, sp, #0x78
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x20]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x20, #0x10]
               	ldrb	w16, [x0, #0x20]
               	strb	w16, [x20, #0x20]
               	add	x1, sp, #0x58
               	str	x1, [sp, #0x10]
               	mov	x0, x1
               	mov	x1, x20
               	mov	x2, #0x20               // =32
               	bl	<addr>
               	ldr	x1, [sp, #0x10]
               	mov	x0, #0x0                // =0
               	ldrb	w2, [x1, x0]
               	mov	x3, #0x1f               // =31
               	sub	x3, x3, x0
               	ldrb	w3, [x20, x3]
               	cmp	w2, w3
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x20
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	ldr	x20, [sp]
               	add	sp, sp, #0x190
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0xb                // =11
               	ldr	x20, [sp]
               	add	sp, sp, #0x190
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0xa                // =10
               	ldr	x20, [sp]
               	add	sp, sp, #0x190
               	ldp	x29, x30, [sp], #0x10
               	ret
