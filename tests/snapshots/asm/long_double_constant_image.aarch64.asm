
long_double_constant_image.aarch64:	file format elf64-littleaarch64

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

<decode>:
               	str	x20, [sp, #-0x40]!
               	stp	x29, x30, [sp, #0x30]
               	add	x29, sp, #0x30
               	str	x8, [sp, #0x28]
               	mov	x1, #0x0                // =0
               	ldrb	w2, [x0]
               	ldrb	w3, [x0, #0x1]
               	ldrb	w4, [x0, #0x2]
               	ldrb	w5, [x0, #0x3]
               	ldrb	w6, [x0, #0x4]
               	ldrb	w7, [x0, #0x5]
               	ldrb	w8, [x0, #0x6]
               	ldrb	w9, [x0, #0x7]
               	ldrb	w10, [x0, #0x8]
               	ldrb	w11, [x0, #0x9]
               	ldrb	w12, [x0, #0xa]
               	ldrb	w13, [x0, #0xb]
               	ldrb	w14, [x0, #0xc]
               	ldrb	w15, [x0, #0xd]
               	ldrb	w20, [x0, #0xe]
               	ldrb	w0, [x0, #0xf]
               	orr	x2, x1, x2
               	orr	x2, x2, x3, lsl #8
               	orr	x2, x2, x4, lsl #16
               	orr	x2, x2, x5, lsl #24
               	orr	x2, x2, x6, lsl #32
               	orr	x2, x2, x7, lsl #40
               	orr	x2, x2, x8, lsl #48
               	orr	x3, x2, x9, lsl #56
               	orr	x1, x1, x10
               	orr	x1, x1, x11, lsl #8
               	orr	x1, x1, x12, lsl #16
               	orr	x1, x1, x13, lsl #24
               	orr	x1, x1, x14, lsl #32
               	orr	x1, x1, x15, lsl #40
               	orr	x1, x1, x20, lsl #48
               	orr	x2, x1, x0, lsl #56
               	add	x0, sp, #0x10
               	stp	xzr, xzr, [x0]
               	str	xzr, [x0, #0x10]
               	ubfx	x1, x2, #48, #15
               	and	x2, x2, #0xffffffffffff
               	cmp	w1, #0x0
               	cset	x4, ne
               	orr	x2, x2, x4, lsl #48
               	stp	x2, x3, [sp, #0x10]
               	mov	x17, #0x3fff            // =16383
               	sub	x2, x1, x17
               	cmp	x1, #0x0
               	csel	x1, x2, xzr, ne
               	str	w1, [sp, #0x20]
               	mov	x16, x0
               	ldr	x17, [sp, #0x28]
               	ldp	x0, x1, [x16]
               	stp	x0, x1, [x17]
               	ldr	x0, [x16, #0x10]
               	str	x0, [x17, #0x10]
               	mov	x0, x17
               	ldp	x29, x30, [sp, #0x30]
               	ldr	x20, [sp], #0x40
               	ret

<ratio>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x20
               	str	x8, [sp, #0x18]
               	mov	x4, sp
               	stp	xzr, xzr, [x4]
               	str	xzr, [x4, #0x10]
               	mov	x4, #0x0                // =0
               	stp	x4, x4, [sp]
               	str	w3, [sp, #0x10]
               	b	<addr>
               	lsl	x0, x0, #1
               	add	x4, x4, #0x1
               	cmp	w4, w2
               	b.ge	<addr>
               	ldr	x3, [sp]
               	lsl	x5, x3, #1
               	ldr	x3, [sp, #0x8]
               	orr	x5, x5, x3, lsr #63
               	lsl	x3, x3, #1
               	stp	x5, x3, [sp]
               	cmp	x0, x1
               	b.lo	<addr>
               	orr	x3, x3, #0x1
               	str	x3, [sp, #0x8]
               	sub	x0, x0, x1
               	b	<addr>
               	cmp	x0, x1
               	b.lo	<addr>
               	cbnz	x0, <addr>
               	ldr	x0, [sp, #0x8]
               	tbz	w0, #0x0, <addr>
               	ldp	x1, x0, [sp]
               	add	x0, x0, #0x1
               	str	x0, [sp, #0x8]
               	cmp	x0, #0x0
               	cset	x0, eq
               	add	x0, x1, x0
               	str	x0, [sp]
               	mov	x0, sp
               	mov	x16, x0
               	ldr	x17, [sp, #0x18]
               	ldp	x0, x1, [x16]
               	stp	x0, x1, [x17]
               	ldr	x0, [x16, #0x10]
               	str	x0, [x17, #0x10]
               	mov	x0, x17
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x50
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	add	x8, sp, #0x20
               	bl	<addr>
               	mov	x0, #0x8                // =8
               	mov	x1, #0x5                // =5
               	mov	x2, #0x71               // =113
               	mov	x3, #-0x4               // =-4
               	add	x8, sp, #0x38
               	bl	<addr>
               	ldp	x0, x2, [sp, #0x20]
               	ldr	w4, [sp, #0x30]
               	ldp	x1, x3, [sp, #0x38]
               	ldr	w5, [sp, #0x48]
               	cmp	x0, x1
               	b.ne	<addr>
               	cmp	x2, x3
               	b.ne	<addr>
               	cmp	w4, w5
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	add	x8, sp, #0x38
               	bl	<addr>
               	ldr	x17, [sp, #0x38]
               	str	x17, [sp, #0x18]
               	ldr	x17, [sp, #0x40]
               	str	x17, [sp, #0x10]
               	ldr	w17, [sp, #0x48]
               	str	x17, [sp, #0x8]
               	mov	x0, #0x8                // =8
               	mov	x1, #0x5                // =5
               	mov	x2, #0x71               // =113
               	mov	x3, #-0x4               // =-4
               	add	x8, sp, #0x38
               	bl	<addr>
               	ldp	x0, x1, [sp, #0x38]
               	ldr	w2, [sp, #0x48]
               	ldr	x16, [sp, #0x18]
               	cmp	x16, x0
               	b.ne	<addr>
               	ldr	x16, [sp, #0x10]
               	cmp	x16, x1
               	b.ne	<addr>
               	ldr	x16, [sp, #0x8]
               	cmp	w16, w2
               	b.ne	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	add	x8, sp, #0x20
               	bl	<addr>
               	mov	x0, #0x4                // =4
               	mov	x1, #0x3                // =3
               	mov	x2, #0x71               // =113
               	mov	x3, #-0x2               // =-2
               	add	x8, sp, #0x38
               	bl	<addr>
               	ldp	x0, x2, [sp, #0x20]
               	ldr	w4, [sp, #0x30]
               	ldp	x1, x3, [sp, #0x38]
               	ldr	w5, [sp, #0x48]
               	cmp	x0, x1
               	b.ne	<addr>
               	cmp	x2, x3
               	b.ne	<addr>
               	cmp	w4, w5
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	add	x8, sp, #0x20
               	bl	<addr>
               	mov	x0, #0x8                // =8
               	mov	x1, #0x5                // =5
               	mov	x2, #0x71               // =113
               	mov	x3, #-0x4               // =-4
               	add	x8, sp, #0x38
               	bl	<addr>
               	ldp	x0, x1, [sp, #0x20]
               	ldr	w2, [sp, #0x30]
               	ldp	x3, x4, [sp, #0x38]
               	ldr	w5, [sp, #0x48]
               	cmp	x0, x3
               	b.ne	<addr>
               	cmp	x1, x4
               	b.ne	<addr>
               	cmp	w2, w5
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	add	x8, sp, #0x38
               	bl	<addr>
               	ldp	x0, x1, [sp, #0x38]
               	ldr	w2, [sp, #0x48]
               	mov	x17, #0x1ffffffffffff   // =562949953421311
               	cmp	x0, x17
               	b.ne	<addr>
               	cmn	x1, #0x1
               	b.ne	<addr>
               	cbz	w2, <addr>
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	add	x8, sp, #0x38
               	bl	<addr>
               	ldp	x0, x1, [sp, #0x38]
               	ldr	w2, [sp, #0x48]
               	mov	x17, #0x1ffffffffffff   // =562949953421311
               	cmp	x0, x17
               	b.ne	<addr>
               	cmn	x1, #0x1
               	b.ne	<addr>
               	mov	x17, #0x3fff            // =16383
               	cmp	w2, w17
               	b.eq	<addr>
               	mov	x0, #0x6                // =6
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	add	x8, sp, #0x38
               	bl	<addr>
               	ldp	x0, x1, [sp, #0x38]
               	ldr	w2, [sp, #0x48]
               	mov	x17, #0x1000000000000   // =281474976710656
               	cmp	x0, x17
               	b.ne	<addr>
               	cbnz	x1, <addr>
               	cmn	w2, #0x70
               	b.eq	<addr>
               	mov	x0, #0x7                // =7
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	add	x8, sp, #0x38
               	bl	<addr>
               	ldp	x0, x1, [sp, #0x38]
               	ldr	w2, [sp, #0x48]
               	mov	x17, #0x1000000000000   // =281474976710656
               	cmp	x0, x17
               	b.ne	<addr>
               	cbnz	x1, <addr>
               	mov	x17, #-0x3ffe           // =-16382
               	cmp	w2, w17
               	b.eq	<addr>
               	mov	x0, #0x8                // =8
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	add	x8, sp, #0x38
               	bl	<addr>
               	ldp	x0, x1, [sp, #0x38]
               	ldr	w2, [sp, #0x48]
               	cbnz	x0, <addr>
               	cmp	x1, #0x1
               	b.ne	<addr>
               	cbz	w2, <addr>
               	mov	x0, #0x9                // =9
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x8                // =8
               	mov	x1, #0x5                // =5
               	mov	x2, #0x35               // =53
               	mov	x3, #-0x4               // =-4
               	add	x8, sp, #0x38
               	bl	<addr>
               	ldr	x1, [sp, #0x40]
               	str	x1, [sp]
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	add	x8, sp, #0x38
               	bl	<addr>
               	ldr	x1, [sp]
               	ldp	x0, x2, [sp, #0x38]
               	ldr	w3, [sp, #0x48]
               	lsr	x4, x1, #4
               	cmp	x0, x4
               	b.ne	<addr>
               	lsl	x0, x1, #60
               	cmp	x2, x0
               	b.eq	<addr>
               	mov	x0, #0xa                // =10
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	cmn	w3, #0x4
               	b.eq	<addr>
               	mov	x0, #0xa                // =10
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	add	x8, sp, #0x38
               	bl	<addr>
               	ldp	x0, x1, [sp, #0x38]
               	ldr	w2, [sp, #0x48]
               	mov	x17, #0x1ffffffffffff   // =562949953421311
               	cmp	x0, x17
               	b.ne	<addr>
               	mov	x17, #-0x2000000000000  // =-562949953421312
               	cmp	x1, x17
               	b.ne	<addr>
               	cmp	w2, #0x3f
               	b.eq	<addr>
               	mov	x0, #0xb                // =11
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	add	x8, sp, #0x20
               	bl	<addr>
               	mov	x0, #0x8                // =8
               	mov	x1, #0x5                // =5
               	mov	x2, #0x71               // =113
               	mov	x3, #-0x4               // =-4
               	add	x8, sp, #0x38
               	bl	<addr>
               	ldp	x0, x1, [sp, #0x20]
               	ldr	w2, [sp, #0x30]
               	ldp	x3, x4, [sp, #0x38]
               	ldr	w5, [sp, #0x48]
               	cmp	x0, x3
               	b.ne	<addr>
               	cmp	x1, x4
               	b.ne	<addr>
               	cmp	w2, w5
               	b.ne	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	add	x0, x0, #0x10
               	add	x8, sp, #0x20
               	bl	<addr>
               	mov	x0, #0x4                // =4
               	mov	x1, #0x3                // =3
               	mov	x2, #0x71               // =113
               	mov	x3, #-0x1               // =-1
               	add	x8, sp, #0x38
               	bl	<addr>
               	ldp	x0, x1, [sp, #0x20]
               	ldr	w2, [sp, #0x30]
               	ldp	x3, x4, [sp, #0x38]
               	ldr	w5, [sp, #0x48]
               	cmp	x0, x3
               	b.ne	<addr>
               	cmp	x1, x4
               	b.ne	<addr>
               	cmp	w2, w5
               	b.eq	<addr>
               	mov	x0, #0xc                // =12
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
