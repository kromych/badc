
int128_divide_edges.aarch64:	file format elf64-littleaarch64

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

<udiv>:
               	orr	x4, x1, x3
               	cbz	x4, <addr>
               	cbz	x3, <addr>
               	clz	x4, x3
               	eor	x14, x4, #0x3f
               	lsl	x4, x3, x4
               	lsr	x5, x2, #1
               	lsr	x5, x5, x14
               	orr	x5, x4, x5
               	lsr	x9, x1, #1
               	lsr	x4, x0, #1
               	orr	x6, x4, x1, lsl #63
               	clz	x4, x5
               	lsl	x10, x5, x4
               	lsr	x7, x10, #32
               	mov	w8, w10
               	eor	x5, x4, #0x3f
               	lsr	x11, x6, #1
               	lsr	x5, x11, x5
               	lsl	x9, x9, x4
               	orr	x11, x9, x5
               	lsl	x4, x6, x4
               	lsr	x9, x4, #32
               	mov	w12, w4
               	udiv	x4, x11, x7
               	msub	x5, x4, x7, x11
               	lsr	x6, x4, #32
               	cbnz	x6, <addr>
               	mul	x6, x4, x8
               	orr	x13, x9, x5, lsl #32
               	cmp	x6, x13
               	b.ls	<addr>
               	sub	x4, x4, #0x1
               	add	x5, x5, x7
               	lsr	x6, x5, #32
               	cbz	x6, <addr>
               	orr	x5, x9, x11, lsl #32
               	msub	x6, x4, x10, x5
               	udiv	x5, x6, x7
               	msub	x6, x5, x7, x6
               	lsr	x9, x5, #32
               	cbnz	x9, <addr>
               	mul	x9, x5, x8
               	orr	x10, x12, x6, lsl #32
               	cmp	x9, x10
               	b.ls	<addr>
               	sub	x5, x5, #0x1
               	add	x6, x6, x7
               	lsr	x9, x6, #32
               	cbz	x9, <addr>
               	orr	x4, x5, x4, lsl #32
               	lsr	x4, x4, x14
               	cmp	x4, #0x0
               	cset	x5, ne
               	sub	x4, x4, x5
               	umulh	x6, x4, x2
               	mul	x5, x4, x2
               	madd	x6, x4, x3, x6
               	cmp	x0, x5
               	cset	x7, lo
               	sub	x5, x0, x5
               	sub	x0, x1, x6
               	sub	x0, x0, x7
               	cmp	x0, x3
               	cset	x1, lo
               	cmp	x0, x3
               	cset	x0, eq
               	cmp	x5, x2
               	cset	x2, lo
               	and	x0, x0, x2
               	orr	x0, x1, x0
               	eor	x0, x0, #0x1
               	add	x0, x4, x0
               	mov	x4, #0x0                // =0
               	mov	x1, x4
               	ret
               	mov	x4, #0x0                // =0
               	cmp	x1, x2
               	b.lo	<addr>
               	udiv	x4, x1, x2
               	msub	x1, x4, x2, x1
               	clz	x3, x2
               	lsl	x7, x2, x3
               	lsr	x5, x7, #32
               	mov	w6, w7
               	eor	x2, x3, #0x3f
               	lsr	x8, x0, #1
               	lsr	x2, x8, x2
               	lsl	x1, x1, x3
               	orr	x8, x1, x2
               	lsl	x0, x0, x3
               	lsr	x3, x0, #32
               	mov	w9, w0
               	udiv	x0, x8, x5
               	msub	x2, x0, x5, x8
               	lsr	x1, x0, #32
               	cbnz	x1, <addr>
               	mul	x1, x0, x6
               	orr	x10, x3, x2, lsl #32
               	cmp	x1, x10
               	b.ls	<addr>
               	sub	x0, x0, #0x1
               	add	x2, x2, x5
               	lsr	x1, x2, #32
               	cbz	x1, <addr>
               	orr	x1, x3, x8, lsl #32
               	msub	x1, x0, x7, x1
               	udiv	x2, x1, x5
               	msub	x3, x2, x5, x1
               	lsr	x1, x2, #32
               	cbnz	x1, <addr>
               	mul	x1, x2, x6
               	orr	x7, x9, x3, lsl #32
               	cmp	x1, x7
               	b.ls	<addr>
               	sub	x2, x2, #0x1
               	add	x3, x3, x5
               	lsr	x1, x3, #32
               	cbz	x1, <addr>
               	orr	x0, x2, x0, lsl #32
               	b	<addr>
               	udiv	x0, x0, x2
               	mov	x1, #0x0                // =0
               	mov	x4, x1
               	b	<addr>

<umod>:
               	orr	x4, x1, x3
               	cbz	x4, <addr>
               	cbz	x3, <addr>
               	clz	x4, x3
               	eor	x14, x4, #0x3f
               	lsl	x4, x3, x4
               	lsr	x5, x2, #1
               	lsr	x5, x5, x14
               	orr	x5, x4, x5
               	lsr	x9, x1, #1
               	lsr	x4, x0, #1
               	orr	x6, x4, x1, lsl #63
               	clz	x4, x5
               	lsl	x10, x5, x4
               	lsr	x7, x10, #32
               	mov	w8, w10
               	eor	x5, x4, #0x3f
               	lsr	x11, x6, #1
               	lsr	x5, x11, x5
               	lsl	x9, x9, x4
               	orr	x11, x9, x5
               	lsl	x4, x6, x4
               	lsr	x9, x4, #32
               	mov	w12, w4
               	udiv	x4, x11, x7
               	msub	x5, x4, x7, x11
               	lsr	x6, x4, #32
               	cbnz	x6, <addr>
               	mul	x6, x4, x8
               	orr	x13, x9, x5, lsl #32
               	cmp	x6, x13
               	b.ls	<addr>
               	sub	x4, x4, #0x1
               	add	x5, x5, x7
               	lsr	x6, x5, #32
               	cbz	x6, <addr>
               	orr	x5, x9, x11, lsl #32
               	msub	x6, x4, x10, x5
               	udiv	x5, x6, x7
               	msub	x6, x5, x7, x6
               	lsr	x9, x5, #32
               	cbnz	x9, <addr>
               	mul	x9, x5, x8
               	orr	x10, x12, x6, lsl #32
               	cmp	x9, x10
               	b.ls	<addr>
               	sub	x5, x5, #0x1
               	add	x6, x6, x7
               	lsr	x9, x6, #32
               	cbz	x9, <addr>
               	orr	x4, x5, x4, lsl #32
               	lsr	x4, x4, x14
               	cmp	x4, #0x0
               	cset	x5, ne
               	sub	x4, x4, x5
               	umulh	x6, x4, x2
               	mul	x5, x4, x2
               	madd	x4, x4, x3, x6
               	cmp	x0, x5
               	cset	x6, lo
               	sub	x0, x0, x5
               	sub	x1, x1, x4
               	sub	x1, x1, x6
               	cmp	x1, x3
               	cset	x4, lo
               	cmp	x1, x3
               	cset	x5, eq
               	cmp	x0, x2
               	cset	x6, lo
               	and	x5, x5, x6
               	orr	x4, x4, x5
               	eor	x5, x4, #0x1
               	neg	x4, x5
               	and	x2, x2, x4
               	and	x3, x3, x4
               	cmp	x0, x2
               	cset	x4, lo
               	sub	x0, x0, x2
               	sub	x1, x1, x3
               	sub	x1, x1, x4
               	ret
               	cmp	x1, x2
               	b.lo	<addr>
               	udiv	x17, x1, x2
               	msub	x1, x17, x2, x1
               	clz	x3, x2
               	lsl	x8, x2, x3
               	lsr	x5, x8, #32
               	mov	w6, w8
               	eor	x4, x3, #0x3f
               	lsr	x7, x0, #1
               	lsr	x4, x7, x4
               	lsl	x1, x1, x3
               	orr	x9, x1, x4
               	lsl	x1, x0, x3
               	lsr	x7, x1, #32
               	mov	w10, w1
               	udiv	x1, x9, x5
               	msub	x3, x1, x5, x9
               	lsr	x4, x1, #32
               	cbnz	x4, <addr>
               	mul	x4, x1, x6
               	orr	x11, x7, x3, lsl #32
               	cmp	x4, x11
               	b.ls	<addr>
               	sub	x1, x1, #0x1
               	add	x3, x3, x5
               	lsr	x4, x3, #32
               	cbz	x4, <addr>
               	orr	x3, x7, x9, lsl #32
               	msub	x4, x1, x8, x3
               	udiv	x3, x4, x5
               	msub	x4, x3, x5, x4
               	lsr	x7, x3, #32
               	cbnz	x7, <addr>
               	mul	x7, x3, x6
               	orr	x8, x10, x4, lsl #32
               	cmp	x7, x8
               	b.ls	<addr>
               	sub	x3, x3, #0x1
               	add	x4, x4, x5
               	lsr	x7, x4, #32
               	cbz	x7, <addr>
               	orr	x4, x3, x1, lsl #32
               	msub	x0, x4, x2, x0
               	mov	x1, #0x0                // =0
               	b	<addr>
               	udiv	x17, x0, x2
               	msub	x0, x17, x2, x0
               	mov	x1, #0x0                // =0
               	b	<addr>

