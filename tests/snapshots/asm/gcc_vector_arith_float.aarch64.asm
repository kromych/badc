
gcc_vector_arith_float.aarch64:	file format elf64-littleaarch64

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
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0xa0
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	q0, [x0]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	q1, [x0]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	q2, [x0]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	q3, [x0]
               	mov	x0, sp
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x0, sp, #0x20
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	fadd	v4.4s, v0.4s, v1.4s
               	str	q4, [sp, #0x40]
               	fmov	s4, s0
               	fmov	s5, s1
               	fadd	s4, s4, s5
               	str	s4, [sp, #0x90]
               	mov	s4, v0.s[1]
               	mov	s5, v1.s[1]
               	fadd	s4, s4, s5
               	str	s4, [sp, #0x94]
               	mov	s4, v0.s[2]
               	mov	s5, v1.s[2]
               	fadd	s4, s4, s5
               	str	s4, [sp, #0x98]
               	mov	s4, v0.s[3]
               	mov	s5, v1.s[3]
               	fadd	s4, s4, s5
               	str	s4, [sp, #0x9c]
               	ldrb	w0, [sp, #0x40]
               	ldrb	w1, [sp, #0x90]
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0xa0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w0, [sp, #0x41]
               	ldrb	w1, [sp, #0x91]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x42]
               	ldrb	w1, [sp, #0x92]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x43]
               	ldrb	w1, [sp, #0x93]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x44]
               	ldrb	w1, [sp, #0x94]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x45]
               	ldrb	w1, [sp, #0x95]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x46]
               	ldrb	w1, [sp, #0x96]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x47]
               	ldrb	w1, [sp, #0x97]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x48]
               	ldrb	w1, [sp, #0x98]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x49]
               	ldrb	w1, [sp, #0x99]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4a]
               	ldrb	w1, [sp, #0x9a]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4b]
               	ldrb	w1, [sp, #0x9b]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4c]
               	ldrb	w1, [sp, #0x9c]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4d]
               	ldrb	w1, [sp, #0x9d]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4e]
               	ldrb	w1, [sp, #0x9e]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4f]
               	ldrb	w1, [sp, #0x9f]
               	cmp	w0, w1
               	b.ne	<addr>
               	fsub	v4.4s, v0.4s, v1.4s
               	str	q4, [sp, #0x40]
               	fmov	s4, s0
               	fmov	s5, s1
               	fsub	s4, s4, s5
               	str	s4, [sp, #0x90]
               	mov	s4, v0.s[1]
               	mov	s5, v1.s[1]
               	fsub	s4, s4, s5
               	str	s4, [sp, #0x94]
               	mov	s4, v0.s[2]
               	mov	s5, v1.s[2]
               	fsub	s4, s4, s5
               	str	s4, [sp, #0x98]
               	mov	s4, v0.s[3]
               	mov	s5, v1.s[3]
               	fsub	s4, s4, s5
               	str	s4, [sp, #0x9c]
               	ldrb	w0, [sp, #0x40]
               	ldrb	w1, [sp, #0x90]
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0xa0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w0, [sp, #0x41]
               	ldrb	w1, [sp, #0x91]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x42]
               	ldrb	w1, [sp, #0x92]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x43]
               	ldrb	w1, [sp, #0x93]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x44]
               	ldrb	w1, [sp, #0x94]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x45]
               	ldrb	w1, [sp, #0x95]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x46]
               	ldrb	w1, [sp, #0x96]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x47]
               	ldrb	w1, [sp, #0x97]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x48]
               	ldrb	w1, [sp, #0x98]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x49]
               	ldrb	w1, [sp, #0x99]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4a]
               	ldrb	w1, [sp, #0x9a]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4b]
               	ldrb	w1, [sp, #0x9b]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4c]
               	ldrb	w1, [sp, #0x9c]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4d]
               	ldrb	w1, [sp, #0x9d]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4e]
               	ldrb	w1, [sp, #0x9e]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4f]
               	ldrb	w1, [sp, #0x9f]
               	cmp	w0, w1
               	b.ne	<addr>
               	fmul	v4.4s, v0.4s, v1.4s
               	str	q4, [sp, #0x40]
               	fmov	s4, s0
               	fmov	s5, s1
               	fmul	s4, s4, s5
               	str	s4, [sp, #0x90]
               	mov	s4, v0.s[1]
               	mov	s5, v1.s[1]
               	fmul	s4, s4, s5
               	str	s4, [sp, #0x94]
               	mov	s4, v0.s[2]
               	mov	s5, v1.s[2]
               	fmul	s4, s4, s5
               	str	s4, [sp, #0x98]
               	mov	s4, v0.s[3]
               	mov	s5, v1.s[3]
               	fmul	s4, s4, s5
               	str	s4, [sp, #0x9c]
               	ldrb	w0, [sp, #0x40]
               	ldrb	w1, [sp, #0x90]
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0xa0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w0, [sp, #0x41]
               	ldrb	w1, [sp, #0x91]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x42]
               	ldrb	w1, [sp, #0x92]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x43]
               	ldrb	w1, [sp, #0x93]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x44]
               	ldrb	w1, [sp, #0x94]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x45]
               	ldrb	w1, [sp, #0x95]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x46]
               	ldrb	w1, [sp, #0x96]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x47]
               	ldrb	w1, [sp, #0x97]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x48]
               	ldrb	w1, [sp, #0x98]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x49]
               	ldrb	w1, [sp, #0x99]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4a]
               	ldrb	w1, [sp, #0x9a]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4b]
               	ldrb	w1, [sp, #0x9b]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4c]
               	ldrb	w1, [sp, #0x9c]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4d]
               	ldrb	w1, [sp, #0x9d]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4e]
               	ldrb	w1, [sp, #0x9e]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4f]
               	ldrb	w1, [sp, #0x9f]
               	cmp	w0, w1
               	b.ne	<addr>
               	fdiv	v4.4s, v0.4s, v1.4s
               	str	q4, [sp, #0x40]
               	fmov	s4, s0
               	fmov	s5, s1
               	fdiv	s4, s4, s5
               	str	s4, [sp, #0x90]
               	mov	s4, v0.s[1]
               	mov	s5, v1.s[1]
               	fdiv	s4, s4, s5
               	str	s4, [sp, #0x94]
               	mov	s4, v0.s[2]
               	mov	s5, v1.s[2]
               	fdiv	s4, s4, s5
               	str	s4, [sp, #0x98]
               	mov	s4, v0.s[3]
               	mov	s5, v1.s[3]
               	fdiv	s4, s4, s5
               	str	s4, [sp, #0x9c]
               	ldrb	w0, [sp, #0x40]
               	ldrb	w1, [sp, #0x90]
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0xa0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w0, [sp, #0x41]
               	ldrb	w1, [sp, #0x91]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x42]
               	ldrb	w1, [sp, #0x92]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x43]
               	ldrb	w1, [sp, #0x93]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x44]
               	ldrb	w1, [sp, #0x94]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x45]
               	ldrb	w1, [sp, #0x95]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x46]
               	ldrb	w1, [sp, #0x96]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x47]
               	ldrb	w1, [sp, #0x97]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x48]
               	ldrb	w1, [sp, #0x98]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x49]
               	ldrb	w1, [sp, #0x99]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4a]
               	ldrb	w1, [sp, #0x9a]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4b]
               	ldrb	w1, [sp, #0x9b]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4c]
               	ldrb	w1, [sp, #0x9c]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4d]
               	ldrb	w1, [sp, #0x9d]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4e]
               	ldrb	w1, [sp, #0x9e]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4f]
               	ldrb	w1, [sp, #0x9f]
               	cmp	w0, w1
               	b.ne	<addr>
               	fadd	v4.2d, v2.2d, v3.2d
               	str	q4, [sp, #0x40]
               	fmov	d5, d2
               	fmov	d6, d3
               	fadd	d5, d5, d6
               	fmov	x0, d5
               	mov	d5, v2.d[1]
               	mov	d6, v3.d[1]
               	fadd	d5, d5, d6
               	fmov	x1, d5
               	umov	w2, v4.b[0]
               	and	x3, x0, #0xff
               	cmp	w2, w3
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0xa0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	umov	w2, v4.b[1]
               	ubfx	x3, x0, #8, #8
               	cmp	w2, w3
               	b.ne	<addr>
               	umov	w2, v4.b[2]
               	ubfx	x3, x0, #16, #8
               	cmp	w2, w3
               	b.ne	<addr>
               	ldrb	w2, [sp, #0x43]
               	ubfx	x3, x0, #24, #8
               	cmp	w2, w3
               	b.ne	<addr>
               	ldrb	w2, [sp, #0x44]
               	ubfx	x3, x0, #32, #8
               	cmp	w2, w3
               	b.ne	<addr>
               	ldrb	w2, [sp, #0x45]
               	ubfx	x3, x0, #40, #8
               	cmp	w2, w3
               	b.ne	<addr>
               	ldrb	w2, [sp, #0x46]
               	ubfx	x3, x0, #48, #8
               	cmp	w2, w3
               	b.ne	<addr>
               	ldrb	w2, [sp, #0x47]
               	lsr	x0, x0, #56
               	cmp	w2, w0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x48]
               	and	x2, x1, #0xff
               	cmp	w0, w2
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x49]
               	ubfx	x2, x1, #8, #8
               	cmp	w0, w2
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4a]
               	ubfx	x2, x1, #16, #8
               	cmp	w0, w2
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4b]
               	ubfx	x2, x1, #24, #8
               	cmp	w0, w2
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4c]
               	ubfx	x2, x1, #32, #8
               	cmp	w0, w2
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4d]
               	ubfx	x2, x1, #40, #8
               	cmp	w0, w2
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4e]
               	ubfx	x2, x1, #48, #8
               	cmp	w0, w2
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4f]
               	lsr	x1, x1, #56
               	cmp	w0, w1
               	b.ne	<addr>
               	fsub	v4.2d, v2.2d, v3.2d
               	str	q4, [sp, #0x40]
               	fmov	d5, d2
               	fmov	d6, d3
               	fsub	d5, d5, d6
               	fmov	x0, d5
               	mov	d5, v2.d[1]
               	mov	d6, v3.d[1]
               	fsub	d5, d5, d6
               	fmov	x1, d5
               	umov	w2, v4.b[0]
               	and	x3, x0, #0xff
               	cmp	w2, w3
               	b.eq	<addr>
               	mov	x0, #0x6                // =6
               	add	sp, sp, #0xa0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	umov	w2, v4.b[1]
               	ubfx	x3, x0, #8, #8
               	cmp	w2, w3
               	b.ne	<addr>
               	umov	w2, v4.b[2]
               	ubfx	x3, x0, #16, #8
               	cmp	w2, w3
               	b.ne	<addr>
               	ldrb	w2, [sp, #0x43]
               	ubfx	x3, x0, #24, #8
               	cmp	w2, w3
               	b.ne	<addr>
               	ldrb	w2, [sp, #0x44]
               	ubfx	x3, x0, #32, #8
               	cmp	w2, w3
               	b.ne	<addr>
               	ldrb	w2, [sp, #0x45]
               	ubfx	x3, x0, #40, #8
               	cmp	w2, w3
               	b.ne	<addr>
               	ldrb	w2, [sp, #0x46]
               	ubfx	x3, x0, #48, #8
               	cmp	w2, w3
               	b.ne	<addr>
               	ldrb	w2, [sp, #0x47]
               	lsr	x0, x0, #56
               	cmp	w2, w0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x48]
               	and	x2, x1, #0xff
               	cmp	w0, w2
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x49]
               	ubfx	x2, x1, #8, #8
               	cmp	w0, w2
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4a]
               	ubfx	x2, x1, #16, #8
               	cmp	w0, w2
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4b]
               	ubfx	x2, x1, #24, #8
               	cmp	w0, w2
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4c]
               	ubfx	x2, x1, #32, #8
               	cmp	w0, w2
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4d]
               	ubfx	x2, x1, #40, #8
               	cmp	w0, w2
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4e]
               	ubfx	x2, x1, #48, #8
               	cmp	w0, w2
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4f]
               	lsr	x1, x1, #56
               	cmp	w0, w1
               	b.ne	<addr>
               	fmul	v4.2d, v2.2d, v3.2d
               	str	q4, [sp, #0x40]
               	fmov	d5, d2
               	fmov	d6, d3
               	fmul	d5, d5, d6
               	fmov	x0, d5
               	mov	d5, v2.d[1]
               	mov	d6, v3.d[1]
               	fmul	d5, d5, d6
               	fmov	x1, d5
               	umov	w2, v4.b[0]
               	and	x3, x0, #0xff
               	cmp	w2, w3
               	b.eq	<addr>
               	mov	x0, #0x7                // =7
               	add	sp, sp, #0xa0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	umov	w2, v4.b[1]
               	ubfx	x3, x0, #8, #8
               	cmp	w2, w3
               	b.ne	<addr>
               	umov	w2, v4.b[2]
               	ubfx	x3, x0, #16, #8
               	cmp	w2, w3
               	b.ne	<addr>
               	ldrb	w2, [sp, #0x43]
               	ubfx	x3, x0, #24, #8
               	cmp	w2, w3
               	b.ne	<addr>
               	ldrb	w2, [sp, #0x44]
               	ubfx	x3, x0, #32, #8
               	cmp	w2, w3
               	b.ne	<addr>
               	ldrb	w2, [sp, #0x45]
               	ubfx	x3, x0, #40, #8
               	cmp	w2, w3
               	b.ne	<addr>
               	ldrb	w2, [sp, #0x46]
               	ubfx	x3, x0, #48, #8
               	cmp	w2, w3
               	b.ne	<addr>
               	ldrb	w2, [sp, #0x47]
               	lsr	x0, x0, #56
               	cmp	w2, w0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x48]
               	and	x2, x1, #0xff
               	cmp	w0, w2
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x49]
               	ubfx	x2, x1, #8, #8
               	cmp	w0, w2
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4a]
               	ubfx	x2, x1, #16, #8
               	cmp	w0, w2
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4b]
               	ubfx	x2, x1, #24, #8
               	cmp	w0, w2
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4c]
               	ubfx	x2, x1, #32, #8
               	cmp	w0, w2
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4d]
               	ubfx	x2, x1, #40, #8
               	cmp	w0, w2
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4e]
               	ubfx	x2, x1, #48, #8
               	cmp	w0, w2
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4f]
               	lsr	x1, x1, #56
               	cmp	w0, w1
               	b.ne	<addr>
               	fdiv	v4.2d, v2.2d, v3.2d
               	str	q4, [sp, #0x40]
               	fmov	d5, d2
               	fmov	d6, d3
               	fdiv	d5, d5, d6
               	fmov	x0, d5
               	mov	d5, v2.d[1]
               	mov	d6, v3.d[1]
               	fdiv	d5, d5, d6
               	fmov	x1, d5
               	umov	w2, v4.b[0]
               	and	x3, x0, #0xff
               	cmp	w2, w3
               	b.eq	<addr>
               	mov	x0, #0x8                // =8
               	add	sp, sp, #0xa0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	umov	w2, v4.b[1]
               	ubfx	x3, x0, #8, #8
               	cmp	w2, w3
               	b.ne	<addr>
               	umov	w2, v4.b[2]
               	ubfx	x3, x0, #16, #8
               	cmp	w2, w3
               	b.ne	<addr>
               	ldrb	w2, [sp, #0x43]
               	ubfx	x3, x0, #24, #8
               	cmp	w2, w3
               	b.ne	<addr>
               	ldrb	w2, [sp, #0x44]
               	ubfx	x3, x0, #32, #8
               	cmp	w2, w3
               	b.ne	<addr>
               	ldrb	w2, [sp, #0x45]
               	ubfx	x3, x0, #40, #8
               	cmp	w2, w3
               	b.ne	<addr>
               	ldrb	w2, [sp, #0x46]
               	ubfx	x3, x0, #48, #8
               	cmp	w2, w3
               	b.ne	<addr>
               	ldrb	w2, [sp, #0x47]
               	lsr	x0, x0, #56
               	cmp	w2, w0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x48]
               	and	x2, x1, #0xff
               	cmp	w0, w2
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x49]
               	ubfx	x2, x1, #8, #8
               	cmp	w0, w2
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4a]
               	ubfx	x2, x1, #16, #8
               	cmp	w0, w2
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4b]
               	ubfx	x2, x1, #24, #8
               	cmp	w0, w2
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4c]
               	ubfx	x2, x1, #32, #8
               	cmp	w0, w2
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4d]
               	ubfx	x2, x1, #40, #8
               	cmp	w0, w2
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4e]
               	ubfx	x2, x1, #48, #8
               	cmp	w0, w2
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4f]
               	lsr	x1, x1, #56
               	cmp	w0, w1
               	b.ne	<addr>
               	ldr	q4, [sp]
               	ldr	q5, [sp, #0x20]
               	fadd	v6.4s, v4.4s, v5.4s
               	ldr	q7, [sp, #0x10]
               	ldr	q19, [sp, #0x30]
               	fadd	v7.4s, v7.4s, v19.4s
               	add	x1, sp, #0x40
               	stp	q6, q7, [sp, #0x40]
               	add	x2, sp, #0x80
               	fmov	s6, s4
               	fmov	s7, s5
               	fadd	s6, s6, s7
               	str	s6, [sp, #0x80]
               	mov	s4, v4.s[1]
               	mov	s5, v5.s[1]
               	fadd	s4, s4, s5
               	str	s4, [sp, #0x84]
               	ldr	s4, [sp, #0x8]
               	ldr	s5, [sp, #0x28]
               	fadd	s4, s4, s5
               	str	s4, [sp, #0x88]
               	ldr	s4, [sp, #0xc]
               	ldr	s5, [sp, #0x2c]
               	fadd	s4, s4, s5
               	str	s4, [sp, #0x8c]
               	ldr	s4, [sp, #0x10]
               	ldr	s5, [sp, #0x30]
               	fadd	s4, s4, s5
               	str	s4, [sp, #0x90]
               	ldr	s4, [sp, #0x14]
               	ldr	s5, [sp, #0x34]
               	fadd	s4, s4, s5
               	str	s4, [sp, #0x94]
               	ldr	s4, [sp, #0x18]
               	ldr	s5, [sp, #0x38]
               	fadd	s4, s4, s5
               	str	s4, [sp, #0x98]
               	ldr	s4, [sp, #0x1c]
               	ldr	s5, [sp, #0x3c]
               	fadd	s4, s4, s5
               	str	s4, [sp, #0x9c]
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x1, x0]
               	ldrb	w4, [x2, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x20
               	b.lt	<addr>
               	ldr	q4, [sp]
               	ldr	q5, [sp, #0x20]
               	fmul	v6.4s, v4.4s, v5.4s
               	ldr	q7, [sp, #0x10]
               	ldr	q19, [sp, #0x30]
               	fmul	v7.4s, v7.4s, v19.4s
               	add	x1, sp, #0x40
               	stp	q6, q7, [sp, #0x40]
               	add	x2, sp, #0x80
               	fmov	s6, s4
               	fmov	s7, s5
               	fmul	s6, s6, s7
               	str	s6, [sp, #0x80]
               	mov	s4, v4.s[1]
               	mov	s5, v5.s[1]
               	fmul	s4, s4, s5
               	str	s4, [sp, #0x84]
               	ldr	s4, [sp, #0x8]
               	ldr	s5, [sp, #0x28]
               	fmul	s4, s4, s5
               	str	s4, [sp, #0x88]
               	ldr	s4, [sp, #0xc]
               	ldr	s5, [sp, #0x2c]
               	fmul	s4, s4, s5
               	str	s4, [sp, #0x8c]
               	ldr	s4, [sp, #0x10]
               	ldr	s5, [sp, #0x30]
               	fmul	s4, s4, s5
               	str	s4, [sp, #0x90]
               	ldr	s4, [sp, #0x14]
               	ldr	s5, [sp, #0x34]
               	fmul	s4, s4, s5
               	str	s4, [sp, #0x94]
               	ldr	s4, [sp, #0x18]
               	ldr	s5, [sp, #0x38]
               	fmul	s4, s4, s5
               	str	s4, [sp, #0x98]
               	ldr	s4, [sp, #0x1c]
               	ldr	s5, [sp, #0x3c]
               	fmul	s4, s4, s5
               	str	s4, [sp, #0x9c]
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x1, x0]
               	ldrb	w4, [x2, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x20
               	b.lt	<addr>
               	fmov	s4, #2.50000000
               	fmov	s5, s0
               	fmul	s5, s5, s4
               	str	s5, [sp, #0x40]
               	mov	s5, v0.s[1]
               	fmul	s5, s5, s4
               	str	s5, [sp, #0x44]
               	mov	s5, v0.s[2]
               	fmul	s5, s5, s4
               	str	s5, [sp, #0x48]
               	mov	s5, v0.s[3]
               	fmul	s5, s5, s4
               	str	s5, [sp, #0x4c]
               	ldrb	w0, [sp, #0x40]
               	ldrb	w1, [sp, #0x41]
               	ldrb	w2, [sp, #0x42]
               	ldrb	w3, [sp, #0x43]
               	ldrb	w4, [sp, #0x44]
               	ldrb	w5, [sp, #0x45]
               	ldrb	w6, [sp, #0x46]
               	ldrb	w7, [sp, #0x47]
               	ldrb	w8, [sp, #0x48]
               	ldrb	w9, [sp, #0x49]
               	ldrb	w10, [sp, #0x4a]
               	ldrb	w11, [sp, #0x4b]
               	ldrb	w12, [sp, #0x4c]
               	ldrb	w13, [sp, #0x4d]
               	ldrb	w14, [sp, #0x4e]
               	ldrb	w15, [sp, #0x4f]
               	fmov	s5, s0
               	fmul	s5, s5, s4
               	str	s5, [sp, #0x90]
               	mov	s5, v0.s[1]
               	fmul	s5, s5, s4
               	str	s5, [sp, #0x94]
               	mov	s5, v0.s[2]
               	fmul	s5, s5, s4
               	str	s5, [sp, #0x98]
               	mov	s5, v0.s[3]
               	fmul	s4, s5, s4
               	str	s4, [sp, #0x9c]
               	ldrb	w17, [sp, #0x90]
               	str	x17, [sp, #0x78]
               	cmp	w0, w17
               	b.eq	<addr>
               	mov	x0, #0xb                // =11
               	add	sp, sp, #0xa0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w0, [sp, #0x91]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x92]
               	cmp	w2, w0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x93]
               	cmp	w3, w0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x94]
               	cmp	w4, w0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x95]
               	cmp	w5, w0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x96]
               	cmp	w6, w0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x97]
               	cmp	w7, w0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x98]
               	cmp	w8, w0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x99]
               	cmp	w9, w0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x9a]
               	cmp	w10, w0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x9b]
               	cmp	w11, w0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x9c]
               	cmp	w12, w0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x9d]
               	cmp	w13, w0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x9e]
               	cmp	w14, w0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x9f]
               	cmp	w15, w0
               	b.ne	<addr>
               	fmov	s4, #3.00000000
               	fmov	s5, s0
               	fmul	s5, s5, s4
               	str	s5, [sp, #0x40]
               	mov	s5, v0.s[1]
               	fmul	s5, s5, s4
               	str	s5, [sp, #0x44]
               	mov	s5, v0.s[2]
               	fmul	s5, s5, s4
               	str	s5, [sp, #0x48]
               	mov	s5, v0.s[3]
               	fmul	s5, s5, s4
               	str	s5, [sp, #0x4c]
               	ldrb	w0, [sp, #0x40]
               	ldrb	w1, [sp, #0x41]
               	ldrb	w2, [sp, #0x42]
               	ldrb	w3, [sp, #0x43]
               	ldrb	w4, [sp, #0x44]
               	ldrb	w5, [sp, #0x45]
               	ldrb	w6, [sp, #0x46]
               	ldrb	w7, [sp, #0x47]
               	ldrb	w8, [sp, #0x48]
               	ldrb	w9, [sp, #0x49]
               	ldrb	w10, [sp, #0x4a]
               	ldrb	w11, [sp, #0x4b]
               	ldrb	w12, [sp, #0x4c]
               	ldrb	w13, [sp, #0x4d]
               	ldrb	w14, [sp, #0x4e]
               	ldrb	w15, [sp, #0x4f]
               	fmov	s5, s0
               	fmul	s5, s5, s4
               	str	s5, [sp, #0x90]
               	mov	s5, v0.s[1]
               	fmul	s5, s5, s4
               	str	s5, [sp, #0x94]
               	mov	s5, v0.s[2]
               	fmul	s5, s5, s4
               	str	s5, [sp, #0x98]
               	mov	s5, v0.s[3]
               	fmul	s4, s5, s4
               	str	s4, [sp, #0x9c]
               	ldrb	w17, [sp, #0x90]
               	str	x17, [sp, #0x78]
               	cmp	w0, w17
               	b.eq	<addr>
               	mov	x0, #0xc                // =12
               	add	sp, sp, #0xa0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w0, [sp, #0x91]
               	cmp	w1, w0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x92]
               	cmp	w2, w0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x93]
               	cmp	w3, w0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x94]
               	cmp	w4, w0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x95]
               	cmp	w5, w0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x96]
               	cmp	w6, w0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x97]
               	cmp	w7, w0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x98]
               	cmp	w8, w0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x99]
               	cmp	w9, w0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x9a]
               	cmp	w10, w0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x9b]
               	cmp	w11, w0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x9c]
               	cmp	w12, w0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x9d]
               	cmp	w13, w0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x9e]
               	cmp	w14, w0
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x9f]
               	cmp	w15, w0
               	b.ne	<addr>
               	fmov	d4, #4.00000000
               	fmov	d5, d2
               	fdiv	d5, d5, d4
               	fmov	x0, d5
               	mov	d5, v2.d[1]
               	fdiv	d5, d5, d4
               	fmov	x1, d5
               	and	x2, x0, #0xff
               	ubfx	x3, x0, #8, #8
               	ubfx	x4, x0, #16, #8
               	ubfx	x5, x0, #24, #8
               	ubfx	x6, x0, #32, #8
               	ubfx	x7, x0, #40, #8
               	ubfx	x8, x0, #48, #8
               	lsr	x9, x0, #56
               	and	x10, x1, #0xff
               	ubfx	x11, x1, #8, #8
               	ubfx	x12, x1, #16, #8
               	ubfx	x13, x1, #24, #8
               	ubfx	x14, x1, #32, #8
               	ubfx	x15, x1, #40, #8
               	ubfx	x16, x1, #48, #8
               	str	x16, [sp, #0x78]
               	lsr	x16, x1, #56
               	str	x16, [sp, #0x70]
               	fmov	d5, d2
               	fdiv	d5, d5, d4
               	fmov	x0, d5
               	mov	d5, v2.d[1]
               	fdiv	d4, d5, d4
               	fmov	x1, d4
               	and	x16, x0, #0xff
               	str	x16, [sp, #0x68]
               	mov	x17, x16
               	cmp	w2, w17
               	b.eq	<addr>
               	mov	x0, #0xd                // =13
               	add	sp, sp, #0xa0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ubfx	x2, x0, #8, #8
               	cmp	w3, w2
               	b.ne	<addr>
               	ubfx	x2, x0, #16, #8
               	cmp	w4, w2
               	b.ne	<addr>
               	ubfx	x2, x0, #24, #8
               	cmp	w5, w2
               	b.ne	<addr>
               	ubfx	x2, x0, #32, #8
               	cmp	w6, w2
               	b.ne	<addr>
               	ubfx	x2, x0, #40, #8
               	cmp	w7, w2
               	b.ne	<addr>
               	ubfx	x2, x0, #48, #8
               	cmp	w8, w2
               	b.ne	<addr>
               	lsr	x0, x0, #56
               	cmp	w9, w0
               	b.ne	<addr>
               	and	x0, x1, #0xff
               	cmp	w10, w0
               	b.ne	<addr>
               	ubfx	x0, x1, #8, #8
               	cmp	w11, w0
               	b.ne	<addr>
               	ubfx	x0, x1, #16, #8
               	cmp	w12, w0
               	b.ne	<addr>
               	ubfx	x0, x1, #24, #8
               	cmp	w13, w0
               	b.ne	<addr>
               	ubfx	x0, x1, #32, #8
               	cmp	w14, w0
               	b.ne	<addr>
               	ubfx	x0, x1, #40, #8
               	cmp	w15, w0
               	b.ne	<addr>
               	ubfx	x0, x1, #48, #8
               	ldr	x16, [sp, #0x78]
               	cmp	w16, w0
               	b.ne	<addr>
               	lsr	x0, x1, #56
               	ldr	x16, [sp, #0x70]
               	cmp	w16, w0
               	b.ne	<addr>
               	fmov	d4, #3.00000000
               	fmov	d5, d2
               	fadd	d5, d5, d4
               	fmov	x0, d5
               	mov	d5, v2.d[1]
               	fadd	d5, d5, d4
               	fmov	x1, d5
               	and	x2, x0, #0xff
               	ubfx	x3, x0, #8, #8
               	ubfx	x4, x0, #16, #8
               	ubfx	x5, x0, #24, #8
               	ubfx	x6, x0, #32, #8
               	ubfx	x7, x0, #40, #8
               	ubfx	x8, x0, #48, #8
               	lsr	x9, x0, #56
               	and	x10, x1, #0xff
               	ubfx	x11, x1, #8, #8
               	ubfx	x12, x1, #16, #8
               	ubfx	x13, x1, #24, #8
               	ubfx	x14, x1, #32, #8
               	ubfx	x15, x1, #40, #8
               	ubfx	x16, x1, #48, #8
               	str	x16, [sp, #0x78]
               	lsr	x16, x1, #56
               	str	x16, [sp, #0x70]
               	fmov	d5, d2
               	fadd	d5, d5, d4
               	fmov	x0, d5
               	mov	d5, v2.d[1]
               	fadd	d4, d5, d4
               	fmov	x1, d4
               	and	x16, x0, #0xff
               	str	x16, [sp, #0x68]
               	mov	x17, x16
               	cmp	w2, w17
               	b.eq	<addr>
               	mov	x0, #0xe                // =14
               	add	sp, sp, #0xa0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ubfx	x2, x0, #8, #8
               	cmp	w3, w2
               	b.ne	<addr>
               	ubfx	x2, x0, #16, #8
               	cmp	w4, w2
               	b.ne	<addr>
               	ubfx	x2, x0, #24, #8
               	cmp	w5, w2
               	b.ne	<addr>
               	ubfx	x2, x0, #32, #8
               	cmp	w6, w2
               	b.ne	<addr>
               	ubfx	x2, x0, #40, #8
               	cmp	w7, w2
               	b.ne	<addr>
               	ubfx	x2, x0, #48, #8
               	cmp	w8, w2
               	b.ne	<addr>
               	lsr	x0, x0, #56
               	cmp	w9, w0
               	b.ne	<addr>
               	and	x0, x1, #0xff
               	cmp	w10, w0
               	b.ne	<addr>
               	ubfx	x0, x1, #8, #8
               	cmp	w11, w0
               	b.ne	<addr>
               	ubfx	x0, x1, #16, #8
               	cmp	w12, w0
               	b.ne	<addr>
               	ubfx	x0, x1, #24, #8
               	cmp	w13, w0
               	b.ne	<addr>
               	ubfx	x0, x1, #32, #8
               	cmp	w14, w0
               	b.ne	<addr>
               	ubfx	x0, x1, #40, #8
               	cmp	w15, w0
               	b.ne	<addr>
               	ubfx	x0, x1, #48, #8
               	ldr	x16, [sp, #0x78]
               	cmp	w16, w0
               	b.ne	<addr>
               	lsr	x0, x1, #56
               	ldr	x16, [sp, #0x70]
               	cmp	w16, w0
               	b.ne	<addr>
               	fmul	v4.4s, v0.4s, v1.4s
               	str	q4, [sp, #0x20]
               	fmul	v4.4s, v0.4s, v1.4s
               	str	q4, [sp, #0x40]
               	umov	w0, v4.b[0]
               	ldrb	w1, [sp, #0x20]
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0xf                // =15
               	add	sp, sp, #0xa0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	umov	w0, v4.b[1]
               	ldrb	w1, [sp, #0x21]
               	cmp	w0, w1
               	b.ne	<addr>
               	umov	w0, v4.b[2]
               	ldrb	w1, [sp, #0x22]
               	cmp	w0, w1
               	b.ne	<addr>
               	umov	w0, v4.b[3]
               	ldrb	w1, [sp, #0x23]
               	cmp	w0, w1
               	b.ne	<addr>
               	umov	w0, v4.b[4]
               	ldrb	w1, [sp, #0x24]
               	cmp	w0, w1
               	b.ne	<addr>
               	umov	w0, v4.b[5]
               	ldrb	w1, [sp, #0x25]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x46]
               	ldrb	w1, [sp, #0x26]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x47]
               	ldrb	w1, [sp, #0x27]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x48]
               	ldrb	w1, [sp, #0x28]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x49]
               	ldrb	w1, [sp, #0x29]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4a]
               	ldrb	w1, [sp, #0x2a]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4b]
               	ldrb	w1, [sp, #0x2b]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4c]
               	ldrb	w1, [sp, #0x2c]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4d]
               	ldrb	w1, [sp, #0x2d]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4e]
               	ldrb	w1, [sp, #0x2e]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4f]
               	ldrb	w1, [sp, #0x2f]
               	cmp	w0, w1
               	b.ne	<addr>
               	fadd	v4.4s, v0.4s, v1.4s
               	str	q4, [sp, #0x20]
               	fadd	v4.4s, v0.4s, v1.4s
               	str	q4, [sp, #0x40]
               	umov	w0, v4.b[0]
               	ldrb	w1, [sp, #0x20]
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x10               // =16
               	add	sp, sp, #0xa0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	umov	w0, v4.b[1]
               	ldrb	w1, [sp, #0x21]
               	cmp	w0, w1
               	b.ne	<addr>
               	umov	w0, v4.b[2]
               	ldrb	w1, [sp, #0x22]
               	cmp	w0, w1
               	b.ne	<addr>
               	umov	w0, v4.b[3]
               	ldrb	w1, [sp, #0x23]
               	cmp	w0, w1
               	b.ne	<addr>
               	umov	w0, v4.b[4]
               	ldrb	w1, [sp, #0x24]
               	cmp	w0, w1
               	b.ne	<addr>
               	umov	w0, v4.b[5]
               	ldrb	w1, [sp, #0x25]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x46]
               	ldrb	w1, [sp, #0x26]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x47]
               	ldrb	w1, [sp, #0x27]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x48]
               	ldrb	w1, [sp, #0x28]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x49]
               	ldrb	w1, [sp, #0x29]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4a]
               	ldrb	w1, [sp, #0x2a]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4b]
               	ldrb	w1, [sp, #0x2b]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4c]
               	ldrb	w1, [sp, #0x2c]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4d]
               	ldrb	w1, [sp, #0x2d]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4e]
               	ldrb	w1, [sp, #0x2e]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4f]
               	ldrb	w1, [sp, #0x2f]
               	cmp	w0, w1
               	b.ne	<addr>
               	fdiv	v4.2d, v2.2d, v3.2d
               	str	q4, [sp, #0x20]
               	fdiv	v3.2d, v2.2d, v3.2d
               	str	q3, [sp, #0x40]
               	umov	w0, v3.b[0]
               	ldrb	w1, [sp, #0x20]
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x11               // =17
               	add	sp, sp, #0xa0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	umov	w0, v3.b[1]
               	ldrb	w1, [sp, #0x21]
               	cmp	w0, w1
               	b.ne	<addr>
               	umov	w0, v3.b[2]
               	ldrb	w1, [sp, #0x22]
               	cmp	w0, w1
               	b.ne	<addr>
               	umov	w0, v3.b[3]
               	ldrb	w1, [sp, #0x23]
               	cmp	w0, w1
               	b.ne	<addr>
               	umov	w0, v3.b[4]
               	ldrb	w1, [sp, #0x24]
               	cmp	w0, w1
               	b.ne	<addr>
               	umov	w0, v3.b[5]
               	ldrb	w1, [sp, #0x25]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x46]
               	ldrb	w1, [sp, #0x26]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x47]
               	ldrb	w1, [sp, #0x27]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x48]
               	ldrb	w1, [sp, #0x28]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x49]
               	ldrb	w1, [sp, #0x29]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4a]
               	ldrb	w1, [sp, #0x2a]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4b]
               	ldrb	w1, [sp, #0x2b]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4c]
               	ldrb	w1, [sp, #0x2c]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4d]
               	ldrb	w1, [sp, #0x2d]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4e]
               	ldrb	w1, [sp, #0x2e]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4f]
               	ldrb	w1, [sp, #0x2f]
               	cmp	w0, w1
               	b.ne	<addr>
               	str	q0, [sp, #0x20]
               	fmov	s3, #2.00000000
               	fmov	s4, s0
               	fmul	s4, s4, s3
               	mov	s5, v0.s[1]
               	fmul	s5, s5, s3
               	mov	s6, v0.s[2]
               	fmul	s6, s6, s3
               	mov	s7, v0.s[3]
               	fmul	s7, s7, s3
               	stp	s4, s5, [sp, #0x20]
               	stp	s6, s7, [sp, #0x28]
               	fmov	s4, s0
               	fmul	s4, s4, s3
               	str	s4, [sp, #0x40]
               	mov	s4, v0.s[1]
               	fmul	s4, s4, s3
               	str	s4, [sp, #0x44]
               	mov	s4, v0.s[2]
               	fmul	s4, s4, s3
               	str	s4, [sp, #0x48]
               	mov	s4, v0.s[3]
               	fmul	s3, s4, s3
               	str	s3, [sp, #0x4c]
               	ldrb	w0, [sp, #0x40]
               	ldrb	w1, [sp, #0x41]
               	ldrb	w2, [sp, #0x42]
               	ldrb	w3, [sp, #0x43]
               	ldrb	w4, [sp, #0x44]
               	ldrb	w5, [sp, #0x45]
               	ldrb	w6, [sp, #0x46]
               	ldrb	w7, [sp, #0x47]
               	ldrb	w8, [sp, #0x48]
               	ldrb	w9, [sp, #0x49]
               	ldrb	w10, [sp, #0x4a]
               	ldrb	w11, [sp, #0x4b]
               	ldrb	w12, [sp, #0x4c]
               	ldrb	w13, [sp, #0x4d]
               	ldrb	w14, [sp, #0x4e]
               	ldrb	w15, [sp, #0x4f]
               	ldrb	w17, [sp, #0x20]
               	str	x17, [sp, #0x78]
               	mov	x16, x17
               	cmp	w16, w0
               	b.eq	<addr>
               	mov	x0, #0x12               // =18
               	add	sp, sp, #0xa0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w0, [sp, #0x21]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x22]
               	cmp	w0, w2
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x23]
               	cmp	w0, w3
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x24]
               	cmp	w0, w4
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x25]
               	cmp	w0, w5
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x26]
               	cmp	w0, w6
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x27]
               	cmp	w0, w7
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x28]
               	cmp	w0, w8
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x29]
               	cmp	w0, w9
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2a]
               	cmp	w0, w10
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2b]
               	cmp	w0, w11
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2c]
               	cmp	w0, w12
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2d]
               	cmp	w0, w13
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2e]
               	cmp	w0, w14
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2f]
               	cmp	w0, w15
               	b.ne	<addr>
               	fmov	s3, s0
               	fneg	s3, s3
               	str	s3, [sp, #0x40]
               	mov	s3, v0.s[1]
               	fneg	s3, s3
               	str	s3, [sp, #0x44]
               	mov	s3, v0.s[2]
               	fneg	s3, s3
               	str	s3, [sp, #0x48]
               	mov	s3, v0.s[3]
               	fneg	s3, s3
               	str	s3, [sp, #0x4c]
               	ldrb	w1, [sp, #0x40]
               	ldrb	w2, [sp, #0x41]
               	ldrb	w3, [sp, #0x42]
               	ldrb	w4, [sp, #0x43]
               	ldrb	w5, [sp, #0x44]
               	ldrb	w6, [sp, #0x45]
               	ldrb	w7, [sp, #0x46]
               	ldrb	w8, [sp, #0x47]
               	ldrb	w9, [sp, #0x48]
               	ldrb	w10, [sp, #0x49]
               	ldrb	w11, [sp, #0x4a]
               	ldrb	w12, [sp, #0x4b]
               	ldrb	w13, [sp, #0x4c]
               	ldrb	w14, [sp, #0x4d]
               	ldrb	w15, [sp, #0x4e]
               	ldrb	w0, [sp, #0x4f]
               	fmov	s3, s0
               	fneg	s3, s3
               	str	s3, [sp, #0x90]
               	mov	s3, v0.s[1]
               	fneg	s3, s3
               	str	s3, [sp, #0x94]
               	mov	s3, v0.s[2]
               	fneg	s3, s3
               	str	s3, [sp, #0x98]
               	mov	s3, v0.s[3]
               	fneg	s3, s3
               	str	s3, [sp, #0x9c]
               	ldrb	w17, [sp, #0x90]
               	str	x17, [sp, #0x78]
               	cmp	w1, w17
               	b.eq	<addr>
               	mov	x0, #0x13               // =19
               	add	sp, sp, #0xa0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w1, [sp, #0x91]
               	cmp	w2, w1
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x92]
               	cmp	w3, w1
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x93]
               	cmp	w4, w1
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x94]
               	cmp	w5, w1
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x95]
               	cmp	w6, w1
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x96]
               	cmp	w7, w1
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x97]
               	cmp	w8, w1
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x98]
               	cmp	w9, w1
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x99]
               	cmp	w10, w1
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x9a]
               	cmp	w11, w1
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x9b]
               	cmp	w12, w1
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x9c]
               	cmp	w13, w1
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x9d]
               	cmp	w14, w1
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x9e]
               	cmp	w15, w1
               	b.ne	<addr>
               	ldrb	w1, [sp, #0x9f]
               	cmp	w0, w1
               	b.ne	<addr>
               	cmp	w0, #0x80
               	b.eq	<addr>
               	mov	x0, #0x14               // =20
               	add	sp, sp, #0xa0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	fmov	d3, d2
               	fneg	d3, d3
               	fmov	x0, d3
               	mov	d3, v2.d[1]
               	fneg	d3, d3
               	fmov	x1, d3
               	and	x2, x0, #0xff
               	ubfx	x3, x0, #8, #8
               	ubfx	x4, x0, #16, #8
               	ubfx	x5, x0, #24, #8
               	ubfx	x6, x0, #32, #8
               	ubfx	x7, x0, #40, #8
               	ubfx	x8, x0, #48, #8
               	lsr	x9, x0, #56
               	and	x10, x1, #0xff
               	ubfx	x11, x1, #8, #8
               	ubfx	x12, x1, #16, #8
               	ubfx	x13, x1, #24, #8
               	ubfx	x14, x1, #32, #8
               	ubfx	x15, x1, #40, #8
               	ubfx	x16, x1, #48, #8
               	str	x16, [sp, #0x78]
               	lsr	x16, x1, #56
               	str	x16, [sp, #0x70]
               	fmov	d3, d2
               	fneg	d3, d3
               	fmov	x0, d3
               	mov	d2, v2.d[1]
               	fneg	d2, d2
               	fmov	x1, d2
               	and	x16, x0, #0xff
               	str	x16, [sp, #0x68]
               	mov	x17, x16
               	cmp	w2, w17
               	b.eq	<addr>
               	mov	x0, #0x15               // =21
               	add	sp, sp, #0xa0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ubfx	x2, x0, #8, #8
               	cmp	w3, w2
               	b.ne	<addr>
               	ubfx	x2, x0, #16, #8
               	cmp	w4, w2
               	b.ne	<addr>
               	ubfx	x2, x0, #24, #8
               	cmp	w5, w2
               	b.ne	<addr>
               	ubfx	x2, x0, #32, #8
               	cmp	w6, w2
               	b.ne	<addr>
               	ubfx	x2, x0, #40, #8
               	cmp	w7, w2
               	b.ne	<addr>
               	ubfx	x2, x0, #48, #8
               	cmp	w8, w2
               	b.ne	<addr>
               	lsr	x0, x0, #56
               	cmp	w9, w0
               	b.ne	<addr>
               	and	x0, x1, #0xff
               	cmp	w10, w0
               	b.ne	<addr>
               	ubfx	x0, x1, #8, #8
               	cmp	w11, w0
               	b.ne	<addr>
               	ubfx	x0, x1, #16, #8
               	cmp	w12, w0
               	b.ne	<addr>
               	ubfx	x0, x1, #24, #8
               	cmp	w13, w0
               	b.ne	<addr>
               	ubfx	x0, x1, #32, #8
               	cmp	w14, w0
               	b.ne	<addr>
               	ubfx	x0, x1, #40, #8
               	cmp	w15, w0
               	b.ne	<addr>
               	ubfx	x0, x1, #48, #8
               	ldr	x16, [sp, #0x78]
               	cmp	w16, w0
               	b.ne	<addr>
               	lsr	x0, x1, #56
               	ldr	x16, [sp, #0x70]
               	cmp	w16, w0
               	b.ne	<addr>
               	fadd	v3.4s, v0.4s, v1.4s
               	fmov	s2, #2.00000000
               	fmov	s4, s3
               	fmul	s4, s4, s2
               	mov	s5, v3.s[1]
               	fmul	s5, s5, s2
               	mov	v4.s[1], v5.s[0]
               	mov	s5, v3.s[2]
               	fmul	s5, s5, s2
               	mov	v4.s[2], v5.s[0]
               	mov	s3, v3.s[3]
               	fmul	s3, s3, s2
               	mov	v16.16b, v4.16b
               	mov	v16.s[3], v3.s[0]
               	mov	v3.16b, v16.16b
               	fsub	v3.4s, v3.4s, v0.4s
               	str	q3, [sp, #0x40]
               	fmov	s3, s0
               	fmov	s4, s1
               	fadd	s3, s3, s4
               	fmov	s4, s0
               	fnmsub	s3, s3, s2, s4
               	str	s3, [sp, #0x90]
               	mov	s3, v0.s[1]
               	mov	s4, v1.s[1]
               	fadd	s3, s3, s4
               	mov	s4, v0.s[1]
               	fnmsub	s3, s3, s2, s4
               	str	s3, [sp, #0x94]
               	mov	s3, v0.s[2]
               	mov	s4, v1.s[2]
               	fadd	s3, s3, s4
               	mov	s4, v0.s[2]
               	fnmsub	s3, s3, s2, s4
               	str	s3, [sp, #0x98]
               	mov	s3, v0.s[3]
               	mov	s1, v1.s[3]
               	fadd	s1, s3, s1
               	mov	s0, v0.s[3]
               	fnmsub	s0, s1, s2, s0
               	str	s0, [sp, #0x9c]
               	ldrb	w0, [sp, #0x40]
               	ldrb	w1, [sp, #0x90]
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x16               // =22
               	add	sp, sp, #0xa0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w0, [sp, #0x41]
               	ldrb	w1, [sp, #0x91]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x42]
               	ldrb	w1, [sp, #0x92]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x43]
               	ldrb	w1, [sp, #0x93]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x44]
               	ldrb	w1, [sp, #0x94]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x45]
               	ldrb	w1, [sp, #0x95]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x46]
               	ldrb	w1, [sp, #0x96]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x47]
               	ldrb	w1, [sp, #0x97]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x48]
               	ldrb	w1, [sp, #0x98]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x49]
               	ldrb	w1, [sp, #0x99]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4a]
               	ldrb	w1, [sp, #0x9a]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4b]
               	ldrb	w1, [sp, #0x9b]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4c]
               	ldrb	w1, [sp, #0x9c]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4d]
               	ldrb	w1, [sp, #0x9d]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4e]
               	ldrb	w1, [sp, #0x9e]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4f]
               	ldrb	w1, [sp, #0x9f]
               	cmp	w0, w1
               	b.ne	<addr>
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0xa0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0xa                // =10
               	add	sp, sp, #0xa0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x9                // =9
               	add	sp, sp, #0xa0
               	ldp	x29, x30, [sp], #0x10
               	ret
