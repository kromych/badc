
counted_loops_close_on_their_step.aarch64:	file format elf64-littleaarch64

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

<post64>:
               	mov	x2, #0x0                // =0
               	subs	x1, x1, #0x1
               	b.lo	<addr>
               	add	x2, x2, x2, lsl #2
               	ldrb	w3, [x0], #0x1
               	add	x2, x2, x3
               	subs	x1, x1, #0x1
               	b.hs	<addr>
               	mov	x0, x2
               	ret

<post32>:
               	mov	x2, #0x0                // =0
               	subs	w1, w1, #0x1
               	b.lo	<addr>
               	add	x2, x2, x2, lsl #2
               	ldrb	w3, [x0], #0x1
               	add	x2, x2, x3
               	subs	w1, w1, #0x1
               	b.hs	<addr>
               	mov	x0, x2
               	ret

<post_int>:
               	sxtw	x1, w1
               	mov	x2, #0x0                // =0
               	subs	x1, x1, #0x1
               	b.lo	<addr>
               	ldrb	w3, [x0], #0x1
               	and	x4, x1, #0x7
               	lsl	x3, x3, x4
               	eor	x2, x2, x3
               	subs	x1, x1, #0x1
               	b.hs	<addr>
               	mov	x0, x2
               	ret

<pre64>:
               	mov	x2, #0x0                // =0
               	add	x2, x2, x2, lsl #2
               	ldrb	w3, [x0], #0x1
               	add	x2, x2, x3
               	subs	x1, x1, #0x1
               	b.ne	<addr>
               	mov	x0, x2
               	ret

<pre32>:
               	mov	x2, #0x0                // =0
               	subs	w1, w1, #0x1
               	b.eq	<addr>
               	add	x2, x2, x2, lsl #2
               	ldrb	w3, [x0], #0x1
               	add	x2, x2, x3
               	subs	w1, w1, #0x1
               	b.ne	<addr>
               	mov	x0, x2
               	ret

<kept>:
               	mov	x5, x0
               	mov	x0, #0x0                // =0
               	mov	x3, #0x0                // =0
               	sub	x4, x1, #0x20
               	mov	x17, #0xffdf            // =65503
               	movk	x17, #0x7fff, lsl #16
               	cmp	x4, x17
               	b.hi	<addr>
               	and	x3, x1, #0xfffffffffffffff0
               	mov	x4, #0x0                // =0
               	movi	v0.2d, #0000000000000000
               	ldr	q1, [x5, x4]
               	uaddlp	v1.8h, v1.16b
               	uaddlp	v1.4s, v1.8h
               	uadalp	v0.2d, v1.4s
               	add	x4, x4, #0x10
               	cmp	x4, x3
               	b.ne	<addr>
               	ext	v1.16b, v0.16b, v0.16b, #0x8
               	add	v0.2d, v0.2d, v1.2d
               	mov	x0, v0.d[0]
               	and	x1, x1, #0xf
               	add	x4, x5, x3
               	subs	x1, x1, #0x1
               	b.lo	<addr>
               	ldrb	w4, [x4]
               	add	x0, x0, x4
               	add	x3, x3, #0x1
               	add	x4, x5, x3
               	subs	x1, x1, #0x1
               	b.hs	<addr>
               	str	x1, [x2]
               	ret