<sdiv>:
               	str	x20, [sp, #-0x20]!
               	stp	x29, x30, [sp, #0x10]
               	add	x29, sp, #0x10
               	asr	x4, x1, #63
               	asr	x5, x3, #63
               	eor	x0, x0, x4
               	eor	x1, x1, x4
               	cmp	x0, x4
               	cset	x6, lo
               	sub	x9, x0, x4
               	sub	x0, x1, x4
               	sub	x6, x0, x6
               	eor	x0, x2, x5
               	eor	x1, x3, x5
               	cmp	x0, x5
               	cset	x2, lo
               	sub	x7, x0, x5
               	sub	x0, x1, x5
               	sub	x8, x0, x2
               	orr	x0, x6, x8
               	cbz	x0, <addr>
               	cbz	x8, <addr>
               	clz	x0, x8
               	eor	x20, x0, #0x3f
               	lsl	x0, x8, x0
               	lsr	x1, x7, #1
               	lsr	x1, x1, x20
               	orr	x1, x0, x1
               	lsr	x11, x6, #1
               	lsr	x0, x9, #1
               	orr	x2, x0, x6, lsl #63
               	clz	x0, x1
               	lsl	x12, x1, x0
               	lsr	x3, x12, #32
               	mov	w10, w12
               	eor	x1, x0, #0x3f
               	lsr	x13, x2, #1
               	lsr	x1, x13, x1
               	lsl	x11, x11, x0
               	orr	x13, x11, x1
               	lsl	x0, x2, x0
               	lsr	x11, x0, #32
               	mov	w14, w0
               	udiv	x0, x13, x3
               	msub	x1, x0, x3, x13
               	lsr	x2, x0, #32
               	cbnz	x2, <addr>
               	mul	x2, x0, x10
               	orr	x15, x11, x1, lsl #32
               	cmp	x2, x15
               	b.ls	<addr>
               	sub	x0, x0, #0x1
               	add	x1, x1, x3
               	lsr	x2, x1, #32
               	cbz	x2, <addr>
               	orr	x1, x11, x13, lsl #32
               	msub	x2, x0, x12, x1
               	udiv	x1, x2, x3
               	msub	x2, x1, x3, x2
               	lsr	x11, x1, #32
               	cbnz	x11, <addr>
               	mul	x11, x1, x10
               	orr	x12, x14, x2, lsl #32
               	cmp	x11, x12
               	b.ls	<addr>
               	sub	x1, x1, #0x1
               	add	x2, x2, x3
               	lsr	x11, x2, #32
               	cbz	x11, <addr>
               	orr	x0, x1, x0, lsl #32
               	lsr	x0, x0, x20
               	cmp	x0, #0x0
               	cset	x1, ne
               	sub	x0, x0, x1
               	umulh	x2, x0, x7
               	mul	x1, x0, x7
               	madd	x2, x0, x8, x2
               	cmp	x9, x1
               	cset	x3, lo
               	sub	x9, x9, x1
               	sub	x1, x6, x2
               	sub	x1, x1, x3
               	cmp	x1, x8
               	cset	x2, lo
               	cmp	x1, x8
               	cset	x1, eq
               	cmp	x9, x7
               	cset	x3, lo
               	and	x1, x1, x3
               	orr	x1, x2, x1
               	eor	x1, x1, #0x1
               	add	x0, x0, x1
               	mov	x3, #0x0                // =0
               	eor	x1, x4, x5
               	eor	x0, x0, x1
               	eor	x2, x3, x1
               	cmp	x0, x1
               	cset	x3, lo
               	sub	x0, x0, x1
               	sub	x1, x2, x1
               	sub	x1, x1, x3
               	ldp	x29, x30, [sp, #0x10]
               	ldr	x20, [sp], #0x20
               	ret
               	mov	x3, #0x0                // =0
               	cmp	x6, x7
               	b.lo	<addr>
               	udiv	x3, x6, x7
               	msub	x6, x3, x7, x6
               	clz	x0, x7
               	lsl	x10, x7, x0
               	lsr	x7, x10, #32
               	mov	w8, w10
               	eor	x1, x0, #0x3f
               	lsr	x2, x9, #1
               	lsr	x1, x2, x1
               	lsl	x2, x6, x0
               	orr	x11, x2, x1
               	lsl	x0, x9, x0
               	lsr	x6, x0, #32
               	mov	w9, w0
               	udiv	x0, x11, x7
               	msub	x1, x0, x7, x11
               	lsr	x2, x0, #32
               	cbnz	x2, <addr>
               	mul	x2, x0, x8
               	orr	x12, x6, x1, lsl #32
               	cmp	x2, x12
               	b.ls	<addr>
               	sub	x0, x0, #0x1
               	add	x1, x1, x7
               	lsr	x2, x1, #32
               	cbz	x2, <addr>
               	orr	x1, x6, x11, lsl #32
               	msub	x2, x0, x10, x1
               	udiv	x1, x2, x7
               	msub	x2, x1, x7, x2
               	lsr	x6, x1, #32
               	cbnz	x6, <addr>
               	mul	x6, x1, x8
               	orr	x10, x9, x2, lsl #32
               	cmp	x6, x10
               	b.ls	<addr>
               	sub	x1, x1, #0x1
               	add	x2, x2, x7
               	lsr	x6, x2, #32
               	cbz	x6, <addr>
               	orr	x0, x1, x0, lsl #32
               	b	<addr>
               	udiv	x0, x9, x7
               	mov	x1, #0x0                // =0
               	mov	x3, x1
               	b	<addr>

<smod>:
               	asr	x4, x1, #63
               	asr	x5, x3, #63
               	eor	x0, x0, x4
               	eor	x1, x1, x4
               	cmp	x0, x4
               	cset	x6, lo
               	sub	x8, x0, x4
               	sub	x0, x1, x4
               	sub	x6, x0, x6
               	eor	x0, x2, x5
               	eor	x1, x3, x5
               	cmp	x0, x5
               	cset	x2, lo
               	sub	x3, x0, x5
               	sub	x0, x1, x5
               	sub	x5, x0, x2
               	orr	x0, x6, x5
               	cbz	x0, <addr>
               	cbz	x5, <addr>
               	clz	x0, x5
               	eor	x15, x0, #0x3f
               	lsl	x0, x5, x0
               	lsr	x1, x3, #1
               	lsr	x1, x1, x15
               	orr	x1, x0, x1
               	lsr	x10, x6, #1
               	lsr	x0, x8, #1
               	orr	x2, x0, x6, lsl #63
               	clz	x0, x1
               	lsl	x11, x1, x0
               	lsr	x7, x11, #32
               	mov	w9, w11
               	eor	x1, x0, #0x3f
               	lsr	x12, x2, #1
               	lsr	x1, x12, x1
               	lsl	x10, x10, x0
               	orr	x12, x10, x1
               	lsl	x0, x2, x0
               	lsr	x10, x0, #32
               	mov	w13, w0
               	udiv	x0, x12, x7
               	msub	x1, x0, x7, x12
               	lsr	x2, x0, #32
               	cbnz	x2, <addr>
               	mul	x2, x0, x9
               	orr	x14, x10, x1, lsl #32
               	cmp	x2, x14
               	b.ls	<addr>
               	sub	x0, x0, #0x1
               	add	x1, x1, x7
               	lsr	x2, x1, #32
               	cbz	x2, <addr>
               	orr	x1, x10, x12, lsl #32
               	msub	x2, x0, x11, x1
               	udiv	x1, x2, x7
               	msub	x2, x1, x7, x2
               	lsr	x10, x1, #32
               	cbnz	x10, <addr>
               	mul	x10, x1, x9
               	orr	x11, x13, x2, lsl #32
               	cmp	x10, x11
               	b.ls	<addr>
               	sub	x1, x1, #0x1
               	add	x2, x2, x7
               	lsr	x10, x2, #32
               	cbz	x10, <addr>
               	orr	x0, x1, x0, lsl #32
               	lsr	x0, x0, x15
               	cmp	x0, #0x0
               	cset	x1, ne
               	sub	x0, x0, x1
               	umulh	x2, x0, x3
               	mul	x1, x0, x3
               	madd	x2, x0, x5, x2
               	cmp	x8, x1
               	cset	x7, lo
               	sub	x0, x8, x1
               	sub	x1, x6, x2
               	sub	x2, x1, x7
               	cmp	x2, x5
               	cset	x1, lo
               	cmp	x2, x5
               	cset	x6, eq
               	cmp	x0, x3
               	cset	x7, lo
               	and	x6, x6, x7
               	orr	x1, x1, x6
               	eor	x1, x1, #0x1
               	neg	x1, x1
               	and	x3, x3, x1
               	and	x5, x5, x1
               	cmp	x0, x3
               	cset	x6, lo
               	sub	x1, x0, x3
               	sub	x0, x2, x5
               	sub	x0, x0, x6
               	eor	x1, x1, x4
               	eor	x2, x0, x4
               	cmp	x1, x4
               	cset	x3, lo
               	sub	x0, x1, x4
               	sub	x1, x2, x4
               	sub	x1, x1, x3
               	ret
               	cmp	x6, x3
               	b.lo	<addr>
               	udiv	x17, x6, x3
               	msub	x6, x17, x3, x6
               	clz	x0, x3
               	lsl	x9, x3, x0
               	lsr	x5, x9, #32
               	mov	w7, w9
               	eor	x1, x0, #0x3f
               	lsr	x2, x8, #1
               	lsr	x1, x2, x1
               	lsl	x2, x6, x0
               	orr	x10, x2, x1
               	lsl	x0, x8, x0
               	lsr	x6, x0, #32
               	mov	w11, w0
               	udiv	x0, x10, x5
               	msub	x1, x0, x5, x10
               	lsr	x2, x0, #32
               	cbnz	x2, <addr>
               	mul	x2, x0, x7
               	orr	x12, x6, x1, lsl #32
               	cmp	x2, x12
               	b.ls	<addr>
               	sub	x0, x0, #0x1
               	add	x1, x1, x5
               	lsr	x2, x1, #32
               	cbz	x2, <addr>
               	orr	x1, x6, x10, lsl #32
               	msub	x2, x0, x9, x1
               	udiv	x1, x2, x5
               	msub	x2, x1, x5, x2
               	lsr	x6, x1, #32
               	cbnz	x6, <addr>
               	mul	x6, x1, x7
               	orr	x9, x11, x2, lsl #32
               	cmp	x6, x9
               	b.ls	<addr>
               	sub	x1, x1, #0x1
               	add	x2, x2, x5
               	lsr	x6, x2, #32
               	cbz	x6, <addr>
               	orr	x6, x1, x0, lsl #32
               	msub	x1, x6, x3, x8
               	mov	x0, #0x0                // =0
               	b	<addr>
               	udiv	x17, x8, x3
               	msub	x1, x17, x3, x8
               	mov	x0, #0x0                // =0
               	b	<addr>

<reference>:
               	stp	x20, x21, [sp, #-0x30]!
               	str	x22, [sp, #0x10]
               	stp	x29, x30, [sp, #0x20]
               	add	x29, sp, #0x20
               	mov	x20, x0
               	mov	x22, x4
               	mov	x12, x1
               	mov	x7, #0x0                // =0
               	mov	x6, #0x7f               // =127
               	mov	x0, x7
               	mov	x1, x7
               	mov	x9, x7
               	mov	x5, x7
               	b	<addr>
               	sub	x6, x6, #0x1
               	tbnz	w6, #0x1f, <addr>
               	lsr	x14, x5, #63
               	lsl	x5, x5, #1
               	orr	x5, x5, x0, lsr #63
               	and	x8, x6, #0x3f
               	mov	x10, #0x3f              // =63
               	sub	x13, x10, x8
               	lsr	x10, x6, #6
               	neg	x10, x10
               	mvn	x11, x10
               	lsr	x15, x12, x8
               	lsl	x4, x12, x13
               	lsr	x21, x20, x8
               	orr	x4, x21, x4, lsl #1
               	and	x4, x4, x11
               	and	x15, x15, x10
               	orr	x15, x4, x15
               	and	x15, x15, #0x1
               	orr	x0, x15, x0, lsl #1
               	cbnz	x14, <addr>
               	cmp	x5, x3
               	cset	x14, lo
               	cmp	x5, x3
               	cset	x15, eq
               	cmp	x0, x2
               	cset	x4, lo
               	and	x15, x15, x4
               	orr	x14, x14, x15
               	eor	x14, x14, #0x1
               	cbz	x14, <addr>
               	cmp	x0, x2
               	cset	x14, lo
               	sub	x0, x0, x2
               	sub	x5, x5, x3
               	sub	x5, x5, x14
               	mov	x14, #0x1               // =1
               	lsl	x15, x14, x8
               	lsr	x13, x14, x13
               	lsl	x8, x7, x8
               	orr	x8, x8, x13, lsr #1
               	and	x13, x15, x11
               	and	x8, x8, x11
               	and	x10, x15, x10
               	orr	x8, x8, x10
               	orr	x9, x9, x13
               	orr	x1, x1, x8
               	b	<addr>
               	stp	x0, x5, [x22]
               	mov	x0, x9
               	ldp	x29, x30, [sp, #0x20]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x30
               	ret

<signed_ok>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x70
               	mov	x4, sp
               	stp	x0, x1, [sp]
               	stp	x2, x3, [sp, #0x10]
               	ldr	x0, [sp]
               	tbz	x1, #0x3f, <addr>
               	cmp	x0, #0x0
               	cset	x2, hi
               	neg	x0, x0
               	neg	x1, x1
               	sub	x1, x1, x2
               	add	x4, sp, #0x40
               	stp	x0, x1, [sp, #0x40]
               	ldp	x2, x3, [sp, #0x10]
               	tbz	x3, #0x3f, <addr>
               	cmp	x2, #0x0
               	cset	x0, hi
               	neg	x2, x2
               	neg	x1, x3
               	sub	x3, x1, x0
               	ldp	x0, x1, [x4]
               	add	x4, sp, #0x20
               	bl	<addr>
               	stp	x0, x1, [sp, #0x30]
               	ldp	x0, x1, [sp]
               	eor	x1, x1, #0x8000000000000000
               	orr	x0, x0, x1
               	cbnz	x0, <addr>
               	ldp	x0, x1, [sp, #0x10]
               	mvn	x0, x0
               	orn	x0, x0, x1
               	cbnz	x0, <addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x70
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldp	x0, x1, [sp]
               	ldp	x2, x3, [sp, #0x10]
               	bl	<addr>
               	ldr	x2, [sp, #0x8]
               	cmp	x2, #0x0
               	cset	x2, lt
               	ldr	x3, [sp, #0x18]
               	cmp	x3, #0x0
               	cset	x3, lt
               	cmp	w2, w3
               	b.eq	<addr>
               	ldp	x2, x3, [sp, #0x30]
               	cmp	x2, #0x0
               	cset	x4, hi
               	neg	x5, x2
               	neg	x2, x3
               	sub	x3, x2, x4
               	add	x2, sp, #0x50
               	stp	x5, x3, [sp, #0x50]
               	ldp	x3, x2, [x2]
               	eor	x0, x0, x3
               	eor	x1, x1, x2
               	orr	x1, x0, x1
               	mov	x0, #0x0                // =0
               	cbnz	x1, <addr>
               	ldp	x0, x1, [sp]
               	ldp	x2, x3, [sp, #0x10]
               	bl	<addr>
               	ldr	x2, [sp, #0x8]
               	tbz	x2, #0x3f, <addr>
               	ldp	x2, x3, [sp, #0x20]
               	cmp	x2, #0x0
               	cset	x4, hi
               	neg	x5, x2
               	neg	x2, x3
               	sub	x3, x2, x4
               	add	x2, sp, #0x60
               	stp	x5, x3, [sp, #0x60]
               	ldp	x3, x2, [x2]
               	eor	x0, x0, x3
               	eor	x1, x1, x2
               	orr	x0, x0, x1
               	cmp	x0, #0x0
               	cset	x0, eq
               	add	sp, sp, #0x70
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x2, sp, #0x20
               	b	<addr>
               	add	x2, sp, #0x30
               	b	<addr>

<main>:
               	stp	x20, x21, [sp, #-0x80]!
               	stp	x22, x23, [sp, #0x10]
               	stp	x24, x25, [sp, #0x20]
               	stp	x26, x27, [sp, #0x30]
               	stp	x29, x30, [sp, #0x70]
               	add	x29, sp, #0x70
               	mov	x3, #0x0                // =0
               	mov	x0, #-0x1               // =-1
               	mov	x2, #0xa                // =10
               	mov	x1, x0
               	bl	<addr>
               	eor	x2, x0, #0x9999999999999999
               	mov	x17, #0x9999            // =39321
               	movk	x17, #0x9999, lsl #16
               	movk	x17, #0x9999, lsl #32
               	movk	x17, #0x1999, lsl #48
               	eor	x0, x1, x17
               	orr	x0, x2, x0
               	cbnz	x0, <addr>
               	mov	x3, #0x0                // =0
               	mov	x0, #-0x1               // =-1
               	mov	x2, #0xa                // =10
               	mov	x1, x0
               	bl	<addr>
               	mov	x17, #0x5               // =5
               	eor	x0, x0, x17
               	orr	x0, x0, x1
               	cbz	x0, <addr>
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp, #0x70]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x80
               	ret
               	mov	x1, #-0x2               // =-2
               	mov	x3, #0x0                // =0
               	mov	x0, #-0x1               // =-1
               	mov	x2, x0
               	bl	<addr>
               	orn	x0, x1, x0
               	cbnz	x0, <addr>
               	mov	x1, #-0x2               // =-2
               	mov	x3, #0x0                // =0
               	mov	x0, #-0x1               // =-1
               	mov	x2, x0
               	bl	<addr>
               	eor	x0, x0, #0xfffffffffffffffe
               	orr	x0, x0, x1
               	cbz	x0, <addr>
               	mov	x0, #0x2                // =2
               	ldp	x29, x30, [sp, #0x70]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x80
               	ret
               	mov	x1, #0x5                // =5
               	mov	x2, #0x0                // =0
               	mov	x0, #0x7                // =7
               	mov	x3, #0x1                // =1
               	bl	<addr>
               	mov	x17, #0x5               // =5
               	eor	x0, x0, x17
               	orr	x0, x0, x1
               	cbnz	x0, <addr>
               	mov	x1, #0x5                // =5
               	mov	x2, #0x0                // =0
               	mov	x0, #0x7                // =7
               	mov	x3, #0x1                // =1
               	bl	<addr>
               	eor	x0, x0, #0x7
               	orr	x0, x0, x1
               	cbz	x0, <addr>
               	mov	x0, #0x3                // =3
               	ldp	x29, x30, [sp, #0x70]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x80
               	ret
               	mov	x0, #-0x1               // =-1
               	mov	x1, x0
               	mov	x3, x0
               	mov	x2, x0
               	bl	<addr>
               	eor	x0, x0, #0x1
               	orr	x0, x0, x1
               	cbnz	x0, <addr>
               	mov	x0, #-0x1               // =-1
               	mov	x1, x0
               	mov	x3, x0
               	mov	x2, x0
               	bl	<addr>
               	orr	x0, x0, x1
               	cbnz	x0, <addr>
               	mov	x0, #-0x2               // =-2
               	mov	x1, #-0x1               // =-1
               	mov	x2, x1
               	mov	x3, x1
               	bl	<addr>
               	orr	x0, x0, x1
               	cbz	x0, <addr>
               	mov	x0, #0x4                // =4
               	ldp	x29, x30, [sp, #0x70]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x80
               	ret
               	mov	x1, #0x123              // =291
               	mov	x3, #0x0                // =0
               	mov	x0, #0x456              // =1110
               	mov	x2, #0x1                // =1
               	bl	<addr>
               	mov	x17, #0x456             // =1110
               	eor	x2, x0, x17
               	mov	x17, #0x123             // =291
               	eor	x0, x1, x17
               	orr	x0, x2, x0
               	cbnz	x0, <addr>
               	mov	x1, #0x123              // =291
               	mov	x3, #0x0                // =0
               	mov	x0, #0x456              // =1110
               	mov	x2, #0x1                // =1
               	bl	<addr>
               	orr	x0, x0, x1
               	cbz	x0, <addr>
               	mov	x0, #0x5                // =5
               	ldp	x29, x30, [sp, #0x70]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x80
               	ret
               	mov	x26, #0x0               // =0
               	add	x27, sp, #0x40
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x20, [x0, x26, lsl #3]
               	sub	x23, x20, #0x1
               	mov	x22, #0x0               // =0
               	mov	x21, #-0x1              // =-1
               	mov	x0, x21
               	mov	x3, x22
               	mov	x2, x20
               	mov	x1, x23
               	add	x4, sp, #0x40
               	bl	<addr>
               	mov	x24, x0
               	mov	x25, x1
               	mov	x0, x21
               	mov	x3, x22
               	mov	x2, x20
               	mov	x1, x23
               	bl	<addr>
               	eor	x2, x0, x24
               	eor	x0, x1, x25
               	orr	x0, x2, x0
               	cbnz	x0, <addr>
               	mov	x0, x21
               	mov	x3, x22
               	mov	x2, x20
               	mov	x1, x23
               	bl	<addr>
               	ldp	x3, x2, [sp, #0x40]
               	eor	x3, x0, x3
               	eor	x0, x1, x2
               	orr	x0, x3, x0
               	cbnz	x0, <addr>
               	sub	x21, x20, #0x1
               	mov	x3, #0x0                // =0
               	str	x3, [sp, #0x58]
               	mov	x0, x3
               	mov	x2, x20
               	mov	x1, x21
               	add	x4, sp, #0x40
               	bl	<addr>
               	ldr	x3, [sp, #0x58]
               	mov	x22, x0
               	mov	x23, x1
               	str	x3, [sp, #0x58]
               	mov	x0, x3
               	mov	x2, x20
               	mov	x1, x21
               	bl	<addr>
               	ldr	x3, [sp, #0x58]
               	eor	x2, x0, x22
               	eor	x0, x1, x23
               	orr	x0, x2, x0
               	cbnz	x0, <addr>
               	mov	x0, x3
               	mov	x2, x20
               	mov	x1, x21
               	bl	<addr>
               	ldp	x3, x2, [sp, #0x40]
               	eor	x3, x0, x3
               	eor	x0, x1, x2
               	orr	x0, x3, x0
               	cbnz	x0, <addr>
               	lsr	x23, x20, #1
               	mov	x22, #0x0               // =0
               	mov	x21, #0x3039            // =12345
               	mov	x0, x21
               	mov	x3, x22
               	mov	x2, x20
               	mov	x1, x23
               	add	x4, sp, #0x40
               	bl	<addr>
               	mov	x24, x0
               	mov	x25, x1
               	mov	x0, x21
               	mov	x3, x22
               	mov	x2, x20
               	mov	x1, x23
               	bl	<addr>
               	eor	x2, x0, x24
               	eor	x0, x1, x25
               	orr	x0, x2, x0
               	cbnz	x0, <addr>
               	mov	x0, x21
               	mov	x3, x22
               	mov	x2, x20
               	mov	x1, x23
               	bl	<addr>
               	ldp	x3, x2, [sp, #0x40]
               	eor	x3, x0, x3
               	eor	x0, x1, x2
               	orr	x0, x3, x0
               	cbnz	x0, <addr>
               	mov	x22, #0x0               // =0
               	mov	x21, #0x1               // =1
               	mov	x0, x21
               	mov	x3, x22
               	mov	x2, x20
               	mov	x1, x20
               	add	x4, sp, #0x40
               	bl	<addr>
               	mov	x23, x0
               	mov	x24, x1
               	mov	x0, x21
               	mov	x3, x22
               	mov	x2, x20
               	mov	x1, x20
               	bl	<addr>
               	eor	x2, x0, x23
               	eor	x0, x1, x24
               	orr	x0, x2, x0
               	cbnz	x0, <addr>
               	mov	x0, x21
               	mov	x3, x22
               	mov	x2, x20
               	mov	x1, x20
               	bl	<addr>
               	ldp	x3, x2, [sp, #0x40]
               	eor	x3, x0, x3
               	eor	x0, x1, x2
               	orr	x0, x3, x0
               	cbnz	x0, <addr>
               	mov	x21, #-0x1              // =-1
               	mov	x22, #0x0               // =0
               	mov	x0, x21
               	mov	x3, x22
               	mov	x2, x20
               	mov	x1, x21
               	add	x4, sp, #0x40
               	bl	<addr>
               	mov	x23, x0
               	mov	x24, x1
               	mov	x0, x21
               	mov	x3, x22
               	mov	x2, x20
               	mov	x1, x21
               	bl	<addr>
               	eor	x2, x0, x23
               	eor	x0, x1, x24
               	orr	x0, x2, x0
               	cbnz	x0, <addr>
               	mov	x0, x21
               	mov	x3, x22
               	mov	x2, x20
               	mov	x1, x21
               	bl	<addr>
               	ldp	x3, x2, [sp, #0x40]
               	eor	x3, x0, x3
               	eor	x0, x1, x2
               	orr	x0, x3, x0
               	cbnz	x0, <addr>
               	mov	x21, #0x3039            // =12345
               	mov	x2, #0x0                // =0
               	str	x2, [sp, #0x58]
               	mov	x0, x21
               	mov	x4, x27
               	mov	x3, x2
               	mov	x1, x2
               	mov	x2, x20
               	bl	<addr>
               	ldr	x2, [sp, #0x58]
               	mov	x22, x0
               	mov	x23, x1
               	str	x2, [sp, #0x58]
               	mov	x0, x21
               	mov	x3, x2
               	mov	x1, x2
               	mov	x2, x20
               	bl	<addr>
               	ldr	x2, [sp, #0x58]
               	eor	x3, x0, x22
               	eor	x0, x1, x23
               	orr	x0, x3, x0
               	cbnz	x0, <addr>
               	mov	x0, x21
               	mov	x3, x2
               	mov	x1, x2
               	mov	x2, x20
               	bl	<addr>
               	ldp	x3, x2, [sp, #0x40]
               	eor	x3, x0, x3
               	eor	x0, x1, x2
               	orr	x0, x3, x0
               	cbnz	x0, <addr>
               	add	x26, x26, #0x1
               	cmp	w26, #0x13
               	b.lt	<addr>
               	mov	x27, #0x0               // =0
               	mov	x7, #0x1                // =1
               	mov	x9, #0x0                // =0
               	add	x6, x27, #0x40
               	and	x1, x6, #0x3f
               	mov	x8, #0x3f               // =63
               	sub	x2, x8, x1
               	lsr	x0, x6, #6
               	neg	x5, x0
               	mvn	x3, x5
               	lsl	x4, x7, x1
               	lsr	x2, x7, x2
               	lsl	x0, x9, x1
               	orr	x0, x0, x2, lsr #1
               	and	x10, x4, x3
               	and	x1, x0, x3
               	and	x0, x4, x5
               	orr	x22, x1, x0
               	mov	x17, #0x5678            // =22136
               	movk	x17, #0x1234, lsl #16
               	movk	x17, #0xdef0, lsl #32
               	movk	x17, #0x9abc, lsl #48
               	orr	x21, x10, x17
               	and	x1, x6, #0x3f
               	sub	x2, x8, x1
               	lsr	x0, x6, #6
               	neg	x5, x0
               	mvn	x3, x5
               	lsl	x4, x7, x1
               	lsr	x2, x7, x2
               	lsl	x0, x9, x1
               	orr	x0, x0, x2, lsr #1
               	and	x2, x4, x3
               	and	x1, x0, x3
               	and	x0, x4, x5
               	orr	x3, x1, x0
               	cmp	x2, #0x1
               	cset	x0, lo
               	sub	x1, x2, #0x1
               	sub	x0, x3, x0
               	orr	x23, x10, x1
               	orr	x24, x22, x0
               	cmp	x21, #0x1
               	cset	x0, lo
               	sub	x3, x21, #0x1
               	sub	x20, x22, x0
               	str	x3, [sp, #0x58]
               	mov	x0, x3
               	mov	x3, x22
               	mov	x2, x21
               	mov	x1, x20
               	add	x4, sp, #0x40
               	bl	<addr>
               	ldr	x3, [sp, #0x58]
               	mov	x25, x0
               	mov	x26, x1
               	str	x3, [sp, #0x58]
               	mov	x0, x3
               	mov	x3, x22
               	mov	x2, x21
               	mov	x1, x20
               	bl	<addr>
               	ldr	x3, [sp, #0x58]
               	eor	x2, x0, x25
               	eor	x0, x1, x26
               	orr	x0, x2, x0
               	cbnz	x0, <addr>
               	mov	x0, x3
               	mov	x3, x22
               	mov	x2, x21
               	mov	x1, x20
               	bl	<addr>
               	ldp	x3, x2, [sp, #0x40]
               	eor	x3, x0, x3
               	eor	x0, x1, x2
               	orr	x0, x3, x0
               	cbnz	x0, <addr>
               	mov	x0, x21
               	mov	x3, x22
               	mov	x2, x21
               	mov	x1, x22
               	add	x4, sp, #0x40
               	bl	<addr>
               	mov	x20, x0
               	mov	x25, x1
               	mov	x0, x21
               	mov	x3, x22
               	mov	x2, x21
               	mov	x1, x22
               	bl	<addr>
               	eor	x2, x0, x20
               	eor	x0, x1, x25
               	orr	x0, x2, x0
               	cbnz	x0, <addr>
               	mov	x0, x21
               	mov	x3, x22
               	mov	x2, x21
               	mov	x1, x22
               	bl	<addr>
               	ldp	x3, x2, [sp, #0x40]
               	eor	x3, x0, x3
               	eor	x0, x1, x2
               	orr	x0, x3, x0
               	cbnz	x0, <addr>
               	mov	x20, #-0x1              // =-1
               	mov	x0, x20
               	mov	x3, x22
               	mov	x2, x21
               	mov	x1, x20
               	add	x4, sp, #0x40
               	bl	<addr>
               	mov	x25, x0
               	mov	x26, x1
               	mov	x0, x20
               	mov	x3, x22
               	mov	x2, x21
               	mov	x1, x20
               	bl	<addr>
               	eor	x2, x0, x25
               	eor	x0, x1, x26
               	orr	x0, x2, x0
               	cbnz	x0, <addr>
               	mov	x0, x20
               	mov	x3, x22
               	mov	x2, x21
               	mov	x1, x20
               	bl	<addr>
               	ldp	x3, x2, [sp, #0x40]
               	eor	x3, x0, x3
               	eor	x0, x1, x2
               	orr	x0, x3, x0
               	cbnz	x0, <addr>
               	mov	x20, #-0x1              // =-1
               	mov	x0, x20
               	mov	x3, x24
               	mov	x2, x23
               	mov	x1, x20
               	add	x4, sp, #0x40
               	bl	<addr>
               	mov	x21, x0
               	mov	x22, x1
               	mov	x0, x20
               	mov	x3, x24
               	mov	x2, x23
               	mov	x1, x20
               	bl	<addr>
               	eor	x2, x0, x21
               	eor	x0, x1, x22
               	orr	x0, x2, x0
               	cbnz	x0, <addr>
               	mov	x0, x20
               	mov	x3, x24
               	mov	x2, x23
               	mov	x1, x20
               	bl	<addr>
               	ldp	x3, x2, [sp, #0x40]
               	eor	x3, x0, x3
               	eor	x0, x1, x2
               	orr	x0, x3, x0
               	cbnz	x0, <addr>
               	mov	x0, #-0x1               // =-1
               	cmp	x0, x23
               	cset	x1, lo
               	sub	x21, x0, x23
               	sub	x0, x0, x24
               	sub	x20, x0, x1
               	mov	x0, x21
               	mov	x3, x24
               	mov	x2, x23
               	mov	x1, x20
               	add	x4, sp, #0x40
               	bl	<addr>
               	mov	x22, x0
               	mov	x25, x1
               	mov	x0, x21
               	mov	x3, x24
               	mov	x2, x23
               	mov	x1, x20
               	bl	<addr>
               	eor	x2, x0, x22
               	eor	x0, x1, x25
               	orr	x0, x2, x0
               	cbnz	x0, <addr>
               	mov	x0, x21
               	mov	x3, x24
               	mov	x2, x23
               	mov	x1, x20
               	bl	<addr>
               	ldp	x3, x2, [sp, #0x40]
               	eor	x3, x0, x3
               	eor	x0, x1, x2
               	orr	x0, x3, x0
               	cbnz	x0, <addr>
               	add	x20, x23, #0x1
               	cmp	x20, x23
               	cset	x0, lo
               	add	x21, x24, x0
               	mov	x0, x20
               	mov	x3, x24
               	mov	x2, x23
               	mov	x1, x21
               	add	x4, sp, #0x40
               	bl	<addr>
               	mov	x22, x0
               	mov	x25, x1
               	mov	x0, x20
               	mov	x3, x24
               	mov	x2, x23
               	mov	x1, x21
               	bl	<addr>
               	eor	x2, x0, x22
               	eor	x0, x1, x25
               	orr	x0, x2, x0
               	cbnz	x0, <addr>
               	mov	x0, x20
               	mov	x3, x24
               	mov	x2, x23
               	mov	x1, x21
               	bl	<addr>
               	ldp	x3, x2, [sp, #0x40]
               	eor	x3, x0, x3
               	eor	x0, x1, x2
               	orr	x0, x3, x0
               	cbnz	x0, <addr>
               	add	x27, x27, #0x1
               	cmp	w27, #0x40
               	b.lt	<addr>
               	mov	x2, #0x0                // =0
               	mov	x0, #-0x1               // =-1
               	mov	x3, #-0x8000000000000000 // =-9223372036854775808
               	mov	x1, x0
               	add	x4, sp, #0x40
               	bl	<addr>
               	mov	x20, x0
               	mov	x21, x1
               	mov	x0, #-0x1               // =-1
               	mov	x2, #0x0                // =0
               	mov	x3, #-0x8000000000000000 // =-9223372036854775808
               	mov	x1, x0
               	bl	<addr>
               	eor	x2, x0, x20
               	eor	x0, x1, x21
               	orr	x0, x2, x0
               	cbnz	x0, <addr>
               	mov	x0, #-0x1               // =-1
               	mov	x2, #0x0                // =0
               	mov	x3, #-0x8000000000000000 // =-9223372036854775808
               	mov	x1, x0
               	bl	<addr>
               	ldp	x3, x2, [sp, #0x40]
               	eor	x3, x0, x3
               	eor	x0, x1, x2
               	orr	x0, x3, x0
               	cbnz	x0, <addr>
               	mov	x0, #-0x1               // =-1
               	mov	x3, #-0x8000000000000000 // =-9223372036854775808
               	mov	x2, #0x1                // =1
               	mov	x1, x0
               	add	x4, sp, #0x40
               	bl	<addr>
               	mov	x20, x0
               	mov	x21, x1
               	mov	x0, #-0x1               // =-1
               	mov	x3, #-0x8000000000000000 // =-9223372036854775808
               	mov	x2, #0x1                // =1
               	mov	x1, x0
               	bl	<addr>
               	eor	x2, x0, x20
               	eor	x0, x1, x21
               	orr	x0, x2, x0
               	cbnz	x0, <addr>
               	mov	x0, #-0x1               // =-1
               	mov	x3, #-0x8000000000000000 // =-9223372036854775808
               	mov	x2, #0x1                // =1
               	mov	x1, x0
               	bl	<addr>
               	ldp	x3, x2, [sp, #0x40]
               	eor	x3, x0, x3
               	eor	x0, x1, x2
               	orr	x0, x3, x0
               	cbz	x0, <addr>
               	mov	x0, #0xb                // =11
               	ldp	x29, x30, [sp, #0x70]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x80
               	ret
               	mov	x2, #0x1                // =1
               	mov	x0, #0x0                // =0
               	mov	x1, #-0x8000000000000000 // =-9223372036854775808
               	mov	x3, x0
               	bl	<addr>
               	eor	x1, x1, #0x8000000000000000
               	orr	x0, x0, x1
               	cbnz	x0, <addr>
               	mov	x2, #0x1                // =1
               	mov	x0, #0x0                // =0
               	mov	x1, #-0x8000000000000000 // =-9223372036854775808
               	mov	x3, x0
               	bl	<addr>
               	orr	x0, x0, x1
               	cbnz	x0, <addr>
               	mov	x0, #0x0                // =0
               	mov	x1, #-0x8000000000000000 // =-9223372036854775808
               	mov	x2, x0
               	mov	x3, x1
               	bl	<addr>
               	eor	x0, x0, #0x1
               	orr	x0, x0, x1
               	cbz	x0, <addr>
               	mov	x0, #0xc                // =12
               	ldp	x29, x30, [sp, #0x70]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x80
               	ret
               	mov	x0, #0x0                // =0
               	mov	x1, #-0x8000000000000000 // =-9223372036854775808
               	mov	x2, #0x2                // =2
               	mov	x3, x0
               	bl	<addr>
               	eor	x1, x1, #0xc000000000000000
               	orr	x0, x0, x1
               	cbnz	x0, <addr>
               	mov	x0, #0x0                // =0
               	mov	x1, #-0x8000000000000000 // =-9223372036854775808
               	mov	x2, #-0x2               // =-2
               	mov	x3, #-0x1               // =-1
               	bl	<addr>
               	eor	x1, x1, #0x4000000000000000
               	orr	x0, x0, x1
               	cbz	x0, <addr>
               	mov	x0, #0xd                // =13
               	ldp	x29, x30, [sp, #0x70]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x80
               	ret
               	mov	x0, #0x0                // =0
               	mov	x1, #-0x8000000000000000 // =-9223372036854775808
               	mov	x3, #0x7fffffffffffffff // =9223372036854775807
               	mov	x2, #-0x1               // =-1
               	bl	<addr>
               	mvn	x2, x0
               	orn	x0, x2, x1
               	cbnz	x0, <addr>
               	mov	x0, #0x0                // =0
               	mov	x1, #-0x8000000000000000 // =-9223372036854775808
               	mov	x3, #0x7fffffffffffffff // =9223372036854775807
               	mov	x2, #-0x1               // =-1
               	bl	<addr>
               	mvn	x2, x0
               	orn	x0, x2, x1
               	cbnz	x0, <addr>
               	mov	x2, #0x0                // =0
               	mov	x1, #0x7fffffffffffffff // =9223372036854775807
               	mov	x0, #-0x1               // =-1
               	mov	x3, #-0x8000000000000000 // =-9223372036854775808
               	bl	<addr>
               	orr	x0, x0, x1
               	cbnz	x0, <addr>
               	mov	x2, #0x0                // =0
               	mov	x1, #0x7fffffffffffffff // =9223372036854775807
               	mov	x0, #-0x1               // =-1
               	mov	x3, #-0x8000000000000000 // =-9223372036854775808
               	bl	<addr>
               	mvn	x2, x0
               	eor	x0, x1, #0x7fffffffffffffff
               	orr	x0, x2, x0
               	cbz	x0, <addr>
               	mov	x0, #0xe                // =14
               	ldp	x29, x30, [sp, #0x70]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x80
               	ret
               	mov	x0, #-0x7               // =-7
               	mov	x1, #-0x1               // =-1
               	mov	x2, #0x2                // =2
               	mov	x3, #0x0                // =0
               	bl	<addr>
               	eor	x2, x0, #0xfffffffffffffffd
               	orn	x0, x2, x1
               	cbnz	x0, <addr>
               	mov	x0, #-0x7               // =-7
               	mov	x1, #-0x1               // =-1
               	mov	x2, #0x2                // =2
               	mov	x3, #0x0                // =0
               	bl	<addr>
               	mvn	x2, x0
               	orn	x0, x2, x1
               	cbnz	x0, <addr>
               	mov	x0, #0x7                // =7
               	mov	x1, #0x0                // =0
               	mov	x2, #-0x2               // =-2
               	mov	x3, #-0x1               // =-1
               	bl	<addr>
               	eor	x2, x0, #0xfffffffffffffffd
               	orn	x0, x2, x1
               	cbnz	x0, <addr>
               	mov	x0, #0x7                // =7
               	mov	x1, #0x0                // =0
               	mov	x2, #-0x2               // =-2
               	mov	x3, #-0x1               // =-1
               	bl	<addr>
               	eor	x0, x0, #0x1
               	orr	x0, x0, x1
               	cbz	x0, <addr>
               	mov	x0, #0xf                // =15
               	ldp	x29, x30, [sp, #0x70]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x80
               	ret
               	mov	x0, #0x0                // =0
               	mov	x1, #-0x8000000000000000 // =-9223372036854775808
               	mov	x2, #0x3                // =3
               	mov	x3, x0
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x0                // =0
               	mov	x1, #-0x8000000000000000 // =-9223372036854775808
               	mov	x2, #-0x3               // =-3
               	mov	x3, #-0x1               // =-1
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #-0x1               // =-1
               	mov	x1, #0x7fffffffffffffff // =9223372036854775807
               	mov	x2, x0
               	mov	x3, x0
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x1                // =1
               	mov	x1, #-0x8000000000000000 // =-9223372036854775808
               	mov	x2, #-0x1               // =-1
               	mov	x3, x2
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x0, #0x10               // =16
               	ldp	x29, x30, [sp, #0x70]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x80
               	ret
               	mov	x0, #0x0                // =0
               	mov	x1, #-0x8000000000000000 // =-9223372036854775808
               	mov	x3, #0x1000000000       // =68719476736
               	mov	x2, x0
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x0                // =0
               	mov	x1, #-0x8000000000000000 // =-9223372036854775808
               	mov	x2, #-0x1               // =-1
               	mov	x3, #-0x2               // =-2
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x0, #0x11               // =17
               	ldp	x29, x30, [sp, #0x70]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x80
               	ret
               	mov	x24, #0x0               // =0
               	add	x25, sp, #0x40
               	adrp	x1, <page>
               	ldr	x0, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x0, x0, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x0, x0, x17
               	eor	x20, x0, x0, lsr #29
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x0, x0, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x0, x0, x17
               	str	x0, [x1, #0x10]
               	eor	x21, x0, x0, lsr #29
               	cbz	x20, <addr>
               	mov	x23, #0x0               // =0
               	cmp	x20, #0xa
               	b.lo	<addr>
               	lsr	x1, x20, #1
               	mov	x0, #0x6667             // =26215
               	movk	x0, #0x6666, lsl #16
               	movk	x0, #0x6666, lsl #32
               	movk	x0, #0x6666, lsl #48
               	umulh	x0, x1, x0
               	lsr	x23, x0, #1
               	mov	x0, #0xa                // =10
               	msub	x0, x23, x0, x20
               	mov	x4, #0xa0000000         // =2684354560
               	lsr	x1, x21, #1
               	lsl	x0, x0, #60
               	orr	x2, x0, x1, lsr #3
               	lsl	x5, x21, #60
               	lsr	x1, x2, #29
               	mov	x0, #0x3334             // =13108
               	movk	x0, #0x3333, lsl #16
               	movk	x0, #0x3333, lsl #32
               	movk	x0, #0x3333, lsl #48
               	umulh	x3, x1, x0
               	msub	x1, x3, x4, x2
               	lsr	x0, x3, #32
               	cbz	x0, <addr>
               	sub	x3, x3, #0x1
               	add	x1, x1, x4
               	lsr	x0, x1, #32
               	cbnz	x0, <addr>
               	lsr	x0, x3, #32
               	cbnz	x0, <addr>
               	lsl	x0, x2, #32
               	orr	x1, x0, x5, lsr #32
               	mov	x0, #-0x6000000000000000 // =-6917529027641081856
               	msub	x2, x3, x0, x1
               	lsr	x1, x2, #29
               	mov	x0, #0x3334             // =13108
               	movk	x0, #0x3333, lsl #16
               	movk	x0, #0x3333, lsl #32
               	movk	x0, #0x3333, lsl #48
               	umulh	x1, x1, x0
               	msub	x2, x1, x4, x2
               	lsr	x0, x1, #32
               	cbz	x0, <addr>
               	sub	x1, x1, #0x1
               	add	x2, x2, x4
               	lsr	x0, x2, #32
               	cbnz	x0, <addr>
               	lsr	x0, x1, #32
               	cbnz	x0, <addr>
               	orr	x22, x1, x3, lsl #32
               	mov	x2, #0xa                // =10
               	mov	x3, #0x0                // =0
               	mov	x0, x21
               	mov	x4, x25
               	mov	x1, x20
               	bl	<addr>
               	eor	x2, x22, x0
               	eor	x0, x23, x1
               	orr	x0, x2, x0
               	cbnz	x0, <addr>
               	cbz	x20, <addr>
               	cmp	x20, #0xa
               	b.lo	<addr>
               	lsr	x1, x20, #1
               	mov	x0, #0x6667             // =26215
               	movk	x0, #0x6666, lsl #16
               	movk	x0, #0x6666, lsl #32
               	movk	x0, #0x6666, lsl #48
               	umulh	x0, x1, x0
               	lsr	x1, x0, #1
               	mov	x0, #0xa                // =10
               	msub	x0, x1, x0, x20
               	mov	x4, #0xa0000000         // =2684354560
               	lsr	x1, x21, #1
               	lsl	x0, x0, #60
               	orr	x2, x0, x1, lsr #3
               	lsl	x5, x21, #60
               	lsr	x1, x2, #29
               	mov	x0, #0x3334             // =13108
               	movk	x0, #0x3333, lsl #16
               	movk	x0, #0x3333, lsl #32
               	movk	x0, #0x3333, lsl #48
               	umulh	x3, x1, x0
               	msub	x1, x3, x4, x2
               	lsr	x0, x3, #32
               	cbz	x0, <addr>
               	sub	x3, x3, #0x1
               	add	x1, x1, x4
               	lsr	x0, x1, #32
               	cbnz	x0, <addr>
               	lsr	x0, x3, #32
               	cbnz	x0, <addr>
               	lsl	x0, x2, #32
               	orr	x1, x0, x5, lsr #32
               	mov	x0, #-0x6000000000000000 // =-6917529027641081856
               	msub	x2, x3, x0, x1
               	lsr	x1, x2, #29
               	mov	x0, #0x3334             // =13108
               	movk	x0, #0x3333, lsl #16
               	movk	x0, #0x3333, lsl #32
               	movk	x0, #0x3333, lsl #48
               	umulh	x1, x1, x0
               	msub	x2, x1, x4, x2
               	lsr	x0, x1, #32
               	cbz	x0, <addr>
               	sub	x1, x1, #0x1
               	add	x2, x2, x4
               	lsr	x0, x2, #32
               	cbnz	x0, <addr>
               	lsr	x0, x1, #32
               	cbnz	x0, <addr>
               	orr	x0, x1, x3, lsl #32
               	mov	x1, #0xa                // =10
               	msub	x2, x0, x1, x21
               	ldp	x0, x1, [sp, #0x40]
               	eor	x0, x2, x0
               	orr	x0, x0, x1
               	cbnz	x0, <addr>
               	mov	x0, #0xca07             // =51719
               	movk	x0, #0x3b9a, lsl #16
               	cbz	x20, <addr>
               	mov	x23, #0x0               // =0
               	cmp	x20, x0
               	b.lo	<addr>
               	mov	x0, #0x8fe5             // =36837
               	movk	x0, #0x12a2, lsl #16
               	movk	x0, #0x5f31, lsl #32
               	movk	x0, #0x8970, lsl #48
               	umulh	x0, x20, x0
               	lsr	x23, x0, #29
               	mov	x0, #0xca07             // =51719
               	movk	x0, #0x3b9a, lsl #16
               	msub	x0, x23, x0, x20
               	mov	x4, #0x281c             // =10268
               	movk	x4, #0xee6b, lsl #16
               	lsr	x1, x21, #1
               	lsl	x0, x0, #34
               	orr	x2, x0, x1, lsr #29
               	lsl	x5, x21, #34
               	lsr	x1, x2, #2
               	mov	x0, #0x47f3             // =18419
               	movk	x0, #0x8951, lsl #16
               	movk	x0, #0x2f98, lsl #32
               	movk	x0, #0x44b8, lsl #48
               	umulh	x0, x1, x0
               	lsr	x3, x0, #28
               	msub	x1, x3, x4, x2
               	lsr	x0, x3, #32
               	cbz	x0, <addr>
               	sub	x3, x3, #0x1
               	add	x1, x1, x4
               	lsr	x0, x1, #32
               	cbnz	x0, <addr>
               	lsr	x0, x3, #32
               	cbnz	x0, <addr>
               	lsl	x0, x2, #32
               	orr	x1, x0, x5, lsr #32
               	mov	x0, #0x281c00000000     // =44100724195328
               	movk	x0, #0xee6b, lsl #48
               	msub	x2, x3, x0, x1
               	lsr	x1, x2, #2
               	mov	x0, #0x47f3             // =18419
               	movk	x0, #0x8951, lsl #16
               	movk	x0, #0x2f98, lsl #32
               	movk	x0, #0x44b8, lsl #48
               	umulh	x0, x1, x0
               	lsr	x1, x0, #28
               	msub	x2, x1, x4, x2
               	lsr	x0, x1, #32
               	cbz	x0, <addr>
               	sub	x1, x1, #0x1
               	add	x2, x2, x4
               	lsr	x0, x2, #32
               	cbnz	x0, <addr>
               	lsr	x0, x1, #32
               	cbnz	x0, <addr>
               	orr	x22, x1, x3, lsl #32
               	mov	x2, #0xca07             // =51719
               	movk	x2, #0x3b9a, lsl #16
               	mov	x3, #0x0                // =0
               	mov	x0, x21
               	mov	x4, x25
               	mov	x1, x20
               	bl	<addr>
               	eor	x2, x22, x0
               	eor	x0, x23, x1
               	orr	x0, x2, x0
               	cbnz	x0, <addr>
               	mov	x6, #0xca07             // =51719
               	movk	x6, #0x3b9a, lsl #16
               	cbz	x20, <addr>
               	cmp	x20, x6
               	b.lo	<addr>
               	mov	x0, #0x8fe5             // =36837
               	movk	x0, #0x12a2, lsl #16
               	movk	x0, #0x5f31, lsl #32
               	movk	x0, #0x8970, lsl #48
               	umulh	x0, x20, x0
               	lsr	x1, x0, #29
               	mov	x0, #0xca07             // =51719
               	movk	x0, #0x3b9a, lsl #16
               	msub	x0, x1, x0, x20
               	mov	x4, #0x281c             // =10268
               	movk	x4, #0xee6b, lsl #16
               	lsr	x1, x21, #1
               	lsl	x0, x0, #34
               	orr	x2, x0, x1, lsr #29
               	lsl	x5, x21, #34
               	lsr	x1, x2, #2
               	mov	x0, #0x47f3             // =18419
               	movk	x0, #0x8951, lsl #16
               	movk	x0, #0x2f98, lsl #32
               	movk	x0, #0x44b8, lsl #48
               	umulh	x0, x1, x0
               	lsr	x3, x0, #28
               	msub	x1, x3, x4, x2
               	lsr	x0, x3, #32
               	cbz	x0, <addr>
               	sub	x3, x3, #0x1
               	add	x1, x1, x4
               	lsr	x0, x1, #32
               	cbnz	x0, <addr>
               	lsr	x0, x3, #32
               	cbnz	x0, <addr>
               	lsl	x0, x2, #32
               	orr	x1, x0, x5, lsr #32
               	mov	x0, #0x281c00000000     // =44100724195328
               	movk	x0, #0xee6b, lsl #48
               	msub	x2, x3, x0, x1
               	lsr	x1, x2, #2
               	mov	x0, #0x47f3             // =18419
               	movk	x0, #0x8951, lsl #16
               	movk	x0, #0x2f98, lsl #32
               	movk	x0, #0x44b8, lsl #48
               	umulh	x0, x1, x0
               	lsr	x1, x0, #28
               	msub	x2, x1, x4, x2
               	lsr	x0, x1, #32
               	cbz	x0, <addr>
               	sub	x1, x1, #0x1
               	add	x2, x2, x4
               	lsr	x0, x2, #32
               	cbnz	x0, <addr>
               	lsr	x0, x1, #32
               	cbnz	x0, <addr>
               	orr	x0, x1, x3, lsl #32
               	msub	x2, x0, x6, x21
               	ldp	x0, x1, [sp, #0x40]
               	eor	x0, x2, x0
               	orr	x0, x0, x1
               	cbnz	x0, <addr>
               	mov	x8, #0x3                // =3
               	mov	x7, #0x5                // =5
               	lsr	x5, x20, #1
               	lsr	x0, x21, #1
               	orr	x0, x0, x20, lsl #63
               	mov	x4, #0xc0000000         // =3221225472
               	lsr	x2, x0, #32
               	mov	w6, w0
               	mov	x0, #0xaaab             // =43691
               	movk	x0, #0xaaaa, lsl #16
               	movk	x0, #0xaaaa, lsl #32
               	movk	x0, #0x2aaa, lsl #48
               	umulh	x0, x5, x0
               	lsr	x3, x0, #29
               	msub	x1, x3, x4, x5
               	lsr	x0, x3, #32
               	cbnz	x0, <addr>
               	orr	x0, x2, x1, lsl #32
               	cmp	x3, x0
               	b.ls	<addr>
               	sub	x3, x3, #0x1
               	add	x1, x1, x4
               	lsr	x0, x1, #32
               	cbz	x0, <addr>
               	orr	x1, x2, x5, lsl #32
               	mov	x0, #-0x3fffffffffffffff // =-4611686018427387903
               	msub	x2, x3, x0, x1
               	lsr	x1, x2, #30
               	mov	x0, #0x5556             // =21846
               	movk	x0, #0x5555, lsl #16
               	movk	x0, #0x5555, lsl #32
               	movk	x0, #0x5555, lsl #48
               	umulh	x0, x1, x0
               	msub	x2, x0, x4, x2
               	lsr	x1, x0, #32
               	cbnz	x1, <addr>
               	orr	x1, x6, x2, lsl #32
               	cmp	x0, x1
               	b.ls	<addr>
               	sub	x0, x0, #0x1
               	add	x2, x2, x4
               	lsr	x1, x2, #32
               	cbz	x1, <addr>
               	orr	x0, x0, x3, lsl #32
               	lsr	x0, x0, #1
               	cmp	x0, #0x0
               	cset	x1, ne
               	sub	x2, x0, x1
               	umulh	x1, x2, x7
               	mul	x0, x2, x7
               	madd	x1, x2, x8, x1
               	cmp	x21, x0
               	cset	x3, lo
               	sub	x4, x21, x0
               	sub	x0, x20, x1
               	sub	x0, x0, x3
               	cmp	x0, #0x3
               	cset	x3, lo
               	cmp	x0, #0x3
               	cset	x1, eq
               	cmp	x4, #0x5
               	cset	x0, lo
               	and	x0, x1, x0
               	orr	x0, x3, x0
               	eor	x0, x0, #0x1
               	add	x22, x2, x0
               	mov	x23, #0x3               // =3
               	mov	x2, #0x5                // =5
               	mov	x0, x21
               	mov	x4, x25
               	mov	x3, x23
               	mov	x1, x20
               	bl	<addr>
               	eor	x0, x22, x0
               	orr	x0, x0, x1
               	cbnz	x0, <addr>
               	mov	x6, #0x5                // =5
               	lsr	x5, x20, #1
               	lsr	x0, x21, #1
               	orr	x0, x0, x20, lsl #63
               	mov	x4, #0xc0000000         // =3221225472
               	lsr	x2, x0, #32
               	mov	w7, w0
               	mov	x0, #0xaaab             // =43691
               	movk	x0, #0xaaaa, lsl #16
               	movk	x0, #0xaaaa, lsl #32
               	movk	x0, #0x2aaa, lsl #48
               	umulh	x0, x5, x0
               	lsr	x3, x0, #29
               	msub	x1, x3, x4, x5
               	lsr	x0, x3, #32
               	cbnz	x0, <addr>
               	orr	x0, x2, x1, lsl #32
               	cmp	x3, x0
               	b.ls	<addr>
               	sub	x3, x3, #0x1
               	add	x1, x1, x4
               	lsr	x0, x1, #32
               	cbz	x0, <addr>
               	orr	x1, x2, x5, lsl #32
               	mov	x0, #-0x3fffffffffffffff // =-4611686018427387903
               	msub	x2, x3, x0, x1
               	lsr	x1, x2, #30
               	mov	x0, #0x5556             // =21846
               	movk	x0, #0x5555, lsl #16
               	movk	x0, #0x5555, lsl #32
               	movk	x0, #0x5555, lsl #48
               	umulh	x0, x1, x0
               	msub	x2, x0, x4, x2
               	lsr	x1, x0, #32
               	cbnz	x1, <addr>
               	orr	x1, x7, x2, lsl #32
               	cmp	x0, x1
               	b.ls	<addr>
               	sub	x0, x0, #0x1
               	add	x2, x2, x4
               	lsr	x1, x2, #32
               	cbz	x1, <addr>
               	orr	x0, x0, x3, lsl #32
               	lsr	x0, x0, #1
               	cmp	x0, #0x0
               	cset	x1, ne
               	sub	x0, x0, x1
               	umulh	x2, x0, x6
               	mul	x1, x0, x6
               	madd	x0, x0, x23, x2
               	cmp	x21, x1
               	cset	x2, lo
               	sub	x4, x21, x1
               	sub	x0, x20, x0
               	sub	x3, x0, x2
               	cmp	x3, #0x3
               	cset	x2, lo
               	cmp	x3, #0x3
               	cset	x1, eq
               	cmp	x4, #0x5
               	cset	x0, lo
               	and	x0, x1, x0
               	orr	x0, x2, x0
               	eor	x0, x0, #0x1
               	neg	x0, x0
               	and	x1, x6, x0
               	and	x0, x23, x0
               	cmp	x4, x1
               	cset	x2, lo
               	sub	x4, x4, x1
               	sub	x0, x3, x0
               	sub	x2, x0, x2
               	ldp	x1, x0, [sp, #0x40]
               	eor	x1, x4, x1
               	eor	x0, x2, x0
               	orr	x0, x1, x0
               	cbnz	x0, <addr>
               	cbz	x20, <addr>
               	cmn	x20, #0x1
               	cset	x1, hs
               	add	x2, x20, x1
               	cmn	x20, #0x1
               	csel	x6, x2, x20, hs
               	csel	x23, x1, xzr, hs
               	mov	x5, #0xffffffff         // =4294967295
               	lsr	x4, x21, #32
               	mov	w7, w21
               	mov	x0, #0x1                // =1
               	movk	x0, #0x8000, lsl #16
               	movk	x0, #0x8000, lsl #48
               	umulh	x0, x6, x0
               	lsr	x3, x0, #31
               	msub	x1, x3, x5, x6
               	lsr	x0, x3, #32
               	cbnz	x0, <addr>
               	mul	x2, x3, x5
               	orr	x0, x4, x1, lsl #32
               	cmp	x2, x0
               	b.ls	<addr>
               	sub	x3, x3, #0x1
               	add	x1, x1, x5
               	lsr	x0, x1, #32
               	cbz	x0, <addr>
               	orr	x0, x4, x6, lsl #32
               	add	x1, x0, x3
               	mov	x0, #0x1                // =1
               	movk	x0, #0x8000, lsl #16
               	movk	x0, #0x8000, lsl #48
               	umulh	x0, x1, x0
               	lsr	x0, x0, #31
               	msub	x2, x0, x5, x1
               	lsr	x1, x0, #32
               	cbnz	x1, <addr>
               	mul	x4, x0, x5
               	orr	x1, x7, x2, lsl #32
               	cmp	x4, x1
               	b.ls	<addr>
               	sub	x0, x0, #0x1
               	add	x2, x2, x5
               	lsr	x1, x2, #32
               	cbz	x1, <addr>
               	orr	x22, x0, x3, lsl #32
               	mov	x2, #-0x1               // =-1
               	mov	x3, #0x0                // =0
               	mov	x0, x21
               	mov	x4, x25
               	mov	x1, x20
               	bl	<addr>
               	eor	x2, x22, x0
               	eor	x0, x23, x1
               	orr	x0, x2, x0
               	cbnz	x0, <addr>
               	cbz	x20, <addr>
               	cmn	x20, #0x1
               	cset	x0, hs
               	add	x1, x20, x0
               	cmn	x20, #0x1
               	csel	x6, x1, x20, hs
               	mov	x5, #0xffffffff         // =4294967295
               	lsr	x4, x21, #32
               	mov	w7, w21
               	mov	x0, #0x1                // =1
               	movk	x0, #0x8000, lsl #16
               	movk	x0, #0x8000, lsl #48
               	umulh	x0, x6, x0
               	lsr	x3, x0, #31
               	msub	x1, x3, x5, x6
               	lsr	x0, x3, #32
               	cbnz	x0, <addr>
               	mul	x2, x3, x5
               	orr	x0, x4, x1, lsl #32
               	cmp	x2, x0
               	b.ls	<addr>
               	sub	x3, x3, #0x1
               	add	x1, x1, x5
               	lsr	x0, x1, #32
               	cbz	x0, <addr>
               	orr	x0, x4, x6, lsl #32
               	add	x1, x0, x3
               	mov	x0, #0x1                // =1
               	movk	x0, #0x8000, lsl #16
               	movk	x0, #0x8000, lsl #48
               	umulh	x0, x1, x0
               	lsr	x0, x0, #31
               	msub	x2, x0, x5, x1
               	lsr	x1, x0, #32
               	cbnz	x1, <addr>
               	mul	x4, x0, x5
               	orr	x1, x7, x2, lsl #32
               	cmp	x4, x1
               	b.ls	<addr>
               	sub	x0, x0, #0x1
               	add	x2, x2, x5
               	lsr	x1, x2, #32
               	cbz	x1, <addr>
               	orr	x0, x0, x3, lsl #32
               	add	x2, x21, x0
               	ldp	x0, x1, [sp, #0x40]
               	eor	x0, x2, x0
               	orr	x0, x0, x1
               	cbz	x0, <addr>
               	b	<addr>
               	cmn	x21, #0x1
               	cset	x0, hs
               	add	x2, x21, x0
               	b	<addr>
               	cmn	x21, #0x1
               	cset	x22, hs
               	mov	x0, #0x0                // =0
               	mov	x23, x0
               	b	<addr>
               	mov	x0, x20
               	b	<addr>
               	mov	x0, #0x8fe5             // =36837
               	movk	x0, #0x12a2, lsl #16
               	movk	x0, #0x5f31, lsl #32
               	movk	x0, #0x8970, lsl #48
               	umulh	x0, x21, x0
               	lsr	x0, x0, #29
               	mov	x1, #0xca07             // =51719
               	movk	x1, #0x3b9a, lsl #16
               	msub	x2, x0, x1, x21
               	b	<addr>
               	mov	x0, x20
               	b	<addr>
               	mov	x0, #0x8fe5             // =36837
               	movk	x0, #0x12a2, lsl #16
               	movk	x0, #0x5f31, lsl #32
               	movk	x0, #0x8970, lsl #48
               	umulh	x0, x21, x0
               	lsr	x22, x0, #29
               	mov	x0, #0x0                // =0
               	mov	x23, x0
               	b	<addr>
               	mov	x0, x20
               	b	<addr>
               	lsr	x1, x21, #1
               	mov	x0, #0x6667             // =26215
               	movk	x0, #0x6666, lsl #16
               	movk	x0, #0x6666, lsl #32
               	movk	x0, #0x6666, lsl #48
               	umulh	x0, x1, x0
               	lsr	x0, x0, #1
               	mov	x1, #0xa                // =10
               	msub	x2, x0, x1, x21
               	b	<addr>
               	mov	x0, x20
               	b	<addr>
               	lsr	x1, x21, #1
               	mov	x0, #0x6667             // =26215
               	movk	x0, #0x6666, lsl #16
               	movk	x0, #0x6666, lsl #32
               	movk	x0, #0x6666, lsl #48
               	umulh	x0, x1, x0
               	lsr	x22, x0, #1
               	mov	x0, #0x0                // =0
               	mov	x23, x0
               	b	<addr>
               	add	x24, x24, #0x1
               	cmp	w24, #0xc8
               	b.lt	<addr>
               	mov	x27, #0x0               // =0
               	adrp	x1, <page>
               	ldr	x0, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x0, x0, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x0, x0, x17
               	eor	x25, x0, x0, lsr #29
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x0, x0, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x0, x0, x17
               	eor	x26, x0, x0, lsr #29
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x0, x0, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x0, x0, x17
               	eor	x7, x0, x0, lsr #29
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x0, x0, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x0, x0, x17
               	eor	x8, x0, x0, lsr #29
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x0, x0, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x0, x0, x17
               	str	x0, [x1, #0x10]
               	eor	x0, x0, x0, lsr #29
               	and	x2, x0, #0x7f
               	and	x1, x0, #0x3f
               	mov	x0, #0x3f               // =63
               	sub	x6, x0, x1
               	lsr	x0, x2, #6
               	neg	x3, x0
               	mvn	x5, x3
               	lsr	x4, x7, x1
               	lsl	x2, x7, x6
               	lsr	x0, x8, x1
               	orr	x0, x0, x2, lsl #1
               	and	x1, x0, x5
               	and	x0, x4, x3
               	orr	x1, x1, x0
               	and	x2, x4, x5
               	orr	x0, x1, x2
               	cmp	x0, #0x0
               	mov	x16, #0x1               // =1
               	csel	x20, x16, x1, eq
               	csel	x21, xzr, x2, eq
               	mov	x0, x26
               	mov	x3, x21
               	mov	x2, x20
               	mov	x1, x25
               	add	x4, sp, #0x40
               	bl	<addr>
               	mov	x22, x0
               	mov	x23, x1
               	mov	x0, x26
               	mov	x3, x21
               	mov	x2, x20
               	mov	x1, x25
               	bl	<addr>
               	eor	x2, x0, x22
               	eor	x0, x1, x23
               	orr	x0, x2, x0
               	cbnz	x0, <addr>
               	mov	x0, x26
               	mov	x3, x21
               	mov	x2, x20
               	mov	x1, x25
               	bl	<addr>
               	ldp	x3, x2, [sp, #0x40]
               	eor	x3, x0, x3
               	eor	x0, x1, x2
               	orr	x0, x3, x0
               	cbnz	x0, <addr>
               	adrp	x1, <page>
               	ldr	x0, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x0, x0, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x0, x0, x17
               	str	x0, [x1, #0x10]
               	eor	x0, x0, x0, lsr #29
               	and	x2, x0, #0x7f
               	and	x1, x0, #0x3f
               	mov	x0, #0x3f               // =63
               	sub	x6, x0, x1
               	lsr	x0, x2, #6
               	neg	x3, x0
               	mvn	x5, x3
               	lsr	x4, x25, x1
               	lsl	x2, x25, x6
               	lsr	x0, x26, x1
               	orr	x0, x0, x2, lsl #1
               	and	x1, x0, x5
               	and	x0, x4, x3
               	orr	x23, x1, x0
               	and	x22, x4, x5
               	mov	x0, x23
               	mov	x3, x21
               	mov	x2, x20
               	mov	x1, x22
               	add	x4, sp, #0x40
               	bl	<addr>
               	mov	x24, x0
               	mov	x16, x1
               	str	x16, [sp, #0x68]
               	mov	x0, x23
               	mov	x3, x21
               	mov	x2, x20
               	mov	x1, x22
               	bl	<addr>
               	eor	x2, x0, x24
               	ldr	x17, [sp, #0x68]
               	eor	x0, x1, x17
               	orr	x0, x2, x0
               	cbnz	x0, <addr>
               	mov	x0, x23
               	mov	x3, x21
               	mov	x2, x20
               	mov	x1, x22
               	bl	<addr>
               	ldp	x3, x2, [sp, #0x40]
               	eor	x3, x0, x3
               	eor	x0, x1, x2
               	orr	x0, x3, x0
               	cbnz	x0, <addr>
               	sub	x3, x20, #0x1
               	adrp	x1, <page>
               	ldr	x0, [x1, #0x10]
               	mov	x17, #0x7f2d            // =32557
               	movk	x17, #0x4c95, lsl #16
               	movk	x17, #0xf42d, lsl #32
               	movk	x17, #0x5851, lsl #48
               	mul	x0, x0, x17
               	mov	x17, #0x814f            // =33103
               	movk	x17, #0xf767, lsl #16
               	movk	x17, #0x7b7e, lsl #32
               	movk	x17, #0x1405, lsl #48
               	add	x0, x0, x17
               	str	x0, [x1, #0x10]
               	eor	x23, x0, x0, lsr #29
               	mov	x24, #0x0               // =0
               	orr	x22, x20, #0x1
               	str	x3, [sp, #0x58]
               	mov	x0, x23
               	mov	x1, x3
               	mov	x2, x22
               	mov	x3, x24
               	add	x4, sp, #0x40
               	bl	<addr>
               	ldr	x3, [sp, #0x58]
               	mov	x16, x0
               	str	x16, [sp, #0x68]
               	mov	x16, x1
               	str	x16, [sp, #0x60]
               	str	x3, [sp, #0x58]
               	mov	x0, x23
               	mov	x1, x3
               	mov	x2, x22
               	mov	x3, x24
               	bl	<addr>
               	ldr	x3, [sp, #0x58]
               	ldr	x17, [sp, #0x68]
               	eor	x2, x0, x17
               	ldr	x17, [sp, #0x60]
               	eor	x0, x1, x17
               	orr	x0, x2, x0
               	cbnz	x0, <addr>
               	mov	x0, x23
               	mov	x1, x3
               	mov	x2, x22
               	mov	x3, x24
               	bl	<addr>
               	ldp	x3, x2, [sp, #0x40]
               	eor	x3, x0, x3
               	eor	x0, x1, x2
               	orr	x0, x3, x0
               	cbnz	x0, <addr>
               	mov	x0, x26
               	mov	x3, x21
               	mov	x2, x20
               	mov	x1, x25
               	bl	<addr>
               	cbz	w0, <addr>
               	lsr	x22, x25, #1
               	lsr	x0, x26, #1
               	orr	x0, x0, x25, lsl #63
               	cmp	x0, #0x0
               	cset	x2, hi
               	neg	x0, x0
               	neg	x1, x22
               	sub	x1, x1, x2
               	mov	x2, x20
               	mov	x3, x21
               	bl	<addr>
               	cbz	w0, <addr>
               	lsr	x0, x26, #1
               	orr	x0, x0, x25, lsl #63
               	lsr	x5, x21, #1
               	lsr	x1, x20, #1
               	orr	x3, x1, x21, lsl #63
               	cmp	x3, #0x0
               	cset	x2, hi
               	neg	x4, x3
               	neg	x1, x5
               	sub	x5, x1, x2
               	cmp	x4, #0x1
               	cset	x1, lo
               	mvn	x2, x3
               	sub	x3, x5, x1
               	mov	x1, x22
               	bl	<addr>
               	cbz	w0, <addr>
               	add	x27, x27, #0x1
               	cmp	w27, #0x3e8
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0x70]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x80
               	ret
               	mov	x0, #0x19               // =25
               	ldp	x29, x30, [sp, #0x70]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x80
               	ret
               	mov	x0, #0x18               // =24
               	ldp	x29, x30, [sp, #0x70]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x80
               	ret
               	mov	x0, #0x17               // =23
               	ldp	x29, x30, [sp, #0x70]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x80
               	ret
               	mov	x0, #0x16               // =22
               	ldp	x29, x30, [sp, #0x70]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x80
               	ret
               	mov	x0, #0x15               // =21
               	ldp	x29, x30, [sp, #0x70]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x80
               	ret
               	mov	x0, #0x14               // =20
               	ldp	x29, x30, [sp, #0x70]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x80
               	ret
               	mov	x0, #0x13               // =19
               	ldp	x29, x30, [sp, #0x70]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x80
               	ret
               	mov	x0, #0x12               // =18
               	ldp	x29, x30, [sp, #0x70]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x80
               	ret
               	mov	x0, #0xa                // =10
               	ldp	x29, x30, [sp, #0x70]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x80
               	ret
               	mov	x0, #0x9                // =9
               	ldp	x29, x30, [sp, #0x70]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x80
               	ret
               	mov	x0, #0x8                // =8
               	ldp	x29, x30, [sp, #0x70]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x80
               	ret
               	mov	x0, #0x7                // =7
               	ldp	x29, x30, [sp, #0x70]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x80
               	ret
               	mov	x0, #0x6                // =6
               	ldp	x29, x30, [sp, #0x70]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x80
               	ret
