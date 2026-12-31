
compound_assign_once.aarch64:	file format elf64-littleaarch64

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
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	w1, [x0, #0x8]
               	sbfx	x2, x1, #0, #7
               	add	x2, x2, #0x1
               	and	x2, x2, #0x7f
               	and	x1, x1, #0xffffffffffffff80
               	orr	x1, x1, x2
               	str	w1, [x0, #0x8]
               	sbfx	x2, x1, #0, #7
               	cmp	w2, #0x1
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	ret
               	ldrsw	x2, [x0]
               	add	x2, x2, #0x5
               	str	w2, [x0]
               	cmp	w2, #0x5
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	b	<addr>
               	and	x1, x1, #0xfffffffffffff07f
               	orr	x1, x1, #0x180
               	ubfx	x2, x1, #7, #5
               	add	x2, x2, x2, lsl #1
               	and	x2, x2, #0x1f
               	and	x1, x1, #0xfffffffffffff07f
               	orr	x1, x1, x2, lsl #7
               	str	w1, [x0, #0x8]
               	ubfx	x1, x1, #7, #5
               	cmp	w1, #0x9
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	b	<addr>
               	adrp	x1, <page>
               	mov	x2, #0x0                // =0
               	mov	x3, #0x1                // =1
               	str	w3, [x1, #0xa8]
               	ldr	w3, [x0, #0x20]
               	sbfx	x4, x3, #0, #7
               	add	x4, x4, #0x1
               	and	x4, x4, #0x7f
               	and	x3, x3, #0xffffffffffffff80
               	orr	x3, x3, x4
               	str	w3, [x0, #0x20]
               	ldrsw	x3, [x1, #0xa8]
               	add	x3, x3, #0x1
               	str	w3, [x1, #0xa8]
               	ldr	w3, [x0, #0x20]
               	ubfx	x4, x3, #7, #5
               	lsl	x4, x4, #1
               	and	x4, x4, #0x1f
               	and	x3, x3, #0xfffffffffffff07f
               	orr	x3, x3, x4, lsl #7
               	str	w3, [x0, #0x20]
               	ldrsw	x3, [x1, #0xa8]
               	add	x3, x3, #0x1
               	str	w3, [x1, #0xa8]
               	ldr	w3, [x0, #0x1c]
               	add	x3, x3, x3, lsl #1
               	str	w3, [x0, #0x1c]
               	ldrsw	x3, [x1, #0xa8]
               	add	x3, x3, #0x1
               	str	w3, [x1, #0xa8]
               	ldr	x3, [x0, #0x20]
               	sbfx	x4, x3, #12, #40
               	sub	x4, x4, #0x1
               	and	x4, x4, #0xffffffffff
               	and	x3, x3, #0xfff0000000000fff
               	orr	x3, x3, x4, lsl #12
               	str	x3, [x0, #0x20]
               	ldrsw	x3, [x1, #0xa8]
               	add	x3, x3, #0x1
               	str	w3, [x1, #0xa8]
               	ldr	d0, [x0, #0x28]
               	fmov	d1, #1.00000000
               	fadd	d0, d0, d1
               	str	d0, [x0, #0x28]
               	ldrsw	x3, [x1, #0xa8]
               	add	x3, x3, #0x1
               	str	w3, [x1, #0xa8]
               	ldrb	w3, [x0, #0x26]
               	and	x3, x3, #0xffffffffffffffef
               	orr	x3, x3, #0x10
               	strb	w3, [x0, #0x26]
               	ldrsw	x1, [x1, #0xa8]
               	cmp	w1, #0x6
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	b	<addr>
               	ldr	w1, [x0, #0x8]
               	and	x1, x1, #0xffffffffffffff80
               	mov	x17, #0x7d              // =125
               	orr	x1, x1, x17
               	sbfx	x3, x1, #0, #7
               	mov	w3, w3
               	ubfx	x3, x3, #1, #7
               	and	x1, x1, #0xffffffffffffff80
               	orr	x1, x1, x3
               	str	w1, [x0, #0x8]
               	sbfx	x3, x1, #0, #7
               	cmn	w3, #0x2
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	ret
               	and	x1, x1, #0xffffffffffffff80
               	mov	x17, #0x7d              // =125
               	orr	x1, x1, x17
               	sbfx	x3, x1, #0, #7
               	mov	w3, w3
               	mov	x17, #0xcccd            // =52429
               	movk	x17, #0xcccc, lsl #16
               	mul	x4, x3, x17
               	lsr	x4, x4, #34
               	add	x4, x4, x4, lsl #2
               	sub	x3, x3, x4
               	and	x1, x1, #0xffffffffffffff80
               	orr	x1, x1, x3
               	str	w1, [x0, #0x8]
               	mov	w3, w1
               	sbfx	x1, x1, #0, #7
               	cmp	w1, #0x3
               	b.eq	<addr>
               	mov	x0, #0x6                // =6
               	b	<addr>
               	and	x1, x3, #0xffffffffffffff80
               	orr	x1, x1, #0x3
               	sbfx	x3, x1, #0, #7
               	scvtf	d1, x3
               	fmov	d0, #1.50000000
               	fmul	d1, d1, d0
               	fcvtzs	x3, d1
               	and	x3, x3, #0x7f
               	and	x1, x1, #0xffffffffffffff80
               	orr	x1, x1, x3
               	str	w1, [x0, #0x8]
               	sbfx	x3, x1, #0, #7
               	cmp	w3, #0x4
               	b.eq	<addr>
               	mov	x0, #0x7                // =7
               	b	<addr>
               	ldrb	w3, [x0, #0xe]
               	and	x3, x3, #0xffffffffffffffef
               	ubfx	x4, x3, #4, #1
               	scvtf	d1, x4
               	fmov	d2, #0.25000000
               	fadd	d1, d1, d2
               	fmov	d17, x2
               	fcmp	d1, d17
               	cset	x4, ne
               	and	x4, x4, #0x1
               	and	x3, x3, #0xffffffffffffffef
               	orr	x3, x3, x4, lsl #4
               	strb	w3, [x0, #0xe]
               	ubfx	x3, x3, #4, #1
               	cmp	w3, #0x1
               	b.eq	<addr>
               	mov	x0, #0x8                // =8
               	b	<addr>
               	and	x1, x1, #0xfffffffffffff07f
               	orr	x1, x1, #0xf00
               	ubfx	x3, x1, #7, #5
               	scvtf	d1, x3
               	fmov	d2, #0.50000000
               	fsub	d1, d1, d2
               	fcvtzs	x3, d1
               	and	x3, x3, #0x1f
               	and	x1, x1, #0xfffffffffffff07f
               	orr	x1, x1, x3, lsl #7
               	str	w1, [x0, #0x8]
               	ubfx	x1, x1, #7, #5
               	cmp	w1, #0x1d
               	b.eq	<addr>
               	mov	x0, #0x9                // =9
               	b	<addr>
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	ldr	x1, [x3, #0x8]
               	and	x1, x1, #0xfffffff000000000
               	str	x1, [x3, #0x8]
               	sbfx	x4, x1, #0, #36
               	asr	x1, x4, #63
               	eor	x5, x1, #0x3
               	eor	x4, x4, x1
               	cmp	x5, x1
               	cset	x7, lo
               	sub	x6, x5, x1
               	sub	x4, x4, x1
               	sub	x4, x4, x7
               	and	x9, x1, #0x8000000000000000
               	clz	x5, x4
               	mov	x1, #0x40               // =64
               	sub	x1, x1, x5
               	and	x5, x5, #0x3f
               	mov	x7, #-0x1               // =-1
               	lsr	x5, x7, x5
               	cmp	w1, #0x0
               	cset	x7, ne
               	mul	x5, x5, x7
               	and	x5, x6, x5
               	cmp	x5, #0x0
               	cset	x10, ne
               	and	x5, x1, #0x3f
               	mov	x8, #0x3f               // =63
               	sub	x11, x8, x5
               	lsr	x7, x1, #6
               	neg	x7, x7
               	lsr	x13, x4, x5
               	lsl	x4, x4, x11
               	lsr	x5, x6, x5
               	orr	x4, x5, x4, lsl #1
               	bic	x4, x4, x7
               	and	x5, x13, x7
               	orr	x4, x4, x5
               	orr	x4, x4, x10
               	ucvtf	d1, x4
               	add	x1, x1, #0x3ff
               	orr	x1, x9, x1, lsl #52
               	fmov	d2, x1
               	fmul	d1, d1, d2
               	fmul	d0, d1, d0
               	fmov	x4, d0
               	asr	x1, x4, #63
               	and	x5, x4, #0x7fffffffffffffff
               	lsr	x5, x5, #52
               	sub	x9, x5, #0x3ff
               	and	x4, x4, #0xfffffffffffff
               	orr	x7, x4, #0x10000000000000
               	sub	x5, x5, #0x433
               	asr	x4, x5, #63
               	eor	x5, x5, x4
               	sub	x5, x5, x4
               	and	x6, x5, #0x7f
               	and	x5, x5, #0x3f
               	sub	x10, x8, x5
               	lsr	x6, x6, #6
               	neg	x8, x6
               	mvn	x6, x8
               	lsl	x11, x7, x5
               	lsr	x12, x7, x10
               	lsl	x13, x2, x5
               	orr	x12, x13, x12, lsr #1
               	and	x13, x11, x6
               	and	x12, x12, x6
               	and	x11, x11, x8
               	orr	x12, x12, x11
               	lsr	x11, x2, x5
               	lsl	x10, x2, x10
               	lsr	x5, x7, x5
               	orr	x5, x5, x10, lsl #1
               	and	x5, x5, x6
               	and	x7, x11, x8
               	orr	x7, x5, x7
               	and	x6, x11, x6
               	mvn	x5, x4
               	and	x8, x13, x5
               	and	x7, x7, x4
               	orr	x7, x8, x7
               	and	x5, x12, x5
               	and	x4, x6, x4
               	orr	x5, x5, x4
               	asr	x4, x9, #63
               	mvn	x4, x4
               	and	x6, x7, x4
               	and	x7, x5, x4
               	cmp	w9, #0x80
               	cset	x4, ge
               	neg	x4, x4
               	eor	x5, x6, x1
               	eor	x6, x7, x1
               	cmp	x5, x1
               	cset	x7, lo
               	sub	x5, x5, x1
               	sub	x6, x6, x1
               	sub	x6, x6, x7
               	mvn	x7, x1
               	eor	x8, x1, #0x7fffffffffffffff
               	mvn	x1, x4
               	and	x5, x5, x1
               	and	x7, x7, x4
               	orr	x5, x5, x7
               	and	x1, x6, x1
               	and	x4, x8, x4
               	orr	x1, x1, x4
               	and	x4, x1, #0xfffffffff
               	ldr	x1, [x3, #0x8]
               	and	x6, x1, #0xfffffff000000000
               	orr	x1, x2, x5
               	orr	x2, x6, x4
               	stp	x1, x2, [x3]
               	lsl	x2, x2, #28
               	orr	x2, x2, x1, lsr #36
               	ubfx	x1, x1, #0, #36
               	orr	x1, x1, x2, lsl #36
               	eor	x1, x1, #0x4
               	orr	x1, x1, x2, asr #28
               	cbz	x1, <addr>
               	mov	x0, #0xf                // =15
               	b	<addr>
               	ldr	x1, [x0, #0x38]
               	and	x1, x1, #0xfff0000000000fff
               	orr	x1, x1, #0x7fffffffff000
               	sbfx	x2, x1, #12, #40
               	add	x2, x2, #0x1
               	and	x3, x2, #0xffffffffff
               	and	x1, x1, #0xfff0000000000fff
               	orr	x1, x1, x3, lsl #12
               	str	x1, [x0, #0x38]
               	sbfx	x0, x2, #0, #40
               	mov	x17, #-0x8000000000     // =-549755813888
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x10               // =16
               	ret
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldr	x0, [x1, #0x38]
               	sbfx	x2, x0, #12, #40
               	add	x2, x2, #0x1
               	and	x3, x2, #0xffffffffff
               	and	x0, x0, #0xfff0000000000fff
               	orr	x0, x0, x3, lsl #12
               	str	x0, [x1, #0x38]
               	sbfx	x0, x2, #0, #40
               	mov	x17, #-0x7fffffffff     // =-549755813887
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x11               // =17
               	b	<addr>
               	ldr	w0, [x1, #0x38]
               	and	x0, x0, #0xffffffffffffff80
               	orr	x0, x0, #0x3f
               	sbfx	x2, x0, #0, #7
               	add	x2, x2, #0x1
               	and	x3, x2, #0x7f
               	and	x0, x0, #0xffffffffffffff80
               	orr	x0, x0, x3
               	str	w0, [x1, #0x38]
               	sbfx	x2, x2, #0, #7
               	cmn	w2, #0x40
               	b.ne	<addr>
               	sbfx	x0, x0, #0, #7
               	cmn	w0, #0x40
               	b.eq	<addr>
               	mov	x0, #0x12               // =18
               	b	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	w2, [x0, #0x8]
               	and	x2, x2, #0xffffffffffffff80
               	orr	x2, x2, #0x3c
               	str	w2, [x0, #0x8]
               	ldr	w2, [x0, #0x8]
               	sbfx	x2, x2, #0, #7
               	add	x2, x2, #0xa
               	and	x3, x2, #0x7f
               	ldr	w4, [x0, #0x8]
               	and	x4, x4, #0xffffffffffffff80
               	orr	x3, x4, x3
               	str	w3, [x0, #0x8]
               	sbfx	x2, x2, #0, #7
               	cmn	w2, #0x3a
               	b.eq	<addr>
               	mov	x0, #0x13               // =19
               	b	<addr>
               	ldr	w2, [x0, #0x8]
               	and	x2, x2, #0xfffffffffffff07f
               	orr	x2, x2, #0xf80
               	str	w2, [x0, #0x8]
               	ldr	w2, [x0, #0x8]
               	ubfx	x2, x2, #7, #5
               	add	x2, x2, #0x1
               	and	x2, x2, #0x1f
               	ldr	w3, [x0, #0x8]
               	and	x3, x3, #0xfffffffffffff07f
               	orr	x3, x3, x2, lsl #7
               	str	w3, [x0, #0x8]
               	cbnz	w2, <addr>
               	ldr	w0, [x0, #0x8]
               	ubfx	x0, x0, #7, #5
               	cbz	w0, <addr>
               	mov	x0, #0x14               // =20
               	b	<addr>
               	ldrb	w0, [x1, #0x3e]
               	and	x0, x0, #0xffffffffffffffef
               	orr	x0, x0, #0x10
               	strb	w0, [x1, #0x3e]
               	ldr	w0, [x1, #0x50]
               	and	x0, x0, #0xffffffffffffff80
               	mov	x17, #0x7d              // =125
               	orr	x0, x0, x17
               	sbfx	x2, x0, #0, #7
               	add	x2, x2, x2, lsl #1
               	and	x2, x2, #0x7f
               	and	x0, x0, #0xffffffffffffff80
               	orr	x0, x0, x2
               	str	w0, [x1, #0x50]
               	sbfx	x0, x0, #0, #7
               	cmn	w0, #0x9
               	b.eq	<addr>
               	mov	x0, #0x18               // =24
               	ret
               	ldrb	w0, [x1, #0x56]
               	and	x0, x0, #0xffffffffffffffef
               	and	x0, x0, #0xffffffffffffffef
               	orr	x0, x0, #0x10
               	strb	w0, [x1, #0x56]
               	ubfx	x0, x0, #4, #1
               	cmp	w0, #0x1
               	b.eq	<addr>
               	mov	x0, #0x1a               // =26
               	b	<addr>
               	mov	x0, #0x0                // =0
               	b	<addr>