<reference>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	xzr, [sp, #0x8]
               	str	xzr, [sp]
               	b	<addr>
               	ldr	x2, [sp, #0x8]
               	add	x2, x2, x2, lsl #2
               	ldr	x3, [sp]
               	ldrb	w3, [x0, x3]
               	add	x2, x2, x3
               	str	x2, [sp, #0x8]
               	ldr	x2, [sp]
               	add	x2, x2, #0x1
               	str	x2, [sp]
               	ldr	x2, [sp]
               	cmp	x2, x1
               	b.lo	<addr>
               	ldr	x0, [sp, #0x8]
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<negatives>:
               	cmn	x0, #0x7
               	cset	x2, eq
               	cmn	x0, #0xfff
               	cset	x3, ne
               	add	x2, x2, x3, lsl #1
               	cmn	x0, #0x1, lsl #12       // =0x1000
               	cset	x3, eq
               	add	x2, x2, x3, lsl #2
               	cmn	w1, #0x1
               	cset	x1, eq
               	add	x1, x2, x1, lsl #3
               	cmn	x0, #0x64
               	cset	x0, lt
               	add	x0, x1, x0, lsl #4
               	ret

<main>:
               	str	x20, [sp, #-0xf0]!
               	stp	x29, x30, [sp, #0xe0]
               	add	x29, sp, #0xe0
               	mov	x0, #0xc0               // =192
               	add	x2, sp, #0x18
               	mov	x1, #0x0                // =0
               	adrp	x16, <page>
               	ldr	q0, [x16]
               	movi	v1.16b, #0x10
               	movi	v2.16b, #0x1d
               	movi	v3.16b, #0x3
               	mul	v4.16b, v0.16b, v2.16b
               	add	v4.16b, v4.16b, v3.16b
               	str	q4, [x2, x1]
               	add	v0.16b, v0.16b, v1.16b
               	add	x1, x1, #0x10
               	cmp	x1, #0xc0
               	b.ne	<addr>
               	cmp	w0, #0xc8
               	b.ge	<addr>
               	add	x1, sp, #0x18
               	mov	x17, #0x1d              // =29
               	mul	x2, x0, x17
               	add	x2, x2, #0x3
               	strb	w2, [x1, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0xc8
               	b.lt	<addr>
               	add	x0, sp, #0x18
               	mov	x1, #0xc8               // =200
               	bl	<addr>
               	mov	x20, x0
               	add	x0, sp, #0x18
               	mov	x1, #0xc8               // =200
               	bl	<addr>
               	cmp	x20, x0
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp, #0xe0]
               	ldr	x20, [sp], #0xf0
               	ret
               	add	x0, sp, #0x18
               	mov	x1, #0x0                // =0
               	bl	<addr>
               	cbz	x0, <addr>
               	mov	x0, #0x2                // =2
               	ldp	x29, x30, [sp, #0xe0]
               	ldr	x20, [sp], #0xf0
               	ret
               	add	x0, sp, #0x18
               	mov	x1, #0x1                // =1
               	bl	<addr>
               	ldrb	w1, [sp, #0x18]
               	cmp	x0, x1
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	ldp	x29, x30, [sp, #0xe0]
               	ldr	x20, [sp], #0xf0
               	ret
               	add	x0, sp, #0x18
               	mov	x1, #0xc8               // =200
               	bl	<addr>
               	mov	x20, x0
               	add	x0, sp, #0x18
               	mov	x1, #0xc8               // =200
               	bl	<addr>
               	cmp	w20, w0
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	ldp	x29, x30, [sp, #0xe0]
               	ldr	x20, [sp], #0xf0
               	ret
               	add	x0, sp, #0x18
               	mov	x1, #0x0                // =0
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x5                // =5
               	ldp	x29, x30, [sp, #0xe0]
               	ldr	x20, [sp], #0xf0
               	ret
               	add	x0, sp, #0x18
               	mov	x1, #0xc8               // =200
               	bl	<addr>
               	mov	x20, x0
               	add	x0, sp, #0x18
               	mov	x1, #0xc8               // =200
               	bl	<addr>
               	cmp	x20, x0
               	b.eq	<addr>
               	mov	x0, #0x6                // =6
               	ldp	x29, x30, [sp, #0xe0]
               	ldr	x20, [sp], #0xf0
               	ret
               	add	x0, sp, #0x18
               	mov	x1, #0x1                // =1
               	bl	<addr>
               	ldrb	w1, [sp, #0x18]
               	cmp	x0, x1
               	b.eq	<addr>
               	mov	x0, #0x7                // =7
               	ldp	x29, x30, [sp, #0xe0]
               	ldr	x20, [sp], #0xf0
               	ret
               	add	x0, sp, #0x18
               	mov	x1, #0xc8               // =200
               	bl	<addr>
               	mov	x20, x0
               	add	x0, sp, #0x18
               	mov	x1, #0xc7               // =199
               	bl	<addr>
               	cmp	w20, w0
               	b.eq	<addr>
               	mov	x0, #0x8                // =8
               	ldp	x29, x30, [sp, #0xe0]
               	ldr	x20, [sp], #0xf0
               	ret
               	add	x0, sp, #0x18
               	mov	x1, #0x1                // =1
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x9                // =9
               	ldp	x29, x30, [sp, #0xe0]
               	ldr	x20, [sp], #0xf0
               	ret
               	ldrb	w0, [sp, #0x18]
               	lsl	x0, x0, #4
               	ldrb	w1, [sp, #0x19]
               	eor	x0, x0, x1, lsl #3
               	ldrb	w1, [sp, #0x1a]
               	eor	x0, x0, x1, lsl #2
               	ldrb	w1, [sp, #0x1b]
               	eor	x0, x0, x1, lsl #1
               	ldrb	w1, [sp, #0x1c]
               	eor	x0, x0, x1
               	ldrb	w1, [sp, #0x1d]
               	eor	x0, x0, x1, lsl #7
               	ldrb	w1, [sp, #0x1e]
               	eor	x0, x0, x1, lsl #6
               	ldrb	w1, [sp, #0x1f]
               	eor	x0, x0, x1, lsl #5
               	ldrb	w1, [sp, #0x20]
               	eor	x0, x0, x1, lsl #4
               	ldrb	w1, [sp, #0x21]
               	eor	x0, x0, x1, lsl #3
               	ldrb	w1, [sp, #0x22]
               	eor	x0, x0, x1, lsl #2
               	ldrb	w1, [sp, #0x23]
               	eor	x0, x0, x1, lsl #1
               	ldrb	w1, [sp, #0x24]
               	eor	x20, x0, x1
               	add	x0, sp, #0x18
               	mov	x1, #0xd                // =13
               	bl	<addr>
               	cmp	w0, w20
               	b.ne	<addr>
               	add	x0, sp, #0x18
               	mov	x1, #0x0                // =0
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0xa                // =10
               	ldp	x29, x30, [sp, #0xe0]
               	ldr	x20, [sp], #0xf0
               	ret
               	mov	x0, #0x1                // =1
               	str	x0, [sp, #0x10]
               	add	x0, sp, #0x18
               	mov	x1, #0xa                // =10
               	add	x2, sp, #0x10
               	bl	<addr>
               	ldrb	w1, [sp, #0x18]
               	ldrb	w2, [sp, #0x19]
               	add	x1, x1, x2
               	ldrb	w2, [sp, #0x1a]
               	add	x1, x1, x2
               	ldrb	w2, [sp, #0x1b]
               	add	x1, x1, x2
               	ldrb	w2, [sp, #0x1c]
               	add	x1, x1, x2
               	ldrb	w2, [sp, #0x1d]
               	add	x1, x1, x2
               	ldrb	w2, [sp, #0x1e]
               	add	x1, x1, x2
               	ldrb	w2, [sp, #0x1f]
               	add	x1, x1, x2
               	ldrb	w2, [sp, #0x20]
               	add	x1, x1, x2
               	ldrb	w2, [sp, #0x21]
               	add	x1, x1, x2
               	cmp	x0, x1
               	b.eq	<addr>
               	mov	x0, #0xb                // =11
               	ldp	x29, x30, [sp, #0xe0]
               	ldr	x20, [sp], #0xf0
               	ret
               	ldr	x0, [sp, #0x10]
               	cmn	x0, #0x1
               	b.eq	<addr>
               	mov	x0, #0xc                // =12
               	ldp	x29, x30, [sp, #0xe0]
               	ldr	x20, [sp], #0xf0
               	ret
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0xe0]
               	ldr	x20, [sp], #0xf0
               	ret
