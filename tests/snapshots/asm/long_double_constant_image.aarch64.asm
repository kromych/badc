
long_double_constant_image.aarch64:	file format elf64-littleaarch64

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

<decode>:
               	stp	x20, x21, [sp, #-0x30]!
               	stp	x29, x30, [sp, #0x20]
               	add	x29, sp, #0x20
               	str	x8, [sp, #0x18]
               	ldr	x1, [sp, #0x18]
               	mov	x2, #0x0                // =0
               	ldrb	w3, [x0]
               	ldrb	w4, [x0, #0x1]
               	ldrb	w5, [x0, #0x2]
               	ldrb	w6, [x0, #0x3]
               	ldrb	w7, [x0, #0x4]
               	ldrb	w8, [x0, #0x5]
               	ldrb	w9, [x0, #0x6]
               	ldrb	w10, [x0, #0x7]
               	ldrb	w11, [x0, #0x8]
               	ldrb	w12, [x0, #0x9]
               	ldrb	w13, [x0, #0xa]
               	ldrb	w14, [x0, #0xb]
               	ldrb	w15, [x0, #0xc]
               	ldrb	w20, [x0, #0xd]
               	ldrb	w21, [x0, #0xe]
               	ldrb	w0, [x0, #0xf]
               	orr	x3, x2, x3
               	orr	x3, x3, x4, lsl #8
               	orr	x3, x3, x5, lsl #16
               	orr	x3, x3, x6, lsl #24
               	orr	x3, x3, x7, lsl #32
               	orr	x3, x3, x8, lsl #40
               	orr	x3, x3, x9, lsl #48
               	orr	x3, x3, x10, lsl #56
               	orr	x2, x2, x11
               	orr	x2, x2, x12, lsl #8
               	orr	x2, x2, x13, lsl #16
               	orr	x2, x2, x14, lsl #24
               	orr	x2, x2, x15, lsl #32
               	orr	x2, x2, x20, lsl #40
               	orr	x2, x2, x21, lsl #48
               	orr	x2, x2, x0, lsl #56
               	ubfx	x0, x2, #48, #15
               	and	x2, x2, #0xffffffffffff
               	cmp	w0, #0x0
               	cset	x4, ne
               	orr	x2, x2, x4, lsl #48
               	mov	x17, #0x3fff            // =16383
               	sub	x4, x0, x17
               	cmp	x0, #0x0
               	csel	x0, x4, xzr, ne
               	stp	x2, x3, [x1]
               	mov	w0, w0
               	str	x0, [x1, #0x10]
               	ldp	x29, x30, [sp, #0x20]
               	ldp	x20, x21, [sp], #0x30
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x40
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	add	x8, sp, #0x10
               	bl	<addr>
               	mov	x1, #0x8                // =8
               	mov	x0, #0x0                // =0
               	mov	x3, x0
               	mov	x2, x0
               	lsl	x3, x3, #1
               	orr	x3, x3, x0, lsr #63
               	lsl	x0, x0, #1
               	orr	x5, x0, #0x1
               	sub	x6, x1, #0x5
               	cmp	w1, #0x5
               	csel	x0, x5, x0, hs
               	csel	x1, x6, x1, hs
               	lsl	x1, x1, #1
               	add	x2, x2, #0x1
               	cmp	w2, #0x71
               	b.lt	<addr>
               	cmp	w1, #0x5
               	b.lo	<addr>
               	cbnz	w1, <addr>
               	tbz	w0, #0x0, <addr>
               	add	x0, x0, #0x1
               	cmp	x0, #0x0
               	cset	x1, eq
               	add	x3, x3, x1
               	stp	x3, x0, [sp, #0x28]
               	mov	x1, #0xfffffffc         // =4294967292
               	str	x1, [sp, #0x38]
               	ldp	x1, x2, [sp, #0x10]
               	ldr	w4, [sp, #0x20]
               	cmp	x1, x3
               	b.ne	<addr>
               	cmp	x2, x0
               	b.ne	<addr>
               	cmn	w4, #0x4
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	add	x8, sp, #0x28
               	bl	<addr>
               	ldp	x7, x8, [sp, #0x28]
               	ldr	w9, [sp, #0x38]
               	mov	x1, #0x8                // =8
               	mov	x0, #0x0                // =0
               	mov	x2, x0
               	mov	x3, x0
               	lsl	x2, x2, #1
               	orr	x2, x2, x0, lsr #63
               	lsl	x0, x0, #1
               	orr	x5, x0, #0x1
               	sub	x6, x1, #0x5
               	cmp	w1, #0x5
               	csel	x0, x5, x0, hs
               	csel	x1, x6, x1, hs
               	lsl	x1, x1, #1
               	add	x3, x3, #0x1
               	cmp	w3, #0x71
               	b.lt	<addr>
               	cmp	w1, #0x5
               	b.lo	<addr>
               	cbnz	w1, <addr>
               	tbz	w0, #0x0, <addr>
               	add	x0, x0, #0x1
               	cmp	x0, #0x0
               	cset	x1, eq
               	add	x2, x2, x1
               	stp	x2, x0, [sp, #0x28]
               	mov	x1, #0xfffffffc         // =4294967292
               	str	x1, [sp, #0x38]
               	cmp	x7, x2
               	b.ne	<addr>
               	cmp	x8, x0
               	b.ne	<addr>
               	cmn	w9, #0x4
               	b.ne	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	add	x8, sp, #0x10
               	bl	<addr>
               	mov	x1, #0x4                // =4
               	mov	x0, #0x0                // =0
               	mov	x2, x0
               	mov	x3, x0
               	lsl	x2, x2, #1
               	orr	x2, x2, x0, lsr #63
               	lsl	x0, x0, #1
               	orr	x5, x0, #0x1
               	sub	x6, x1, #0x3
               	cmp	w1, #0x3
               	csel	x0, x5, x0, hs
               	csel	x1, x6, x1, hs
               	lsl	x1, x1, #1
               	add	x3, x3, #0x1
               	cmp	w3, #0x71
               	b.lt	<addr>
               	cmp	w1, #0x3
               	b.lo	<addr>
               	cbnz	w1, <addr>
               	tbz	w0, #0x0, <addr>
               	add	x0, x0, #0x1
               	cmp	x0, #0x0
               	cset	x1, eq
               	add	x2, x2, x1
               	stp	x2, x0, [sp, #0x28]
               	mov	x1, #0xfffffffe         // =4294967294
               	str	x1, [sp, #0x38]
               	ldp	x1, x3, [sp, #0x10]
               	ldr	w4, [sp, #0x20]
               	cmp	x1, x2
               	b.ne	<addr>
               	cmp	x3, x0
               	b.ne	<addr>
               	cmn	w4, #0x2
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	add	x8, sp, #0x10
               	bl	<addr>
               	mov	x2, #0x8                // =8
               	mov	x0, #0x0                // =0
               	mov	x1, x0
               	mov	x3, x0
               	lsl	x1, x1, #1
               	orr	x1, x1, x0, lsr #63
               	lsl	x0, x0, #1
               	orr	x5, x0, #0x1
               	sub	x6, x2, #0x5
               	cmp	w2, #0x5
               	csel	x0, x5, x0, hs
               	csel	x2, x6, x2, hs
               	lsl	x2, x2, #1
               	add	x3, x3, #0x1
               	cmp	w3, #0x71
               	b.lt	<addr>
               	cmp	w2, #0x5
               	b.lo	<addr>
               	cbnz	w2, <addr>
               	tbz	w0, #0x0, <addr>
               	add	x0, x0, #0x1
               	cmp	x0, #0x0
               	cset	x2, eq
               	add	x1, x1, x2
               	stp	x1, x0, [sp, #0x28]
               	mov	x2, #0xfffffffc         // =4294967292
               	str	x2, [sp, #0x38]
               	ldp	x2, x3, [sp, #0x10]
               	ldr	w4, [sp, #0x20]
               	cmp	x2, x1
               	b.ne	<addr>
               	cmp	x3, x0
               	b.ne	<addr>
               	cmn	w4, #0x4
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	add	x8, sp, #0x28
               	bl	<addr>
               	ldp	x0, x1, [sp, #0x28]
               	ldr	w2, [sp, #0x38]
               	mov	x17, #0x1ffffffffffff   // =562949953421311
               	cmp	x0, x17
               	b.ne	<addr>
               	cmn	x1, #0x1
               	b.ne	<addr>
               	cbz	w2, <addr>
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	add	x8, sp, #0x28
               	bl	<addr>
               	ldp	x0, x1, [sp, #0x28]
               	ldr	w2, [sp, #0x38]
               	mov	x17, #0x1ffffffffffff   // =562949953421311
               	cmp	x0, x17
               	b.ne	<addr>
               	cmn	x1, #0x1
               	b.ne	<addr>
               	mov	x17, #0x3fff            // =16383
               	cmp	w2, w17
               	b.eq	<addr>
               	mov	x0, #0x6                // =6
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	add	x8, sp, #0x28
               	bl	<addr>
               	ldp	x0, x1, [sp, #0x28]
               	ldr	w2, [sp, #0x38]
               	mov	x17, #0x1000000000000   // =281474976710656
               	cmp	x0, x17
               	b.ne	<addr>
               	cbnz	x1, <addr>
               	cmn	w2, #0x70
               	b.eq	<addr>
               	mov	x0, #0x7                // =7
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	add	x8, sp, #0x28
               	bl	<addr>
               	ldp	x0, x1, [sp, #0x28]
               	ldr	w2, [sp, #0x38]
               	mov	x17, #0x1000000000000   // =281474976710656
               	cmp	x0, x17
               	b.ne	<addr>
               	cbnz	x1, <addr>
               	mov	x17, #-0x3ffe           // =-16382
               	cmp	w2, w17
               	b.eq	<addr>
               	mov	x0, #0x8                // =8
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	add	x8, sp, #0x28
               	bl	<addr>
               	ldp	x0, x1, [sp, #0x28]
               	ldr	w2, [sp, #0x38]
               	cbnz	x0, <addr>
               	cmp	x1, #0x1
               	b.ne	<addr>
               	cbz	w2, <addr>
               	mov	x0, #0x9                // =9
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x8                // =8
               	mov	x1, #0x0                // =0
               	mov	x2, x1
               	mov	x3, x1
               	lsl	x2, x2, #1
               	orr	x2, x2, x1, lsr #63
               	lsl	x1, x1, #1
               	orr	x5, x1, #0x1
               	sub	x6, x0, #0x5
               	cmp	w0, #0x5
               	csel	x1, x5, x1, hs
               	csel	x0, x6, x0, hs
               	lsl	x0, x0, #1
               	add	x3, x3, #0x1
               	cmp	w3, #0x35
               	b.lt	<addr>
               	cmp	w0, #0x5
               	b.lo	<addr>
               	cbnz	w0, <addr>
               	tbz	w1, #0x0, <addr>
               	add	x1, x1, #0x1
               	cmp	x1, #0x0
               	cset	x0, eq
               	add	x2, x2, x0
               	stp	x2, x1, [sp, #0x28]
               	mov	x0, #0xfffffffc         // =4294967292
               	str	x0, [sp, #0x38]
               	str	x1, [sp, #0x8]
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	add	x8, sp, #0x28
               	bl	<addr>
               	ldr	x1, [sp, #0x8]
               	ldp	x0, x2, [sp, #0x28]
               	ldr	w3, [sp, #0x38]
               	lsr	x4, x1, #4
               	cmp	x0, x4
               	b.ne	<addr>
               	lsl	x0, x1, #60
               	cmp	x2, x0
               	b.eq	<addr>
               	mov	x0, #0xa                // =10
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	cmn	w3, #0x4
               	b.eq	<addr>
               	mov	x0, #0xa                // =10
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	add	x8, sp, #0x28
               	bl	<addr>
               	ldp	x0, x1, [sp, #0x28]
               	ldr	w2, [sp, #0x38]
               	mov	x17, #0x1ffffffffffff   // =562949953421311
               	cmp	x0, x17
               	b.ne	<addr>
               	mov	x17, #-0x2000000000000  // =-562949953421312
               	cmp	x1, x17
               	b.ne	<addr>
               	cmp	w2, #0x3f
               	b.eq	<addr>
               	mov	x0, #0xb                // =11
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	add	x8, sp, #0x10
               	bl	<addr>
               	mov	x2, #0x8                // =8
               	mov	x0, #0x0                // =0
               	mov	x1, x0
               	mov	x3, x0
               	lsl	x1, x1, #1
               	orr	x1, x1, x0, lsr #63
               	lsl	x0, x0, #1
               	orr	x5, x0, #0x1
               	sub	x6, x2, #0x5
               	cmp	w2, #0x5
               	csel	x0, x5, x0, hs
               	csel	x2, x6, x2, hs
               	lsl	x2, x2, #1
               	add	x3, x3, #0x1
               	cmp	w3, #0x71
               	b.lt	<addr>
               	cmp	w2, #0x5
               	b.lo	<addr>
               	cbnz	w2, <addr>
               	tbz	w0, #0x0, <addr>
               	add	x0, x0, #0x1
               	cmp	x0, #0x0
               	cset	x2, eq
               	add	x1, x1, x2
               	stp	x1, x0, [sp, #0x28]
               	mov	x2, #0xfffffffc         // =4294967292
               	str	x2, [sp, #0x38]
               	ldp	x2, x3, [sp, #0x10]
               	ldr	w4, [sp, #0x20]
               	cmp	x2, x1
               	b.ne	<addr>
               	cmp	x3, x0
               	b.ne	<addr>
               	cmn	w4, #0x4
               	b.ne	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	add	x0, x0, #0x10
               	add	x8, sp, #0x10
               	bl	<addr>
               	mov	x2, #0x4                // =4
               	mov	x0, #0x0                // =0
               	mov	x1, x0
               	mov	x3, x0
               	lsl	x1, x1, #1
               	orr	x1, x1, x0, lsr #63
               	lsl	x0, x0, #1
               	orr	x5, x0, #0x1
               	sub	x6, x2, #0x3
               	cmp	w2, #0x3
               	csel	x0, x5, x0, hs
               	csel	x2, x6, x2, hs
               	lsl	x2, x2, #1
               	add	x3, x3, #0x1
               	cmp	w3, #0x71
               	b.lt	<addr>
               	cmp	w2, #0x3
               	b.lo	<addr>
               	cbnz	w2, <addr>
               	tbz	w0, #0x0, <addr>
               	add	x0, x0, #0x1
               	cmp	x0, #0x0
               	cset	x2, eq
               	add	x1, x1, x2
               	stp	x1, x0, [sp, #0x28]
               	mov	x2, #0xffffffff         // =4294967295
               	str	x2, [sp, #0x38]
               	ldp	x2, x3, [sp, #0x10]
               	ldr	w4, [sp, #0x20]
               	cmp	x2, x1
               	b.ne	<addr>
               	cmp	x3, x0
               	b.ne	<addr>
               	cmn	w4, #0x1
               	b.eq	<addr>
               	mov	x0, #0xc                // =12
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
