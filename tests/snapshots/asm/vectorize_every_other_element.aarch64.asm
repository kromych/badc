
vectorize_every_other_element.aarch64:	file format elf64-littleaarch64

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

<even_f64>:
               	mov	x3, #0x0                // =0
               	cmp	w3, w2
               	b.ge	<addr>
               	lsl	x4, x3, #1
               	ldr	d0, [x1, w4, sxtw #3]
               	str	d0, [x0, x3, lsl #3]
               	add	x3, x3, #0x1
               	cmp	w3, w2
               	b.lt	<addr>
               	ret

<odd_f64>:
               	sxtw	x2, w2
               	sxtw	x3, w3
               	cmp	w2, w3
               	cset	x5, lt
               	sub	x4, x3, x2
               	cmp	x4, #0x4
               	cset	x6, hs
               	and	x5, x5, x6
               	cbz	x5, <addr>
               	and	x4, x4, #0xfffffffffffffffe
               	lsl	x6, x4, #3
               	add	x5, x1, x2, lsl #4
               	add	x7, x5, #0x8
               	add	x8, x0, x2, lsl #3
               	add	x2, x2, x4
               	mov	x4, #0x0                // =0
               	add	x5, x7, x4
               	add	x5, x5, x4
               	ldr	q1, [x5]
               	ldur	q0, [x5, #0x8]
               	ext	v0.16b, v0.16b, v0.16b, #0x8
               	uzp1	v0.2d, v1.2d, v0.2d
               	str	q0, [x8, x4]
               	add	x4, x4, #0x10
               	cmp	x4, x6
               	b.ne	<addr>
               	cmp	w2, w3
               	b.ge	<addr>
               	lsl	x4, x2, #1
               	add	x4, x4, #0x1
               	ldr	d0, [x1, w4, sxtw #3]
               	str	d0, [x0, x2, lsl #3]
               	add	x2, x2, #0x1
               	cmp	w2, w3
               	b.lt	<addr>
               	ret

<both_f64>:
               	mov	x3, #0x0                // =0
               	cmp	x3, x2
               	b.ge	<addr>
               	add	x4, x1, x3, lsl #4
               	ldp	d0, d1, [x4]
               	fmul	d0, d0, d1
               	str	d0, [x0, x3, lsl #3]
               	add	x3, x3, #0x1
               	cmp	x3, x2
               	b.lt	<addr>
               	ret

<mixed_f64>:
               	mov	x3, #0x0                // =0
               	cmp	x3, x2
               	b.ge	<addr>
               	ldr	d0, [x1, x3, lsl #3]
               	lsl	x4, x3, #1
               	ldr	d1, [x1, x4, lsl #3]
               	fadd	d0, d0, d1
               	str	d0, [x0, x3, lsl #3]
               	add	x3, x3, #0x1
               	cmp	x3, x2
               	b.lt	<addr>
               	ret

<one_f64>:
               	lsl	x3, x2, #3
               	add	x0, x0, x3
               	add	x3, x1, x3
               	ldr	d0, [x3]
               	lsl	x2, x2, #1
               	ldr	d1, [x1, x2, lsl #3]
               	fadd	d0, d0, d1
               	str	d0, [x0]
               	ret

<even_f32>:
               	sxtw	x2, w2
               	mov	x3, #0x0                // =0
               	cmp	w2, #0x8
               	b.lt	<addr>
               	and	x4, x2, #0xfffffffffffffffc
               	lsl	x6, x4, #2
               	add	x5, x0, x6
               	add	x7, x1, x6
               	add	x7, x7, x6
               	cmp	x5, x1
               	cset	x5, ls
               	cmp	x7, x0
               	cset	x7, ls
               	orr	x5, x5, x7
               	cbz	x5, <addr>
               	mov	x3, #0x0                // =0
               	add	x5, x1, x3
               	add	x5, x5, x3
               	ldr	q1, [x5]
               	ldur	q0, [x5, #0xc]
               	ext	v0.16b, v0.16b, v0.16b, #0x4
               	uzp1	v0.4s, v1.4s, v0.4s
               	str	q0, [x0, x3]
               	add	x3, x3, #0x10
               	cmp	x3, x6
               	b.ne	<addr>
               	mov	x3, x4
               	cmp	w3, w2
               	b.ge	<addr>
               	lsl	x4, x3, #1
               	ldr	s0, [x1, w4, sxtw #2]
               	str	s0, [x0, x3, lsl #2]
               	add	x3, x3, #0x1
               	cmp	w3, w2
               	b.lt	<addr>
               	ret

<odd_f32>:
               	sxtw	x2, w2
               	sxtw	x3, w3
               	cmp	w2, w3
               	cset	x5, lt
               	sub	x4, x3, x2
               	cmp	x4, #0x8
               	cset	x6, hs
               	and	x5, x5, x6
               	cbz	x5, <addr>
               	and	x4, x4, #0xfffffffffffffffc
               	lsl	x6, x4, #2
               	add	x5, x1, x2, lsl #3
               	add	x7, x5, #0x4
               	add	x8, x0, x2, lsl #2
               	add	x2, x2, x4
               	mov	x4, #0x0                // =0
               	add	x5, x7, x4
               	add	x5, x5, x4
               	ldr	q1, [x5]
               	ldur	q0, [x5, #0xc]
               	ext	v0.16b, v0.16b, v0.16b, #0x4
               	uzp1	v0.4s, v1.4s, v0.4s
               	str	q0, [x8, x4]
               	add	x4, x4, #0x10
               	cmp	x4, x6
               	b.ne	<addr>
               	cmp	w2, w3
               	b.ge	<addr>
               	lsl	x4, x2, #1
               	add	x4, x4, #0x1
               	ldr	s0, [x1, w4, sxtw #2]
               	str	s0, [x0, x2, lsl #2]
               	add	x2, x2, #0x1
               	cmp	w2, w3
               	b.lt	<addr>
               	ret

<both_f32>:
               	mov	x3, #0x0                // =0
               	cmp	x2, #0x8
               	b.lt	<addr>
               	and	x4, x2, #0xfffffffffffffffc
               	lsl	x5, x4, #2
               	add	x7, x1, #0x4
               	add	x6, x0, x5
               	add	x8, x1, x5
               	add	x8, x8, x5
               	cmp	x6, x1
               	cset	x6, ls
               	cmp	x8, x0
               	cset	x8, ls
               	orr	x6, x6, x8
               	add	x8, x0, x5
               	add	x9, x7, x5
               	add	x9, x9, x5
               	cmp	x8, x7
               	cset	x8, ls
               	cmp	x9, x0
               	cset	x9, ls
               	orr	x8, x8, x9
               	and	x6, x6, x8
               	cbz	x6, <addr>
               	mov	x3, #0x0                // =0
               	add	x6, x1, x3
               	add	x6, x6, x3
               	ldr	q1, [x6]
               	ldur	q0, [x6, #0xc]
               	ext	v0.16b, v0.16b, v0.16b, #0x4
               	uzp1	v1.4s, v1.4s, v0.4s
               	add	x6, x7, x3
               	add	x6, x6, x3
               	ldr	q2, [x6]
               	ldur	q0, [x6, #0xc]
               	ext	v0.16b, v0.16b, v0.16b, #0x4
               	uzp1	v0.4s, v2.4s, v0.4s
               	fmul	v0.4s, v1.4s, v0.4s
               	str	q0, [x0, x3]
               	add	x3, x3, #0x10
               	cmp	x3, x5
               	b.ne	<addr>
               	mov	x3, x4
               	cmp	x3, x2
               	b.ge	<addr>
               	add	x4, x1, x3, lsl #3
               	ldp	s0, s1, [x4]
               	fmul	s0, s0, s1
               	str	s0, [x0, x3, lsl #2]
               	add	x3, x3, #0x1
               	cmp	x3, x2
               	b.lt	<addr>
               	ret

<mixed_f32>:
               	mov	x3, #0x0                // =0
               	cmp	x2, #0x8
               	b.lt	<addr>
               	and	x4, x2, #0xfffffffffffffffc
               	lsl	x5, x4, #2
               	add	x6, x0, x5
               	add	x7, x1, x5
               	cmp	x6, x1
               	cset	x6, ls
               	cmp	x7, x0
               	cset	x7, ls
               	orr	x6, x6, x7
               	add	x7, x0, x5
               	add	x8, x1, x5
               	add	x8, x8, x5
               	cmp	x7, x1
               	cset	x7, ls
               	cmp	x8, x0
               	cset	x8, ls
               	orr	x7, x7, x8
               	and	x6, x6, x7
               	cbz	x6, <addr>
               	mov	x3, #0x0                // =0
               	ldr	q1, [x1, x3]
               	add	x6, x1, x3
               	add	x6, x6, x3
               	ldr	q2, [x6]
               	ldur	q0, [x6, #0xc]
               	ext	v0.16b, v0.16b, v0.16b, #0x4
               	uzp1	v0.4s, v2.4s, v0.4s
               	fadd	v0.4s, v1.4s, v0.4s
               	str	q0, [x0, x3]
               	add	x3, x3, #0x10
               	cmp	x3, x5
               	b.ne	<addr>
               	mov	x3, x4
               	cmp	x3, x2
               	b.ge	<addr>
               	ldr	s0, [x1, x3, lsl #2]
               	lsl	x4, x3, #1
               	ldr	s1, [x1, x4, lsl #2]
               	fadd	s0, s0, s1
               	str	s0, [x0, x3, lsl #2]
               	add	x3, x3, #0x1
               	cmp	x3, x2
               	b.lt	<addr>
               	ret

<one_f32>:
               	lsl	x3, x2, #2
               	add	x0, x0, x3
               	add	x3, x1, x3
               	ldr	s0, [x3]
               	lsl	x2, x2, #1
               	ldr	s1, [x1, x2, lsl #2]
               	fadd	s0, s0, s1
               	str	s0, [x0]
               	ret

<even_i64>:
               	mov	x3, #0x0                // =0
               	cmp	w3, w2
               	b.ge	<addr>
               	lsl	x4, x3, #1
               	ldr	x4, [x1, w4, sxtw #3]
               	str	x4, [x0, x3, lsl #3]
               	add	x3, x3, #0x1
               	cmp	w3, w2
               	b.lt	<addr>
               	ret

<odd_i64>:
               	sxtw	x2, w2
               	sxtw	x3, w3
               	cmp	w2, w3
               	cset	x5, lt
               	sub	x4, x3, x2
               	cmp	x4, #0x4
               	cset	x6, hs
               	and	x5, x5, x6
               	cbz	x5, <addr>
               	and	x4, x4, #0xfffffffffffffffe
               	lsl	x6, x4, #3
               	add	x5, x1, x2, lsl #4
               	add	x7, x5, #0x8
               	add	x8, x0, x2, lsl #3
               	add	x2, x2, x4
               	mov	x4, #0x0                // =0
               	add	x5, x7, x4
               	add	x5, x5, x4
               	ldr	q1, [x5]
               	ldur	q0, [x5, #0x8]
               	ext	v0.16b, v0.16b, v0.16b, #0x8
               	uzp1	v0.2d, v1.2d, v0.2d
               	str	q0, [x8, x4]
               	add	x4, x4, #0x10
               	cmp	x4, x6
               	b.ne	<addr>
               	cmp	w2, w3
               	b.ge	<addr>
               	lsl	x4, x2, #1
               	add	x4, x4, #0x1
               	ldr	x4, [x1, w4, sxtw #3]
               	str	x4, [x0, x2, lsl #3]
               	add	x2, x2, #0x1
               	cmp	w2, w3
               	b.lt	<addr>
               	ret

<both_i64>:
               	mov	x3, #0x0                // =0
               	cmp	x3, x2
               	b.ge	<addr>
               	add	x4, x1, x3, lsl #4
               	ldp	x5, x4, [x4]
               	mul	x4, x5, x4
               	str	x4, [x0, x3, lsl #3]
               	add	x3, x3, #0x1
               	cmp	x3, x2
               	b.lt	<addr>
               	ret

<mixed_i64>:
               	mov	x3, #0x0                // =0
               	cmp	x3, x2
               	b.ge	<addr>
               	ldr	x4, [x1, x3, lsl #3]
               	lsl	x5, x3, #1
               	ldr	x5, [x1, x5, lsl #3]
               	add	x4, x4, x5
               	str	x4, [x0, x3, lsl #3]
               	add	x3, x3, #0x1
               	cmp	x3, x2
               	b.lt	<addr>
               	ret

<one_i64>:
               	lsl	x3, x2, #3
               	add	x0, x0, x3
               	add	x3, x1, x3
               	ldr	x3, [x3]
               	lsl	x2, x2, #1
               	ldr	x1, [x1, x2, lsl #3]
               	add	x1, x3, x1
               	str	x1, [x0]
               	ret

<even_i32>:
               	sxtw	x2, w2
               	mov	x3, #0x0                // =0
               	cmp	w2, #0x8
               	b.lt	<addr>
               	and	x4, x2, #0xfffffffffffffffc
               	lsl	x6, x4, #2
               	add	x5, x0, x6
               	add	x7, x1, x6
               	add	x7, x7, x6
               	cmp	x5, x1
               	cset	x5, ls
               	cmp	x7, x0
               	cset	x7, ls
               	orr	x5, x5, x7
               	cbz	x5, <addr>
               	mov	x3, #0x0                // =0
               	add	x5, x1, x3
               	add	x5, x5, x3
               	ldr	q1, [x5]
               	ldur	q0, [x5, #0xc]
               	ext	v0.16b, v0.16b, v0.16b, #0x4
               	uzp1	v0.4s, v1.4s, v0.4s
               	str	q0, [x0, x3]
               	add	x3, x3, #0x10
               	cmp	x3, x6
               	b.ne	<addr>
               	mov	x3, x4
               	cmp	w3, w2
               	b.ge	<addr>
               	lsl	x4, x3, #1
               	ldrsw	x4, [x1, w4, sxtw #2]
               	str	w4, [x0, x3, lsl #2]
               	add	x3, x3, #0x1
               	cmp	w3, w2
               	b.lt	<addr>
               	ret

<odd_i32>:
               	sxtw	x2, w2
               	sxtw	x3, w3
               	cmp	w2, w3
               	cset	x5, lt
               	sub	x4, x3, x2
               	cmp	x4, #0x8
               	cset	x6, hs
               	and	x5, x5, x6
               	cbz	x5, <addr>
               	and	x4, x4, #0xfffffffffffffffc
               	lsl	x6, x4, #2
               	add	x5, x1, x2, lsl #3
               	add	x7, x5, #0x4
               	add	x8, x0, x2, lsl #2
               	add	x2, x2, x4
               	mov	x4, #0x0                // =0
               	add	x5, x7, x4
               	add	x5, x5, x4
               	ldr	q1, [x5]
               	ldur	q0, [x5, #0xc]
               	ext	v0.16b, v0.16b, v0.16b, #0x4
               	uzp1	v0.4s, v1.4s, v0.4s
               	str	q0, [x8, x4]
               	add	x4, x4, #0x10
               	cmp	x4, x6
               	b.ne	<addr>
               	cmp	w2, w3
               	b.ge	<addr>
               	lsl	x4, x2, #1
               	add	x4, x4, #0x1
               	ldrsw	x4, [x1, w4, sxtw #2]
               	str	w4, [x0, x2, lsl #2]
               	add	x2, x2, #0x1
               	cmp	w2, w3
               	b.lt	<addr>
               	ret

<both_i32>:
               	mov	x3, #0x0                // =0
               	cmp	x2, #0x8
               	b.lt	<addr>
               	and	x4, x2, #0xfffffffffffffffc
               	lsl	x5, x4, #2
               	add	x7, x1, #0x4
               	add	x6, x0, x5
               	add	x8, x1, x5
               	add	x8, x8, x5
               	cmp	x6, x1
               	cset	x6, ls
               	cmp	x8, x0
               	cset	x8, ls
               	orr	x6, x6, x8
               	add	x8, x0, x5
               	add	x9, x7, x5
               	add	x9, x9, x5
               	cmp	x8, x7
               	cset	x8, ls
               	cmp	x9, x0
               	cset	x9, ls
               	orr	x8, x8, x9
               	and	x6, x6, x8
               	cbz	x6, <addr>
               	mov	x3, #0x0                // =0
               	add	x6, x1, x3
               	add	x6, x6, x3
               	ldr	q1, [x6]
               	ldur	q0, [x6, #0xc]
               	ext	v0.16b, v0.16b, v0.16b, #0x4
               	uzp1	v1.4s, v1.4s, v0.4s
               	add	x6, x7, x3
               	add	x6, x6, x3
               	ldr	q2, [x6]
               	ldur	q0, [x6, #0xc]
               	ext	v0.16b, v0.16b, v0.16b, #0x4
               	uzp1	v0.4s, v2.4s, v0.4s
               	mul	v0.4s, v1.4s, v0.4s
               	str	q0, [x0, x3]
               	add	x3, x3, #0x10
               	cmp	x3, x5
               	b.ne	<addr>
               	mov	x3, x4
               	cmp	x3, x2
               	b.ge	<addr>
               	add	x4, x1, x3, lsl #3
               	ldpsw	x5, x4, [x4]
               	mul	x4, x5, x4
               	str	w4, [x0, x3, lsl #2]
               	add	x3, x3, #0x1
               	cmp	x3, x2
               	b.lt	<addr>
               	ret

<mixed_i32>:
               	mov	x3, #0x0                // =0
               	cmp	x2, #0x8
               	b.lt	<addr>
               	and	x4, x2, #0xfffffffffffffffc
               	lsl	x5, x4, #2
               	add	x6, x0, x5
               	add	x7, x1, x5
               	cmp	x6, x1
               	cset	x6, ls
               	cmp	x7, x0
               	cset	x7, ls
               	orr	x6, x6, x7
               	add	x7, x0, x5
               	add	x8, x1, x5
               	add	x8, x8, x5
               	cmp	x7, x1
               	cset	x7, ls
               	cmp	x8, x0
               	cset	x8, ls
               	orr	x7, x7, x8
               	and	x6, x6, x7
               	cbz	x6, <addr>
               	mov	x3, #0x0                // =0
               	ldr	q1, [x1, x3]
               	add	x6, x1, x3
               	add	x6, x6, x3
               	ldr	q2, [x6]
               	ldur	q0, [x6, #0xc]
               	ext	v0.16b, v0.16b, v0.16b, #0x4
               	uzp1	v0.4s, v2.4s, v0.4s
               	add	v0.4s, v1.4s, v0.4s
               	str	q0, [x0, x3]
               	add	x3, x3, #0x10
               	cmp	x3, x5
               	b.ne	<addr>
               	mov	x3, x4
               	cmp	x3, x2
               	b.ge	<addr>
               	ldrsw	x4, [x1, x3, lsl #2]
               	lsl	x5, x3, #1
               	ldrsw	x5, [x1, x5, lsl #2]
               	add	x4, x4, x5
               	str	w4, [x0, x3, lsl #2]
               	add	x3, x3, #0x1
               	cmp	x3, x2
               	b.lt	<addr>
               	ret

<one_i32>:
               	lsl	x3, x2, #2
               	add	x0, x0, x3
               	add	x3, x1, x3
               	ldrsw	x3, [x3]
               	lsl	x2, x2, #1
               	ldrsw	x1, [x1, x2, lsl #2]
               	add	x1, x3, x1
               	str	w1, [x0]
               	ret

<even_i16>:
               	sxtw	x2, w2
               	mov	x3, #0x0                // =0
               	cmp	w2, #0x10
               	b.lt	<addr>
               	and	x4, x2, #0xfffffffffffffff8
               	lsl	x6, x4, #1
               	add	x5, x0, x6
               	add	x7, x1, x6
               	add	x7, x7, x6
               	cmp	x5, x1
               	cset	x5, ls
               	cmp	x7, x0
               	cset	x7, ls
               	orr	x5, x5, x7
               	cbz	x5, <addr>
               	mov	x3, #0x0                // =0
               	add	x5, x1, x3
               	add	x5, x5, x3
               	ldr	q1, [x5]
               	ldur	q0, [x5, #0xe]
               	ext	v0.16b, v0.16b, v0.16b, #0x2
               	uzp1	v0.8h, v1.8h, v0.8h
               	str	q0, [x0, x3]
               	add	x3, x3, #0x10
               	cmp	x3, x6
               	b.ne	<addr>
               	mov	x3, x4
               	cmp	w3, w2
               	b.ge	<addr>
               	lsl	x4, x3, #1
               	add	x5, x0, x4
               	ldrsh	x4, [x1, w4, sxtw #1]
               	strh	w4, [x5]
               	add	x3, x3, #0x1
               	cmp	w3, w2
               	b.lt	<addr>
               	ret

<odd_i16>:
               	sxtw	x2, w2
               	sxtw	x3, w3
               	cmp	w2, w3
               	cset	x5, lt
               	sub	x4, x3, x2
               	cmp	x4, #0x10
               	cset	x6, hs
               	and	x5, x5, x6
               	cbz	x5, <addr>
               	and	x4, x4, #0xfffffffffffffff8
               	lsl	x6, x4, #1
               	add	x5, x1, x2, lsl #2
               	add	x7, x5, #0x2
               	add	x8, x0, x2, lsl #1
               	add	x2, x2, x4
               	mov	x4, #0x0                // =0
               	add	x5, x7, x4
               	add	x5, x5, x4
               	ldr	q1, [x5]
               	ldur	q0, [x5, #0xe]
               	ext	v0.16b, v0.16b, v0.16b, #0x2
               	uzp1	v0.8h, v1.8h, v0.8h
               	str	q0, [x8, x4]
               	add	x4, x4, #0x10
               	cmp	x4, x6
               	b.ne	<addr>
               	cmp	w2, w3
               	b.ge	<addr>
               	lsl	x4, x2, #1
               	add	x5, x0, x4
               	add	x4, x4, #0x1
               	ldrsh	x4, [x1, w4, sxtw #1]
               	strh	w4, [x5]
               	add	x2, x2, #0x1
               	cmp	w2, w3
               	b.lt	<addr>
               	ret

<both_i16>:
               	mov	x3, #0x0                // =0
               	cmp	x2, #0x10
               	b.lt	<addr>
               	and	x4, x2, #0xfffffffffffffff8
               	lsl	x5, x4, #1
               	add	x7, x1, #0x2
               	add	x6, x0, x5
               	add	x8, x1, x5
               	add	x8, x8, x5
               	cmp	x6, x1
               	cset	x6, ls
               	cmp	x8, x0
               	cset	x8, ls
               	orr	x6, x6, x8
               	add	x8, x0, x5
               	add	x9, x7, x5
               	add	x9, x9, x5
               	cmp	x8, x7
               	cset	x8, ls
               	cmp	x9, x0
               	cset	x9, ls
               	orr	x8, x8, x9
               	and	x6, x6, x8
               	cbz	x6, <addr>
               	mov	x3, #0x0                // =0
               	add	x6, x1, x3
               	add	x6, x6, x3
               	ldr	q1, [x6]
               	ldur	q0, [x6, #0xe]
               	ext	v0.16b, v0.16b, v0.16b, #0x2
               	uzp1	v1.8h, v1.8h, v0.8h
               	add	x6, x7, x3
               	add	x6, x6, x3
               	ldr	q2, [x6]
               	ldur	q0, [x6, #0xe]
               	ext	v0.16b, v0.16b, v0.16b, #0x2
               	uzp1	v0.8h, v2.8h, v0.8h
               	mul	v0.8h, v1.8h, v0.8h
               	str	q0, [x0, x3]
               	add	x3, x3, #0x10
               	cmp	x3, x5
               	b.ne	<addr>
               	mov	x3, x4
               	cmp	x3, x2
               	b.ge	<addr>
               	add	x4, x1, x3, lsl #2
               	ldrsh	x5, [x4]
               	ldrsh	x4, [x4, #0x2]
               	mul	x4, x5, x4
               	strh	w4, [x0, x3, lsl #1]
               	add	x3, x3, #0x1
               	cmp	x3, x2
               	b.lt	<addr>
               	ret

<mixed_i16>:
               	mov	x3, #0x0                // =0
               	cmp	x2, #0x10
               	b.lt	<addr>
               	and	x4, x2, #0xfffffffffffffff8
               	lsl	x5, x4, #1
               	add	x6, x0, x5
               	add	x7, x1, x5
               	cmp	x6, x1
               	cset	x6, ls
               	cmp	x7, x0
               	cset	x7, ls
               	orr	x6, x6, x7
               	add	x7, x0, x5
               	add	x8, x1, x5
               	add	x8, x8, x5
               	cmp	x7, x1
               	cset	x7, ls
               	cmp	x8, x0
               	cset	x8, ls
               	orr	x7, x7, x8
               	and	x6, x6, x7
               	cbz	x6, <addr>
               	mov	x3, #0x0                // =0
               	ldr	q1, [x1, x3]
               	add	x6, x1, x3
               	add	x6, x6, x3
               	ldr	q2, [x6]
               	ldur	q0, [x6, #0xe]
               	ext	v0.16b, v0.16b, v0.16b, #0x2
               	uzp1	v0.8h, v2.8h, v0.8h
               	add	v0.8h, v1.8h, v0.8h
               	str	q0, [x0, x3]
               	add	x3, x3, #0x10
               	cmp	x3, x5
               	b.ne	<addr>
               	mov	x3, x4
               	cmp	x3, x2
               	b.ge	<addr>
               	lsl	x4, x3, #1
               	add	x5, x0, x4
               	add	x6, x1, x4
               	ldrsh	x6, [x6]
               	ldrsh	x4, [x1, x4, lsl #1]
               	add	x4, x6, x4
               	strh	w4, [x5]
               	add	x3, x3, #0x1
               	cmp	x3, x2
               	b.lt	<addr>
               	ret

<one_i16>:
               	lsl	x2, x2, #1
               	add	x0, x0, x2
               	add	x3, x1, x2
               	ldrsh	x3, [x3]
               	ldrsh	x1, [x1, x2, lsl #1]
               	add	x1, x3, x1
               	strh	w1, [x0]
               	ret

<even_i8>:
               	sxtw	x2, w2
               	mov	x3, #0x0                // =0
               	cmp	w2, #0x20
               	b.lt	<addr>
               	and	x4, x2, #0xfffffffffffffff0
               	add	x5, x0, x4
               	add	x6, x1, x4
               	add	x6, x6, x4
               	cmp	x5, x1
               	cset	x5, ls
               	cmp	x6, x0
               	cset	x6, ls
               	orr	x5, x5, x6
               	cbz	x5, <addr>
               	mov	x3, #0x0                // =0
               	add	x5, x1, x3
               	add	x5, x5, x3
               	ldr	q1, [x5]
               	ldur	q0, [x5, #0xf]
               	ext	v0.16b, v0.16b, v0.16b, #0x1
               	uzp1	v0.16b, v1.16b, v0.16b
               	str	q0, [x0, x3]
               	add	x3, x3, #0x10
               	cmp	x3, x4
               	b.ne	<addr>
               	mov	x3, x4
               	cmp	w3, w2
               	b.ge	<addr>
               	lsl	x4, x3, #1
               	ldrsb	x4, [x1, w4, sxtw]
               	strb	w4, [x0, x3]
               	add	x3, x3, #0x1
               	cmp	w3, w2
               	b.lt	<addr>
               	ret

<odd_i8>:
               	sxtw	x2, w2
               	sxtw	x3, w3
               	cmp	w2, w3
               	cset	x5, lt
               	sub	x4, x3, x2
               	cmp	x4, #0x20
               	cset	x6, hs
               	and	x5, x5, x6
               	cbz	x5, <addr>
               	and	x6, x4, #0xfffffffffffffff0
               	add	x4, x1, x2, lsl #1
               	add	x7, x4, #0x1
               	add	x8, x0, x2
               	add	x2, x2, x6
               	mov	x4, #0x0                // =0
               	add	x5, x7, x4
               	add	x5, x5, x4
               	ldr	q1, [x5]
               	ldur	q0, [x5, #0xf]
               	ext	v0.16b, v0.16b, v0.16b, #0x1
               	uzp1	v0.16b, v1.16b, v0.16b
               	str	q0, [x8, x4]
               	add	x4, x4, #0x10
               	cmp	x4, x6
               	b.ne	<addr>
               	cmp	w2, w3
               	b.ge	<addr>
               	lsl	x4, x2, #1
               	add	x4, x4, #0x1
               	ldrsb	x4, [x1, w4, sxtw]
               	strb	w4, [x0, x2]
               	add	x2, x2, #0x1
               	cmp	w2, w3
               	b.lt	<addr>
               	ret

<both_i8>:
               	mov	x3, #0x0                // =0
               	cmp	x2, #0x20
               	b.lt	<addr>
               	and	x4, x2, #0xfffffffffffffff0
               	add	x6, x1, #0x1
               	add	x5, x0, x4
               	add	x7, x1, x4
               	add	x7, x7, x4
               	cmp	x5, x1
               	cset	x5, ls
               	cmp	x7, x0
               	cset	x7, ls
               	orr	x5, x5, x7
               	add	x7, x0, x4
               	add	x8, x6, x4
               	add	x8, x8, x4
               	cmp	x7, x6
               	cset	x7, ls
               	cmp	x8, x0
               	cset	x8, ls
               	orr	x7, x7, x8
               	and	x5, x5, x7
               	cbz	x5, <addr>
               	mov	x3, #0x0                // =0
               	add	x5, x1, x3
               	add	x5, x5, x3
               	ldr	q1, [x5]
               	ldur	q0, [x5, #0xf]
               	ext	v0.16b, v0.16b, v0.16b, #0x1
               	uzp1	v1.16b, v1.16b, v0.16b
               	add	x5, x6, x3
               	add	x5, x5, x3
               	ldr	q2, [x5]
               	ldur	q0, [x5, #0xf]
               	ext	v0.16b, v0.16b, v0.16b, #0x1
               	uzp1	v0.16b, v2.16b, v0.16b
               	mul	v0.16b, v1.16b, v0.16b
               	str	q0, [x0, x3]
               	add	x3, x3, #0x10
               	cmp	x3, x4
               	b.ne	<addr>
               	mov	x3, x4
               	cmp	x3, x2
               	b.ge	<addr>
               	add	x4, x1, x3, lsl #1
               	ldrsb	x5, [x4]
               	ldrsb	x4, [x4, #0x1]
               	mul	x4, x5, x4
               	strb	w4, [x0, x3]
               	add	x3, x3, #0x1
               	cmp	x3, x2
               	b.lt	<addr>
               	ret

<mixed_i8>:
               	mov	x3, #0x0                // =0
               	cmp	x2, #0x20
               	b.lt	<addr>
               	and	x4, x2, #0xfffffffffffffff0
               	add	x5, x0, x4
               	add	x6, x1, x4
               	cmp	x5, x1
               	cset	x5, ls
               	cmp	x6, x0
               	cset	x6, ls
               	orr	x5, x5, x6
               	add	x6, x0, x4
               	add	x7, x1, x4
               	add	x7, x7, x4
               	cmp	x6, x1
               	cset	x6, ls
               	cmp	x7, x0
               	cset	x7, ls
               	orr	x6, x6, x7
               	and	x5, x5, x6
               	cbz	x5, <addr>
               	mov	x3, #0x0                // =0
               	ldr	q1, [x1, x3]
               	add	x5, x1, x3
               	add	x5, x5, x3
               	ldr	q2, [x5]
               	ldur	q0, [x5, #0xf]
               	ext	v0.16b, v0.16b, v0.16b, #0x1
               	uzp1	v0.16b, v2.16b, v0.16b
               	add	v0.16b, v1.16b, v0.16b
               	str	q0, [x0, x3]
               	add	x3, x3, #0x10
               	cmp	x3, x4
               	b.ne	<addr>
               	mov	x3, x4
               	cmp	x3, x2
               	b.ge	<addr>
               	ldrsb	x4, [x1, x3]
               	lsl	x5, x3, #1
               	ldrsb	x5, [x1, x5]
               	add	x4, x4, x5
               	strb	w4, [x0, x3]
               	add	x3, x3, #0x1
               	cmp	x3, x2
               	b.lt	<addr>
               	ret

<one_i8>:
               	add	x0, x0, x2
               	ldrsb	x3, [x1, x2]
               	lsl	x2, x2, #1
               	ldrsb	x1, [x1, x2]
               	add	x1, x3, x1
               	strb	w1, [x0]
               	ret

<main>:
               	stp	x20, x21, [sp, #-0x80]!
               	stp	x22, x23, [sp, #0x10]
               	stp	x24, x25, [sp, #0x20]
               	stp	x26, x27, [sp, #0x30]
               	str	x28, [sp, #0x40]
               	stp	x29, x30, [sp, #0x70]
               	add	x29, sp, #0x70
               	mov	x0, #0x1e               // =30
               	bl	<addr>
               	adrp	x1, <page>
               	str	x0, [x1, #0x20]
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	add	x1, x0, x0, lsl #1
               	mov	x0, #0x0                // =0
               	mov	x2, #0x3                // =3
               	mov	x3, #0x22               // =34
               	mov	x4, #-0x1               // =-1
               	mov	x5, #0x0                // =0
               	bl	<addr>
               	mov	x20, x0
               	cmn	x20, #0x1
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldr	x1, [x0, #0x20]
               	add	x0, x20, x1, lsl #1
               	mov	x2, #0x0                // =0
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x26, #0x0               // =0
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	add	x1, x0, x0, lsl #1
               	mov	x0, #0x0                // =0
               	mov	x2, #0x3                // =3
               	mov	x3, #0x22               // =34
               	mov	x4, #-0x1               // =-1
               	mov	x5, #0x0                // =0
               	bl	<addr>
               	mov	x20, x0
               	cmn	x20, #0x1
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldr	x1, [x0, #0x20]
               	add	x0, x20, x1, lsl #1
               	mov	x2, #0x0                // =0
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x27, #0x0               // =0
               	sub	x20, x27, #0x230
               	cbnz	x26, <addr>
               	mov	x16, #0x1               // =1
               	str	x16, [sp, #0x58]
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	add	x1, x0, x0, lsl #1
               	mov	x0, #0x0                // =0
               	mov	x2, #0x3                // =3
               	mov	x3, #0x22               // =34
               	mov	x4, #-0x1               // =-1
               	mov	x5, #0x0                // =0
               	bl	<addr>
               	mov	x20, x0
               	cmn	x20, #0x1
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldr	x1, [x0, #0x20]
               	add	x0, x20, x1, lsl #1
               	mov	x2, #0x0                // =0
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x26, #0x0               // =0
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	add	x1, x0, x0, lsl #1
               	mov	x0, #0x0                // =0
               	mov	x2, #0x3                // =3
               	mov	x3, #0x22               // =34
               	mov	x4, #-0x1               // =-1
               	mov	x5, #0x0                // =0
               	bl	<addr>
               	mov	x20, x0
               	cmn	x20, #0x1
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldr	x1, [x0, #0x20]
               	add	x0, x20, x1, lsl #1
               	mov	x2, #0x0                // =0
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x27, #0x0               // =0
               	sub	x20, x27, #0x118
               	cbnz	x26, <addr>
               	mov	x16, #0x1               // =1
               	str	x16, [sp, #0x50]
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	add	x1, x0, x0, lsl #1
               	mov	x0, #0x0                // =0
               	mov	x2, #0x3                // =3
               	mov	x3, #0x22               // =34
               	mov	x4, #-0x1               // =-1
               	mov	x5, #0x0                // =0
               	bl	<addr>
               	mov	x20, x0
               	cmn	x20, #0x1
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldr	x1, [x0, #0x20]
               	add	x0, x20, x1, lsl #1
               	mov	x2, #0x0                // =0
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x26, #0x0               // =0
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	add	x1, x0, x0, lsl #1
               	mov	x0, #0x0                // =0
               	mov	x2, #0x3                // =3
               	mov	x3, #0x22               // =34
               	mov	x4, #-0x1               // =-1
               	mov	x5, #0x0                // =0
               	bl	<addr>
               	mov	x20, x0
               	cmn	x20, #0x1
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldr	x1, [x0, #0x20]
               	add	x0, x20, x1, lsl #1
               	mov	x2, #0x0                // =0
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x27, #0x0               // =0
               	sub	x20, x27, #0x230
               	cbnz	x26, <addr>
               	mov	x16, #0x1               // =1
               	str	x16, [sp, #0x68]
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	add	x1, x0, x0, lsl #1
               	mov	x0, #0x0                // =0
               	mov	x2, #0x3                // =3
               	mov	x3, #0x22               // =34
               	mov	x4, #-0x1               // =-1
               	mov	x5, #0x0                // =0
               	bl	<addr>
               	mov	x20, x0
               	cmn	x20, #0x1
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldr	x1, [x0, #0x20]
               	add	x0, x20, x1, lsl #1
               	mov	x2, #0x0                // =0
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x26, #0x0               // =0
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	add	x1, x0, x0, lsl #1
               	mov	x0, #0x0                // =0
               	mov	x2, #0x3                // =3
               	mov	x3, #0x22               // =34
               	mov	x4, #-0x1               // =-1
               	mov	x5, #0x0                // =0
               	bl	<addr>
               	mov	x20, x0
               	cmn	x20, #0x1
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldr	x1, [x0, #0x20]
               	add	x0, x20, x1, lsl #1
               	mov	x2, #0x0                // =0
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x27, #0x0               // =0
               	sub	x20, x27, #0x118
               	cbnz	x26, <addr>
               	mov	x16, #0x1               // =1
               	str	x16, [sp, #0x60]
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	add	x1, x0, x0, lsl #1
               	mov	x0, #0x0                // =0
               	mov	x2, #0x3                // =3
               	mov	x3, #0x22               // =34
               	mov	x4, #-0x1               // =-1
               	mov	x5, #0x0                // =0
               	bl	<addr>
               	mov	x20, x0
               	cmn	x20, #0x1
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldr	x1, [x0, #0x20]
               	add	x0, x20, x1, lsl #1
               	mov	x2, #0x0                // =0
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x27, #0x0               // =0
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	add	x1, x0, x0, lsl #1
               	mov	x0, #0x0                // =0
               	mov	x2, #0x3                // =3
               	mov	x3, #0x22               // =34
               	mov	x4, #-0x1               // =-1
               	mov	x5, #0x0                // =0
               	bl	<addr>
               	mov	x20, x0
               	cmn	x20, #0x1
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldr	x1, [x0, #0x20]
               	add	x0, x20, x1, lsl #1
               	mov	x2, #0x0                // =0
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x26, #0x0               // =0
               	sub	x20, x26, #0x8c
               	cbnz	x27, <addr>
               	mov	x28, #0x1               // =1
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	add	x1, x0, x0, lsl #1
               	mov	x0, #0x0                // =0
               	mov	x2, #0x3                // =3
               	mov	x3, #0x22               // =34
               	mov	x4, #-0x1               // =-1
               	mov	x5, #0x0                // =0
               	bl	<addr>
               	mov	x20, x0
               	cmn	x20, #0x1
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldr	x1, [x0, #0x20]
               	add	x0, x20, x1, lsl #1
               	mov	x2, #0x0                // =0
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x26, #0x0               // =0
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	add	x1, x0, x0, lsl #1
               	mov	x0, #0x0                // =0
               	mov	x2, #0x3                // =3
               	mov	x3, #0x22               // =34
               	mov	x4, #-0x1               // =-1
               	mov	x5, #0x0                // =0
               	bl	<addr>
               	mov	x20, x0
               	cmn	x20, #0x1
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldr	x1, [x0, #0x20]
               	add	x0, x20, x1, lsl #1
               	mov	x2, #0x0                // =0
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x27, #0x0               // =0
               	sub	x20, x27, #0x46
               	cbnz	x26, <addr>
               	mov	x20, #0x1               // =1
               	ldr	x16, [sp, #0x58]
               	ldr	x17, [sp, #0x50]
               	orr	x0, x16, x17
               	ldr	x17, [sp, #0x68]
               	orr	x0, x0, x17
               	ldr	x17, [sp, #0x60]
               	orr	x0, x0, x17
               	orr	x0, x0, x28
               	orr	x0, x0, x20
               	cbz	x0, <addr>
               	mov	x5, x28
               	mov	x6, x20
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	x1, [sp, #0x58]
               	ldr	x2, [sp, #0x50]
               	ldr	x3, [sp, #0x68]
               	ldr	x4, [sp, #0x60]
               	bl	<addr>
               	ldr	x16, [sp, #0x58]
               	ldr	x17, [sp, #0x50]
               	orr	x0, x16, x17
               	ldr	x17, [sp, #0x68]
               	orr	x0, x0, x17
               	ldr	x17, [sp, #0x60]
               	orr	x0, x0, x17
               	orr	x0, x0, x28
               	orr	x0, x0, x20
               	ldp	x29, x30, [sp, #0x70]
               	ldr	x28, [sp, #0x40]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x80
               	ret
               	mov	x6, #0x7                // =7
               	mov	x5, #0xb                // =11
               	mov	x4, #0xd175             // =53621
               	movk	x4, #0x1745, lsl #16
               	mov	x1, #0x1                // =1
               	sub	x3, x26, x1
               	mul	x2, x1, x6
               	mul	x0, x2, x4
               	lsr	x0, x0, #32
               	msub	x0, x0, x5, x2
               	strb	w0, [x3]
               	add	x1, x1, #0x1
               	cmp	w1, #0x8c
               	b.le	<addr>
               	mov	x22, #0x1               // =1
               	lsl	x0, x22, #1
               	sub	x0, x0, #0x1
               	sub	x21, x26, x0
               	sub	x0, x27, x22
               	mov	x1, x21
               	mov	x2, x22
               	bl	<addr>
               	mov	x0, #0x46               // =70
               	sub	x3, x0, x22
               	mov	x1, #0x0                // =0
               	cmp	w1, w22
               	b.ge	<addr>
               	add	x0, x3, x1
               	ldrsb	x2, [x20, w0, sxtw]
               	lsl	x0, x1, #1
               	ldrsb	x0, [x21, w0, sxtw]
               	cmp	w2, w0
               	b.ne	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, w22
               	b.lt	<addr>
               	sub	x24, x26, x22, lsl #1
               	sub	x25, x27, x22
               	mov	x0, #0x46               // =70
               	sub	x23, x0, x22
               	mov	x21, #0x0               // =0
               	cmp	w21, w22
               	b.ge	<addr>
               	mov	x2, #0x40               // =64
               	mov	x0, #0x0                // =0
               	movi	v1.16b, #0x63
               	str	q1, [x20, x0]
               	add	x0, x0, #0x10
               	cmp	x0, #0x40
               	b.ne	<addr>
               	cmp	w2, #0x46
               	b.ge	<addr>
               	mov	x0, #0x63               // =99
               	strb	w0, [x20, x2]
               	add	x2, x2, #0x1
               	cmp	w2, #0x46
               	b.lt	<addr>
               	mov	x0, x25
               	mov	x3, x22
               	mov	x2, x21
               	mov	x1, x24
               	bl	<addr>
               	mov	x1, #0x0                // =0
               	cmp	w1, w22
               	b.ge	<addr>
               	add	x0, x23, x1
               	ldrsb	x2, [x20, w0, sxtw]
               	cmp	w1, w21
               	b.ge	<addr>
               	mov	x0, #0x63               // =99
               	cmp	w2, w0
               	b.eq	<addr>
               	b	<addr>
               	lsl	x0, x1, #1
               	add	x0, x0, #0x1
               	ldrsb	x0, [x24, w0, sxtw]
               	cmp	w2, w0
               	b.ne	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, w22
               	b.lt	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0x3
               	b.lt	<addr>
               	mov	x0, x20
               	mov	x2, x22
               	mov	x1, x24
               	bl	<addr>
               	mov	x1, #0x0                // =0
               	cmp	w1, w22
               	b.ge	<addr>
               	ldrsb	x3, [x20, x1]
               	lsl	x0, x1, #1
               	sxtw	x0, w0
               	ldrsb	x2, [x24, x0]
               	add	x0, x0, #0x1
               	ldrsb	x0, [x24, w0, sxtw]
               	mul	x0, x2, x0
               	sxtb	x0, w0
               	cmp	w3, w0
               	b.ne	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, w22
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x23, #0xd               // =13
               	mov	x24, #0x3b14            // =15124
               	movk	x24, #0x13b1, lsl #16
               	adrp	x21, <addr>
               	add	x21, x21, <lo12>
               	adrp	x22, <addr>
               	add	x22, x22, <lo12>
               	add	x26, x22, #0x8
               	mov	x27, #0x0               // =0
               	mov	x1, #0x0                // =0
               	add	x2, x1, x1, lsl #2
               	mul	x0, x2, x24
               	lsr	x0, x0, #32
               	msub	x0, x0, x23, x2
               	strb	w0, [x22, x1]
               	strb	w0, [x21, x1]
               	add	x3, x1, #0x1
               	add	x2, x3, x3, lsl #2
               	mul	x0, x2, x24
               	lsr	x0, x0, #32
               	msub	x0, x0, x23, x2
               	strb	w0, [x22, x3]
               	strb	w0, [x21, x3]
               	add	x3, x1, #0x2
               	add	x2, x3, x3, lsl #2
               	mul	x0, x2, x24
               	lsr	x0, x0, #32
               	msub	x0, x0, x23, x2
               	strb	w0, [x22, x3]
               	strb	w0, [x21, x3]
               	add	x3, x1, #0x3
               	add	x2, x3, x3, lsl #2
               	mul	x0, x2, x24
               	lsr	x0, x0, #32
               	msub	x0, x0, x23, x2
               	strb	w0, [x22, x3]
               	strb	w0, [x21, x3]
               	add	x1, x1, #0x4
               	cmp	w1, #0x118
               	b.lt	<addr>
               	add	x0, x21, x27
               	add	x1, x21, #0x8
               	mov	x2, #0x46               // =70
               	bl	<addr>
               	add	x25, x22, x27
               	mov	x20, #0x0               // =0
               	mov	x0, x25
               	mov	x2, x20
               	mov	x1, x26
               	bl	<addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0x46
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	ldrsb	x2, [x21, x0]
               	ldrsb	x1, [x22, x0]
               	cmp	w2, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x118
               	b.lt	<addr>
               	add	x27, x27, #0x1
               	cmp	w27, #0x8c
               	b.le	<addr>
               	mov	x20, #0x0               // =0
               	b	<addr>
               	mov	x20, #0x5               // =5
               	b	<addr>
               	mov	x20, #0x4               // =4
               	b	<addr>
               	mov	x20, #0x3               // =3
               	b	<addr>
               	mov	x20, #0x2               // =2
               	b	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	add	x27, x20, x0, lsl #1
               	b	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	add	x26, x20, x0, lsl #1
               	b	<addr>
               	mov	x5, #0x7                // =7
               	mov	x6, #0xb                // =11
               	mov	x4, #0xd175             // =53621
               	movk	x4, #0x1745, lsl #16
               	mov	x1, #0x1                // =1
               	neg	x3, x1
               	mul	x2, x1, x5
               	mul	x0, x2, x4
               	lsr	x0, x0, #32
               	msub	x0, x0, x6, x2
               	strh	w0, [x27, x3, lsl #1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x8c
               	b.le	<addr>
               	mov	x22, #0x1               // =1
               	lsl	x1, x22, #1
               	sub	x0, x1, #0x1
               	sub	x21, x27, x0, lsl #1
               	sub	x0, x26, x1
               	mov	x1, x21
               	mov	x2, x22
               	bl	<addr>
               	mov	x0, #0x46               // =70
               	sub	x3, x0, x22
               	mov	x1, #0x0                // =0
               	cmp	w1, w22
               	b.ge	<addr>
               	add	x0, x3, x1
               	ldrsh	x2, [x20, w0, sxtw #1]
               	lsl	x0, x1, #1
               	ldrsh	x0, [x21, w0, sxtw #1]
               	cmp	w2, w0
               	b.ne	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, w22
               	b.lt	<addr>
               	lsl	x0, x22, #1
               	sub	x24, x27, x0, lsl #1
               	sub	x25, x26, x22, lsl #1
               	mov	x0, #0x46               // =70
               	sub	x23, x0, x22
               	mov	x21, #0x0               // =0
               	cmp	w21, w22
               	b.ge	<addr>
               	mov	x2, #0x40               // =64
               	mov	x0, #0x0                // =0
               	movi	v1.8h, #0x63
               	str	q1, [x20, x0]
               	add	x0, x0, #0x10
               	cmp	x0, #0x80
               	b.ne	<addr>
               	cmp	w2, #0x46
               	b.ge	<addr>
               	mov	x0, #0x63               // =99
               	strh	w0, [x20, x2, lsl #1]
               	add	x2, x2, #0x1
               	cmp	w2, #0x46
               	b.lt	<addr>
               	mov	x0, x25
               	mov	x3, x22
               	mov	x2, x21
               	mov	x1, x24
               	bl	<addr>
               	mov	x1, #0x0                // =0
               	cmp	w1, w22
               	b.ge	<addr>
               	add	x0, x23, x1
               	ldrsh	x2, [x20, w0, sxtw #1]
               	cmp	w1, w21
               	b.ge	<addr>
               	mov	x0, #0x63               // =99
               	cmp	w2, w0
               	b.eq	<addr>
               	b	<addr>
               	lsl	x0, x1, #1
               	add	x0, x0, #0x1
               	ldrsh	x0, [x24, w0, sxtw #1]
               	cmp	w2, w0
               	b.ne	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, w22
               	b.lt	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0x3
               	b.lt	<addr>
               	mov	x0, x20
               	mov	x2, x22
               	mov	x1, x24
               	bl	<addr>
               	mov	x2, #0x0                // =0
               	cmp	w2, w22
               	b.ge	<addr>
               	lsl	x1, x2, #1
               	add	x0, x26, x1
               	ldursh	x3, [x0, #-0x8c]
               	sxtw	x0, w1
               	ldrsh	x1, [x24, x0, lsl #1]
               	add	x0, x0, #0x1
               	ldrsh	x0, [x24, w0, sxtw #1]
               	mul	x0, x1, x0
               	sxth	x0, w0
               	cmp	w3, w0
               	b.ne	<addr>
               	add	x2, x2, #0x1
               	cmp	w2, w22
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #0xd               // =13
               	mov	x23, #0x3b14            // =15124
               	movk	x23, #0x13b1, lsl #16
               	adrp	x21, <addr>
               	add	x21, x21, <lo12>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	add	x28, x0, #0x10
               	add	x26, x21, #0x10
               	mov	x27, #0x0               // =0
               	mov	x1, #0x0                // =0
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	add	x2, x1, x1, lsl #2
               	mul	x0, x2, x23
               	lsr	x0, x0, #32
               	msub	x0, x0, x22, x2
               	strh	w0, [x21, x1, lsl #1]
               	strh	w0, [x4, x1, lsl #1]
               	add	x3, x1, #0x1
               	add	x2, x3, x3, lsl #2
               	mul	x0, x2, x23
               	lsr	x0, x0, #32
               	msub	x0, x0, x22, x2
               	strh	w0, [x21, x3, lsl #1]
               	strh	w0, [x4, x3, lsl #1]
               	add	x3, x1, #0x2
               	add	x2, x3, x3, lsl #2
               	mul	x0, x2, x23
               	lsr	x0, x0, #32
               	msub	x0, x0, x22, x2
               	strh	w0, [x21, x3, lsl #1]
               	strh	w0, [x4, x3, lsl #1]
               	add	x3, x1, #0x3
               	add	x2, x3, x3, lsl #2
               	mul	x0, x2, x23
               	lsr	x0, x0, #32
               	msub	x0, x0, x22, x2
               	strh	w0, [x21, x3, lsl #1]
               	strh	w0, [x4, x3, lsl #1]
               	add	x1, x1, #0x4
               	cmp	w1, #0x118
               	b.lt	<addr>
               	adrp	x25, <addr>
               	add	x25, x25, <lo12>
               	lsl	x20, x27, #1
               	add	x0, x25, x20
               	mov	x1, x28
               	mov	x2, #0x46               // =70
               	bl	<addr>
               	add	x24, x21, x20
               	mov	x20, #0x0               // =0
               	mov	x0, x24
               	mov	x2, x20
               	mov	x1, x26
               	bl	<addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0x46
               	b.lt	<addr>
               	mov	x1, #0x0                // =0
               	ldrsh	x2, [x25, x1, lsl #1]
               	ldrsh	x0, [x21, x1, lsl #1]
               	cmp	w2, w0
               	b.ne	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, #0x118
               	b.lt	<addr>
               	add	x27, x27, #0x1
               	cmp	w27, #0x8c
               	b.le	<addr>
               	mov	x28, #0x0               // =0
               	b	<addr>
               	mov	x28, #0x5               // =5
               	b	<addr>
               	mov	x28, #0x4               // =4
               	b	<addr>
               	mov	x28, #0x3               // =3
               	b	<addr>
               	mov	x28, #0x2               // =2
               	b	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	add	x26, x20, x0, lsl #1
               	b	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	add	x27, x20, x0, lsl #1
               	b	<addr>
               	mov	x6, #0x7                // =7
               	mov	x5, #0xb                // =11
               	mov	x4, #0xd175             // =53621
               	movk	x4, #0x1745, lsl #16
               	mov	x1, #0x1                // =1
               	neg	x3, x1
               	mul	x2, x1, x6
               	mul	x0, x2, x4
               	lsr	x0, x0, #32
               	msub	x0, x0, x5, x2
               	str	w0, [x26, x3, lsl #2]
               	add	x1, x1, #0x1
               	cmp	w1, #0x8c
               	b.le	<addr>
               	mov	x22, #0x1               // =1
               	lsl	x0, x22, #1
               	sub	x0, x0, #0x1
               	sub	x21, x26, x0, lsl #2
               	sub	x0, x27, x22, lsl #2
               	mov	x1, x21
               	mov	x2, x22
               	bl	<addr>
               	mov	x0, #0x46               // =70
               	sub	x3, x0, x22
               	mov	x1, #0x0                // =0
               	cmp	w1, w22
               	b.ge	<addr>
               	add	x0, x3, x1
               	ldrsw	x2, [x20, w0, sxtw #2]
               	lsl	x0, x1, #1
               	ldrsw	x0, [x21, w0, sxtw #2]
               	cmp	w2, w0
               	b.ne	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, w22
               	b.lt	<addr>
               	lsl	x0, x22, #1
               	sub	x24, x26, x0, lsl #2
               	sub	x25, x27, x22, lsl #2
               	mov	x0, #0x46               // =70
               	sub	x23, x0, x22
               	mov	x21, #0x0               // =0
               	cmp	w21, w22
               	b.ge	<addr>
               	mov	x2, #0x44               // =68
               	mov	x0, #0x0                // =0
               	movi	v1.4s, #0x63
               	str	q1, [x20, x0]
               	add	x0, x0, #0x10
               	cmp	x0, #0x110
               	b.ne	<addr>
               	cmp	w2, #0x46
               	b.ge	<addr>
               	mov	x0, #0x63               // =99
               	str	w0, [x20, x2, lsl #2]
               	add	x2, x2, #0x1
               	cmp	w2, #0x46
               	b.lt	<addr>
               	mov	x0, x25
               	mov	x3, x22
               	mov	x2, x21
               	mov	x1, x24
               	bl	<addr>
               	mov	x1, #0x0                // =0
               	cmp	w1, w22
               	b.ge	<addr>
               	add	x0, x23, x1
               	ldrsw	x2, [x20, w0, sxtw #2]
               	cmp	w1, w21
               	b.ge	<addr>
               	mov	x0, #0x63               // =99
               	cmp	w2, w0
               	b.eq	<addr>
               	b	<addr>
               	lsl	x0, x1, #1
               	add	x0, x0, #0x1
               	ldrsw	x0, [x24, w0, sxtw #2]
               	cmp	w2, w0
               	b.ne	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, w22
               	b.lt	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0x3
               	b.lt	<addr>
               	mov	x0, x20
               	mov	x2, x22
               	mov	x1, x24
               	bl	<addr>
               	mov	x1, #0x0                // =0
               	cmp	w1, w22
               	b.ge	<addr>
               	ldrsw	x3, [x20, x1, lsl #2]
               	lsl	x0, x1, #1
               	sxtw	x0, w0
               	ldrsw	x2, [x24, x0, lsl #2]
               	add	x0, x0, #0x1
               	ldrsw	x0, [x24, w0, sxtw #2]
               	mul	x0, x2, x0
               	cmp	w3, w0
               	b.ne	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, w22
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x22, #0xd               // =13
               	mov	x23, #0x3b14            // =15124
               	movk	x23, #0x13b1, lsl #16
               	adrp	x21, <addr>
               	add	x21, x21, <lo12>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	add	x28, x0, #0x20
               	add	x26, x21, #0x20
               	mov	x27, #0x0               // =0
               	mov	x1, #0x0                // =0
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	add	x2, x1, x1, lsl #2
               	mul	x0, x2, x23
               	lsr	x0, x0, #32
               	msub	x0, x0, x22, x2
               	str	w0, [x21, x1, lsl #2]
               	str	w0, [x4, x1, lsl #2]
               	add	x3, x1, #0x1
               	add	x2, x3, x3, lsl #2
               	mul	x0, x2, x23
               	lsr	x0, x0, #32
               	msub	x0, x0, x22, x2
               	str	w0, [x21, x3, lsl #2]
               	str	w0, [x4, x3, lsl #2]
               	add	x3, x1, #0x2
               	add	x2, x3, x3, lsl #2
               	mul	x0, x2, x23
               	lsr	x0, x0, #32
               	msub	x0, x0, x22, x2
               	str	w0, [x21, x3, lsl #2]
               	str	w0, [x4, x3, lsl #2]
               	add	x3, x1, #0x3
               	add	x2, x3, x3, lsl #2
               	mul	x0, x2, x23
               	lsr	x0, x0, #32
               	msub	x0, x0, x22, x2
               	str	w0, [x21, x3, lsl #2]
               	str	w0, [x4, x3, lsl #2]
               	add	x1, x1, #0x4
               	cmp	w1, #0x118
               	b.lt	<addr>
               	adrp	x25, <addr>
               	add	x25, x25, <lo12>
               	lsl	x20, x27, #2
               	add	x0, x25, x20
               	mov	x1, x28
               	mov	x2, #0x46               // =70
               	bl	<addr>
               	add	x24, x21, x20
               	mov	x20, #0x0               // =0
               	mov	x0, x24
               	mov	x2, x20
               	mov	x1, x26
               	bl	<addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0x46
               	b.lt	<addr>
               	mov	x1, #0x0                // =0
               	ldrsw	x2, [x25, x1, lsl #2]
               	ldrsw	x0, [x21, x1, lsl #2]
               	cmp	w2, w0
               	b.ne	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, #0x118
               	b.lt	<addr>
               	add	x27, x27, #0x1
               	cmp	w27, #0x8c
               	b.le	<addr>
               	mov	x16, #0x0               // =0
               	str	x16, [sp, #0x60]
               	b	<addr>
               	mov	x16, #0x5               // =5
               	str	x16, [sp, #0x60]
               	b	<addr>
               	mov	x16, #0x4               // =4
               	str	x16, [sp, #0x60]
               	b	<addr>
               	mov	x16, #0x3               // =3
               	str	x16, [sp, #0x60]
               	b	<addr>
               	mov	x16, #0x2               // =2
               	str	x16, [sp, #0x60]
               	b	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	add	x27, x20, x0, lsl #1
               	b	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	add	x26, x20, x0, lsl #1
               	b	<addr>
               	mov	x6, #0x7                // =7
               	mov	x5, #0xb                // =11
               	mov	x4, #0xd175             // =53621
               	movk	x4, #0x1745, lsl #16
               	mov	x1, #0x1                // =1
               	neg	x3, x1
               	mul	x2, x1, x6
               	mul	x0, x2, x4
               	lsr	x0, x0, #32
               	msub	x0, x0, x5, x2
               	str	x0, [x26, x3, lsl #3]
               	add	x1, x1, #0x1
               	cmp	w1, #0x8c
               	b.le	<addr>
               	mov	x22, #0x1               // =1
               	lsl	x0, x22, #1
               	sub	x0, x0, #0x1
               	sub	x21, x26, x0, lsl #3
               	sub	x0, x27, x22, lsl #3
               	mov	x1, x21
               	mov	x2, x22
               	bl	<addr>
               	mov	x0, #0x46               // =70
               	sub	x3, x0, x22
               	mov	x1, #0x0                // =0
               	cmp	w1, w22
               	b.ge	<addr>
               	add	x0, x3, x1
               	ldr	x2, [x20, w0, sxtw #3]
               	lsl	x0, x1, #1
               	ldr	x0, [x21, w0, sxtw #3]
               	cmp	x2, x0
               	b.ne	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, w22
               	b.lt	<addr>
               	lsl	x0, x22, #1
               	sub	x24, x26, x0, lsl #3
               	sub	x25, x27, x22, lsl #3
               	mov	x0, #0x46               // =70
               	sub	x23, x0, x22
               	mov	x21, #0x0               // =0
               	cmp	w21, w22
               	b.ge	<addr>
               	mov	x0, #0x0                // =0
               	mov	x16, #0x63              // =99
               	dup	v1.2d, x16
               	str	q1, [x20, x0]
               	add	x0, x0, #0x10
               	cmp	x0, #0x230
               	b.ne	<addr>
               	mov	x0, x25
               	mov	x3, x22
               	mov	x2, x21
               	mov	x1, x24
               	bl	<addr>
               	mov	x1, #0x0                // =0
               	cmp	w1, w22
               	b.ge	<addr>
               	add	x0, x23, x1
               	ldr	x2, [x20, w0, sxtw #3]
               	cmp	w1, w21
               	b.ge	<addr>
               	mov	x0, #0x63               // =99
               	cmp	x2, x0
               	b.eq	<addr>
               	b	<addr>
               	lsl	x0, x1, #1
               	add	x0, x0, #0x1
               	ldr	x0, [x24, w0, sxtw #3]
               	cmp	x2, x0
               	b.ne	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, w22
               	b.lt	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0x3
               	b.lt	<addr>
               	mov	x0, x20
               	mov	x2, x22
               	mov	x1, x24
               	bl	<addr>
               	mov	x1, #0x0                // =0
               	cmp	w1, w22
               	b.ge	<addr>
               	ldr	x3, [x20, x1, lsl #3]
               	lsl	x0, x1, #1
               	sxtw	x0, w0
               	ldr	x2, [x24, x0, lsl #3]
               	add	x0, x0, #0x1
               	ldr	x0, [x24, w0, sxtw #3]
               	mul	x0, x2, x0
               	cmp	x3, x0
               	b.ne	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, w22
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x23, #0xd               // =13
               	mov	x24, #0x3b14            // =15124
               	movk	x24, #0x13b1, lsl #16
               	adrp	x22, <addr>
               	add	x22, x22, <lo12>
               	adrp	x21, <addr>
               	add	x21, x21, <lo12>
               	add	x28, x22, #0x40
               	add	x26, x21, #0x40
               	mov	x27, #0x0               // =0
               	mov	x1, #0x0                // =0
               	add	x2, x1, x1, lsl #2
               	mul	x0, x2, x24
               	lsr	x0, x0, #32
               	msub	x0, x0, x23, x2
               	str	x0, [x21, x1, lsl #3]
               	str	x0, [x22, x1, lsl #3]
               	add	x3, x1, #0x1
               	add	x2, x3, x3, lsl #2
               	mul	x0, x2, x24
               	lsr	x0, x0, #32
               	msub	x0, x0, x23, x2
               	str	x0, [x21, x3, lsl #3]
               	str	x0, [x22, x3, lsl #3]
               	add	x3, x1, #0x2
               	add	x2, x3, x3, lsl #2
               	mul	x0, x2, x24
               	lsr	x0, x0, #32
               	msub	x0, x0, x23, x2
               	str	x0, [x21, x3, lsl #3]
               	str	x0, [x22, x3, lsl #3]
               	add	x3, x1, #0x3
               	add	x2, x3, x3, lsl #2
               	mul	x0, x2, x24
               	lsr	x0, x0, #32
               	msub	x0, x0, x23, x2
               	str	x0, [x21, x3, lsl #3]
               	str	x0, [x22, x3, lsl #3]
               	add	x1, x1, #0x4
               	cmp	w1, #0x118
               	b.lt	<addr>
               	lsl	x20, x27, #3
               	add	x0, x22, x20
               	mov	x1, x28
               	mov	x2, #0x46               // =70
               	bl	<addr>
               	add	x25, x21, x20
               	mov	x20, #0x0               // =0
               	mov	x0, x25
               	mov	x2, x20
               	mov	x1, x26
               	bl	<addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0x46
               	b.lt	<addr>
               	mov	x1, #0x0                // =0
               	ldr	x2, [x22, x1, lsl #3]
               	ldr	x0, [x21, x1, lsl #3]
               	cmp	x2, x0
               	b.ne	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, #0x118
               	b.lt	<addr>
               	add	x27, x27, #0x1
               	cmp	w27, #0x8c
               	b.le	<addr>
               	mov	x16, #0x0               // =0
               	str	x16, [sp, #0x68]
               	b	<addr>
               	mov	x16, #0x5               // =5
               	str	x16, [sp, #0x68]
               	b	<addr>
               	mov	x16, #0x4               // =4
               	str	x16, [sp, #0x68]
               	b	<addr>
               	mov	x16, #0x3               // =3
               	str	x16, [sp, #0x68]
               	b	<addr>
               	mov	x16, #0x2               // =2
               	str	x16, [sp, #0x68]
               	b	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	add	x27, x20, x0, lsl #1
               	b	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	add	x26, x20, x0, lsl #1
               	b	<addr>
               	mov	x5, #0x7                // =7
               	mov	x6, #0xb                // =11
               	mov	x4, #0xd175             // =53621
               	movk	x4, #0x1745, lsl #16
               	mov	x1, #0x1                // =1
               	neg	x3, x1
               	mul	x2, x1, x5
               	mul	x0, x2, x4
               	lsr	x0, x0, #32
               	msub	x0, x0, x6, x2
               	scvtf	s0, x0
               	str	s0, [x26, x3, lsl #2]
               	add	x1, x1, #0x1
               	cmp	w1, #0x8c
               	b.le	<addr>
               	mov	x22, #0x1               // =1
               	lsl	x0, x22, #1
               	sub	x0, x0, #0x1
               	sub	x21, x26, x0, lsl #2
               	sub	x0, x27, x22, lsl #2
               	mov	x1, x21
               	mov	x2, x22
               	bl	<addr>
               	mov	x0, #0x46               // =70
               	sub	x2, x0, x22
               	mov	x1, #0x0                // =0
               	cmp	w1, w22
               	b.ge	<addr>
               	add	x0, x2, x1
               	ldr	s1, [x20, w0, sxtw #2]
               	lsl	x0, x1, #1
               	ldr	s0, [x21, w0, sxtw #2]
               	fcmp	s1, s0
               	b.ne	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, w22
               	b.lt	<addr>
               	lsl	x0, x22, #1
               	sub	x24, x26, x0, lsl #2
               	sub	x25, x27, x22, lsl #2
               	mov	x0, #0x46               // =70
               	sub	x23, x0, x22
               	mov	x21, #0x0               // =0
               	cmp	w21, w22
               	b.ge	<addr>
               	mov	x2, #0x44               // =68
               	mov	x0, #0x0                // =0
               	mov	x16, #0x42c60000        // =1120272384
               	fmov	s0, w16
               	dup	v1.4s, v0.s[0]
               	str	q1, [x20, x0]
               	add	x0, x0, #0x10
               	cmp	x0, #0x110
               	b.ne	<addr>
               	cmp	w2, #0x46
               	b.ge	<addr>
               	mov	x0, #0x42c60000         // =1120272384
               	fmov	d16, x0
               	str	s16, [x20, x2, lsl #2]
               	add	x2, x2, #0x1
               	cmp	w2, #0x46
               	b.lt	<addr>
               	mov	x0, x25
               	mov	x3, x22
               	mov	x2, x21
               	mov	x1, x24
               	bl	<addr>
               	mov	x1, #0x0                // =0
               	cmp	w1, w22
               	b.ge	<addr>
               	add	x0, x23, x1
               	ldr	s1, [x20, w0, sxtw #2]
               	cmp	w1, w21
               	b.ge	<addr>
               	mov	x17, #0x42c60000        // =1120272384
               	fmov	s0, w17
               	fcmp	s1, s0
               	b.eq	<addr>
               	b	<addr>
               	lsl	x0, x1, #1
               	add	x0, x0, #0x1
               	ldr	s0, [x24, w0, sxtw #2]
               	fcmp	s1, s0
               	b.ne	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, w22
               	b.lt	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0x3
               	b.lt	<addr>
               	mov	x0, x20
               	mov	x2, x22
               	mov	x1, x24
               	bl	<addr>
               	mov	x1, #0x0                // =0
               	cmp	w1, w22
               	b.ge	<addr>
               	ldr	s2, [x20, x1, lsl #2]
               	lsl	x0, x1, #1
               	sxtw	x0, w0
               	ldr	s1, [x24, x0, lsl #2]
               	add	x0, x0, #0x1
               	ldr	s0, [x24, w0, sxtw #2]
               	fmul	s0, s1, s0
               	fcmp	s2, s0
               	b.ne	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, w22
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x23, #0xd               // =13
               	mov	x24, #0x3b14            // =15124
               	movk	x24, #0x13b1, lsl #16
               	adrp	x22, <addr>
               	add	x22, x22, <lo12>
               	adrp	x21, <addr>
               	add	x21, x21, <lo12>
               	add	x28, x22, #0x20
               	add	x26, x21, #0x20
               	mov	x27, #0x0               // =0
               	mov	x1, #0x0                // =0
               	add	x2, x1, x1, lsl #2
               	mul	x0, x2, x24
               	lsr	x0, x0, #32
               	msub	x0, x0, x23, x2
               	scvtf	s0, x0
               	str	s0, [x21, x1, lsl #2]
               	str	s0, [x22, x1, lsl #2]
               	add	x3, x1, #0x1
               	add	x2, x3, x3, lsl #2
               	mul	x0, x2, x24
               	lsr	x0, x0, #32
               	msub	x0, x0, x23, x2
               	scvtf	s0, x0
               	str	s0, [x21, x3, lsl #2]
               	str	s0, [x22, x3, lsl #2]
               	add	x3, x1, #0x2
               	add	x2, x3, x3, lsl #2
               	mul	x0, x2, x24
               	lsr	x0, x0, #32
               	msub	x0, x0, x23, x2
               	scvtf	s0, x0
               	str	s0, [x21, x3, lsl #2]
               	str	s0, [x22, x3, lsl #2]
               	add	x3, x1, #0x3
               	add	x2, x3, x3, lsl #2
               	mul	x0, x2, x24
               	lsr	x0, x0, #32
               	msub	x0, x0, x23, x2
               	scvtf	s0, x0
               	str	s0, [x21, x3, lsl #2]
               	str	s0, [x22, x3, lsl #2]
               	add	x1, x1, #0x4
               	cmp	w1, #0x118
               	b.lt	<addr>
               	lsl	x20, x27, #2
               	add	x0, x22, x20
               	mov	x1, x28
               	mov	x2, #0x46               // =70
               	bl	<addr>
               	add	x25, x21, x20
               	mov	x20, #0x0               // =0
               	mov	x0, x25
               	mov	x2, x20
               	mov	x1, x26
               	bl	<addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0x46
               	b.lt	<addr>
               	mov	x1, #0x0                // =0
               	ldr	s1, [x22, x1, lsl #2]
               	ldr	s0, [x21, x1, lsl #2]
               	fcmp	s1, s0
               	b.ne	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, #0x118
               	b.lt	<addr>
               	add	x27, x27, #0x1
               	cmp	w27, #0x8c
               	b.le	<addr>
               	mov	x16, #0x0               // =0
               	str	x16, [sp, #0x50]
               	b	<addr>
               	mov	x16, #0x5               // =5
               	str	x16, [sp, #0x50]
               	b	<addr>
               	mov	x16, #0x4               // =4
               	str	x16, [sp, #0x50]
               	b	<addr>
               	mov	x16, #0x3               // =3
               	str	x16, [sp, #0x50]
               	b	<addr>
               	mov	x16, #0x2               // =2
               	str	x16, [sp, #0x50]
               	b	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	add	x27, x20, x0, lsl #1
               	b	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	add	x26, x20, x0, lsl #1
               	b	<addr>
               	mov	x5, #0x7                // =7
               	mov	x6, #0xb                // =11
               	mov	x4, #0xd175             // =53621
               	movk	x4, #0x1745, lsl #16
               	mov	x1, #0x1                // =1
               	neg	x3, x1
               	mul	x2, x1, x5
               	mul	x0, x2, x4
               	lsr	x0, x0, #32
               	msub	x0, x0, x6, x2
               	scvtf	d0, x0
               	str	d0, [x26, x3, lsl #3]
               	add	x1, x1, #0x1
               	cmp	w1, #0x8c
               	b.le	<addr>
               	mov	x22, #0x1               // =1
               	lsl	x0, x22, #1
               	sub	x0, x0, #0x1
               	sub	x21, x26, x0, lsl #3
               	sub	x0, x27, x22, lsl #3
               	mov	x1, x21
               	mov	x2, x22
               	bl	<addr>
               	mov	x0, #0x46               // =70
               	sub	x2, x0, x22
               	mov	x1, #0x0                // =0
               	cmp	w1, w22
               	b.ge	<addr>
               	add	x0, x2, x1
               	ldr	d1, [x20, w0, sxtw #3]
               	lsl	x0, x1, #1
               	ldr	d0, [x21, w0, sxtw #3]
               	fcmp	d1, d0
               	b.ne	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, w22
               	b.lt	<addr>
               	lsl	x0, x22, #1
               	sub	x24, x26, x0, lsl #3
               	sub	x25, x27, x22, lsl #3
               	mov	x0, #0x46               // =70
               	sub	x23, x0, x22
               	mov	x21, #0x0               // =0
               	cmp	w21, w22
               	b.ge	<addr>
               	mov	x0, #0x0                // =0
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x18]
               	dup	v1.2d, v0.d[0]
               	str	q1, [x20, x0]
               	add	x0, x0, #0x10
               	cmp	x0, #0x230
               	b.ne	<addr>
               	mov	x0, x25
               	mov	x3, x22
               	mov	x2, x21
               	mov	x1, x24
               	bl	<addr>
               	mov	x1, #0x0                // =0
               	cmp	w1, w22
               	b.ge	<addr>
               	add	x0, x23, x1
               	ldr	d1, [x20, w0, sxtw #3]
               	cmp	w1, w21
               	b.ge	<addr>
               	adrp	x17, <page>
               	ldr	d0, [x17, #0x18]
               	fcmp	d1, d0
               	b.eq	<addr>
               	b	<addr>
               	lsl	x0, x1, #1
               	add	x0, x0, #0x1
               	ldr	d0, [x24, w0, sxtw #3]
               	fcmp	d1, d0
               	b.ne	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, w22
               	b.lt	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0x3
               	b.lt	<addr>
               	mov	x0, x20
               	mov	x2, x22
               	mov	x1, x24
               	bl	<addr>
               	mov	x1, #0x0                // =0
               	cmp	w1, w22
               	b.ge	<addr>
               	ldr	d2, [x20, x1, lsl #3]
               	lsl	x0, x1, #1
               	sxtw	x0, w0
               	ldr	d1, [x24, x0, lsl #3]
               	add	x0, x0, #0x1
               	ldr	d0, [x24, w0, sxtw #3]
               	fmul	d0, d1, d0
               	fcmp	d2, d0
               	b.ne	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, w22
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x46
               	b.le	<addr>
               	mov	x23, #0xd               // =13
               	mov	x24, #0x3b14            // =15124
               	movk	x24, #0x13b1, lsl #16
               	adrp	x22, <page>
               	add	x22, x22, <lo12>
               	adrp	x21, <page>
               	add	x21, x21, <lo12>
               	add	x28, x22, #0x40
               	add	x26, x21, #0x40
               	mov	x27, #0x0               // =0
               	mov	x1, #0x0                // =0
               	add	x2, x1, x1, lsl #2
               	mul	x0, x2, x24
               	lsr	x0, x0, #32
               	msub	x0, x0, x23, x2
               	scvtf	d0, x0
               	str	d0, [x21, x1, lsl #3]
               	str	d0, [x22, x1, lsl #3]
               	add	x3, x1, #0x1
               	add	x2, x3, x3, lsl #2
               	mul	x0, x2, x24
               	lsr	x0, x0, #32
               	msub	x0, x0, x23, x2
               	scvtf	d0, x0
               	str	d0, [x21, x3, lsl #3]
               	str	d0, [x22, x3, lsl #3]
               	add	x3, x1, #0x2
               	add	x2, x3, x3, lsl #2
               	mul	x0, x2, x24
               	lsr	x0, x0, #32
               	msub	x0, x0, x23, x2
               	scvtf	d0, x0
               	str	d0, [x21, x3, lsl #3]
               	str	d0, [x22, x3, lsl #3]
               	add	x3, x1, #0x3
               	add	x2, x3, x3, lsl #2
               	mul	x0, x2, x24
               	lsr	x0, x0, #32
               	msub	x0, x0, x23, x2
               	scvtf	d0, x0
               	str	d0, [x21, x3, lsl #3]
               	str	d0, [x22, x3, lsl #3]
               	add	x1, x1, #0x4
               	cmp	w1, #0x118
               	b.lt	<addr>
               	lsl	x20, x27, #3
               	add	x0, x22, x20
               	mov	x1, x28
               	mov	x2, #0x46               // =70
               	bl	<addr>
               	add	x25, x21, x20
               	mov	x20, #0x0               // =0
               	mov	x0, x25
               	mov	x2, x20
               	mov	x1, x26
               	bl	<addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0x46
               	b.lt	<addr>
               	mov	x1, #0x0                // =0
               	ldr	d1, [x22, x1, lsl #3]
               	ldr	d0, [x21, x1, lsl #3]
               	fcmp	d1, d0
               	b.ne	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, #0x118
               	b.lt	<addr>
               	add	x27, x27, #0x1
               	cmp	w27, #0x8c
               	b.le	<addr>
               	mov	x16, #0x0               // =0
               	str	x16, [sp, #0x58]
               	b	<addr>
               	mov	x16, #0x5               // =5
               	str	x16, [sp, #0x58]
               	b	<addr>
               	mov	x16, #0x4               // =4
               	str	x16, [sp, #0x58]
               	b	<addr>
               	mov	x16, #0x3               // =3
               	str	x16, [sp, #0x58]
               	b	<addr>
               	mov	x16, #0x2               // =2
               	str	x16, [sp, #0x58]
               	b	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	add	x27, x20, x0, lsl #1
               	b	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	add	x26, x20, x0, lsl #1
               	b	<addr>
