
gcc_vector_arith_float.aarch64:	file format elf64-littleaarch64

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

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0xa0
               	mov	x0, sp
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x0, sp, #0x10
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	q0, [x0]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	q3, [x0]
               	add	x0, sp, #0x20
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x0, sp, #0x40
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldr	q1, [sp]
               	ldr	q2, [sp, #0x10]
               	fadd	v4.4s, v1.4s, v2.4s
               	add	x1, sp, #0x60
               	str	q4, [sp, #0x60]
               	add	x2, sp, #0x90
               	fmov	s4, s1
               	fmov	s5, s2
               	fadd	s4, s4, s5
               	str	s4, [sp, #0x90]
               	mov	s4, v1.s[1]
               	mov	s5, v2.s[1]
               	fadd	s4, s4, s5
               	str	s4, [sp, #0x94]
               	mov	s1, v1.s[2]
               	mov	s2, v2.s[2]
               	fadd	s1, s1, s2
               	str	s1, [sp, #0x98]
               	ldr	s1, [sp, #0xc]
               	ldr	s2, [sp, #0x1c]
               	fadd	s1, s1, s2
               	str	s1, [sp, #0x9c]
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x1, x0]
               	ldrb	w4, [x2, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	ldr	q1, [sp]
               	ldr	q2, [sp, #0x10]
               	fsub	v4.4s, v1.4s, v2.4s
               	add	x1, sp, #0x60
               	str	q4, [sp, #0x60]
               	add	x2, sp, #0x90
               	fmov	s4, s1
               	fmov	s5, s2
               	fsub	s4, s4, s5
               	str	s4, [sp, #0x90]
               	mov	s4, v1.s[1]
               	mov	s5, v2.s[1]
               	fsub	s4, s4, s5
               	str	s4, [sp, #0x94]
               	mov	s1, v1.s[2]
               	mov	s2, v2.s[2]
               	fsub	s1, s1, s2
               	str	s1, [sp, #0x98]
               	ldr	s1, [sp, #0xc]
               	ldr	s2, [sp, #0x1c]
               	fsub	s1, s1, s2
               	str	s1, [sp, #0x9c]
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x1, x0]
               	ldrb	w4, [x2, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	ldr	q1, [sp]
               	ldr	q2, [sp, #0x10]
               	fmul	v4.4s, v1.4s, v2.4s
               	add	x1, sp, #0x60
               	str	q4, [sp, #0x60]
               	add	x2, sp, #0x90
               	fmov	s4, s1
               	fmov	s5, s2
               	fmul	s4, s4, s5
               	str	s4, [sp, #0x90]
               	mov	s4, v1.s[1]
               	mov	s5, v2.s[1]
               	fmul	s4, s4, s5
               	str	s4, [sp, #0x94]
               	mov	s1, v1.s[2]
               	mov	s2, v2.s[2]
               	fmul	s1, s1, s2
               	str	s1, [sp, #0x98]
               	ldr	s1, [sp, #0xc]
               	ldr	s2, [sp, #0x1c]
               	fmul	s1, s1, s2
               	str	s1, [sp, #0x9c]
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x1, x0]
               	ldrb	w4, [x2, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	ldr	q1, [sp]
               	ldr	q2, [sp, #0x10]
               	fdiv	v4.4s, v1.4s, v2.4s
               	add	x1, sp, #0x60
               	str	q4, [sp, #0x60]
               	add	x2, sp, #0x90
               	fmov	s4, s1
               	fmov	s5, s2
               	fdiv	s4, s4, s5
               	str	s4, [sp, #0x90]
               	mov	s4, v1.s[1]
               	mov	s5, v2.s[1]
               	fdiv	s4, s4, s5
               	str	s4, [sp, #0x94]
               	mov	s1, v1.s[2]
               	mov	s2, v2.s[2]
               	fdiv	s1, s1, s2
               	str	s1, [sp, #0x98]
               	ldr	s1, [sp, #0xc]
               	ldr	s2, [sp, #0x1c]
               	fdiv	s1, s1, s2
               	str	s1, [sp, #0x9c]
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x1, x0]
               	ldrb	w4, [x2, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	fadd	v1.2d, v0.2d, v3.2d
               	add	x1, sp, #0x60
               	str	q1, [sp, #0x60]
               	add	x2, sp, #0x90
               	fmov	d1, d0
               	fmov	d2, d3
               	fadd	d1, d1, d2
               	str	d1, [sp, #0x90]
               	mov	d1, v0.d[1]
               	mov	d2, v3.d[1]
               	fadd	d1, d1, d2
               	str	d1, [sp, #0x98]
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x1, x0]
               	ldrb	w4, [x2, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	fsub	v1.2d, v0.2d, v3.2d
               	add	x1, sp, #0x60
               	str	q1, [sp, #0x60]
               	add	x2, sp, #0x90
               	fmov	d1, d0
               	fmov	d2, d3
               	fsub	d1, d1, d2
               	str	d1, [sp, #0x90]
               	mov	d1, v0.d[1]
               	mov	d2, v3.d[1]
               	fsub	d1, d1, d2
               	str	d1, [sp, #0x98]
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x1, x0]
               	ldrb	w4, [x2, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	fmul	v1.2d, v0.2d, v3.2d
               	add	x1, sp, #0x60
               	str	q1, [sp, #0x60]
               	add	x2, sp, #0x90
               	fmov	d1, d0
               	fmov	d2, d3
               	fmul	d1, d1, d2
               	str	d1, [sp, #0x90]
               	mov	d1, v0.d[1]
               	mov	d2, v3.d[1]
               	fmul	d1, d1, d2
               	str	d1, [sp, #0x98]
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x1, x0]
               	ldrb	w4, [x2, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	fdiv	v1.2d, v0.2d, v3.2d
               	add	x1, sp, #0x60
               	str	q1, [sp, #0x60]
               	add	x2, sp, #0x90
               	fmov	d1, d0
               	fmov	d2, d3
               	fdiv	d1, d1, d2
               	str	d1, [sp, #0x90]
               	mov	d1, v0.d[1]
               	mov	d2, v3.d[1]
               	fdiv	d1, d1, d2
               	str	d1, [sp, #0x98]
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x1, x0]
               	ldrb	w4, [x2, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	ldr	q1, [sp, #0x20]
               	ldr	q2, [sp, #0x40]
               	fadd	v4.4s, v1.4s, v2.4s
               	ldr	q5, [sp, #0x30]
               	ldr	q6, [sp, #0x50]
               	fadd	v5.4s, v5.4s, v6.4s
               	add	x1, sp, #0x60
               	str	q4, [sp, #0x60]
               	str	q5, [sp, #0x70]
               	add	x2, sp, #0x80
               	fmov	s4, s1
               	fmov	s5, s2
               	fadd	s4, s4, s5
               	str	s4, [sp, #0x80]
               	mov	s1, v1.s[1]
               	mov	s2, v2.s[1]
               	fadd	s1, s1, s2
               	str	s1, [sp, #0x84]
               	ldr	s1, [sp, #0x28]
               	ldr	s2, [sp, #0x48]
               	fadd	s1, s1, s2
               	str	s1, [sp, #0x88]
               	ldr	s1, [sp, #0x2c]
               	ldr	s2, [sp, #0x4c]
               	fadd	s1, s1, s2
               	str	s1, [sp, #0x8c]
               	ldr	s1, [sp, #0x30]
               	ldr	s2, [sp, #0x50]
               	fadd	s1, s1, s2
               	str	s1, [sp, #0x90]
               	ldr	s1, [sp, #0x34]
               	ldr	s2, [sp, #0x54]
               	fadd	s1, s1, s2
               	str	s1, [sp, #0x94]
               	ldr	s1, [sp, #0x38]
               	ldr	s2, [sp, #0x58]
               	fadd	s1, s1, s2
               	str	s1, [sp, #0x98]
               	ldr	s1, [sp, #0x3c]
               	ldr	s2, [sp, #0x5c]
               	fadd	s1, s1, s2
               	str	s1, [sp, #0x9c]
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x1, x0]
               	ldrb	w4, [x2, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x20
               	b.lt	<addr>
               	ldr	q1, [sp, #0x20]
               	ldr	q2, [sp, #0x40]
               	fmul	v4.4s, v1.4s, v2.4s
               	ldr	q5, [sp, #0x30]
               	ldr	q6, [sp, #0x50]
               	fmul	v5.4s, v5.4s, v6.4s
               	add	x1, sp, #0x60
               	str	q4, [sp, #0x60]
               	str	q5, [sp, #0x70]
               	add	x2, sp, #0x80
               	fmov	s4, s1
               	fmov	s5, s2
               	fmul	s4, s4, s5
               	str	s4, [sp, #0x80]
               	mov	s1, v1.s[1]
               	mov	s2, v2.s[1]
               	fmul	s1, s1, s2
               	str	s1, [sp, #0x84]
               	ldr	s1, [sp, #0x28]
               	ldr	s2, [sp, #0x48]
               	fmul	s1, s1, s2
               	str	s1, [sp, #0x88]
               	ldr	s1, [sp, #0x2c]
               	ldr	s2, [sp, #0x4c]
               	fmul	s1, s1, s2
               	str	s1, [sp, #0x8c]
               	ldr	s1, [sp, #0x30]
               	ldr	s2, [sp, #0x50]
               	fmul	s1, s1, s2
               	str	s1, [sp, #0x90]
               	ldr	s1, [sp, #0x34]
               	ldr	s2, [sp, #0x54]
               	fmul	s1, s1, s2
               	str	s1, [sp, #0x94]
               	ldr	s1, [sp, #0x38]
               	ldr	s2, [sp, #0x58]
               	fmul	s1, s1, s2
               	str	s1, [sp, #0x98]
               	ldr	s1, [sp, #0x3c]
               	ldr	s2, [sp, #0x5c]
               	fmul	s1, s1, s2
               	str	s1, [sp, #0x9c]
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x1, x0]
               	ldrb	w4, [x2, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x20
               	b.lt	<addr>
               	fmov	s1, #2.50000000
               	ldr	s2, [sp]
               	fmul	s6, s2, s1
               	ldr	s4, [sp, #0x4]
               	fmul	s7, s4, s1
               	ldr	s5, [sp, #0x8]
               	fmul	s19, s5, s1
               	ldr	s20, [sp, #0xc]
               	fmul	s20, s20, s1
               	add	x1, sp, #0x60
               	str	s6, [sp, #0x60]
               	str	s7, [sp, #0x64]
               	str	s19, [sp, #0x68]
               	str	s20, [sp, #0x6c]
               	add	x2, sp, #0x90
               	fmul	s2, s2, s1
               	str	s2, [sp, #0x90]
               	fmul	s2, s4, s1
               	str	s2, [sp, #0x94]
               	fmul	s2, s5, s1
               	str	s2, [sp, #0x98]
               	ldr	s2, [sp, #0xc]
               	fmul	s1, s2, s1
               	str	s1, [sp, #0x9c]
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x1, x0]
               	ldrb	w4, [x2, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	fmov	s1, #3.00000000
               	ldr	s2, [sp]
               	fmul	s6, s2, s1
               	ldr	s4, [sp, #0x4]
               	fmul	s7, s4, s1
               	ldr	s5, [sp, #0x8]
               	fmul	s19, s5, s1
               	ldr	s20, [sp, #0xc]
               	fmul	s20, s20, s1
               	add	x1, sp, #0x60
               	str	s6, [sp, #0x60]
               	str	s7, [sp, #0x64]
               	str	s19, [sp, #0x68]
               	str	s20, [sp, #0x6c]
               	add	x2, sp, #0x90
               	fmul	s2, s2, s1
               	str	s2, [sp, #0x90]
               	fmul	s2, s4, s1
               	str	s2, [sp, #0x94]
               	fmul	s2, s5, s1
               	str	s2, [sp, #0x98]
               	ldr	s2, [sp, #0xc]
               	fmul	s1, s2, s1
               	str	s1, [sp, #0x9c]
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x1, x0]
               	ldrb	w4, [x2, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	fmov	d1, #4.00000000
               	fmov	d2, d0
               	fdiv	d2, d2, d1
               	mov	d4, v0.d[1]
               	fdiv	d4, d4, d1
               	add	x1, sp, #0x60
               	str	d2, [sp, #0x60]
               	str	d4, [sp, #0x68]
               	add	x2, sp, #0x90
               	fmov	d2, d0
               	fdiv	d2, d2, d1
               	str	d2, [sp, #0x90]
               	mov	d2, v0.d[1]
               	fdiv	d1, d2, d1
               	str	d1, [sp, #0x98]
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x1, x0]
               	ldrb	w4, [x2, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	fmov	d1, #3.00000000
               	fmov	d2, d0
               	fadd	d2, d2, d1
               	mov	d4, v0.d[1]
               	fadd	d4, d4, d1
               	add	x1, sp, #0x60
               	str	d2, [sp, #0x60]
               	str	d4, [sp, #0x68]
               	add	x2, sp, #0x90
               	fmov	d2, d0
               	fadd	d2, d2, d1
               	str	d2, [sp, #0x90]
               	mov	d2, v0.d[1]
               	fadd	d1, d2, d1
               	str	d1, [sp, #0x98]
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x1, x0]
               	ldrb	w4, [x2, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x0, sp
               	ldr	q1, [sp]
               	ldr	q2, [sp, #0x10]
               	fmul	v1.4s, v1.4s, v2.4s
               	add	x2, sp, #0x40
               	str	q1, [sp, #0x40]
               	add	x1, sp, #0x60
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldr	q1, [sp]
               	ldr	q2, [sp, #0x10]
               	fmul	v1.4s, v1.4s, v2.4s
               	str	q1, [sp, #0x60]
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x1, x0]
               	ldrb	w4, [x2, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x0, sp
               	ldr	q1, [sp]
               	ldr	q2, [sp, #0x10]
               	fadd	v1.4s, v1.4s, v2.4s
               	add	x2, sp, #0x40
               	str	q1, [sp, #0x40]
               	add	x1, sp, #0x60
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldr	q1, [sp]
               	ldr	q2, [sp, #0x10]
               	fadd	v1.4s, v1.4s, v2.4s
               	str	q1, [sp, #0x60]
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x1, x0]
               	ldrb	w4, [x2, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	fdiv	v1.2d, v0.2d, v3.2d
               	add	x1, sp, #0x40
               	str	q1, [sp, #0x40]
               	add	x2, sp, #0x60
               	fdiv	v1.2d, v0.2d, v3.2d
               	str	q1, [sp, #0x60]
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x0, sp
               	add	x1, sp, #0x40
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	fmov	s1, #2.00000000
               	ldr	s2, [sp]
               	fmul	s6, s2, s1
               	ldr	s3, [sp, #0x4]
               	fmul	s7, s3, s1
               	ldr	s4, [sp, #0x8]
               	fmul	s19, s4, s1
               	ldr	s5, [sp, #0xc]
               	fmul	s20, s5, s1
               	str	s6, [sp, #0x40]
               	str	s7, [sp, #0x44]
               	str	s19, [sp, #0x48]
               	str	s20, [sp, #0x4c]
               	fmul	s2, s2, s1
               	fmul	s3, s3, s1
               	fmul	s4, s4, s1
               	fmul	s1, s5, s1
               	add	x2, sp, #0x60
               	str	s2, [sp, #0x60]
               	str	s3, [sp, #0x64]
               	str	s4, [sp, #0x68]
               	str	s1, [sp, #0x6c]
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x1, x0]
               	ldrb	w4, [x2, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	ldr	s1, [sp]
               	fneg	s4, s1
               	ldr	s2, [sp, #0x4]
               	fneg	s5, s2
               	ldr	s3, [sp, #0x8]
               	fneg	s6, s3
               	ldr	s7, [sp, #0xc]
               	fneg	s7, s7
               	add	x1, sp, #0x60
               	str	s4, [sp, #0x60]
               	str	s5, [sp, #0x64]
               	str	s6, [sp, #0x68]
               	str	s7, [sp, #0x6c]
               	add	x2, sp, #0x90
               	fneg	s1, s1
               	str	s1, [sp, #0x90]
               	fneg	s1, s2
               	str	s1, [sp, #0x94]
               	fneg	s1, s3
               	str	s1, [sp, #0x98]
               	ldr	s1, [sp, #0xc]
               	fneg	s1, s1
               	str	s1, [sp, #0x9c]
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x1, x0]
               	ldrb	w4, [x2, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	ldrb	w0, [sp, #0x6f]
               	cmp	w0, #0x80
               	b.eq	<addr>
               	mov	x0, #0x14               // =20
               	add	sp, sp, #0xa0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	fmov	d1, d0
               	fneg	d1, d1
               	mov	d2, v0.d[1]
               	fneg	d2, d2
               	add	x2, sp, #0x60
               	str	d1, [sp, #0x60]
               	str	d2, [sp, #0x68]
               	add	x1, sp, #0x90
               	fmov	d1, d0
               	fneg	d1, d1
               	str	d1, [sp, #0x90]
               	mov	d0, v0.d[1]
               	fneg	d0, d0
               	str	d0, [sp, #0x98]
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x3, sp
               	add	x4, sp, #0x10
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x10]
               	fadd	v1.4s, v0.4s, v1.4s
               	fmov	s0, #2.00000000
               	fmov	s2, s1
               	fmul	s2, s2, s0
               	mov	s3, v1.s[1]
               	fmul	s3, s3, s0
               	mov	v2.s[1], v3.s[0]
               	mov	s3, v1.s[2]
               	fmul	s3, s3, s0
               	mov	v2.s[2], v3.s[0]
               	mov	s1, v1.s[3]
               	fmul	s1, s1, s0
               	mov	v16.16b, v2.16b
               	mov	v16.s[3], v1.s[0]
               	mov	v1.16b, v16.16b
               	ldr	q2, [sp]
               	fsub	v1.4s, v1.4s, v2.4s
               	str	q1, [sp, #0x60]
               	mov	x0, #0x0                // =0
               	ldr	s1, [x3, x0, lsl #2]
               	ldr	s2, [x4, x0, lsl #2]
               	fadd	s2, s1, s2
               	fnmsub	s1, s2, s0, s1
               	str	s1, [x1, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	add	x1, sp, #0x60
               	add	x2, sp, #0x90
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x1, x0]
               	ldrb	w4, [x2, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0xa0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x16               // =22
               	add	sp, sp, #0xa0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x15               // =21
               	add	sp, sp, #0xa0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x13               // =19
               	add	sp, sp, #0xa0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x12               // =18
               	add	sp, sp, #0xa0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x11               // =17
               	add	sp, sp, #0xa0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x10               // =16
               	add	sp, sp, #0xa0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0xf                // =15
               	add	sp, sp, #0xa0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0xe                // =14
               	add	sp, sp, #0xa0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0xd                // =13
               	add	sp, sp, #0xa0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0xc                // =12
               	add	sp, sp, #0xa0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0xb                // =11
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
               	mov	x0, #0x8                // =8
               	add	sp, sp, #0xa0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x7                // =7
               	add	sp, sp, #0xa0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x6                // =6
               	add	sp, sp, #0xa0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0xa0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0xa0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0xa0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0xa0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0xa0
               	ldp	x29, x30, [sp], #0x10
               	ret
