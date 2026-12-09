
gcc_vector_arith_ops.aarch64:	file format elf64-littleaarch64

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
               	sub	sp, sp, #0x1b0
               	mov	x1, sp
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	add	x2, sp, #0x10
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	add	x0, sp, #0x20
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	ldp	x16, x17, [x3]
               	stp	x16, x17, [x0]
               	add	x0, sp, #0x30
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	ldp	x16, x17, [x3]
               	stp	x16, x17, [x0]
               	add	x0, sp, #0x40
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	ldp	x16, x17, [x3]
               	stp	x16, x17, [x0]
               	add	x0, sp, #0x50
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	ldp	x16, x17, [x3]
               	stp	x16, x17, [x0]
               	add	x0, sp, #0x60
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	ldp	x16, x17, [x3]
               	stp	x16, x17, [x0]
               	add	x0, sp, #0x70
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	ldp	x16, x17, [x3]
               	stp	x16, x17, [x0]
               	add	x0, sp, #0x80
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	ldp	x16, x17, [x3]
               	stp	x16, x17, [x0]
               	add	x0, sp, #0x90
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	ldp	x16, x17, [x3]
               	stp	x16, x17, [x0]
               	add	x0, sp, #0xa0
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	ldp	x16, x17, [x3]
               	stp	x16, x17, [x0]
               	add	x0, sp, #0xb0
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	ldp	x16, x17, [x3]
               	stp	x16, x17, [x0]
               	add	x0, sp, #0xc0
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	ldp	x16, x17, [x3]
               	stp	x16, x17, [x0]
               	add	x0, sp, #0xd0
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	ldp	x16, x17, [x3]
               	stp	x16, x17, [x0]
               	add	x0, sp, #0xe0
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	ldp	x16, x17, [x3]
               	stp	x16, x17, [x0]
               	add	x0, sp, #0xf0
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	ldp	x16, x17, [x3]
               	stp	x16, x17, [x0]
               	add	x0, sp, #0x178
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	ldr	x16, [x3]
               	str	x16, [x0]
               	add	x0, sp, #0x180
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	ldr	x16, [x3]
               	str	x16, [x0]
               	add	x0, sp, #0x100
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	ldp	x16, x17, [x3]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x3, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x0, sp, #0x120
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	ldp	x16, x17, [x3]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x3, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x10]
               	add	v0.16b, v0.16b, v1.16b
               	str	q0, [sp, #0x140]
               	mov	x0, #0x0                // =0
               	add	x3, sp, #0x1a0
               	ldrb	w4, [x1, x0]
               	ldrb	w5, [x2, x0]
               	add	x4, x4, x5
               	and	x4, x4, #0xff
               	strb	w4, [x3, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x2, sp, #0x140
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x4, sp
               	add	x5, sp, #0x10
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x10]
               	sub	v0.16b, v0.16b, v1.16b
               	str	q0, [sp, #0x140]
               	mov	x0, #0x0                // =0
               	ldrb	w2, [x4, x0]
               	ldrb	w3, [x5, x0]
               	sub	x2, x2, x3
               	and	x2, x2, #0xff
               	strb	w2, [x1, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x2, sp, #0x140
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x4, sp
               	add	x5, sp, #0x10
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x10]
               	mul	v0.16b, v0.16b, v1.16b
               	str	q0, [sp, #0x140]
               	mov	x0, #0x0                // =0
               	ldrb	w2, [x4, x0]
               	ldrb	w3, [x5, x0]
               	mul	x2, x2, x3
               	and	x2, x2, #0xff
               	strb	w2, [x1, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x2, sp, #0x140
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x4, sp
               	add	x5, sp, #0x10
               	add	x0, sp, #0x140
               	ldrb	w2, [sp]
               	ldrb	w3, [sp, #0x10]
               	udiv	w2, w2, w3
               	strb	w2, [sp, #0x140]
               	ldrb	w2, [sp, #0x1]
               	ldrb	w3, [sp, #0x11]
               	udiv	w2, w2, w3
               	strb	w2, [sp, #0x141]
               	ldrb	w2, [sp, #0x2]
               	ldrb	w3, [sp, #0x12]
               	udiv	w2, w2, w3
               	strb	w2, [sp, #0x142]
               	ldrb	w2, [sp, #0x3]
               	ldrb	w3, [sp, #0x13]
               	udiv	w2, w2, w3
               	strb	w2, [sp, #0x143]
               	ldrb	w2, [sp, #0x4]
               	ldrb	w3, [sp, #0x14]
               	udiv	w2, w2, w3
               	strb	w2, [sp, #0x144]
               	ldrb	w2, [sp, #0x5]
               	ldrb	w3, [sp, #0x15]
               	udiv	w2, w2, w3
               	strb	w2, [sp, #0x145]
               	ldrb	w2, [sp, #0x6]
               	ldrb	w3, [sp, #0x16]
               	udiv	w2, w2, w3
               	strb	w2, [sp, #0x146]
               	ldrb	w2, [sp, #0x7]
               	ldrb	w3, [sp, #0x17]
               	udiv	w2, w2, w3
               	strb	w2, [sp, #0x147]
               	ldrb	w2, [sp, #0x8]
               	ldrb	w3, [sp, #0x18]
               	udiv	w2, w2, w3
               	strb	w2, [sp, #0x148]
               	ldrb	w2, [sp, #0x9]
               	ldrb	w3, [sp, #0x19]
               	udiv	w2, w2, w3
               	strb	w2, [sp, #0x149]
               	ldrb	w2, [sp, #0xa]
               	ldrb	w3, [sp, #0x1a]
               	udiv	w2, w2, w3
               	strb	w2, [sp, #0x14a]
               	ldrb	w2, [sp, #0xb]
               	ldrb	w3, [sp, #0x1b]
               	udiv	w2, w2, w3
               	strb	w2, [sp, #0x14b]
               	ldrb	w2, [sp, #0xc]
               	ldrb	w3, [sp, #0x1c]
               	udiv	w2, w2, w3
               	strb	w2, [sp, #0x14c]
               	ldrb	w2, [sp, #0xd]
               	ldrb	w3, [sp, #0x1d]
               	udiv	w2, w2, w3
               	strb	w2, [sp, #0x14d]
               	ldrb	w2, [sp, #0xe]
               	ldrb	w3, [sp, #0x1e]
               	udiv	w2, w2, w3
               	strb	w2, [sp, #0x14e]
               	ldrb	w2, [sp, #0xf]
               	ldrb	w3, [sp, #0x1f]
               	udiv	w2, w2, w3
               	strb	w2, [sp, #0x14f]
               	add	x2, sp, #0x160
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	mov	x0, #0x0                // =0
               	ldrb	w2, [x4, x0]
               	ldrb	w3, [x5, x0]
               	sdiv	w2, w2, w3
               	and	x2, x2, #0xff
               	strb	w2, [x1, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x2, sp, #0x160
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x4, sp
               	add	x5, sp, #0x10
               	add	x0, sp, #0x140
               	ldrb	w2, [sp]
               	ldrb	w3, [sp, #0x10]
               	udiv	w17, w2, w3
               	msub	w2, w17, w3, w2
               	strb	w2, [sp, #0x140]
               	ldrb	w2, [sp, #0x1]
               	ldrb	w3, [sp, #0x11]
               	udiv	w17, w2, w3
               	msub	w2, w17, w3, w2
               	strb	w2, [sp, #0x141]
               	ldrb	w2, [sp, #0x2]
               	ldrb	w3, [sp, #0x12]
               	udiv	w17, w2, w3
               	msub	w2, w17, w3, w2
               	strb	w2, [sp, #0x142]
               	ldrb	w2, [sp, #0x3]
               	ldrb	w3, [sp, #0x13]
               	udiv	w17, w2, w3
               	msub	w2, w17, w3, w2
               	strb	w2, [sp, #0x143]
               	ldrb	w2, [sp, #0x4]
               	ldrb	w3, [sp, #0x14]
               	udiv	w17, w2, w3
               	msub	w2, w17, w3, w2
               	strb	w2, [sp, #0x144]
               	ldrb	w2, [sp, #0x5]
               	ldrb	w3, [sp, #0x15]
               	udiv	w17, w2, w3
               	msub	w2, w17, w3, w2
               	strb	w2, [sp, #0x145]
               	ldrb	w2, [sp, #0x6]
               	ldrb	w3, [sp, #0x16]
               	udiv	w17, w2, w3
               	msub	w2, w17, w3, w2
               	strb	w2, [sp, #0x146]
               	ldrb	w2, [sp, #0x7]
               	ldrb	w3, [sp, #0x17]
               	udiv	w17, w2, w3
               	msub	w2, w17, w3, w2
               	strb	w2, [sp, #0x147]
               	ldrb	w2, [sp, #0x8]
               	ldrb	w3, [sp, #0x18]
               	udiv	w17, w2, w3
               	msub	w2, w17, w3, w2
               	strb	w2, [sp, #0x148]
               	ldrb	w2, [sp, #0x9]
               	ldrb	w3, [sp, #0x19]
               	udiv	w17, w2, w3
               	msub	w2, w17, w3, w2
               	strb	w2, [sp, #0x149]
               	ldrb	w2, [sp, #0xa]
               	ldrb	w3, [sp, #0x1a]
               	udiv	w17, w2, w3
               	msub	w2, w17, w3, w2
               	strb	w2, [sp, #0x14a]
               	ldrb	w2, [sp, #0xb]
               	ldrb	w3, [sp, #0x1b]
               	udiv	w17, w2, w3
               	msub	w2, w17, w3, w2
               	strb	w2, [sp, #0x14b]
               	ldrb	w2, [sp, #0xc]
               	ldrb	w3, [sp, #0x1c]
               	udiv	w17, w2, w3
               	msub	w2, w17, w3, w2
               	strb	w2, [sp, #0x14c]
               	ldrb	w2, [sp, #0xd]
               	ldrb	w3, [sp, #0x1d]
               	udiv	w17, w2, w3
               	msub	w2, w17, w3, w2
               	strb	w2, [sp, #0x14d]
               	ldrb	w2, [sp, #0xe]
               	ldrb	w3, [sp, #0x1e]
               	udiv	w17, w2, w3
               	msub	w2, w17, w3, w2
               	strb	w2, [sp, #0x14e]
               	ldrb	w2, [sp, #0xf]
               	ldrb	w3, [sp, #0x1f]
               	udiv	w17, w2, w3
               	msub	w2, w17, w3, w2
               	strb	w2, [sp, #0x14f]
               	add	x2, sp, #0x160
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	mov	x0, #0x0                // =0
               	ldrb	w2, [x4, x0]
               	ldrb	w3, [x5, x0]
               	sdiv	w17, w2, w3
               	msub	w2, w17, w3, w2
               	and	x2, x2, #0xff
               	strb	w2, [x1, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x2, sp, #0x160
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x4, sp
               	add	x5, sp, #0x10
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x10]
               	and	v0.16b, v0.16b, v1.16b
               	str	q0, [sp, #0x140]
               	mov	x0, #0x0                // =0
               	ldrb	w2, [x4, x0]
               	ldrb	w3, [x5, x0]
               	and	x2, x2, x3
               	strb	w2, [x1, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x2, sp, #0x140
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x4, sp
               	add	x5, sp, #0x10
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x10]
               	orr	v0.16b, v0.16b, v1.16b
               	str	q0, [sp, #0x140]
               	mov	x0, #0x0                // =0
               	ldrb	w2, [x4, x0]
               	ldrb	w3, [x5, x0]
               	orr	x2, x2, x3
               	strb	w2, [x1, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x2, sp, #0x140
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x4, sp
               	add	x5, sp, #0x10
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x10]
               	eor	v0.16b, v0.16b, v1.16b
               	str	q0, [sp, #0x140]
               	mov	x0, #0x0                // =0
               	ldrb	w2, [x4, x0]
               	ldrb	w3, [x5, x0]
               	eor	x2, x2, x3
               	strb	w2, [x1, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x2, sp, #0x140
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x4, sp, #0x20
               	add	x5, sp, #0x30
               	ldr	q0, [sp, #0x20]
               	ldr	q1, [sp, #0x30]
               	add	v0.16b, v0.16b, v1.16b
               	str	q0, [sp, #0x140]
               	mov	x0, #0x0                // =0
               	ldrsb	x2, [x4, x0]
               	ldrsb	x3, [x5, x0]
               	add	x2, x2, x3
               	strb	w2, [x1, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x2, sp, #0x140
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x4, sp, #0x20
               	add	x5, sp, #0x30
               	ldr	q0, [sp, #0x20]
               	ldr	q1, [sp, #0x30]
               	sub	v0.16b, v0.16b, v1.16b
               	str	q0, [sp, #0x140]
               	mov	x0, #0x0                // =0
               	ldrsb	x2, [x4, x0]
               	ldrsb	x3, [x5, x0]
               	sub	x2, x2, x3
               	strb	w2, [x1, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x2, sp, #0x140
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x4, sp, #0x20
               	add	x5, sp, #0x30
               	ldr	q0, [sp, #0x20]
               	ldr	q1, [sp, #0x30]
               	mul	v0.16b, v0.16b, v1.16b
               	str	q0, [sp, #0x140]
               	mov	x0, #0x0                // =0
               	ldrsb	x2, [x4, x0]
               	ldrsb	x3, [x5, x0]
               	mul	x2, x2, x3
               	strb	w2, [x1, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x2, sp, #0x140
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x4, sp, #0x20
               	add	x5, sp, #0x30
               	add	x0, sp, #0x140
               	ldrsb	x2, [sp, #0x20]
               	ldrsb	x3, [sp, #0x30]
               	sdiv	x2, x2, x3
               	strb	w2, [sp, #0x140]
               	ldrsb	x2, [sp, #0x21]
               	ldrsb	x3, [sp, #0x31]
               	sdiv	x2, x2, x3
               	strb	w2, [sp, #0x141]
               	ldrsb	x2, [sp, #0x22]
               	ldrsb	x3, [sp, #0x32]
               	sdiv	x2, x2, x3
               	strb	w2, [sp, #0x142]
               	ldrsb	x2, [sp, #0x23]
               	ldrsb	x3, [sp, #0x33]
               	sdiv	x2, x2, x3
               	strb	w2, [sp, #0x143]
               	ldrsb	x2, [sp, #0x24]
               	ldrsb	x3, [sp, #0x34]
               	sdiv	x2, x2, x3
               	strb	w2, [sp, #0x144]
               	ldrsb	x2, [sp, #0x25]
               	ldrsb	x3, [sp, #0x35]
               	sdiv	x2, x2, x3
               	strb	w2, [sp, #0x145]
               	ldrsb	x2, [sp, #0x26]
               	ldrsb	x3, [sp, #0x36]
               	sdiv	x2, x2, x3
               	strb	w2, [sp, #0x146]
               	ldrsb	x2, [sp, #0x27]
               	ldrsb	x3, [sp, #0x37]
               	sdiv	x2, x2, x3
               	strb	w2, [sp, #0x147]
               	ldrsb	x2, [sp, #0x28]
               	ldrsb	x3, [sp, #0x38]
               	sdiv	x2, x2, x3
               	strb	w2, [sp, #0x148]
               	ldrsb	x2, [sp, #0x29]
               	ldrsb	x3, [sp, #0x39]
               	sdiv	x2, x2, x3
               	strb	w2, [sp, #0x149]
               	ldrsb	x2, [sp, #0x2a]
               	ldrsb	x3, [sp, #0x3a]
               	sdiv	x2, x2, x3
               	strb	w2, [sp, #0x14a]
               	ldrsb	x2, [sp, #0x2b]
               	ldrsb	x3, [sp, #0x3b]
               	sdiv	x2, x2, x3
               	strb	w2, [sp, #0x14b]
               	ldrsb	x2, [sp, #0x2c]
               	ldrsb	x3, [sp, #0x3c]
               	sdiv	x2, x2, x3
               	strb	w2, [sp, #0x14c]
               	ldrsb	x2, [sp, #0x2d]
               	ldrsb	x3, [sp, #0x3d]
               	sdiv	x2, x2, x3
               	strb	w2, [sp, #0x14d]
               	ldrsb	x2, [sp, #0x2e]
               	ldrsb	x3, [sp, #0x3e]
               	sdiv	x2, x2, x3
               	strb	w2, [sp, #0x14e]
               	ldrsb	x2, [sp, #0x2f]
               	ldrsb	x3, [sp, #0x3f]
               	sdiv	x2, x2, x3
               	strb	w2, [sp, #0x14f]
               	add	x2, sp, #0x160
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	mov	x0, #0x0                // =0
               	ldrsb	x2, [x4, x0]
               	ldrsb	x3, [x5, x0]
               	sdiv	w2, w2, w3
               	strb	w2, [x1, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x2, sp, #0x160
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x4, sp, #0x20
               	add	x5, sp, #0x30
               	add	x0, sp, #0x140
               	ldrsb	x2, [sp, #0x20]
               	ldrsb	x3, [sp, #0x30]
               	sdiv	x17, x2, x3
               	msub	x2, x17, x3, x2
               	strb	w2, [sp, #0x140]
               	ldrsb	x2, [sp, #0x21]
               	ldrsb	x3, [sp, #0x31]
               	sdiv	x17, x2, x3
               	msub	x2, x17, x3, x2
               	strb	w2, [sp, #0x141]
               	ldrsb	x2, [sp, #0x22]
               	ldrsb	x3, [sp, #0x32]
               	sdiv	x17, x2, x3
               	msub	x2, x17, x3, x2
               	strb	w2, [sp, #0x142]
               	ldrsb	x2, [sp, #0x23]
               	ldrsb	x3, [sp, #0x33]
               	sdiv	x17, x2, x3
               	msub	x2, x17, x3, x2
               	strb	w2, [sp, #0x143]
               	ldrsb	x2, [sp, #0x24]
               	ldrsb	x3, [sp, #0x34]
               	sdiv	x17, x2, x3
               	msub	x2, x17, x3, x2
               	strb	w2, [sp, #0x144]
               	ldrsb	x2, [sp, #0x25]
               	ldrsb	x3, [sp, #0x35]
               	sdiv	x17, x2, x3
               	msub	x2, x17, x3, x2
               	strb	w2, [sp, #0x145]
               	ldrsb	x2, [sp, #0x26]
               	ldrsb	x3, [sp, #0x36]
               	sdiv	x17, x2, x3
               	msub	x2, x17, x3, x2
               	strb	w2, [sp, #0x146]
               	ldrsb	x2, [sp, #0x27]
               	ldrsb	x3, [sp, #0x37]
               	sdiv	x17, x2, x3
               	msub	x2, x17, x3, x2
               	strb	w2, [sp, #0x147]
               	ldrsb	x2, [sp, #0x28]
               	ldrsb	x3, [sp, #0x38]
               	sdiv	x17, x2, x3
               	msub	x2, x17, x3, x2
               	strb	w2, [sp, #0x148]
               	ldrsb	x2, [sp, #0x29]
               	ldrsb	x3, [sp, #0x39]
               	sdiv	x17, x2, x3
               	msub	x2, x17, x3, x2
               	strb	w2, [sp, #0x149]
               	ldrsb	x2, [sp, #0x2a]
               	ldrsb	x3, [sp, #0x3a]
               	sdiv	x17, x2, x3
               	msub	x2, x17, x3, x2
               	strb	w2, [sp, #0x14a]
               	ldrsb	x2, [sp, #0x2b]
               	ldrsb	x3, [sp, #0x3b]
               	sdiv	x17, x2, x3
               	msub	x2, x17, x3, x2
               	strb	w2, [sp, #0x14b]
               	ldrsb	x2, [sp, #0x2c]
               	ldrsb	x3, [sp, #0x3c]
               	sdiv	x17, x2, x3
               	msub	x2, x17, x3, x2
               	strb	w2, [sp, #0x14c]
               	ldrsb	x2, [sp, #0x2d]
               	ldrsb	x3, [sp, #0x3d]
               	sdiv	x17, x2, x3
               	msub	x2, x17, x3, x2
               	strb	w2, [sp, #0x14d]
               	ldrsb	x2, [sp, #0x2e]
               	ldrsb	x3, [sp, #0x3e]
               	sdiv	x17, x2, x3
               	msub	x2, x17, x3, x2
               	strb	w2, [sp, #0x14e]
               	ldrsb	x2, [sp, #0x2f]
               	ldrsb	x3, [sp, #0x3f]
               	sdiv	x17, x2, x3
               	msub	x2, x17, x3, x2
               	strb	w2, [sp, #0x14f]
               	add	x2, sp, #0x160
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	mov	x0, #0x0                // =0
               	ldrsb	x2, [x4, x0]
               	ldrsb	x3, [x5, x0]
               	sdiv	w17, w2, w3
               	msub	w2, w17, w3, w2
               	strb	w2, [x1, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x2, sp, #0x160
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x4, sp, #0x20
               	add	x5, sp, #0x30
               	ldr	q0, [sp, #0x20]
               	ldr	q1, [sp, #0x30]
               	and	v0.16b, v0.16b, v1.16b
               	str	q0, [sp, #0x140]
               	mov	x0, #0x0                // =0
               	ldrsb	x2, [x4, x0]
               	ldrsb	x3, [x5, x0]
               	and	x2, x2, x3
               	strb	w2, [x1, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x2, sp, #0x140
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x4, sp, #0x40
               	add	x5, sp, #0x50
               	ldr	q0, [sp, #0x40]
               	ldr	q1, [sp, #0x50]
               	add	v0.8h, v0.8h, v1.8h
               	str	q0, [sp, #0x140]
               	mov	x0, #0x0                // =0
               	ldrh	w2, [x4, x0, lsl #1]
               	ldrh	w3, [x5, x0, lsl #1]
               	add	x2, x2, x3
               	and	x2, x2, #0xffff
               	strh	w2, [x1, x0, lsl #1]
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lt	<addr>
               	add	x2, sp, #0x140
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x4, sp, #0x40
               	add	x5, sp, #0x50
               	ldr	q0, [sp, #0x40]
               	ldr	q1, [sp, #0x50]
               	sub	v0.8h, v0.8h, v1.8h
               	str	q0, [sp, #0x140]
               	mov	x0, #0x0                // =0
               	ldrh	w2, [x4, x0, lsl #1]
               	ldrh	w3, [x5, x0, lsl #1]
               	sub	x2, x2, x3
               	and	x2, x2, #0xffff
               	strh	w2, [x1, x0, lsl #1]
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lt	<addr>
               	add	x2, sp, #0x140
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x4, sp, #0x40
               	add	x5, sp, #0x50
               	ldr	q0, [sp, #0x40]
               	ldr	q1, [sp, #0x50]
               	mul	v0.8h, v0.8h, v1.8h
               	str	q0, [sp, #0x140]
               	mov	x0, #0x0                // =0
               	ldrh	w2, [x4, x0, lsl #1]
               	ldrh	w3, [x5, x0, lsl #1]
               	mul	x2, x2, x3
               	and	x2, x2, #0xffff
               	strh	w2, [x1, x0, lsl #1]
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lt	<addr>
               	add	x2, sp, #0x140
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x4, sp, #0x40
               	add	x5, sp, #0x50
               	ldrh	w0, [sp, #0x40]
               	ldrh	w2, [sp, #0x50]
               	udiv	w0, w0, w2
               	ldrh	w2, [sp, #0x42]
               	ldrh	w3, [sp, #0x52]
               	udiv	w2, w2, w3
               	ldrh	w3, [sp, #0x44]
               	ldrh	w6, [sp, #0x54]
               	udiv	w3, w3, w6
               	ldrh	w6, [sp, #0x46]
               	ldrh	w7, [sp, #0x56]
               	udiv	w6, w6, w7
               	ldrh	w7, [sp, #0x48]
               	ldrh	w8, [sp, #0x58]
               	udiv	w7, w7, w8
               	ldrh	w8, [sp, #0x4a]
               	ldrh	w9, [sp, #0x5a]
               	udiv	w8, w8, w9
               	ldrh	w9, [sp, #0x4c]
               	ldrh	w10, [sp, #0x5c]
               	udiv	w9, w9, w10
               	ldrh	w10, [sp, #0x4e]
               	ldrh	w11, [sp, #0x5e]
               	udiv	w10, w10, w11
               	strh	w0, [sp, #0x140]
               	strh	w2, [sp, #0x142]
               	strh	w3, [sp, #0x144]
               	strh	w6, [sp, #0x146]
               	strh	w7, [sp, #0x148]
               	strh	w8, [sp, #0x14a]
               	strh	w9, [sp, #0x14c]
               	strh	w10, [sp, #0x14e]
               	mov	x0, #0x0                // =0
               	ldrh	w2, [x4, x0, lsl #1]
               	ldrh	w3, [x5, x0, lsl #1]
               	sdiv	w2, w2, w3
               	and	x2, x2, #0xffff
               	strh	w2, [x1, x0, lsl #1]
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lt	<addr>
               	add	x2, sp, #0x140
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x4, sp, #0x40
               	add	x5, sp, #0x50
               	ldrh	w0, [sp, #0x40]
               	ldrh	w2, [sp, #0x50]
               	udiv	w17, w0, w2
               	msub	w0, w17, w2, w0
               	ldrh	w2, [sp, #0x42]
               	ldrh	w3, [sp, #0x52]
               	udiv	w17, w2, w3
               	msub	w2, w17, w3, w2
               	ldrh	w3, [sp, #0x44]
               	ldrh	w6, [sp, #0x54]
               	udiv	w17, w3, w6
               	msub	w3, w17, w6, w3
               	ldrh	w6, [sp, #0x46]
               	ldrh	w7, [sp, #0x56]
               	udiv	w17, w6, w7
               	msub	w6, w17, w7, w6
               	ldrh	w7, [sp, #0x48]
               	ldrh	w8, [sp, #0x58]
               	udiv	w17, w7, w8
               	msub	w7, w17, w8, w7
               	ldrh	w8, [sp, #0x4a]
               	ldrh	w9, [sp, #0x5a]
               	udiv	w17, w8, w9
               	msub	w8, w17, w9, w8
               	ldrh	w9, [sp, #0x4c]
               	ldrh	w10, [sp, #0x5c]
               	udiv	w17, w9, w10
               	msub	w9, w17, w10, w9
               	ldrh	w10, [sp, #0x4e]
               	ldrh	w11, [sp, #0x5e]
               	udiv	w17, w10, w11
               	msub	w10, w17, w11, w10
               	strh	w0, [sp, #0x140]
               	strh	w2, [sp, #0x142]
               	strh	w3, [sp, #0x144]
               	strh	w6, [sp, #0x146]
               	strh	w7, [sp, #0x148]
               	strh	w8, [sp, #0x14a]
               	strh	w9, [sp, #0x14c]
               	strh	w10, [sp, #0x14e]
               	mov	x0, #0x0                // =0
               	ldrh	w2, [x4, x0, lsl #1]
               	ldrh	w3, [x5, x0, lsl #1]
               	sdiv	w17, w2, w3
               	msub	w2, w17, w3, w2
               	and	x2, x2, #0xffff
               	strh	w2, [x1, x0, lsl #1]
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lt	<addr>
               	add	x2, sp, #0x140
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x4, sp, #0x60
               	add	x5, sp, #0x70
               	ldr	q0, [sp, #0x60]
               	ldr	q1, [sp, #0x70]
               	add	v0.8h, v0.8h, v1.8h
               	str	q0, [sp, #0x140]
               	mov	x0, #0x0                // =0
               	ldrsh	x2, [x4, x0, lsl #1]
               	ldrsh	x3, [x5, x0, lsl #1]
               	add	x2, x2, x3
               	strh	w2, [x1, x0, lsl #1]
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lt	<addr>
               	add	x2, sp, #0x140
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x4, sp, #0x60
               	add	x5, sp, #0x70
               	ldr	q0, [sp, #0x60]
               	ldr	q1, [sp, #0x70]
               	sub	v0.8h, v0.8h, v1.8h
               	str	q0, [sp, #0x140]
               	mov	x0, #0x0                // =0
               	ldrsh	x2, [x4, x0, lsl #1]
               	ldrsh	x3, [x5, x0, lsl #1]
               	sub	x2, x2, x3
               	strh	w2, [x1, x0, lsl #1]
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lt	<addr>
               	add	x2, sp, #0x140
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x4, sp, #0x60
               	add	x5, sp, #0x70
               	ldr	q0, [sp, #0x60]
               	ldr	q1, [sp, #0x70]
               	mul	v0.8h, v0.8h, v1.8h
               	str	q0, [sp, #0x140]
               	mov	x0, #0x0                // =0
               	ldrsh	x2, [x4, x0, lsl #1]
               	ldrsh	x3, [x5, x0, lsl #1]
               	mul	x2, x2, x3
               	strh	w2, [x1, x0, lsl #1]
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lt	<addr>
               	add	x2, sp, #0x140
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x4, sp, #0x60
               	add	x5, sp, #0x70
               	ldrsh	x0, [sp, #0x60]
               	ldrsh	x2, [sp, #0x70]
               	sdiv	x0, x0, x2
               	ldrsh	x2, [sp, #0x62]
               	ldrsh	x3, [sp, #0x72]
               	sdiv	x2, x2, x3
               	ldrsh	x3, [sp, #0x64]
               	ldrsh	x6, [sp, #0x74]
               	sdiv	x3, x3, x6
               	ldrsh	x6, [sp, #0x66]
               	ldrsh	x7, [sp, #0x76]
               	sdiv	x6, x6, x7
               	ldrsh	x7, [sp, #0x68]
               	ldrsh	x8, [sp, #0x78]
               	sdiv	x7, x7, x8
               	ldrsh	x8, [sp, #0x6a]
               	ldrsh	x9, [sp, #0x7a]
               	sdiv	x8, x8, x9
               	ldrsh	x9, [sp, #0x6c]
               	ldrsh	x10, [sp, #0x7c]
               	sdiv	x9, x9, x10
               	ldrsh	x10, [sp, #0x6e]
               	ldrsh	x11, [sp, #0x7e]
               	sdiv	x10, x10, x11
               	and	x0, x0, #0xffff
               	strh	w0, [sp, #0x140]
               	and	x0, x2, #0xffff
               	strh	w0, [sp, #0x142]
               	and	x0, x3, #0xffff
               	strh	w0, [sp, #0x144]
               	and	x0, x6, #0xffff
               	strh	w0, [sp, #0x146]
               	and	x0, x7, #0xffff
               	strh	w0, [sp, #0x148]
               	and	x0, x8, #0xffff
               	strh	w0, [sp, #0x14a]
               	and	x0, x9, #0xffff
               	strh	w0, [sp, #0x14c]
               	and	x0, x10, #0xffff
               	strh	w0, [sp, #0x14e]
               	mov	x0, #0x0                // =0
               	ldrsh	x2, [x4, x0, lsl #1]
               	ldrsh	x3, [x5, x0, lsl #1]
               	sdiv	w2, w2, w3
               	strh	w2, [x1, x0, lsl #1]
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lt	<addr>
               	add	x2, sp, #0x140
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x4, sp, #0x60
               	add	x5, sp, #0x70
               	ldrsh	x0, [sp, #0x60]
               	ldrsh	x2, [sp, #0x70]
               	sdiv	x17, x0, x2
               	msub	x0, x17, x2, x0
               	ldrsh	x2, [sp, #0x62]
               	ldrsh	x3, [sp, #0x72]
               	sdiv	x17, x2, x3
               	msub	x2, x17, x3, x2
               	ldrsh	x3, [sp, #0x64]
               	ldrsh	x6, [sp, #0x74]
               	sdiv	x17, x3, x6
               	msub	x3, x17, x6, x3
               	ldrsh	x6, [sp, #0x66]
               	ldrsh	x7, [sp, #0x76]
               	sdiv	x17, x6, x7
               	msub	x6, x17, x7, x6
               	ldrsh	x7, [sp, #0x68]
               	ldrsh	x8, [sp, #0x78]
               	sdiv	x17, x7, x8
               	msub	x7, x17, x8, x7
               	ldrsh	x8, [sp, #0x6a]
               	ldrsh	x9, [sp, #0x7a]
               	sdiv	x17, x8, x9
               	msub	x8, x17, x9, x8
               	ldrsh	x9, [sp, #0x6c]
               	ldrsh	x10, [sp, #0x7c]
               	sdiv	x17, x9, x10
               	msub	x9, x17, x10, x9
               	ldrsh	x10, [sp, #0x6e]
               	ldrsh	x11, [sp, #0x7e]
               	sdiv	x17, x10, x11
               	msub	x10, x17, x11, x10
               	and	x0, x0, #0xffff
               	strh	w0, [sp, #0x140]
               	and	x0, x2, #0xffff
               	strh	w0, [sp, #0x142]
               	and	x0, x3, #0xffff
               	strh	w0, [sp, #0x144]
               	and	x0, x6, #0xffff
               	strh	w0, [sp, #0x146]
               	and	x0, x7, #0xffff
               	strh	w0, [sp, #0x148]
               	and	x0, x8, #0xffff
               	strh	w0, [sp, #0x14a]
               	and	x0, x9, #0xffff
               	strh	w0, [sp, #0x14c]
               	and	x0, x10, #0xffff
               	strh	w0, [sp, #0x14e]
               	mov	x0, #0x0                // =0
               	ldrsh	x2, [x4, x0, lsl #1]
               	ldrsh	x3, [x5, x0, lsl #1]
               	sdiv	w17, w2, w3
               	msub	w2, w17, w3, w2
               	strh	w2, [x1, x0, lsl #1]
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lt	<addr>
               	add	x2, sp, #0x140
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x4, sp, #0x80
               	add	x5, sp, #0x90
               	ldr	q0, [sp, #0x80]
               	ldr	q1, [sp, #0x90]
               	add	v0.4s, v0.4s, v1.4s
               	str	q0, [sp, #0x140]
               	mov	x0, #0x0                // =0
               	ldr	w2, [x4, x0, lsl #2]
               	ldr	w3, [x5, x0, lsl #2]
               	add	x2, x2, x3
               	str	w2, [x1, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	add	x2, sp, #0x140
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x4, sp, #0x80
               	add	x5, sp, #0x90
               	ldr	q0, [sp, #0x80]
               	ldr	q1, [sp, #0x90]
               	sub	v0.4s, v0.4s, v1.4s
               	str	q0, [sp, #0x140]
               	mov	x0, #0x0                // =0
               	ldr	w2, [x4, x0, lsl #2]
               	ldr	w3, [x5, x0, lsl #2]
               	sub	x2, x2, x3
               	str	w2, [x1, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	add	x2, sp, #0x140
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x4, sp, #0x80
               	add	x5, sp, #0x90
               	ldr	q0, [sp, #0x80]
               	ldr	q1, [sp, #0x90]
               	mul	v0.4s, v0.4s, v1.4s
               	str	q0, [sp, #0x140]
               	mov	x0, #0x0                // =0
               	ldr	w2, [x4, x0, lsl #2]
               	ldr	w3, [x5, x0, lsl #2]
               	mul	x2, x2, x3
               	str	w2, [x1, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	add	x2, sp, #0x140
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x4, sp, #0x80
               	add	x5, sp, #0x90
               	ldr	w0, [sp, #0x80]
               	ldr	w2, [sp, #0x90]
               	udiv	w0, w0, w2
               	ldr	w2, [sp, #0x84]
               	ldr	w3, [sp, #0x94]
               	udiv	w2, w2, w3
               	ldr	w3, [sp, #0x88]
               	ldr	w6, [sp, #0x98]
               	udiv	w3, w3, w6
               	ldr	w6, [sp, #0x8c]
               	ldr	w7, [sp, #0x9c]
               	udiv	w6, w6, w7
               	str	w0, [sp, #0x140]
               	str	w2, [sp, #0x144]
               	str	w3, [sp, #0x148]
               	str	w6, [sp, #0x14c]
               	mov	x0, #0x0                // =0
               	ldr	w2, [x4, x0, lsl #2]
               	ldr	w3, [x5, x0, lsl #2]
               	udiv	w2, w2, w3
               	str	w2, [x1, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	add	x2, sp, #0x140
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x4, sp, #0x80
               	add	x5, sp, #0x90
               	ldr	w0, [sp, #0x80]
               	ldr	w2, [sp, #0x90]
               	udiv	w17, w0, w2
               	msub	w0, w17, w2, w0
               	ldr	w2, [sp, #0x84]
               	ldr	w3, [sp, #0x94]
               	udiv	w17, w2, w3
               	msub	w2, w17, w3, w2
               	ldr	w3, [sp, #0x88]
               	ldr	w6, [sp, #0x98]
               	udiv	w17, w3, w6
               	msub	w3, w17, w6, w3
               	ldr	w6, [sp, #0x8c]
               	ldr	w7, [sp, #0x9c]
               	udiv	w17, w6, w7
               	msub	w6, w17, w7, w6
               	str	w0, [sp, #0x140]
               	str	w2, [sp, #0x144]
               	str	w3, [sp, #0x148]
               	str	w6, [sp, #0x14c]
               	mov	x0, #0x0                // =0
               	ldr	w2, [x4, x0, lsl #2]
               	ldr	w3, [x5, x0, lsl #2]
               	udiv	w17, w2, w3
               	msub	w2, w17, w3, w2
               	str	w2, [x1, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	add	x2, sp, #0x140
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x4, sp, #0xa0
               	add	x5, sp, #0xb0
               	ldr	q0, [sp, #0xa0]
               	ldr	q1, [sp, #0xb0]
               	add	v0.4s, v0.4s, v1.4s
               	str	q0, [sp, #0x140]
               	mov	x0, #0x0                // =0
               	ldrsw	x2, [x4, x0, lsl #2]
               	ldrsw	x3, [x5, x0, lsl #2]
               	add	x2, x2, x3
               	str	w2, [x1, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	add	x2, sp, #0x140
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x4, sp, #0xa0
               	add	x5, sp, #0xb0
               	ldr	q0, [sp, #0xa0]
               	ldr	q1, [sp, #0xb0]
               	sub	v0.4s, v0.4s, v1.4s
               	str	q0, [sp, #0x140]
               	mov	x0, #0x0                // =0
               	ldrsw	x2, [x4, x0, lsl #2]
               	ldrsw	x3, [x5, x0, lsl #2]
               	sub	x2, x2, x3
               	str	w2, [x1, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	add	x2, sp, #0x140
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x4, sp, #0xa0
               	add	x5, sp, #0xb0
               	ldr	q0, [sp, #0xa0]
               	ldr	q1, [sp, #0xb0]
               	mul	v0.4s, v0.4s, v1.4s
               	str	q0, [sp, #0x140]
               	mov	x0, #0x0                // =0
               	ldrsw	x2, [x4, x0, lsl #2]
               	ldrsw	x3, [x5, x0, lsl #2]
               	mul	x2, x2, x3
               	str	w2, [x1, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	add	x2, sp, #0x140
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x4, sp, #0xa0
               	add	x5, sp, #0xb0
               	ldrsw	x0, [sp, #0xa0]
               	ldrsw	x2, [sp, #0xb0]
               	sdiv	x0, x0, x2
               	ldrsw	x2, [sp, #0xa4]
               	ldrsw	x3, [sp, #0xb4]
               	sdiv	x2, x2, x3
               	ldrsw	x3, [sp, #0xa8]
               	ldrsw	x6, [sp, #0xb8]
               	sdiv	x3, x3, x6
               	ldrsw	x6, [sp, #0xac]
               	ldrsw	x7, [sp, #0xbc]
               	sdiv	x6, x6, x7
               	str	w0, [sp, #0x140]
               	str	w2, [sp, #0x144]
               	str	w3, [sp, #0x148]
               	str	w6, [sp, #0x14c]
               	mov	x0, #0x0                // =0
               	ldrsw	x2, [x4, x0, lsl #2]
               	ldrsw	x3, [x5, x0, lsl #2]
               	sdiv	w2, w2, w3
               	str	w2, [x1, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	add	x2, sp, #0x140
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x4, sp, #0xa0
               	add	x5, sp, #0xb0
               	ldrsw	x0, [sp, #0xa0]
               	ldrsw	x2, [sp, #0xb0]
               	sdiv	x17, x0, x2
               	msub	x0, x17, x2, x0
               	ldrsw	x2, [sp, #0xa4]
               	ldrsw	x3, [sp, #0xb4]
               	sdiv	x17, x2, x3
               	msub	x2, x17, x3, x2
               	ldrsw	x3, [sp, #0xa8]
               	ldrsw	x6, [sp, #0xb8]
               	sdiv	x17, x3, x6
               	msub	x3, x17, x6, x3
               	ldrsw	x6, [sp, #0xac]
               	ldrsw	x7, [sp, #0xbc]
               	sdiv	x17, x6, x7
               	msub	x6, x17, x7, x6
               	str	w0, [sp, #0x140]
               	str	w2, [sp, #0x144]
               	str	w3, [sp, #0x148]
               	str	w6, [sp, #0x14c]
               	mov	x0, #0x0                // =0
               	ldrsw	x2, [x4, x0, lsl #2]
               	ldrsw	x3, [x5, x0, lsl #2]
               	sdiv	w17, w2, w3
               	msub	w2, w17, w3, w2
               	str	w2, [x1, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	add	x2, sp, #0x140
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x4, sp, #0xc0
               	add	x5, sp, #0xd0
               	ldr	q0, [sp, #0xc0]
               	ldr	q1, [sp, #0xd0]
               	add	v0.2d, v0.2d, v1.2d
               	str	q0, [sp, #0x140]
               	mov	x0, #0x0                // =0
               	ldr	x2, [x4, x0, lsl #3]
               	ldr	x3, [x5, x0, lsl #3]
               	add	x2, x2, x3
               	str	x2, [x1, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	add	x2, sp, #0x140
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x4, sp, #0xc0
               	add	x5, sp, #0xd0
               	ldr	q0, [sp, #0xc0]
               	ldr	q1, [sp, #0xd0]
               	sub	v0.2d, v0.2d, v1.2d
               	str	q0, [sp, #0x140]
               	mov	x0, #0x0                // =0
               	ldr	x2, [x4, x0, lsl #3]
               	ldr	x3, [x5, x0, lsl #3]
               	sub	x2, x2, x3
               	str	x2, [x1, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	add	x2, sp, #0x140
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x4, sp, #0xc0
               	add	x5, sp, #0xd0
               	ldr	x0, [sp, #0xc0]
               	ldr	x2, [sp, #0xd0]
               	mul	x0, x0, x2
               	ldr	x2, [sp, #0xc8]
               	ldr	x3, [sp, #0xd8]
               	mul	x2, x2, x3
               	str	x0, [sp, #0x140]
               	str	x2, [sp, #0x148]
               	mov	x0, #0x0                // =0
               	ldr	x2, [x4, x0, lsl #3]
               	ldr	x3, [x5, x0, lsl #3]
               	mul	x2, x2, x3
               	str	x2, [x1, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	add	x2, sp, #0x140
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x4, sp, #0xc0
               	add	x5, sp, #0xd0
               	ldr	x0, [sp, #0xc0]
               	ldr	x2, [sp, #0xd0]
               	udiv	x0, x0, x2
               	ldr	x2, [sp, #0xc8]
               	ldr	x3, [sp, #0xd8]
               	udiv	x2, x2, x3
               	str	x0, [sp, #0x140]
               	str	x2, [sp, #0x148]
               	mov	x0, #0x0                // =0
               	ldr	x2, [x4, x0, lsl #3]
               	ldr	x3, [x5, x0, lsl #3]
               	udiv	x2, x2, x3
               	str	x2, [x1, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	add	x2, sp, #0x140
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x4, sp, #0xc0
               	add	x5, sp, #0xd0
               	ldr	x0, [sp, #0xc0]
               	ldr	x2, [sp, #0xd0]
               	udiv	x17, x0, x2
               	msub	x0, x17, x2, x0
               	ldr	x2, [sp, #0xc8]
               	ldr	x3, [sp, #0xd8]
               	udiv	x17, x2, x3
               	msub	x2, x17, x3, x2
               	str	x0, [sp, #0x140]
               	str	x2, [sp, #0x148]
               	mov	x0, #0x0                // =0
               	ldr	x2, [x4, x0, lsl #3]
               	ldr	x3, [x5, x0, lsl #3]
               	udiv	x17, x2, x3
               	msub	x2, x17, x3, x2
               	str	x2, [x1, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	add	x2, sp, #0x140
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x4, sp, #0xe0
               	add	x5, sp, #0xf0
               	ldr	q0, [sp, #0xe0]
               	ldr	q1, [sp, #0xf0]
               	add	v0.2d, v0.2d, v1.2d
               	str	q0, [sp, #0x140]
               	mov	x0, #0x0                // =0
               	ldr	x2, [x4, x0, lsl #3]
               	ldr	x3, [x5, x0, lsl #3]
               	add	x2, x2, x3
               	str	x2, [x1, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	add	x2, sp, #0x140
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x4, sp, #0xe0
               	add	x5, sp, #0xf0
               	ldr	q0, [sp, #0xe0]
               	ldr	q1, [sp, #0xf0]
               	sub	v0.2d, v0.2d, v1.2d
               	str	q0, [sp, #0x140]
               	mov	x0, #0x0                // =0
               	ldr	x2, [x4, x0, lsl #3]
               	ldr	x3, [x5, x0, lsl #3]
               	sub	x2, x2, x3
               	str	x2, [x1, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	add	x2, sp, #0x140
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x4, sp, #0xe0
               	add	x5, sp, #0xf0
               	ldr	x0, [sp, #0xe0]
               	ldr	x2, [sp, #0xf0]
               	mul	x0, x0, x2
               	ldr	x2, [sp, #0xe8]
               	ldr	x3, [sp, #0xf8]
               	mul	x2, x2, x3
               	str	x0, [sp, #0x140]
               	str	x2, [sp, #0x148]
               	mov	x0, #0x0                // =0
               	ldr	x2, [x4, x0, lsl #3]
               	ldr	x3, [x5, x0, lsl #3]
               	mul	x2, x2, x3
               	str	x2, [x1, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	add	x2, sp, #0x140
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x4, sp, #0xe0
               	add	x5, sp, #0xf0
               	ldr	x0, [sp, #0xe0]
               	ldr	x2, [sp, #0xf0]
               	sdiv	x0, x0, x2
               	ldr	x2, [sp, #0xe8]
               	ldr	x3, [sp, #0xf8]
               	sdiv	x2, x2, x3
               	str	x0, [sp, #0x140]
               	str	x2, [sp, #0x148]
               	mov	x0, #0x0                // =0
               	ldr	x2, [x4, x0, lsl #3]
               	ldr	x3, [x5, x0, lsl #3]
               	sdiv	x2, x2, x3
               	str	x2, [x1, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	add	x2, sp, #0x140
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x4, sp, #0xe0
               	add	x5, sp, #0xf0
               	ldr	x0, [sp, #0xe0]
               	ldr	x2, [sp, #0xf0]
               	sdiv	x17, x0, x2
               	msub	x0, x17, x2, x0
               	ldr	x2, [sp, #0xe8]
               	ldr	x3, [sp, #0xf8]
               	sdiv	x17, x2, x3
               	msub	x2, x17, x3, x2
               	str	x0, [sp, #0x140]
               	str	x2, [sp, #0x148]
               	mov	x0, #0x0                // =0
               	ldr	x2, [x4, x0, lsl #3]
               	ldr	x3, [x5, x0, lsl #3]
               	sdiv	x17, x2, x3
               	msub	x2, x17, x3, x2
               	str	x2, [x1, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	add	x1, sp, #0x140
               	add	x2, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x1, x0]
               	ldrb	w4, [x2, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x3, sp, #0x178
               	add	x4, sp, #0x180
               	ldr	d0, [sp, #0x178]
               	ldr	d1, [sp, #0x180]
               	add	v0.8b, v0.8b, v1.8b
               	str	d0, [sp, #0x188]
               	mov	x0, #0x0                // =0
               	add	x5, sp, #0x1a8
               	ldrb	w1, [x3, x0]
               	ldrb	w2, [x4, x0]
               	add	x1, x1, x2
               	and	x1, x1, #0xff
               	strb	w1, [x5, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lt	<addr>
               	add	x2, sp, #0x188
               	add	x1, sp, #0x1a8
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lt	<addr>
               	add	x4, sp, #0x178
               	add	x5, sp, #0x180
               	ldr	d0, [sp, #0x178]
               	ldr	d1, [sp, #0x180]
               	mul	v0.8b, v0.8b, v1.8b
               	str	d0, [sp, #0x188]
               	mov	x0, #0x0                // =0
               	ldrb	w2, [x4, x0]
               	ldrb	w3, [x5, x0]
               	mul	x2, x2, x3
               	and	x2, x2, #0xff
               	strb	w2, [x1, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lt	<addr>
               	add	x1, sp, #0x188
               	add	x2, sp, #0x1a8
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x1, x0]
               	ldrb	w4, [x2, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lt	<addr>
               	add	x1, sp, #0x100
               	add	x2, sp, #0x120
               	ldr	q0, [sp, #0x100]
               	ldr	q1, [sp, #0x120]
               	add	v0.4s, v0.4s, v1.4s
               	ldr	q1, [sp, #0x110]
               	ldr	q2, [sp, #0x130]
               	add	v1.4s, v1.4s, v2.4s
               	str	q0, [sp, #0x140]
               	str	q1, [sp, #0x150]
               	mov	x3, #0x20               // =32
               	add	x4, sp, #0x190
               	mov	x0, #0x0                // =0
               	add	x5, x1, x0
               	ldr	q0, [x5]
               	add	x5, x2, x0
               	ldr	q1, [x5]
               	add	v0.4s, v0.4s, v1.4s
               	add	x5, x4, x0
               	str	q0, [x5]
               	add	x0, x0, #0x10
               	cmp	x0, x3
               	b.ne	<addr>
               	add	x2, sp, #0x140
               	add	x1, sp, #0x190
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x20
               	b.lt	<addr>
               	add	x2, sp, #0x100
               	add	x3, sp, #0x120
               	ldr	q0, [sp, #0x100]
               	ldr	q1, [sp, #0x120]
               	sub	v0.4s, v0.4s, v1.4s
               	ldr	q1, [sp, #0x110]
               	ldr	q2, [sp, #0x130]
               	sub	v1.4s, v1.4s, v2.4s
               	str	q0, [sp, #0x140]
               	str	q1, [sp, #0x150]
               	mov	x4, #0x20               // =32
               	mov	x0, #0x0                // =0
               	add	x5, x2, x0
               	ldr	q0, [x5]
               	add	x5, x3, x0
               	ldr	q1, [x5]
               	sub	v0.4s, v0.4s, v1.4s
               	add	x5, x1, x0
               	str	q0, [x5]
               	add	x0, x0, #0x10
               	cmp	x0, x4
               	b.ne	<addr>
               	add	x1, sp, #0x140
               	add	x2, sp, #0x190
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x1, x0]
               	ldrb	w4, [x2, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x20
               	b.lt	<addr>
               	add	x1, sp, #0x160
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	add	x0, sp, #0x120
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	mov	x4, sp
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x160]
               	ushl	v0.16b, v0.16b, v1.16b
               	str	q0, [sp, #0x140]
               	mov	x0, #0x0                // =0
               	add	x5, sp, #0x1a0
               	ldrb	w2, [x4, x0]
               	ldrb	w3, [x1, x0]
               	lsl	x2, x2, x3
               	and	x2, x2, #0xff
               	strb	w2, [x5, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x2, sp, #0x140
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x4, sp
               	add	x5, sp, #0x160
               	ldr	q0, [sp, #0x160]
               	neg	v0.16b, v0.16b
               	ldr	q1, [sp]
               	ushl	v0.16b, v1.16b, v0.16b
               	str	q0, [sp, #0x140]
               	mov	x0, #0x0                // =0
               	ldrb	w2, [x4, x0]
               	ldrb	w3, [x5, x0]
               	lsr	x2, x2, x3
               	and	x2, x2, #0xff
               	strb	w2, [x1, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x2, sp, #0x140
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x4, sp, #0x60
               	add	x5, sp, #0x120
               	ldr	q0, [sp, #0x120]
               	neg	v0.8h, v0.8h
               	ldr	q1, [sp, #0x60]
               	sshl	v0.8h, v1.8h, v0.8h
               	str	q0, [sp, #0x140]
               	mov	x0, #0x0                // =0
               	ldrsh	x2, [x4, x0, lsl #1]
               	ldrsh	x3, [x5, x0, lsl #1]
               	asr	x2, x2, x3
               	strh	w2, [x1, x0, lsl #1]
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lt	<addr>
               	add	x2, sp, #0x140
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x4, sp, #0x60
               	add	x5, sp, #0x120
               	ldr	q0, [sp, #0x60]
               	ldr	q1, [sp, #0x120]
               	ushl	v0.8h, v0.8h, v1.8h
               	str	q0, [sp, #0x140]
               	mov	x0, #0x0                // =0
               	ldrsh	x2, [x4, x0, lsl #1]
               	ldrsh	x3, [x5, x0, lsl #1]
               	lsl	x2, x2, x3
               	strh	w2, [x1, x0, lsl #1]
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lt	<addr>
               	add	x2, sp, #0x140
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x3, sp, #0xa0
               	ldr	q0, [sp, #0xa0]
               	sshr	v0.4s, v0.4s, #0x3
               	str	q0, [sp, #0x140]
               	mov	x0, #0x0                // =0
               	ldrsw	x2, [x3, x0, lsl #2]
               	asr	x2, x2, #3
               	str	w2, [x1, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	add	x2, sp, #0x140
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x3, sp, #0x80
               	ldr	q0, [sp, #0x80]
               	ushr	v0.4s, v0.4s, #0x3
               	str	q0, [sp, #0x140]
               	mov	x0, #0x0                // =0
               	ldr	w2, [x3, x0, lsl #2]
               	lsr	x2, x2, #3
               	str	w2, [x1, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	add	x2, sp, #0x140
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x3, sp, #0x20
               	ldr	q0, [sp, #0x20]
               	shl	v0.16b, v0.16b, #0x2
               	str	q0, [sp, #0x140]
               	mov	x0, #0x0                // =0
               	ldrsb	x2, [x3, x0]
               	lsl	x2, x2, #2
               	strb	w2, [x1, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x2, sp, #0x140
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x3, sp
               	add	x0, sp, #0x140
               	ldrb	w2, [sp]
               	sub	x2, x2, #0x40
               	strb	w2, [sp, #0x140]
               	ldrb	w2, [sp, #0x1]
               	sub	x2, x2, #0x40
               	strb	w2, [sp, #0x141]
               	ldrb	w2, [sp, #0x2]
               	sub	x2, x2, #0x40
               	strb	w2, [sp, #0x142]
               	ldrb	w2, [sp, #0x3]
               	sub	x2, x2, #0x40
               	strb	w2, [sp, #0x143]
               	ldrb	w2, [sp, #0x4]
               	sub	x2, x2, #0x40
               	strb	w2, [sp, #0x144]
               	ldrb	w2, [sp, #0x5]
               	sub	x2, x2, #0x40
               	strb	w2, [sp, #0x145]
               	ldrb	w2, [sp, #0x6]
               	sub	x2, x2, #0x40
               	strb	w2, [sp, #0x146]
               	ldrb	w2, [sp, #0x7]
               	sub	x2, x2, #0x40
               	strb	w2, [sp, #0x147]
               	ldrb	w2, [sp, #0x8]
               	sub	x2, x2, #0x40
               	strb	w2, [sp, #0x148]
               	ldrb	w2, [sp, #0x9]
               	sub	x2, x2, #0x40
               	strb	w2, [sp, #0x149]
               	ldrb	w2, [sp, #0xa]
               	sub	x2, x2, #0x40
               	strb	w2, [sp, #0x14a]
               	ldrb	w2, [sp, #0xb]
               	sub	x2, x2, #0x40
               	strb	w2, [sp, #0x14b]
               	ldrb	w2, [sp, #0xc]
               	sub	x2, x2, #0x40
               	strb	w2, [sp, #0x14c]
               	ldrb	w2, [sp, #0xd]
               	sub	x2, x2, #0x40
               	strb	w2, [sp, #0x14d]
               	ldrb	w2, [sp, #0xe]
               	sub	x2, x2, #0x40
               	strb	w2, [sp, #0x14e]
               	ldrb	w2, [sp, #0xf]
               	sub	x2, x2, #0x40
               	strb	w2, [sp, #0x14f]
               	add	x2, sp, #0x120
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	mov	x0, #0x0                // =0
               	ldrb	w2, [x3, x0]
               	sub	x2, x2, #0x40
               	and	x2, x2, #0xff
               	strb	w2, [x1, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x2, sp, #0x120
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x3, sp
               	add	x0, sp, #0x140
               	ldrb	w2, [sp]
               	add	x2, x2, #0x64
               	strb	w2, [sp, #0x140]
               	ldrb	w2, [sp, #0x1]
               	add	x2, x2, #0x64
               	strb	w2, [sp, #0x141]
               	ldrb	w2, [sp, #0x2]
               	add	x2, x2, #0x64
               	strb	w2, [sp, #0x142]
               	ldrb	w2, [sp, #0x3]
               	add	x2, x2, #0x64
               	strb	w2, [sp, #0x143]
               	ldrb	w2, [sp, #0x4]
               	add	x2, x2, #0x64
               	strb	w2, [sp, #0x144]
               	ldrb	w2, [sp, #0x5]
               	add	x2, x2, #0x64
               	strb	w2, [sp, #0x145]
               	ldrb	w2, [sp, #0x6]
               	add	x2, x2, #0x64
               	strb	w2, [sp, #0x146]
               	ldrb	w2, [sp, #0x7]
               	add	x2, x2, #0x64
               	strb	w2, [sp, #0x147]
               	ldrb	w2, [sp, #0x8]
               	add	x2, x2, #0x64
               	strb	w2, [sp, #0x148]
               	ldrb	w2, [sp, #0x9]
               	add	x2, x2, #0x64
               	strb	w2, [sp, #0x149]
               	ldrb	w2, [sp, #0xa]
               	add	x2, x2, #0x64
               	strb	w2, [sp, #0x14a]
               	ldrb	w2, [sp, #0xb]
               	add	x2, x2, #0x64
               	strb	w2, [sp, #0x14b]
               	ldrb	w2, [sp, #0xc]
               	add	x2, x2, #0x64
               	strb	w2, [sp, #0x14c]
               	ldrb	w2, [sp, #0xd]
               	add	x2, x2, #0x64
               	strb	w2, [sp, #0x14d]
               	ldrb	w2, [sp, #0xe]
               	add	x2, x2, #0x64
               	strb	w2, [sp, #0x14e]
               	ldrb	w2, [sp, #0xf]
               	add	x2, x2, #0x64
               	strb	w2, [sp, #0x14f]
               	add	x2, sp, #0x120
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	mov	x0, #0x0                // =0
               	ldrb	w2, [x3, x0]
               	add	x2, x2, #0x64
               	and	x2, x2, #0xff
               	strb	w2, [x1, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x1, sp, #0x120
               	add	x2, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x1, x0]
               	ldrb	w4, [x2, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x4, sp
               	mov	x0, #0x7                // =7
               	add	x1, sp, #0x140
               	ldrb	w3, [sp]
               	mul	x3, x3, x0
               	strb	w3, [sp, #0x140]
               	ldrb	w3, [sp, #0x1]
               	mul	x3, x3, x0
               	strb	w3, [sp, #0x141]
               	ldrb	w3, [sp, #0x2]
               	mul	x3, x3, x0
               	strb	w3, [sp, #0x142]
               	ldrb	w3, [sp, #0x3]
               	mul	x3, x3, x0
               	strb	w3, [sp, #0x143]
               	ldrb	w3, [sp, #0x4]
               	mul	x3, x3, x0
               	strb	w3, [sp, #0x144]
               	ldrb	w3, [sp, #0x5]
               	mul	x3, x3, x0
               	strb	w3, [sp, #0x145]
               	ldrb	w3, [sp, #0x6]
               	mul	x3, x3, x0
               	strb	w3, [sp, #0x146]
               	ldrb	w3, [sp, #0x7]
               	mul	x3, x3, x0
               	strb	w3, [sp, #0x147]
               	ldrb	w3, [sp, #0x8]
               	mul	x3, x3, x0
               	strb	w3, [sp, #0x148]
               	ldrb	w3, [sp, #0x9]
               	mul	x3, x3, x0
               	strb	w3, [sp, #0x149]
               	ldrb	w3, [sp, #0xa]
               	mul	x3, x3, x0
               	strb	w3, [sp, #0x14a]
               	ldrb	w3, [sp, #0xb]
               	mul	x3, x3, x0
               	strb	w3, [sp, #0x14b]
               	ldrb	w3, [sp, #0xc]
               	mul	x3, x3, x0
               	strb	w3, [sp, #0x14c]
               	ldrb	w3, [sp, #0xd]
               	mul	x3, x3, x0
               	strb	w3, [sp, #0x14d]
               	ldrb	w3, [sp, #0xe]
               	mul	x3, x3, x0
               	strb	w3, [sp, #0x14e]
               	ldrb	w3, [sp, #0xf]
               	mul	x3, x3, x0
               	strb	w3, [sp, #0x14f]
               	add	x3, sp, #0x120
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x3]
               	mov	x1, #0x0                // =0
               	ldrb	w3, [x4, x1]
               	mul	x3, x3, x0
               	and	x3, x3, #0xff
               	strb	w3, [x2, x1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x10
               	b.lt	<addr>
               	add	x2, sp, #0x120
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x3, sp
               	add	x0, sp, #0x140
               	ldrb	w2, [sp]
               	mov	x17, #0x4925            // =18725
               	movk	x17, #0x2492, lsl #16
               	mul	x2, x2, x17
               	lsr	x2, x2, #32
               	strb	w2, [sp, #0x140]
               	ldrb	w2, [sp, #0x1]
               	mov	x17, #0x4925            // =18725
               	movk	x17, #0x2492, lsl #16
               	mul	x2, x2, x17
               	lsr	x2, x2, #32
               	strb	w2, [sp, #0x141]
               	ldrb	w2, [sp, #0x2]
               	mov	x17, #0x4925            // =18725
               	movk	x17, #0x2492, lsl #16
               	mul	x2, x2, x17
               	lsr	x2, x2, #32
               	strb	w2, [sp, #0x142]
               	ldrb	w2, [sp, #0x3]
               	mov	x17, #0x4925            // =18725
               	movk	x17, #0x2492, lsl #16
               	mul	x2, x2, x17
               	lsr	x2, x2, #32
               	strb	w2, [sp, #0x143]
               	ldrb	w2, [sp, #0x4]
               	mov	x17, #0x4925            // =18725
               	movk	x17, #0x2492, lsl #16
               	mul	x2, x2, x17
               	lsr	x2, x2, #32
               	strb	w2, [sp, #0x144]
               	ldrb	w2, [sp, #0x5]
               	mov	x17, #0x4925            // =18725
               	movk	x17, #0x2492, lsl #16
               	mul	x2, x2, x17
               	lsr	x2, x2, #32
               	strb	w2, [sp, #0x145]
               	ldrb	w2, [sp, #0x6]
               	mov	x17, #0x4925            // =18725
               	movk	x17, #0x2492, lsl #16
               	mul	x2, x2, x17
               	lsr	x2, x2, #32
               	strb	w2, [sp, #0x146]
               	ldrb	w2, [sp, #0x7]
               	mov	x17, #0x4925            // =18725
               	movk	x17, #0x2492, lsl #16
               	mul	x2, x2, x17
               	lsr	x2, x2, #32
               	strb	w2, [sp, #0x147]
               	ldrb	w2, [sp, #0x8]
               	mov	x17, #0x4925            // =18725
               	movk	x17, #0x2492, lsl #16
               	mul	x2, x2, x17
               	lsr	x2, x2, #32
               	strb	w2, [sp, #0x148]
               	ldrb	w2, [sp, #0x9]
               	mov	x17, #0x4925            // =18725
               	movk	x17, #0x2492, lsl #16
               	mul	x2, x2, x17
               	lsr	x2, x2, #32
               	strb	w2, [sp, #0x149]
               	ldrb	w2, [sp, #0xa]
               	mov	x17, #0x4925            // =18725
               	movk	x17, #0x2492, lsl #16
               	mul	x2, x2, x17
               	lsr	x2, x2, #32
               	strb	w2, [sp, #0x14a]
               	ldrb	w2, [sp, #0xb]
               	mov	x17, #0x4925            // =18725
               	movk	x17, #0x2492, lsl #16
               	mul	x2, x2, x17
               	lsr	x2, x2, #32
               	strb	w2, [sp, #0x14b]
               	ldrb	w2, [sp, #0xc]
               	mov	x17, #0x4925            // =18725
               	movk	x17, #0x2492, lsl #16
               	mul	x2, x2, x17
               	lsr	x2, x2, #32
               	strb	w2, [sp, #0x14c]
               	ldrb	w2, [sp, #0xd]
               	mov	x17, #0x4925            // =18725
               	movk	x17, #0x2492, lsl #16
               	mul	x2, x2, x17
               	lsr	x2, x2, #32
               	strb	w2, [sp, #0x14d]
               	ldrb	w2, [sp, #0xe]
               	mov	x17, #0x4925            // =18725
               	movk	x17, #0x2492, lsl #16
               	mul	x2, x2, x17
               	lsr	x2, x2, #32
               	strb	w2, [sp, #0x14e]
               	ldrb	w2, [sp, #0xf]
               	mov	x17, #0x4925            // =18725
               	movk	x17, #0x2492, lsl #16
               	mul	x2, x2, x17
               	lsr	x2, x2, #32
               	strb	w2, [sp, #0x14f]
               	add	x2, sp, #0x120
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	mov	x0, #0x0                // =0
               	mov	x4, #0x4925             // =18725
               	movk	x4, #0x2492, lsl #16
               	ldrb	w2, [x3, x0]
               	mul	x2, x2, x4
               	lsr	x2, x2, #32
               	strb	w2, [x1, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x2, sp, #0x120
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x5, sp
               	add	x2, sp, #0x140
               	ldrb	w0, [sp]
               	mov	x17, #0x4925            // =18725
               	movk	x17, #0x2492, lsl #16
               	mul	x3, x0, x17
               	lsr	x4, x3, #32
               	mov	x3, #0x7                // =7
               	msub	x0, x4, x3, x0
               	strb	w0, [sp, #0x140]
               	ldrb	w0, [sp, #0x1]
               	mov	x17, #0x4925            // =18725
               	movk	x17, #0x2492, lsl #16
               	mul	x4, x0, x17
               	lsr	x4, x4, #32
               	mov	x6, #0x7                // =7
               	msub	x0, x4, x6, x0
               	strb	w0, [sp, #0x141]
               	ldrb	w0, [sp, #0x2]
               	mov	x17, #0x4925            // =18725
               	movk	x17, #0x2492, lsl #16
               	mul	x4, x0, x17
               	lsr	x4, x4, #32
               	mov	x6, #0x7                // =7
               	msub	x0, x4, x6, x0
               	strb	w0, [sp, #0x142]
               	ldrb	w0, [sp, #0x3]
               	mov	x17, #0x4925            // =18725
               	movk	x17, #0x2492, lsl #16
               	mul	x4, x0, x17
               	lsr	x4, x4, #32
               	mov	x6, #0x7                // =7
               	msub	x0, x4, x6, x0
               	strb	w0, [sp, #0x143]
               	ldrb	w0, [sp, #0x4]
               	mov	x17, #0x4925            // =18725
               	movk	x17, #0x2492, lsl #16
               	mul	x4, x0, x17
               	lsr	x4, x4, #32
               	mov	x6, #0x7                // =7
               	msub	x0, x4, x6, x0
               	strb	w0, [sp, #0x144]
               	ldrb	w0, [sp, #0x5]
               	mov	x17, #0x4925            // =18725
               	movk	x17, #0x2492, lsl #16
               	mul	x4, x0, x17
               	lsr	x4, x4, #32
               	mov	x6, #0x7                // =7
               	msub	x0, x4, x6, x0
               	strb	w0, [sp, #0x145]
               	ldrb	w0, [sp, #0x6]
               	mov	x17, #0x4925            // =18725
               	movk	x17, #0x2492, lsl #16
               	mul	x4, x0, x17
               	lsr	x4, x4, #32
               	mov	x6, #0x7                // =7
               	msub	x0, x4, x6, x0
               	strb	w0, [sp, #0x146]
               	ldrb	w0, [sp, #0x7]
               	mov	x17, #0x4925            // =18725
               	movk	x17, #0x2492, lsl #16
               	mul	x4, x0, x17
               	lsr	x4, x4, #32
               	mov	x6, #0x7                // =7
               	msub	x0, x4, x6, x0
               	strb	w0, [sp, #0x147]
               	ldrb	w0, [sp, #0x8]
               	mov	x17, #0x4925            // =18725
               	movk	x17, #0x2492, lsl #16
               	mul	x4, x0, x17
               	lsr	x4, x4, #32
               	mov	x6, #0x7                // =7
               	msub	x0, x4, x6, x0
               	strb	w0, [sp, #0x148]
               	ldrb	w0, [sp, #0x9]
               	mov	x17, #0x4925            // =18725
               	movk	x17, #0x2492, lsl #16
               	mul	x4, x0, x17
               	lsr	x4, x4, #32
               	mov	x6, #0x7                // =7
               	msub	x0, x4, x6, x0
               	strb	w0, [sp, #0x149]
               	ldrb	w0, [sp, #0xa]
               	mov	x17, #0x4925            // =18725
               	movk	x17, #0x2492, lsl #16
               	mul	x4, x0, x17
               	lsr	x4, x4, #32
               	mov	x6, #0x7                // =7
               	msub	x0, x4, x6, x0
               	strb	w0, [sp, #0x14a]
               	ldrb	w0, [sp, #0xb]
               	mov	x17, #0x4925            // =18725
               	movk	x17, #0x2492, lsl #16
               	mul	x4, x0, x17
               	lsr	x4, x4, #32
               	mov	x6, #0x7                // =7
               	msub	x0, x4, x6, x0
               	strb	w0, [sp, #0x14b]
               	ldrb	w0, [sp, #0xc]
               	mov	x17, #0x4925            // =18725
               	movk	x17, #0x2492, lsl #16
               	mul	x4, x0, x17
               	lsr	x4, x4, #32
               	mov	x6, #0x7                // =7
               	msub	x0, x4, x6, x0
               	strb	w0, [sp, #0x14c]
               	ldrb	w0, [sp, #0xd]
               	mov	x17, #0x4925            // =18725
               	movk	x17, #0x2492, lsl #16
               	mul	x4, x0, x17
               	lsr	x4, x4, #32
               	mov	x6, #0x7                // =7
               	msub	x0, x4, x6, x0
               	strb	w0, [sp, #0x14d]
               	ldrb	w0, [sp, #0xe]
               	mov	x17, #0x4925            // =18725
               	movk	x17, #0x2492, lsl #16
               	mul	x4, x0, x17
               	lsr	x4, x4, #32
               	mov	x6, #0x7                // =7
               	msub	x0, x4, x6, x0
               	strb	w0, [sp, #0x14e]
               	ldrb	w0, [sp, #0xf]
               	mov	x17, #0x4925            // =18725
               	movk	x17, #0x2492, lsl #16
               	mul	x4, x0, x17
               	lsr	x4, x4, #32
               	mov	x6, #0x7                // =7
               	msub	x0, x4, x6, x0
               	strb	w0, [sp, #0x14f]
               	add	x0, sp, #0x120
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	mov	x0, #0x0                // =0
               	mov	x6, #0x4925             // =18725
               	movk	x6, #0x2492, lsl #16
               	ldrb	w2, [x5, x0]
               	mul	x4, x2, x6
               	lsr	x4, x4, #32
               	msub	x2, x4, x3, x2
               	strb	w2, [x1, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x2, sp, #0x120
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x3, sp
               	mov	x0, #0xf                // =15
               	add	x2, sp, #0x140
               	ldrb	w4, [sp]
               	and	x4, x4, x0
               	strb	w4, [sp, #0x140]
               	ldrb	w4, [sp, #0x1]
               	and	x4, x4, x0
               	strb	w4, [sp, #0x141]
               	ldrb	w4, [sp, #0x2]
               	and	x4, x4, x0
               	strb	w4, [sp, #0x142]
               	ldrb	w4, [sp, #0x3]
               	and	x4, x4, x0
               	strb	w4, [sp, #0x143]
               	ldrb	w4, [sp, #0x4]
               	and	x4, x4, x0
               	strb	w4, [sp, #0x144]
               	ldrb	w4, [sp, #0x5]
               	and	x4, x4, x0
               	strb	w4, [sp, #0x145]
               	ldrb	w4, [sp, #0x6]
               	and	x4, x4, x0
               	strb	w4, [sp, #0x146]
               	ldrb	w4, [sp, #0x7]
               	and	x4, x4, x0
               	strb	w4, [sp, #0x147]
               	ldrb	w4, [sp, #0x8]
               	and	x4, x4, x0
               	strb	w4, [sp, #0x148]
               	ldrb	w4, [sp, #0x9]
               	and	x4, x4, x0
               	strb	w4, [sp, #0x149]
               	ldrb	w4, [sp, #0xa]
               	and	x4, x4, x0
               	strb	w4, [sp, #0x14a]
               	ldrb	w4, [sp, #0xb]
               	and	x4, x4, x0
               	strb	w4, [sp, #0x14b]
               	ldrb	w4, [sp, #0xc]
               	and	x4, x4, x0
               	strb	w4, [sp, #0x14c]
               	ldrb	w4, [sp, #0xd]
               	and	x4, x4, x0
               	strb	w4, [sp, #0x14d]
               	ldrb	w4, [sp, #0xe]
               	and	x4, x4, x0
               	strb	w4, [sp, #0x14e]
               	ldrb	w4, [sp, #0xf]
               	and	x0, x4, x0
               	strb	w0, [sp, #0x14f]
               	add	x0, sp, #0x120
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	mov	x0, #0x0                // =0
               	ldrb	w2, [x3, x0]
               	and	x2, x2, #0xf
               	strb	w2, [x1, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x2, sp, #0x120
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x3, sp
               	mov	x0, #0xf0               // =240
               	add	x2, sp, #0x140
               	ldrb	w4, [sp]
               	orr	x4, x4, x0
               	strb	w4, [sp, #0x140]
               	ldrb	w4, [sp, #0x1]
               	orr	x4, x4, x0
               	strb	w4, [sp, #0x141]
               	ldrb	w4, [sp, #0x2]
               	orr	x4, x4, x0
               	strb	w4, [sp, #0x142]
               	ldrb	w4, [sp, #0x3]
               	orr	x4, x4, x0
               	strb	w4, [sp, #0x143]
               	ldrb	w4, [sp, #0x4]
               	orr	x4, x4, x0
               	strb	w4, [sp, #0x144]
               	ldrb	w4, [sp, #0x5]
               	orr	x4, x4, x0
               	strb	w4, [sp, #0x145]
               	ldrb	w4, [sp, #0x6]
               	orr	x4, x4, x0
               	strb	w4, [sp, #0x146]
               	ldrb	w4, [sp, #0x7]
               	orr	x4, x4, x0
               	strb	w4, [sp, #0x147]
               	ldrb	w4, [sp, #0x8]
               	orr	x4, x4, x0
               	strb	w4, [sp, #0x148]
               	ldrb	w4, [sp, #0x9]
               	orr	x4, x4, x0
               	strb	w4, [sp, #0x149]
               	ldrb	w4, [sp, #0xa]
               	orr	x4, x4, x0
               	strb	w4, [sp, #0x14a]
               	ldrb	w4, [sp, #0xb]
               	orr	x4, x4, x0
               	strb	w4, [sp, #0x14b]
               	ldrb	w4, [sp, #0xc]
               	orr	x4, x4, x0
               	strb	w4, [sp, #0x14c]
               	ldrb	w4, [sp, #0xd]
               	orr	x4, x4, x0
               	strb	w4, [sp, #0x14d]
               	ldrb	w4, [sp, #0xe]
               	orr	x4, x4, x0
               	strb	w4, [sp, #0x14e]
               	ldrb	w4, [sp, #0xf]
               	orr	x0, x4, x0
               	strb	w0, [sp, #0x14f]
               	add	x0, sp, #0x120
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	mov	x0, #0x0                // =0
               	ldrb	w2, [x3, x0]
               	orr	x2, x2, #0xf0
               	strb	w2, [x1, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x1, sp, #0x120
               	add	x2, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x1, x0]
               	ldrb	w4, [x2, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x4, sp
               	mov	x0, #0x55               // =85
               	add	x1, sp, #0x140
               	ldrb	w3, [sp]
               	eor	x3, x3, x0
               	strb	w3, [sp, #0x140]
               	ldrb	w3, [sp, #0x1]
               	eor	x3, x3, x0
               	strb	w3, [sp, #0x141]
               	ldrb	w3, [sp, #0x2]
               	eor	x3, x3, x0
               	strb	w3, [sp, #0x142]
               	ldrb	w3, [sp, #0x3]
               	eor	x3, x3, x0
               	strb	w3, [sp, #0x143]
               	ldrb	w3, [sp, #0x4]
               	eor	x3, x3, x0
               	strb	w3, [sp, #0x144]
               	ldrb	w3, [sp, #0x5]
               	eor	x3, x3, x0
               	strb	w3, [sp, #0x145]
               	ldrb	w3, [sp, #0x6]
               	eor	x3, x3, x0
               	strb	w3, [sp, #0x146]
               	ldrb	w3, [sp, #0x7]
               	eor	x3, x3, x0
               	strb	w3, [sp, #0x147]
               	ldrb	w3, [sp, #0x8]
               	eor	x3, x3, x0
               	strb	w3, [sp, #0x148]
               	ldrb	w3, [sp, #0x9]
               	eor	x3, x3, x0
               	strb	w3, [sp, #0x149]
               	ldrb	w3, [sp, #0xa]
               	eor	x3, x3, x0
               	strb	w3, [sp, #0x14a]
               	ldrb	w3, [sp, #0xb]
               	eor	x3, x3, x0
               	strb	w3, [sp, #0x14b]
               	ldrb	w3, [sp, #0xc]
               	eor	x3, x3, x0
               	strb	w3, [sp, #0x14c]
               	ldrb	w3, [sp, #0xd]
               	eor	x3, x3, x0
               	strb	w3, [sp, #0x14d]
               	ldrb	w3, [sp, #0xe]
               	eor	x3, x3, x0
               	strb	w3, [sp, #0x14e]
               	ldrb	w3, [sp, #0xf]
               	eor	x3, x3, x0
               	strb	w3, [sp, #0x14f]
               	add	x3, sp, #0x120
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x3]
               	mov	x1, #0x0                // =0
               	ldrb	w3, [x4, x1]
               	eor	x3, x3, x0
               	strb	w3, [x2, x1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x10
               	b.lt	<addr>
               	add	x2, sp, #0x120
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x3, sp, #0x20
               	add	x0, sp, #0x140
               	ldrsb	x2, [sp, #0x20]
               	sub	x2, x2, #0x64
               	strb	w2, [sp, #0x140]
               	ldrsb	x2, [sp, #0x21]
               	sub	x2, x2, #0x64
               	strb	w2, [sp, #0x141]
               	ldrsb	x2, [sp, #0x22]
               	sub	x2, x2, #0x64
               	strb	w2, [sp, #0x142]
               	ldrsb	x2, [sp, #0x23]
               	sub	x2, x2, #0x64
               	strb	w2, [sp, #0x143]
               	ldrsb	x2, [sp, #0x24]
               	sub	x2, x2, #0x64
               	strb	w2, [sp, #0x144]
               	ldrsb	x2, [sp, #0x25]
               	sub	x2, x2, #0x64
               	strb	w2, [sp, #0x145]
               	ldrsb	x2, [sp, #0x26]
               	sub	x2, x2, #0x64
               	strb	w2, [sp, #0x146]
               	ldrsb	x2, [sp, #0x27]
               	sub	x2, x2, #0x64
               	strb	w2, [sp, #0x147]
               	ldrsb	x2, [sp, #0x28]
               	sub	x2, x2, #0x64
               	strb	w2, [sp, #0x148]
               	ldrsb	x2, [sp, #0x29]
               	sub	x2, x2, #0x64
               	strb	w2, [sp, #0x149]
               	ldrsb	x2, [sp, #0x2a]
               	sub	x2, x2, #0x64
               	strb	w2, [sp, #0x14a]
               	ldrsb	x2, [sp, #0x2b]
               	sub	x2, x2, #0x64
               	strb	w2, [sp, #0x14b]
               	ldrsb	x2, [sp, #0x2c]
               	sub	x2, x2, #0x64
               	strb	w2, [sp, #0x14c]
               	ldrsb	x2, [sp, #0x2d]
               	sub	x2, x2, #0x64
               	strb	w2, [sp, #0x14d]
               	ldrsb	x2, [sp, #0x2e]
               	sub	x2, x2, #0x64
               	strb	w2, [sp, #0x14e]
               	ldrsb	x2, [sp, #0x2f]
               	sub	x2, x2, #0x64
               	strb	w2, [sp, #0x14f]
               	add	x2, sp, #0x120
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	mov	x0, #0x0                // =0
               	ldrsb	x2, [x3, x0]
               	sub	x2, x2, #0x64
               	strb	w2, [x1, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x2, sp, #0x120
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x3, sp, #0x20
               	add	x2, sp, #0x140
               	ldrsb	x0, [sp, #0x20]
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x5555, lsl #16
               	mul	x0, x0, x17
               	asr	x0, x0, #32
               	add	x0, x0, x0, lsr #63
               	strb	w0, [sp, #0x140]
               	ldrsb	x0, [sp, #0x21]
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x5555, lsl #16
               	mul	x0, x0, x17
               	asr	x0, x0, #32
               	add	x0, x0, x0, lsr #63
               	strb	w0, [sp, #0x141]
               	ldrsb	x0, [sp, #0x22]
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x5555, lsl #16
               	mul	x0, x0, x17
               	asr	x0, x0, #32
               	add	x0, x0, x0, lsr #63
               	strb	w0, [sp, #0x142]
               	ldrsb	x0, [sp, #0x23]
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x5555, lsl #16
               	mul	x0, x0, x17
               	asr	x0, x0, #32
               	add	x0, x0, x0, lsr #63
               	strb	w0, [sp, #0x143]
               	ldrsb	x0, [sp, #0x24]
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x5555, lsl #16
               	mul	x0, x0, x17
               	asr	x0, x0, #32
               	add	x0, x0, x0, lsr #63
               	strb	w0, [sp, #0x144]
               	ldrsb	x0, [sp, #0x25]
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x5555, lsl #16
               	mul	x0, x0, x17
               	asr	x0, x0, #32
               	add	x0, x0, x0, lsr #63
               	strb	w0, [sp, #0x145]
               	ldrsb	x0, [sp, #0x26]
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x5555, lsl #16
               	mul	x0, x0, x17
               	asr	x0, x0, #32
               	add	x0, x0, x0, lsr #63
               	strb	w0, [sp, #0x146]
               	ldrsb	x0, [sp, #0x27]
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x5555, lsl #16
               	mul	x0, x0, x17
               	asr	x0, x0, #32
               	add	x0, x0, x0, lsr #63
               	strb	w0, [sp, #0x147]
               	ldrsb	x0, [sp, #0x28]
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x5555, lsl #16
               	mul	x0, x0, x17
               	asr	x0, x0, #32
               	add	x0, x0, x0, lsr #63
               	strb	w0, [sp, #0x148]
               	ldrsb	x0, [sp, #0x29]
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x5555, lsl #16
               	mul	x0, x0, x17
               	asr	x0, x0, #32
               	add	x0, x0, x0, lsr #63
               	strb	w0, [sp, #0x149]
               	ldrsb	x0, [sp, #0x2a]
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x5555, lsl #16
               	mul	x0, x0, x17
               	asr	x0, x0, #32
               	add	x0, x0, x0, lsr #63
               	strb	w0, [sp, #0x14a]
               	ldrsb	x0, [sp, #0x2b]
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x5555, lsl #16
               	mul	x0, x0, x17
               	asr	x0, x0, #32
               	add	x0, x0, x0, lsr #63
               	strb	w0, [sp, #0x14b]
               	ldrsb	x0, [sp, #0x2c]
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x5555, lsl #16
               	mul	x0, x0, x17
               	asr	x0, x0, #32
               	add	x0, x0, x0, lsr #63
               	strb	w0, [sp, #0x14c]
               	ldrsb	x0, [sp, #0x2d]
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x5555, lsl #16
               	mul	x0, x0, x17
               	asr	x0, x0, #32
               	add	x0, x0, x0, lsr #63
               	strb	w0, [sp, #0x14d]
               	ldrsb	x0, [sp, #0x2e]
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x5555, lsl #16
               	mul	x0, x0, x17
               	asr	x0, x0, #32
               	add	x0, x0, x0, lsr #63
               	strb	w0, [sp, #0x14e]
               	ldrsb	x0, [sp, #0x2f]
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x5555, lsl #16
               	mul	x0, x0, x17
               	asr	x0, x0, #32
               	add	x0, x0, x0, lsr #63
               	strb	w0, [sp, #0x14f]
               	add	x0, sp, #0x120
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	mov	x0, #0x0                // =0
               	mov	x4, #0x5556             // =21846
               	movk	x4, #0x5555, lsl #16
               	ldrsb	x2, [x3, x0]
               	mul	x2, x2, x4
               	asr	x2, x2, #32
               	add	x2, x2, x2, lsr #63
               	strb	w2, [x1, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x2, sp, #0x120
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x4, sp, #0x20
               	add	x3, sp, #0x140
               	ldrsb	x0, [sp, #0x20]
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x5555, lsl #16
               	mul	x2, x0, x17
               	asr	x2, x2, #32
               	add	x2, x2, x2, lsr #63
               	add	x2, x2, x2, lsl #1
               	sub	x0, x0, x2
               	strb	w0, [sp, #0x140]
               	ldrsb	x0, [sp, #0x21]
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x5555, lsl #16
               	mul	x2, x0, x17
               	asr	x2, x2, #32
               	add	x2, x2, x2, lsr #63
               	add	x2, x2, x2, lsl #1
               	sub	x0, x0, x2
               	strb	w0, [sp, #0x141]
               	ldrsb	x0, [sp, #0x22]
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x5555, lsl #16
               	mul	x2, x0, x17
               	asr	x2, x2, #32
               	add	x2, x2, x2, lsr #63
               	add	x2, x2, x2, lsl #1
               	sub	x0, x0, x2
               	strb	w0, [sp, #0x142]
               	ldrsb	x0, [sp, #0x23]
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x5555, lsl #16
               	mul	x2, x0, x17
               	asr	x2, x2, #32
               	add	x2, x2, x2, lsr #63
               	add	x2, x2, x2, lsl #1
               	sub	x0, x0, x2
               	strb	w0, [sp, #0x143]
               	ldrsb	x0, [sp, #0x24]
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x5555, lsl #16
               	mul	x2, x0, x17
               	asr	x2, x2, #32
               	add	x2, x2, x2, lsr #63
               	add	x2, x2, x2, lsl #1
               	sub	x0, x0, x2
               	strb	w0, [sp, #0x144]
               	ldrsb	x0, [sp, #0x25]
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x5555, lsl #16
               	mul	x2, x0, x17
               	asr	x2, x2, #32
               	add	x2, x2, x2, lsr #63
               	add	x2, x2, x2, lsl #1
               	sub	x0, x0, x2
               	strb	w0, [sp, #0x145]
               	ldrsb	x0, [sp, #0x26]
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x5555, lsl #16
               	mul	x2, x0, x17
               	asr	x2, x2, #32
               	add	x2, x2, x2, lsr #63
               	add	x2, x2, x2, lsl #1
               	sub	x0, x0, x2
               	strb	w0, [sp, #0x146]
               	ldrsb	x0, [sp, #0x27]
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x5555, lsl #16
               	mul	x2, x0, x17
               	asr	x2, x2, #32
               	add	x2, x2, x2, lsr #63
               	add	x2, x2, x2, lsl #1
               	sub	x0, x0, x2
               	strb	w0, [sp, #0x147]
               	ldrsb	x0, [sp, #0x28]
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x5555, lsl #16
               	mul	x2, x0, x17
               	asr	x2, x2, #32
               	add	x2, x2, x2, lsr #63
               	add	x2, x2, x2, lsl #1
               	sub	x0, x0, x2
               	strb	w0, [sp, #0x148]
               	ldrsb	x0, [sp, #0x29]
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x5555, lsl #16
               	mul	x2, x0, x17
               	asr	x2, x2, #32
               	add	x2, x2, x2, lsr #63
               	add	x2, x2, x2, lsl #1
               	sub	x0, x0, x2
               	strb	w0, [sp, #0x149]
               	ldrsb	x0, [sp, #0x2a]
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x5555, lsl #16
               	mul	x2, x0, x17
               	asr	x2, x2, #32
               	add	x2, x2, x2, lsr #63
               	add	x2, x2, x2, lsl #1
               	sub	x0, x0, x2
               	strb	w0, [sp, #0x14a]
               	ldrsb	x0, [sp, #0x2b]
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x5555, lsl #16
               	mul	x2, x0, x17
               	asr	x2, x2, #32
               	add	x2, x2, x2, lsr #63
               	add	x2, x2, x2, lsl #1
               	sub	x0, x0, x2
               	strb	w0, [sp, #0x14b]
               	ldrsb	x0, [sp, #0x2c]
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x5555, lsl #16
               	mul	x2, x0, x17
               	asr	x2, x2, #32
               	add	x2, x2, x2, lsr #63
               	add	x2, x2, x2, lsl #1
               	sub	x0, x0, x2
               	strb	w0, [sp, #0x14c]
               	ldrsb	x0, [sp, #0x2d]
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x5555, lsl #16
               	mul	x2, x0, x17
               	asr	x2, x2, #32
               	add	x2, x2, x2, lsr #63
               	add	x2, x2, x2, lsl #1
               	sub	x0, x0, x2
               	strb	w0, [sp, #0x14d]
               	ldrsb	x0, [sp, #0x2e]
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x5555, lsl #16
               	mul	x2, x0, x17
               	asr	x2, x2, #32
               	add	x2, x2, x2, lsr #63
               	add	x2, x2, x2, lsl #1
               	sub	x0, x0, x2
               	strb	w0, [sp, #0x14e]
               	ldrsb	x0, [sp, #0x2f]
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x5555, lsl #16
               	mul	x2, x0, x17
               	asr	x2, x2, #32
               	add	x2, x2, x2, lsr #63
               	add	x2, x2, x2, lsl #1
               	sub	x0, x0, x2
               	strb	w0, [sp, #0x14f]
               	add	x0, sp, #0x120
               	ldp	x16, x17, [x3]
               	stp	x16, x17, [x0]
               	mov	x0, #0x0                // =0
               	mov	x5, #0x5556             // =21846
               	movk	x5, #0x5555, lsl #16
               	ldrsb	x2, [x4, x0]
               	mul	x3, x2, x5
               	asr	x3, x3, #32
               	add	x3, x3, x3, lsr #63
               	add	x3, x3, x3, lsl #1
               	sub	x2, x2, x3
               	strb	w2, [x1, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x1, sp, #0x120
               	add	x2, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x1, x0]
               	ldrb	w4, [x2, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x4, sp, #0x40
               	mov	x0, #0x3e8              // =1000
               	ldrh	w1, [sp, #0x40]
               	mul	x1, x1, x0
               	ldrh	w3, [sp, #0x42]
               	mul	x3, x3, x0
               	ldrh	w5, [sp, #0x44]
               	mul	x5, x5, x0
               	ldrh	w6, [sp, #0x46]
               	mul	x6, x6, x0
               	ldrh	w7, [sp, #0x48]
               	mul	x7, x7, x0
               	ldrh	w8, [sp, #0x4a]
               	mul	x8, x8, x0
               	ldrh	w9, [sp, #0x4c]
               	mul	x9, x9, x0
               	ldrh	w10, [sp, #0x4e]
               	mul	x10, x10, x0
               	and	x1, x1, #0xffff
               	strh	w1, [sp, #0x140]
               	and	x1, x3, #0xffff
               	strh	w1, [sp, #0x142]
               	and	x1, x5, #0xffff
               	strh	w1, [sp, #0x144]
               	and	x1, x6, #0xffff
               	strh	w1, [sp, #0x146]
               	and	x1, x7, #0xffff
               	strh	w1, [sp, #0x148]
               	and	x1, x8, #0xffff
               	strh	w1, [sp, #0x14a]
               	and	x1, x9, #0xffff
               	strh	w1, [sp, #0x14c]
               	and	x1, x10, #0xffff
               	strh	w1, [sp, #0x14e]
               	mov	x1, #0x0                // =0
               	ldrh	w3, [x4, x1, lsl #1]
               	mul	x3, x3, x0
               	and	x3, x3, #0xffff
               	strh	w3, [x2, x1, lsl #1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x8
               	b.lt	<addr>
               	add	x1, sp, #0x140
               	add	x2, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x1, x0]
               	ldrb	w4, [x2, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x4, sp, #0xe0
               	mov	x1, #0x7                // =7
               	ldr	x0, [sp, #0xe0]
               	mul	x0, x0, x1
               	ldr	x3, [sp, #0xe8]
               	mul	x3, x3, x1
               	str	x0, [sp, #0x140]
               	str	x3, [sp, #0x148]
               	mov	x0, #0x0                // =0
               	ldr	x3, [x4, x0, lsl #3]
               	mul	x3, x3, x1
               	str	x3, [x2, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	add	x2, sp, #0x140
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x0, #0x40               // =64
               	mov	x4, sp
               	add	x2, sp, #0x140
               	ldrb	w3, [sp]
               	sub	x3, x0, x3
               	strb	w3, [sp, #0x140]
               	ldrb	w3, [sp, #0x1]
               	sub	x3, x0, x3
               	strb	w3, [sp, #0x141]
               	ldrb	w3, [sp, #0x2]
               	sub	x3, x0, x3
               	strb	w3, [sp, #0x142]
               	ldrb	w3, [sp, #0x3]
               	sub	x3, x0, x3
               	strb	w3, [sp, #0x143]
               	ldrb	w3, [sp, #0x4]
               	sub	x3, x0, x3
               	strb	w3, [sp, #0x144]
               	ldrb	w3, [sp, #0x5]
               	sub	x3, x0, x3
               	strb	w3, [sp, #0x145]
               	ldrb	w3, [sp, #0x6]
               	sub	x3, x0, x3
               	strb	w3, [sp, #0x146]
               	ldrb	w3, [sp, #0x7]
               	sub	x3, x0, x3
               	strb	w3, [sp, #0x147]
               	ldrb	w3, [sp, #0x8]
               	sub	x3, x0, x3
               	strb	w3, [sp, #0x148]
               	ldrb	w3, [sp, #0x9]
               	sub	x3, x0, x3
               	strb	w3, [sp, #0x149]
               	ldrb	w3, [sp, #0xa]
               	sub	x3, x0, x3
               	strb	w3, [sp, #0x14a]
               	ldrb	w3, [sp, #0xb]
               	sub	x3, x0, x3
               	strb	w3, [sp, #0x14b]
               	ldrb	w3, [sp, #0xc]
               	sub	x3, x0, x3
               	strb	w3, [sp, #0x14c]
               	ldrb	w3, [sp, #0xd]
               	sub	x3, x0, x3
               	strb	w3, [sp, #0x14d]
               	ldrb	w3, [sp, #0xe]
               	sub	x3, x0, x3
               	strb	w3, [sp, #0x14e]
               	ldrb	w3, [sp, #0xf]
               	sub	x0, x0, x3
               	strb	w0, [sp, #0x14f]
               	add	x0, sp, #0x120
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	mov	x0, #0x0                // =0
               	mov	x2, #0x40               // =64
               	ldrb	w3, [x4, x0]
               	sub	x2, x2, x3
               	and	x2, x2, #0xff
               	strb	w2, [x1, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x2, sp, #0x120
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x0, #0x64               // =100
               	add	x4, sp, #0x20
               	add	x2, sp, #0x140
               	ldrsb	x3, [sp, #0x20]
               	sub	x3, x0, x3
               	strb	w3, [sp, #0x140]
               	ldrsb	x3, [sp, #0x21]
               	sub	x3, x0, x3
               	strb	w3, [sp, #0x141]
               	ldrsb	x3, [sp, #0x22]
               	sub	x3, x0, x3
               	strb	w3, [sp, #0x142]
               	ldrsb	x3, [sp, #0x23]
               	sub	x3, x0, x3
               	strb	w3, [sp, #0x143]
               	ldrsb	x3, [sp, #0x24]
               	sub	x3, x0, x3
               	strb	w3, [sp, #0x144]
               	ldrsb	x3, [sp, #0x25]
               	sub	x3, x0, x3
               	strb	w3, [sp, #0x145]
               	ldrsb	x3, [sp, #0x26]
               	sub	x3, x0, x3
               	strb	w3, [sp, #0x146]
               	ldrsb	x3, [sp, #0x27]
               	sub	x3, x0, x3
               	strb	w3, [sp, #0x147]
               	ldrsb	x3, [sp, #0x28]
               	sub	x3, x0, x3
               	strb	w3, [sp, #0x148]
               	ldrsb	x3, [sp, #0x29]
               	sub	x3, x0, x3
               	strb	w3, [sp, #0x149]
               	ldrsb	x3, [sp, #0x2a]
               	sub	x3, x0, x3
               	strb	w3, [sp, #0x14a]
               	ldrsb	x3, [sp, #0x2b]
               	sub	x3, x0, x3
               	strb	w3, [sp, #0x14b]
               	ldrsb	x3, [sp, #0x2c]
               	sub	x3, x0, x3
               	strb	w3, [sp, #0x14c]
               	ldrsb	x3, [sp, #0x2d]
               	sub	x3, x0, x3
               	strb	w3, [sp, #0x14d]
               	ldrsb	x3, [sp, #0x2e]
               	sub	x3, x0, x3
               	strb	w3, [sp, #0x14e]
               	ldrsb	x3, [sp, #0x2f]
               	sub	x0, x0, x3
               	strb	w0, [sp, #0x14f]
               	add	x0, sp, #0x120
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	mov	x0, #0x0                // =0
               	mov	x2, #0x64               // =100
               	ldrsb	x3, [x4, x0]
               	sub	x2, x2, x3
               	strb	w2, [x1, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x2, sp, #0x120
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x0, #0xfa               // =250
               	add	x4, sp, #0x10
               	add	x2, sp, #0x140
               	ldrb	w3, [sp, #0x10]
               	udiv	w3, w0, w3
               	strb	w3, [sp, #0x140]
               	ldrb	w3, [sp, #0x11]
               	udiv	w3, w0, w3
               	strb	w3, [sp, #0x141]
               	ldrb	w3, [sp, #0x12]
               	udiv	w3, w0, w3
               	strb	w3, [sp, #0x142]
               	ldrb	w3, [sp, #0x13]
               	udiv	w3, w0, w3
               	strb	w3, [sp, #0x143]
               	ldrb	w3, [sp, #0x14]
               	udiv	w3, w0, w3
               	strb	w3, [sp, #0x144]
               	ldrb	w3, [sp, #0x15]
               	udiv	w3, w0, w3
               	strb	w3, [sp, #0x145]
               	ldrb	w3, [sp, #0x16]
               	udiv	w3, w0, w3
               	strb	w3, [sp, #0x146]
               	ldrb	w3, [sp, #0x17]
               	udiv	w3, w0, w3
               	strb	w3, [sp, #0x147]
               	ldrb	w3, [sp, #0x18]
               	udiv	w3, w0, w3
               	strb	w3, [sp, #0x148]
               	ldrb	w3, [sp, #0x19]
               	udiv	w3, w0, w3
               	strb	w3, [sp, #0x149]
               	ldrb	w3, [sp, #0x1a]
               	udiv	w3, w0, w3
               	strb	w3, [sp, #0x14a]
               	ldrb	w3, [sp, #0x1b]
               	udiv	w3, w0, w3
               	strb	w3, [sp, #0x14b]
               	ldrb	w3, [sp, #0x1c]
               	udiv	w3, w0, w3
               	strb	w3, [sp, #0x14c]
               	ldrb	w3, [sp, #0x1d]
               	udiv	w3, w0, w3
               	strb	w3, [sp, #0x14d]
               	ldrb	w3, [sp, #0x1e]
               	udiv	w3, w0, w3
               	strb	w3, [sp, #0x14e]
               	ldrb	w3, [sp, #0x1f]
               	udiv	w0, w0, w3
               	strb	w0, [sp, #0x14f]
               	add	x0, sp, #0x120
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	mov	x0, #0x0                // =0
               	mov	x2, #0xfa               // =250
               	ldrb	w3, [x4, x0]
               	sdiv	w2, w2, w3
               	and	x2, x2, #0xff
               	strb	w2, [x1, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x2, sp, #0x120
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x0, #0xfa               // =250
               	add	x4, sp, #0x10
               	add	x2, sp, #0x140
               	ldrb	w3, [sp, #0x10]
               	udiv	w17, w0, w3
               	msub	w3, w17, w3, w0
               	strb	w3, [sp, #0x140]
               	ldrb	w3, [sp, #0x11]
               	udiv	w17, w0, w3
               	msub	w3, w17, w3, w0
               	strb	w3, [sp, #0x141]
               	ldrb	w3, [sp, #0x12]
               	udiv	w17, w0, w3
               	msub	w3, w17, w3, w0
               	strb	w3, [sp, #0x142]
               	ldrb	w3, [sp, #0x13]
               	udiv	w17, w0, w3
               	msub	w3, w17, w3, w0
               	strb	w3, [sp, #0x143]
               	ldrb	w3, [sp, #0x14]
               	udiv	w17, w0, w3
               	msub	w3, w17, w3, w0
               	strb	w3, [sp, #0x144]
               	ldrb	w3, [sp, #0x15]
               	udiv	w17, w0, w3
               	msub	w3, w17, w3, w0
               	strb	w3, [sp, #0x145]
               	ldrb	w3, [sp, #0x16]
               	udiv	w17, w0, w3
               	msub	w3, w17, w3, w0
               	strb	w3, [sp, #0x146]
               	ldrb	w3, [sp, #0x17]
               	udiv	w17, w0, w3
               	msub	w3, w17, w3, w0
               	strb	w3, [sp, #0x147]
               	ldrb	w3, [sp, #0x18]
               	udiv	w17, w0, w3
               	msub	w3, w17, w3, w0
               	strb	w3, [sp, #0x148]
               	ldrb	w3, [sp, #0x19]
               	udiv	w17, w0, w3
               	msub	w3, w17, w3, w0
               	strb	w3, [sp, #0x149]
               	ldrb	w3, [sp, #0x1a]
               	udiv	w17, w0, w3
               	msub	w3, w17, w3, w0
               	strb	w3, [sp, #0x14a]
               	ldrb	w3, [sp, #0x1b]
               	udiv	w17, w0, w3
               	msub	w3, w17, w3, w0
               	strb	w3, [sp, #0x14b]
               	ldrb	w3, [sp, #0x1c]
               	udiv	w17, w0, w3
               	msub	w3, w17, w3, w0
               	strb	w3, [sp, #0x14c]
               	ldrb	w3, [sp, #0x1d]
               	udiv	w17, w0, w3
               	msub	w3, w17, w3, w0
               	strb	w3, [sp, #0x14d]
               	ldrb	w3, [sp, #0x1e]
               	udiv	w17, w0, w3
               	msub	w3, w17, w3, w0
               	strb	w3, [sp, #0x14e]
               	ldrb	w3, [sp, #0x1f]
               	udiv	w17, w0, w3
               	msub	w0, w17, w3, w0
               	strb	w0, [sp, #0x14f]
               	add	x0, sp, #0x120
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	mov	x0, #0x0                // =0
               	mov	x2, #0xfa               // =250
               	ldrb	w3, [x4, x0]
               	sdiv	w17, w2, w3
               	msub	w2, w17, w3, w2
               	and	x2, x2, #0xff
               	strb	w2, [x1, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x2, sp, #0x120
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x0, #0xf                // =15
               	add	x3, sp, #0x10
               	add	x2, sp, #0x140
               	ldrb	w4, [sp, #0x10]
               	and	x4, x0, x4
               	strb	w4, [sp, #0x140]
               	ldrb	w4, [sp, #0x11]
               	and	x4, x0, x4
               	strb	w4, [sp, #0x141]
               	ldrb	w4, [sp, #0x12]
               	and	x4, x0, x4
               	strb	w4, [sp, #0x142]
               	ldrb	w4, [sp, #0x13]
               	and	x4, x0, x4
               	strb	w4, [sp, #0x143]
               	ldrb	w4, [sp, #0x14]
               	and	x4, x0, x4
               	strb	w4, [sp, #0x144]
               	ldrb	w4, [sp, #0x15]
               	and	x4, x0, x4
               	strb	w4, [sp, #0x145]
               	ldrb	w4, [sp, #0x16]
               	and	x4, x0, x4
               	strb	w4, [sp, #0x146]
               	ldrb	w4, [sp, #0x17]
               	and	x4, x0, x4
               	strb	w4, [sp, #0x147]
               	ldrb	w4, [sp, #0x18]
               	and	x4, x0, x4
               	strb	w4, [sp, #0x148]
               	ldrb	w4, [sp, #0x19]
               	and	x4, x0, x4
               	strb	w4, [sp, #0x149]
               	ldrb	w4, [sp, #0x1a]
               	and	x4, x0, x4
               	strb	w4, [sp, #0x14a]
               	ldrb	w4, [sp, #0x1b]
               	and	x4, x0, x4
               	strb	w4, [sp, #0x14b]
               	ldrb	w4, [sp, #0x1c]
               	and	x4, x0, x4
               	strb	w4, [sp, #0x14c]
               	ldrb	w4, [sp, #0x1d]
               	and	x4, x0, x4
               	strb	w4, [sp, #0x14d]
               	ldrb	w4, [sp, #0x1e]
               	and	x4, x0, x4
               	strb	w4, [sp, #0x14e]
               	ldrb	w4, [sp, #0x1f]
               	and	x0, x0, x4
               	strb	w0, [sp, #0x14f]
               	add	x0, sp, #0x120
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	mov	x0, #0x0                // =0
               	ldrb	w2, [x3, x0]
               	and	x2, x2, #0xf
               	strb	w2, [x1, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x2, sp, #0x120
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x0, #0x3                // =3
               	add	x4, sp, #0x160
               	add	x2, sp, #0x140
               	ldrb	w3, [sp, #0x160]
               	lsl	x3, x0, x3
               	strb	w3, [sp, #0x140]
               	ldrb	w3, [sp, #0x161]
               	lsl	x3, x0, x3
               	strb	w3, [sp, #0x141]
               	ldrb	w3, [sp, #0x162]
               	lsl	x3, x0, x3
               	strb	w3, [sp, #0x142]
               	ldrb	w3, [sp, #0x163]
               	lsl	x3, x0, x3
               	strb	w3, [sp, #0x143]
               	ldrb	w3, [sp, #0x164]
               	lsl	x3, x0, x3
               	strb	w3, [sp, #0x144]
               	ldrb	w3, [sp, #0x165]
               	lsl	x3, x0, x3
               	strb	w3, [sp, #0x145]
               	ldrb	w3, [sp, #0x166]
               	lsl	x3, x0, x3
               	strb	w3, [sp, #0x146]
               	ldrb	w3, [sp, #0x167]
               	lsl	x3, x0, x3
               	strb	w3, [sp, #0x147]
               	ldrb	w3, [sp, #0x168]
               	lsl	x3, x0, x3
               	strb	w3, [sp, #0x148]
               	ldrb	w3, [sp, #0x169]
               	lsl	x3, x0, x3
               	strb	w3, [sp, #0x149]
               	ldrb	w3, [sp, #0x16a]
               	lsl	x3, x0, x3
               	strb	w3, [sp, #0x14a]
               	ldrb	w3, [sp, #0x16b]
               	lsl	x3, x0, x3
               	strb	w3, [sp, #0x14b]
               	ldrb	w3, [sp, #0x16c]
               	lsl	x3, x0, x3
               	strb	w3, [sp, #0x14c]
               	ldrb	w3, [sp, #0x16d]
               	lsl	x3, x0, x3
               	strb	w3, [sp, #0x14d]
               	ldrb	w3, [sp, #0x16e]
               	lsl	x3, x0, x3
               	strb	w3, [sp, #0x14e]
               	ldrb	w3, [sp, #0x16f]
               	lsl	x0, x0, x3
               	strb	w0, [sp, #0x14f]
               	add	x0, sp, #0x120
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	mov	x0, #0x0                // =0
               	mov	x2, #0x3                // =3
               	ldrb	w3, [x4, x0]
               	lsl	x2, x2, x3
               	and	x2, x2, #0xff
               	strb	w2, [x1, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x2, sp, #0x120
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x0, #0x80               // =128
               	add	x4, sp, #0x160
               	add	x2, sp, #0x140
               	ldrb	w3, [sp, #0x160]
               	lsr	x3, x0, x3
               	strb	w3, [sp, #0x140]
               	ldrb	w3, [sp, #0x161]
               	lsr	x3, x0, x3
               	strb	w3, [sp, #0x141]
               	ldrb	w3, [sp, #0x162]
               	lsr	x3, x0, x3
               	strb	w3, [sp, #0x142]
               	ldrb	w3, [sp, #0x163]
               	lsr	x3, x0, x3
               	strb	w3, [sp, #0x143]
               	ldrb	w3, [sp, #0x164]
               	lsr	x3, x0, x3
               	strb	w3, [sp, #0x144]
               	ldrb	w3, [sp, #0x165]
               	lsr	x3, x0, x3
               	strb	w3, [sp, #0x145]
               	ldrb	w3, [sp, #0x166]
               	lsr	x3, x0, x3
               	strb	w3, [sp, #0x146]
               	ldrb	w3, [sp, #0x167]
               	lsr	x3, x0, x3
               	strb	w3, [sp, #0x147]
               	ldrb	w3, [sp, #0x168]
               	lsr	x3, x0, x3
               	strb	w3, [sp, #0x148]
               	ldrb	w3, [sp, #0x169]
               	lsr	x3, x0, x3
               	strb	w3, [sp, #0x149]
               	ldrb	w3, [sp, #0x16a]
               	lsr	x3, x0, x3
               	strb	w3, [sp, #0x14a]
               	ldrb	w3, [sp, #0x16b]
               	lsr	x3, x0, x3
               	strb	w3, [sp, #0x14b]
               	ldrb	w3, [sp, #0x16c]
               	lsr	x3, x0, x3
               	strb	w3, [sp, #0x14c]
               	ldrb	w3, [sp, #0x16d]
               	lsr	x3, x0, x3
               	strb	w3, [sp, #0x14d]
               	ldrb	w3, [sp, #0x16e]
               	lsr	x3, x0, x3
               	strb	w3, [sp, #0x14e]
               	ldrb	w3, [sp, #0x16f]
               	lsr	x0, x0, x3
               	strb	w0, [sp, #0x14f]
               	add	x0, sp, #0x120
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	mov	x0, #0x0                // =0
               	mov	x2, #0x80               // =128
               	ldrb	w3, [x4, x0]
               	lsr	x2, x2, x3
               	and	x2, x2, #0xff
               	strb	w2, [x1, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x2, sp, #0x120
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x0, #-0x7               // =-7
               	add	x4, sp, #0xb0
               	ldrsw	x2, [sp, #0xb0]
               	sdiv	x2, x0, x2
               	ldrsw	x3, [sp, #0xb4]
               	sdiv	x3, x0, x3
               	ldrsw	x5, [sp, #0xb8]
               	sdiv	x5, x0, x5
               	ldrsw	x6, [sp, #0xbc]
               	sdiv	x0, x0, x6
               	str	w2, [sp, #0x140]
               	str	w3, [sp, #0x144]
               	str	w5, [sp, #0x148]
               	str	w0, [sp, #0x14c]
               	mov	x0, #0x0                // =0
               	mov	x2, #-0x7               // =-7
               	ldrsw	x3, [x4, x0, lsl #2]
               	sdiv	w2, w2, w3
               	str	w2, [x1, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	add	x2, sp, #0x140
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x0, #-0x7               // =-7
               	add	x4, sp, #0xb0
               	ldrsw	x2, [sp, #0xb0]
               	sdiv	x17, x0, x2
               	msub	x2, x17, x2, x0
               	ldrsw	x3, [sp, #0xb4]
               	sdiv	x17, x0, x3
               	msub	x3, x17, x3, x0
               	ldrsw	x5, [sp, #0xb8]
               	sdiv	x17, x0, x5
               	msub	x5, x17, x5, x0
               	ldrsw	x6, [sp, #0xbc]
               	sdiv	x17, x0, x6
               	msub	x0, x17, x6, x0
               	str	w2, [sp, #0x140]
               	str	w3, [sp, #0x144]
               	str	w5, [sp, #0x148]
               	str	w0, [sp, #0x14c]
               	mov	x0, #0x0                // =0
               	mov	x2, #-0x7               // =-7
               	ldrsw	x3, [x4, x0, lsl #2]
               	sdiv	w17, w2, w3
               	msub	w2, w17, w3, w2
               	str	w2, [x1, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	add	x2, sp, #0x140
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x3, sp
               	add	x0, sp, #0x140
               	ldrb	w2, [sp]
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x5555, lsl #16
               	mul	x2, x2, x17
               	lsr	x2, x2, #32
               	strb	w2, [sp, #0x140]
               	ldrb	w2, [sp, #0x1]
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x5555, lsl #16
               	mul	x2, x2, x17
               	lsr	x2, x2, #32
               	strb	w2, [sp, #0x141]
               	ldrb	w2, [sp, #0x2]
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x5555, lsl #16
               	mul	x2, x2, x17
               	lsr	x2, x2, #32
               	strb	w2, [sp, #0x142]
               	ldrb	w2, [sp, #0x3]
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x5555, lsl #16
               	mul	x2, x2, x17
               	lsr	x2, x2, #32
               	strb	w2, [sp, #0x143]
               	ldrb	w2, [sp, #0x4]
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x5555, lsl #16
               	mul	x2, x2, x17
               	lsr	x2, x2, #32
               	strb	w2, [sp, #0x144]
               	ldrb	w2, [sp, #0x5]
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x5555, lsl #16
               	mul	x2, x2, x17
               	lsr	x2, x2, #32
               	strb	w2, [sp, #0x145]
               	ldrb	w2, [sp, #0x6]
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x5555, lsl #16
               	mul	x2, x2, x17
               	lsr	x2, x2, #32
               	strb	w2, [sp, #0x146]
               	ldrb	w2, [sp, #0x7]
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x5555, lsl #16
               	mul	x2, x2, x17
               	lsr	x2, x2, #32
               	strb	w2, [sp, #0x147]
               	ldrb	w2, [sp, #0x8]
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x5555, lsl #16
               	mul	x2, x2, x17
               	lsr	x2, x2, #32
               	strb	w2, [sp, #0x148]
               	ldrb	w2, [sp, #0x9]
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x5555, lsl #16
               	mul	x2, x2, x17
               	lsr	x2, x2, #32
               	strb	w2, [sp, #0x149]
               	ldrb	w2, [sp, #0xa]
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x5555, lsl #16
               	mul	x2, x2, x17
               	lsr	x2, x2, #32
               	strb	w2, [sp, #0x14a]
               	ldrb	w2, [sp, #0xb]
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x5555, lsl #16
               	mul	x2, x2, x17
               	lsr	x2, x2, #32
               	strb	w2, [sp, #0x14b]
               	ldrb	w2, [sp, #0xc]
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x5555, lsl #16
               	mul	x2, x2, x17
               	lsr	x2, x2, #32
               	strb	w2, [sp, #0x14c]
               	ldrb	w2, [sp, #0xd]
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x5555, lsl #16
               	mul	x2, x2, x17
               	lsr	x2, x2, #32
               	strb	w2, [sp, #0x14d]
               	ldrb	w2, [sp, #0xe]
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x5555, lsl #16
               	mul	x2, x2, x17
               	lsr	x2, x2, #32
               	strb	w2, [sp, #0x14e]
               	ldrb	w2, [sp, #0xf]
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x5555, lsl #16
               	mul	x2, x2, x17
               	lsr	x2, x2, #32
               	strb	w2, [sp, #0x14f]
               	add	x2, sp, #0x120
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	mov	x0, #0x0                // =0
               	mov	x4, #0x5556             // =21846
               	movk	x4, #0x5555, lsl #16
               	ldrb	w2, [x3, x0]
               	mul	x2, x2, x4
               	lsr	x2, x2, #32
               	strb	w2, [x1, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x2, sp, #0x120
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x3, sp, #0xa0
               	ldrsw	x0, [sp, #0xa0]
               	mov	x17, #0x2493            // =9363
               	movk	x17, #0x9249, lsl #16
               	mul	x0, x0, x17
               	asr	x0, x0, #34
               	add	x2, x0, x0, lsr #63
               	ldrsw	x0, [sp, #0xa4]
               	mov	x17, #0x2493            // =9363
               	movk	x17, #0x9249, lsl #16
               	mul	x0, x0, x17
               	asr	x0, x0, #34
               	add	x4, x0, x0, lsr #63
               	ldrsw	x0, [sp, #0xa8]
               	mov	x17, #0x2493            // =9363
               	movk	x17, #0x9249, lsl #16
               	mul	x0, x0, x17
               	asr	x0, x0, #34
               	add	x5, x0, x0, lsr #63
               	ldrsw	x0, [sp, #0xac]
               	mov	x17, #0x2493            // =9363
               	movk	x17, #0x9249, lsl #16
               	mul	x0, x0, x17
               	asr	x0, x0, #34
               	add	x0, x0, x0, lsr #63
               	str	w2, [sp, #0x140]
               	str	w4, [sp, #0x144]
               	str	w5, [sp, #0x148]
               	str	w0, [sp, #0x14c]
               	mov	x0, #0x0                // =0
               	mov	x4, #0x2493             // =9363
               	movk	x4, #0x9249, lsl #16
               	ldrsw	x2, [x3, x0, lsl #2]
               	mul	x2, x2, x4
               	asr	x2, x2, #34
               	add	x2, x2, x2, lsr #63
               	str	w2, [x1, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	add	x2, sp, #0x140
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x3, sp
               	ldr	q0, [sp]
               	neg	v0.16b, v0.16b
               	str	q0, [sp, #0x140]
               	mov	x0, #0x0                // =0
               	ldrb	w2, [x3, x0]
               	neg	x2, x2
               	and	x2, x2, #0xff
               	strb	w2, [x1, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x2, sp, #0x140
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x3, sp, #0x20
               	ldr	q0, [sp, #0x20]
               	neg	v0.16b, v0.16b
               	str	q0, [sp, #0x140]
               	mov	x0, #0x0                // =0
               	ldrsb	x2, [x3, x0]
               	neg	x2, x2
               	strb	w2, [x1, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x2, sp, #0x140
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x3, sp, #0xa0
               	ldr	q0, [sp, #0xa0]
               	neg	v0.4s, v0.4s
               	str	q0, [sp, #0x140]
               	mov	x0, #0x0                // =0
               	ldrsw	x2, [x3, x0, lsl #2]
               	neg	x2, x2
               	str	w2, [x1, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	add	x2, sp, #0x140
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x3, sp
               	ldr	q0, [sp]
               	mvn	v0.16b, v0.16b
               	str	q0, [sp, #0x140]
               	mov	x0, #0x0                // =0
               	ldrb	w2, [x3, x0]
               	mvn	x2, x2
               	and	x2, x2, #0xff
               	strb	w2, [x1, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x2, sp, #0x140
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x3, sp, #0xe0
               	ldr	q0, [sp, #0xe0]
               	mvn	v0.16b, v0.16b
               	str	q0, [sp, #0x140]
               	mov	x0, #0x0                // =0
               	ldr	x2, [x3, x0, lsl #3]
               	mvn	x2, x2
               	str	x2, [x1, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	add	x1, sp, #0x140
               	add	x2, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x1, x0]
               	ldrb	w4, [x2, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x0, sp
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x10]
               	add	v0.16b, v0.16b, v1.16b
               	add	x2, sp, #0x120
               	str	q0, [sp, #0x120]
               	add	x1, sp, #0x140
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x10]
               	add	v0.16b, v0.16b, v1.16b
               	str	q0, [sp, #0x140]
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x1, x0]
               	ldrb	w4, [x2, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x0, sp
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x10]
               	sub	v0.16b, v0.16b, v1.16b
               	add	x2, sp, #0x120
               	str	q0, [sp, #0x120]
               	add	x1, sp, #0x140
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x10]
               	sub	v0.16b, v0.16b, v1.16b
               	str	q0, [sp, #0x140]
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x1, x0]
               	ldrb	w4, [x2, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x0, sp
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x10]
               	mul	v0.16b, v0.16b, v1.16b
               	add	x2, sp, #0x120
               	str	q0, [sp, #0x120]
               	add	x1, sp, #0x140
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x10]
               	mul	v0.16b, v0.16b, v1.16b
               	str	q0, [sp, #0x140]
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x1, x0]
               	ldrb	w4, [x2, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x0, sp
               	add	x1, sp, #0x140
               	ldrb	w2, [sp]
               	ldrb	w3, [sp, #0x10]
               	udiv	w2, w2, w3
               	strb	w2, [sp, #0x140]
               	ldrb	w2, [sp, #0x1]
               	ldrb	w3, [sp, #0x11]
               	udiv	w2, w2, w3
               	strb	w2, [sp, #0x141]
               	ldrb	w2, [sp, #0x2]
               	ldrb	w3, [sp, #0x12]
               	udiv	w2, w2, w3
               	strb	w2, [sp, #0x142]
               	ldrb	w2, [sp, #0x3]
               	ldrb	w3, [sp, #0x13]
               	udiv	w2, w2, w3
               	strb	w2, [sp, #0x143]
               	ldrb	w2, [sp, #0x4]
               	ldrb	w3, [sp, #0x14]
               	udiv	w2, w2, w3
               	strb	w2, [sp, #0x144]
               	ldrb	w2, [sp, #0x5]
               	ldrb	w3, [sp, #0x15]
               	udiv	w2, w2, w3
               	strb	w2, [sp, #0x145]
               	ldrb	w2, [sp, #0x6]
               	ldrb	w3, [sp, #0x16]
               	udiv	w2, w2, w3
               	strb	w2, [sp, #0x146]
               	ldrb	w2, [sp, #0x7]
               	ldrb	w3, [sp, #0x17]
               	udiv	w2, w2, w3
               	strb	w2, [sp, #0x147]
               	ldrb	w2, [sp, #0x8]
               	ldrb	w3, [sp, #0x18]
               	udiv	w2, w2, w3
               	strb	w2, [sp, #0x148]
               	ldrb	w2, [sp, #0x9]
               	ldrb	w3, [sp, #0x19]
               	udiv	w2, w2, w3
               	strb	w2, [sp, #0x149]
               	ldrb	w2, [sp, #0xa]
               	ldrb	w3, [sp, #0x1a]
               	udiv	w2, w2, w3
               	strb	w2, [sp, #0x14a]
               	ldrb	w2, [sp, #0xb]
               	ldrb	w3, [sp, #0x1b]
               	udiv	w2, w2, w3
               	strb	w2, [sp, #0x14b]
               	ldrb	w2, [sp, #0xc]
               	ldrb	w3, [sp, #0x1c]
               	udiv	w2, w2, w3
               	strb	w2, [sp, #0x14c]
               	ldrb	w2, [sp, #0xd]
               	ldrb	w3, [sp, #0x1d]
               	udiv	w2, w2, w3
               	strb	w2, [sp, #0x14d]
               	ldrb	w2, [sp, #0xe]
               	ldrb	w3, [sp, #0x1e]
               	udiv	w2, w2, w3
               	strb	w2, [sp, #0x14e]
               	ldrb	w2, [sp, #0xf]
               	ldrb	w3, [sp, #0x1f]
               	udiv	w2, w2, w3
               	strb	w2, [sp, #0x14f]
               	add	x2, sp, #0x100
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x2]
               	add	x1, sp, #0x120
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	add	x0, sp, #0x140
               	ldrb	w3, [sp]
               	ldrb	w4, [sp, #0x10]
               	udiv	w3, w3, w4
               	strb	w3, [sp, #0x140]
               	ldrb	w3, [sp, #0x121]
               	ldrb	w4, [sp, #0x11]
               	udiv	w3, w3, w4
               	strb	w3, [sp, #0x141]
               	ldrb	w3, [sp, #0x122]
               	ldrb	w4, [sp, #0x12]
               	udiv	w3, w3, w4
               	strb	w3, [sp, #0x142]
               	ldrb	w3, [sp, #0x123]
               	ldrb	w4, [sp, #0x13]
               	udiv	w3, w3, w4
               	strb	w3, [sp, #0x143]
               	ldrb	w3, [sp, #0x124]
               	ldrb	w4, [sp, #0x14]
               	udiv	w3, w3, w4
               	strb	w3, [sp, #0x144]
               	ldrb	w3, [sp, #0x125]
               	ldrb	w4, [sp, #0x15]
               	udiv	w3, w3, w4
               	strb	w3, [sp, #0x145]
               	ldrb	w3, [sp, #0x126]
               	ldrb	w4, [sp, #0x16]
               	udiv	w3, w3, w4
               	strb	w3, [sp, #0x146]
               	ldrb	w3, [sp, #0x127]
               	ldrb	w4, [sp, #0x17]
               	udiv	w3, w3, w4
               	strb	w3, [sp, #0x147]
               	ldrb	w3, [sp, #0x128]
               	ldrb	w4, [sp, #0x18]
               	udiv	w3, w3, w4
               	strb	w3, [sp, #0x148]
               	ldrb	w3, [sp, #0x129]
               	ldrb	w4, [sp, #0x19]
               	udiv	w3, w3, w4
               	strb	w3, [sp, #0x149]
               	ldrb	w3, [sp, #0x12a]
               	ldrb	w4, [sp, #0x1a]
               	udiv	w3, w3, w4
               	strb	w3, [sp, #0x14a]
               	ldrb	w3, [sp, #0x12b]
               	ldrb	w4, [sp, #0x1b]
               	udiv	w3, w3, w4
               	strb	w3, [sp, #0x14b]
               	ldrb	w3, [sp, #0x12c]
               	ldrb	w4, [sp, #0x1c]
               	udiv	w3, w3, w4
               	strb	w3, [sp, #0x14c]
               	ldrb	w3, [sp, #0x12d]
               	ldrb	w4, [sp, #0x1d]
               	udiv	w3, w3, w4
               	strb	w3, [sp, #0x14d]
               	ldrb	w3, [sp, #0x12e]
               	ldrb	w4, [sp, #0x1e]
               	udiv	w3, w3, w4
               	strb	w3, [sp, #0x14e]
               	ldrb	w3, [sp, #0x12f]
               	ldrb	w4, [sp, #0x1f]
               	udiv	w3, w3, w4
               	strb	w3, [sp, #0x14f]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x1, x0]
               	ldrb	w4, [x2, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x0, sp
               	add	x1, sp, #0x140
               	ldrb	w2, [sp]
               	ldrb	w3, [sp, #0x10]
               	udiv	w17, w2, w3
               	msub	w2, w17, w3, w2
               	strb	w2, [sp, #0x140]
               	ldrb	w2, [sp, #0x1]
               	ldrb	w3, [sp, #0x11]
               	udiv	w17, w2, w3
               	msub	w2, w17, w3, w2
               	strb	w2, [sp, #0x141]
               	ldrb	w2, [sp, #0x2]
               	ldrb	w3, [sp, #0x12]
               	udiv	w17, w2, w3
               	msub	w2, w17, w3, w2
               	strb	w2, [sp, #0x142]
               	ldrb	w2, [sp, #0x3]
               	ldrb	w3, [sp, #0x13]
               	udiv	w17, w2, w3
               	msub	w2, w17, w3, w2
               	strb	w2, [sp, #0x143]
               	ldrb	w2, [sp, #0x4]
               	ldrb	w3, [sp, #0x14]
               	udiv	w17, w2, w3
               	msub	w2, w17, w3, w2
               	strb	w2, [sp, #0x144]
               	ldrb	w2, [sp, #0x5]
               	ldrb	w3, [sp, #0x15]
               	udiv	w17, w2, w3
               	msub	w2, w17, w3, w2
               	strb	w2, [sp, #0x145]
               	ldrb	w2, [sp, #0x6]
               	ldrb	w3, [sp, #0x16]
               	udiv	w17, w2, w3
               	msub	w2, w17, w3, w2
               	strb	w2, [sp, #0x146]
               	ldrb	w2, [sp, #0x7]
               	ldrb	w3, [sp, #0x17]
               	udiv	w17, w2, w3
               	msub	w2, w17, w3, w2
               	strb	w2, [sp, #0x147]
               	ldrb	w2, [sp, #0x8]
               	ldrb	w3, [sp, #0x18]
               	udiv	w17, w2, w3
               	msub	w2, w17, w3, w2
               	strb	w2, [sp, #0x148]
               	ldrb	w2, [sp, #0x9]
               	ldrb	w3, [sp, #0x19]
               	udiv	w17, w2, w3
               	msub	w2, w17, w3, w2
               	strb	w2, [sp, #0x149]
               	ldrb	w2, [sp, #0xa]
               	ldrb	w3, [sp, #0x1a]
               	udiv	w17, w2, w3
               	msub	w2, w17, w3, w2
               	strb	w2, [sp, #0x14a]
               	ldrb	w2, [sp, #0xb]
               	ldrb	w3, [sp, #0x1b]
               	udiv	w17, w2, w3
               	msub	w2, w17, w3, w2
               	strb	w2, [sp, #0x14b]
               	ldrb	w2, [sp, #0xc]
               	ldrb	w3, [sp, #0x1c]
               	udiv	w17, w2, w3
               	msub	w2, w17, w3, w2
               	strb	w2, [sp, #0x14c]
               	ldrb	w2, [sp, #0xd]
               	ldrb	w3, [sp, #0x1d]
               	udiv	w17, w2, w3
               	msub	w2, w17, w3, w2
               	strb	w2, [sp, #0x14d]
               	ldrb	w2, [sp, #0xe]
               	ldrb	w3, [sp, #0x1e]
               	udiv	w17, w2, w3
               	msub	w2, w17, w3, w2
               	strb	w2, [sp, #0x14e]
               	ldrb	w2, [sp, #0xf]
               	ldrb	w3, [sp, #0x1f]
               	udiv	w17, w2, w3
               	msub	w2, w17, w3, w2
               	strb	w2, [sp, #0x14f]
               	add	x2, sp, #0x100
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x2]
               	add	x1, sp, #0x120
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	add	x0, sp, #0x140
               	ldrb	w3, [sp]
               	ldrb	w4, [sp, #0x10]
               	udiv	w17, w3, w4
               	msub	w3, w17, w4, w3
               	strb	w3, [sp, #0x140]
               	ldrb	w3, [sp, #0x121]
               	ldrb	w4, [sp, #0x11]
               	udiv	w17, w3, w4
               	msub	w3, w17, w4, w3
               	strb	w3, [sp, #0x141]
               	ldrb	w3, [sp, #0x122]
               	ldrb	w4, [sp, #0x12]
               	udiv	w17, w3, w4
               	msub	w3, w17, w4, w3
               	strb	w3, [sp, #0x142]
               	ldrb	w3, [sp, #0x123]
               	ldrb	w4, [sp, #0x13]
               	udiv	w17, w3, w4
               	msub	w3, w17, w4, w3
               	strb	w3, [sp, #0x143]
               	ldrb	w3, [sp, #0x124]
               	ldrb	w4, [sp, #0x14]
               	udiv	w17, w3, w4
               	msub	w3, w17, w4, w3
               	strb	w3, [sp, #0x144]
               	ldrb	w3, [sp, #0x125]
               	ldrb	w4, [sp, #0x15]
               	udiv	w17, w3, w4
               	msub	w3, w17, w4, w3
               	strb	w3, [sp, #0x145]
               	ldrb	w3, [sp, #0x126]
               	ldrb	w4, [sp, #0x16]
               	udiv	w17, w3, w4
               	msub	w3, w17, w4, w3
               	strb	w3, [sp, #0x146]
               	ldrb	w3, [sp, #0x127]
               	ldrb	w4, [sp, #0x17]
               	udiv	w17, w3, w4
               	msub	w3, w17, w4, w3
               	strb	w3, [sp, #0x147]
               	ldrb	w3, [sp, #0x128]
               	ldrb	w4, [sp, #0x18]
               	udiv	w17, w3, w4
               	msub	w3, w17, w4, w3
               	strb	w3, [sp, #0x148]
               	ldrb	w3, [sp, #0x129]
               	ldrb	w4, [sp, #0x19]
               	udiv	w17, w3, w4
               	msub	w3, w17, w4, w3
               	strb	w3, [sp, #0x149]
               	ldrb	w3, [sp, #0x12a]
               	ldrb	w4, [sp, #0x1a]
               	udiv	w17, w3, w4
               	msub	w3, w17, w4, w3
               	strb	w3, [sp, #0x14a]
               	ldrb	w3, [sp, #0x12b]
               	ldrb	w4, [sp, #0x1b]
               	udiv	w17, w3, w4
               	msub	w3, w17, w4, w3
               	strb	w3, [sp, #0x14b]
               	ldrb	w3, [sp, #0x12c]
               	ldrb	w4, [sp, #0x1c]
               	udiv	w17, w3, w4
               	msub	w3, w17, w4, w3
               	strb	w3, [sp, #0x14c]
               	ldrb	w3, [sp, #0x12d]
               	ldrb	w4, [sp, #0x1d]
               	udiv	w17, w3, w4
               	msub	w3, w17, w4, w3
               	strb	w3, [sp, #0x14d]
               	ldrb	w3, [sp, #0x12e]
               	ldrb	w4, [sp, #0x1e]
               	udiv	w17, w3, w4
               	msub	w3, w17, w4, w3
               	strb	w3, [sp, #0x14e]
               	ldrb	w3, [sp, #0x12f]
               	ldrb	w4, [sp, #0x1f]
               	udiv	w17, w3, w4
               	msub	w3, w17, w4, w3
               	strb	w3, [sp, #0x14f]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x1, x0]
               	ldrb	w4, [x2, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x0, sp
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x10]
               	and	v0.16b, v0.16b, v1.16b
               	add	x2, sp, #0x120
               	str	q0, [sp, #0x120]
               	add	x1, sp, #0x140
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x10]
               	and	v0.16b, v0.16b, v1.16b
               	str	q0, [sp, #0x140]
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x1, x0]
               	ldrb	w4, [x2, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x0, sp
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x10]
               	orr	v0.16b, v0.16b, v1.16b
               	add	x2, sp, #0x120
               	str	q0, [sp, #0x120]
               	add	x1, sp, #0x140
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x10]
               	orr	v0.16b, v0.16b, v1.16b
               	str	q0, [sp, #0x140]
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x1, x0]
               	ldrb	w4, [x2, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x0, sp
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x10]
               	eor	v0.16b, v0.16b, v1.16b
               	add	x2, sp, #0x120
               	str	q0, [sp, #0x120]
               	add	x1, sp, #0x140
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x10]
               	eor	v0.16b, v0.16b, v1.16b
               	str	q0, [sp, #0x140]
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x1, x0]
               	ldrb	w4, [x2, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x0, sp
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x160]
               	ushl	v0.16b, v0.16b, v1.16b
               	add	x2, sp, #0x120
               	str	q0, [sp, #0x120]
               	add	x1, sp, #0x140
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x160]
               	ushl	v0.16b, v0.16b, v1.16b
               	str	q0, [sp, #0x140]
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x1, x0]
               	ldrb	w4, [x2, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x0, sp
               	ldr	q0, [sp, #0x160]
               	neg	v0.16b, v0.16b
               	ldr	q1, [sp]
               	ushl	v0.16b, v1.16b, v0.16b
               	add	x2, sp, #0x120
               	str	q0, [sp, #0x120]
               	add	x1, sp, #0x140
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldr	q0, [sp, #0x160]
               	neg	v0.16b, v0.16b
               	ldr	q1, [sp]
               	ushl	v0.16b, v1.16b, v0.16b
               	str	q0, [sp, #0x140]
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x1, x0]
               	ldrb	w4, [x2, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x0, sp, #0x60
               	ldrsh	x1, [sp, #0x60]
               	ldrsh	x2, [sp, #0x70]
               	sdiv	x1, x1, x2
               	ldrsh	x2, [sp, #0x62]
               	ldrsh	x3, [sp, #0x72]
               	sdiv	x3, x2, x3
               	ldrsh	x2, [sp, #0x64]
               	ldrsh	x4, [sp, #0x74]
               	sdiv	x4, x2, x4
               	ldrsh	x2, [sp, #0x66]
               	ldrsh	x5, [sp, #0x76]
               	sdiv	x5, x2, x5
               	ldrsh	x2, [sp, #0x68]
               	ldrsh	x6, [sp, #0x78]
               	sdiv	x6, x2, x6
               	ldrsh	x2, [sp, #0x6a]
               	ldrsh	x7, [sp, #0x7a]
               	sdiv	x7, x2, x7
               	ldrsh	x2, [sp, #0x6c]
               	ldrsh	x8, [sp, #0x7c]
               	sdiv	x8, x2, x8
               	ldrsh	x2, [sp, #0x6e]
               	ldrsh	x9, [sp, #0x7e]
               	sdiv	x9, x2, x9
               	add	x2, sp, #0x120
               	and	x1, x1, #0xffff
               	strh	w1, [sp, #0x120]
               	and	x1, x3, #0xffff
               	strh	w1, [sp, #0x122]
               	and	x1, x4, #0xffff
               	strh	w1, [sp, #0x124]
               	and	x1, x5, #0xffff
               	strh	w1, [sp, #0x126]
               	and	x1, x6, #0xffff
               	strh	w1, [sp, #0x128]
               	and	x1, x7, #0xffff
               	strh	w1, [sp, #0x12a]
               	and	x1, x8, #0xffff
               	strh	w1, [sp, #0x12c]
               	and	x1, x9, #0xffff
               	strh	w1, [sp, #0x12e]
               	add	x1, sp, #0x140
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldrsh	x0, [sp, #0x60]
               	ldrsh	x3, [sp, #0x70]
               	sdiv	x0, x0, x3
               	ldrsh	x3, [sp, #0x62]
               	ldrsh	x4, [sp, #0x72]
               	sdiv	x3, x3, x4
               	ldrsh	x4, [sp, #0x64]
               	ldrsh	x5, [sp, #0x74]
               	sdiv	x4, x4, x5
               	ldrsh	x5, [sp, #0x66]
               	ldrsh	x6, [sp, #0x76]
               	sdiv	x5, x5, x6
               	ldrsh	x6, [sp, #0x68]
               	ldrsh	x7, [sp, #0x78]
               	sdiv	x6, x6, x7
               	ldrsh	x7, [sp, #0x6a]
               	ldrsh	x8, [sp, #0x7a]
               	sdiv	x7, x7, x8
               	ldrsh	x8, [sp, #0x6c]
               	ldrsh	x9, [sp, #0x7c]
               	sdiv	x8, x8, x9
               	ldrsh	x9, [sp, #0x6e]
               	ldrsh	x10, [sp, #0x7e]
               	sdiv	x9, x9, x10
               	and	x0, x0, #0xffff
               	strh	w0, [sp, #0x140]
               	and	x0, x3, #0xffff
               	strh	w0, [sp, #0x142]
               	and	x0, x4, #0xffff
               	strh	w0, [sp, #0x144]
               	and	x0, x5, #0xffff
               	strh	w0, [sp, #0x146]
               	and	x0, x6, #0xffff
               	strh	w0, [sp, #0x148]
               	and	x0, x7, #0xffff
               	strh	w0, [sp, #0x14a]
               	and	x0, x8, #0xffff
               	strh	w0, [sp, #0x14c]
               	and	x0, x9, #0xffff
               	strh	w0, [sp, #0x14e]
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x1, x0]
               	ldrb	w4, [x2, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x0, sp, #0xe0
               	ldr	x1, [sp, #0xe0]
               	ldr	x2, [sp, #0xf0]
               	mul	x1, x1, x2
               	ldr	x2, [sp, #0xe8]
               	ldr	x3, [sp, #0xf8]
               	mul	x3, x2, x3
               	add	x2, sp, #0x120
               	str	x1, [sp, #0x120]
               	str	x3, [sp, #0x128]
               	add	x1, sp, #0x140
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldr	x0, [sp, #0xe0]
               	ldr	x3, [sp, #0xf0]
               	mul	x0, x0, x3
               	ldr	x3, [sp, #0xe8]
               	ldr	x4, [sp, #0xf8]
               	mul	x3, x3, x4
               	str	x0, [sp, #0x140]
               	str	x3, [sp, #0x148]
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x1, x0]
               	ldrb	w4, [x2, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x0, sp
               	add	x1, sp, #0x100
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	add	x0, sp, #0x140
               	ldrb	w2, [sp]
               	sub	x2, x2, #0x40
               	strb	w2, [sp, #0x140]
               	ldrb	w2, [sp, #0x101]
               	sub	x2, x2, #0x40
               	strb	w2, [sp, #0x141]
               	ldrb	w2, [sp, #0x102]
               	sub	x2, x2, #0x40
               	strb	w2, [sp, #0x142]
               	ldrb	w2, [sp, #0x103]
               	sub	x2, x2, #0x40
               	strb	w2, [sp, #0x143]
               	ldrb	w2, [sp, #0x104]
               	sub	x2, x2, #0x40
               	strb	w2, [sp, #0x144]
               	ldrb	w2, [sp, #0x105]
               	sub	x2, x2, #0x40
               	strb	w2, [sp, #0x145]
               	ldrb	w2, [sp, #0x106]
               	sub	x2, x2, #0x40
               	strb	w2, [sp, #0x146]
               	ldrb	w2, [sp, #0x107]
               	sub	x2, x2, #0x40
               	strb	w2, [sp, #0x147]
               	ldrb	w2, [sp, #0x108]
               	sub	x2, x2, #0x40
               	strb	w2, [sp, #0x148]
               	ldrb	w2, [sp, #0x109]
               	sub	x2, x2, #0x40
               	strb	w2, [sp, #0x149]
               	ldrb	w2, [sp, #0x10a]
               	sub	x2, x2, #0x40
               	strb	w2, [sp, #0x14a]
               	ldrb	w2, [sp, #0x10b]
               	sub	x2, x2, #0x40
               	strb	w2, [sp, #0x14b]
               	ldrb	w2, [sp, #0x10c]
               	sub	x2, x2, #0x40
               	strb	w2, [sp, #0x14c]
               	ldrb	w2, [sp, #0x10d]
               	sub	x2, x2, #0x40
               	strb	w2, [sp, #0x14d]
               	ldrb	w2, [sp, #0x10e]
               	sub	x2, x2, #0x40
               	strb	w2, [sp, #0x14e]
               	ldrb	w2, [sp, #0x10f]
               	sub	x2, x2, #0x40
               	strb	w2, [sp, #0x14f]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	add	x0, sp, #0x140
               	ldrb	w2, [sp]
               	sub	x2, x2, #0x40
               	strb	w2, [sp, #0x140]
               	ldrb	w2, [sp, #0x1]
               	sub	x2, x2, #0x40
               	strb	w2, [sp, #0x141]
               	ldrb	w2, [sp, #0x2]
               	sub	x2, x2, #0x40
               	strb	w2, [sp, #0x142]
               	ldrb	w2, [sp, #0x3]
               	sub	x2, x2, #0x40
               	strb	w2, [sp, #0x143]
               	ldrb	w2, [sp, #0x4]
               	sub	x2, x2, #0x40
               	strb	w2, [sp, #0x144]
               	ldrb	w2, [sp, #0x5]
               	sub	x2, x2, #0x40
               	strb	w2, [sp, #0x145]
               	ldrb	w2, [sp, #0x6]
               	sub	x2, x2, #0x40
               	strb	w2, [sp, #0x146]
               	ldrb	w2, [sp, #0x7]
               	sub	x2, x2, #0x40
               	strb	w2, [sp, #0x147]
               	ldrb	w2, [sp, #0x8]
               	sub	x2, x2, #0x40
               	strb	w2, [sp, #0x148]
               	ldrb	w2, [sp, #0x9]
               	sub	x2, x2, #0x40
               	strb	w2, [sp, #0x149]
               	ldrb	w2, [sp, #0xa]
               	sub	x2, x2, #0x40
               	strb	w2, [sp, #0x14a]
               	ldrb	w2, [sp, #0xb]
               	sub	x2, x2, #0x40
               	strb	w2, [sp, #0x14b]
               	ldrb	w2, [sp, #0xc]
               	sub	x2, x2, #0x40
               	strb	w2, [sp, #0x14c]
               	ldrb	w2, [sp, #0xd]
               	sub	x2, x2, #0x40
               	strb	w2, [sp, #0x14d]
               	ldrb	w2, [sp, #0xe]
               	sub	x2, x2, #0x40
               	strb	w2, [sp, #0x14e]
               	ldrb	w2, [sp, #0xf]
               	sub	x2, x2, #0x40
               	strb	w2, [sp, #0x14f]
               	add	x2, sp, #0x120
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x1, x0]
               	ldrb	w4, [x2, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x1, sp
               	add	x0, sp, #0x120
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x2, sp, #0x140
               	ldrb	w3, [sp]
               	sub	x3, x3, #0x40
               	strb	w3, [sp, #0x140]
               	ldrb	w3, [sp, #0x121]
               	sub	x3, x3, #0x40
               	strb	w3, [sp, #0x141]
               	ldrb	w3, [sp, #0x122]
               	sub	x3, x3, #0x40
               	strb	w3, [sp, #0x142]
               	ldrb	w3, [sp, #0x123]
               	sub	x3, x3, #0x40
               	strb	w3, [sp, #0x143]
               	ldrb	w3, [sp, #0x124]
               	sub	x3, x3, #0x40
               	strb	w3, [sp, #0x144]
               	ldrb	w3, [sp, #0x125]
               	sub	x3, x3, #0x40
               	strb	w3, [sp, #0x145]
               	ldrb	w3, [sp, #0x126]
               	sub	x3, x3, #0x40
               	strb	w3, [sp, #0x146]
               	ldrb	w3, [sp, #0x127]
               	sub	x3, x3, #0x40
               	strb	w3, [sp, #0x147]
               	ldrb	w3, [sp, #0x128]
               	sub	x3, x3, #0x40
               	strb	w3, [sp, #0x148]
               	ldrb	w3, [sp, #0x129]
               	sub	x3, x3, #0x40
               	strb	w3, [sp, #0x149]
               	ldrb	w3, [sp, #0x12a]
               	sub	x3, x3, #0x40
               	strb	w3, [sp, #0x14a]
               	ldrb	w3, [sp, #0x12b]
               	sub	x3, x3, #0x40
               	strb	w3, [sp, #0x14b]
               	ldrb	w3, [sp, #0x12c]
               	sub	x3, x3, #0x40
               	strb	w3, [sp, #0x14c]
               	ldrb	w3, [sp, #0x12d]
               	sub	x3, x3, #0x40
               	strb	w3, [sp, #0x14d]
               	ldrb	w3, [sp, #0x12e]
               	sub	x3, x3, #0x40
               	strb	w3, [sp, #0x14e]
               	ldrb	w3, [sp, #0x12f]
               	sub	x3, x3, #0x40
               	strb	w3, [sp, #0x14f]
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	add	x2, sp, #0x140
               	ldrb	w3, [sp, #0x140]
               	sub	x3, x3, #0x40
               	strb	w3, [sp, #0x140]
               	ldrb	w3, [sp, #0x121]
               	sub	x3, x3, #0x40
               	strb	w3, [sp, #0x141]
               	ldrb	w3, [sp, #0x122]
               	sub	x3, x3, #0x40
               	strb	w3, [sp, #0x142]
               	ldrb	w3, [sp, #0x123]
               	sub	x3, x3, #0x40
               	strb	w3, [sp, #0x143]
               	ldrb	w3, [sp, #0x124]
               	sub	x3, x3, #0x40
               	strb	w3, [sp, #0x144]
               	ldrb	w3, [sp, #0x125]
               	sub	x3, x3, #0x40
               	strb	w3, [sp, #0x145]
               	ldrb	w3, [sp, #0x126]
               	sub	x3, x3, #0x40
               	strb	w3, [sp, #0x146]
               	ldrb	w3, [sp, #0x127]
               	sub	x3, x3, #0x40
               	strb	w3, [sp, #0x147]
               	ldrb	w3, [sp, #0x128]
               	sub	x3, x3, #0x40
               	strb	w3, [sp, #0x148]
               	ldrb	w3, [sp, #0x129]
               	sub	x3, x3, #0x40
               	strb	w3, [sp, #0x149]
               	ldrb	w3, [sp, #0x12a]
               	sub	x3, x3, #0x40
               	strb	w3, [sp, #0x14a]
               	ldrb	w3, [sp, #0x12b]
               	sub	x3, x3, #0x40
               	strb	w3, [sp, #0x14b]
               	ldrb	w3, [sp, #0x12c]
               	sub	x3, x3, #0x40
               	strb	w3, [sp, #0x14c]
               	ldrb	w3, [sp, #0x12d]
               	sub	x3, x3, #0x40
               	strb	w3, [sp, #0x14d]
               	ldrb	w3, [sp, #0x12e]
               	sub	x3, x3, #0x40
               	strb	w3, [sp, #0x14e]
               	ldrb	w3, [sp, #0x12f]
               	sub	x3, x3, #0x40
               	strb	w3, [sp, #0x14f]
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	add	x2, sp, #0x140
               	ldrb	w3, [sp, #0x140]
               	sub	x3, x3, #0x40
               	strb	w3, [sp, #0x140]
               	ldrb	w3, [sp, #0x121]
               	sub	x3, x3, #0x40
               	strb	w3, [sp, #0x141]
               	ldrb	w3, [sp, #0x122]
               	sub	x3, x3, #0x40
               	strb	w3, [sp, #0x142]
               	ldrb	w3, [sp, #0x123]
               	sub	x3, x3, #0x40
               	strb	w3, [sp, #0x143]
               	ldrb	w3, [sp, #0x124]
               	sub	x3, x3, #0x40
               	strb	w3, [sp, #0x144]
               	ldrb	w3, [sp, #0x125]
               	sub	x3, x3, #0x40
               	strb	w3, [sp, #0x145]
               	ldrb	w3, [sp, #0x126]
               	sub	x3, x3, #0x40
               	strb	w3, [sp, #0x146]
               	ldrb	w3, [sp, #0x127]
               	sub	x3, x3, #0x40
               	strb	w3, [sp, #0x147]
               	ldrb	w3, [sp, #0x128]
               	sub	x3, x3, #0x40
               	strb	w3, [sp, #0x148]
               	ldrb	w3, [sp, #0x129]
               	sub	x3, x3, #0x40
               	strb	w3, [sp, #0x149]
               	ldrb	w3, [sp, #0x12a]
               	sub	x3, x3, #0x40
               	strb	w3, [sp, #0x14a]
               	ldrb	w3, [sp, #0x12b]
               	sub	x3, x3, #0x40
               	strb	w3, [sp, #0x14b]
               	ldrb	w3, [sp, #0x12c]
               	sub	x3, x3, #0x40
               	strb	w3, [sp, #0x14c]
               	ldrb	w3, [sp, #0x12d]
               	sub	x3, x3, #0x40
               	strb	w3, [sp, #0x14d]
               	ldrb	w3, [sp, #0x12e]
               	sub	x3, x3, #0x40
               	strb	w3, [sp, #0x14e]
               	ldrb	w3, [sp, #0x12f]
               	sub	x3, x3, #0x40
               	strb	w3, [sp, #0x14f]
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	mov	x0, #0x0                // =0
               	add	x3, sp, #0x1a0
               	ldrb	w2, [x1, x0]
               	sub	x2, x2, #0xc0
               	and	x2, x2, #0xff
               	strb	w2, [x3, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x2, sp, #0x120
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x4, sp
               	add	x5, sp, #0x10
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x10]
               	add	v0.16b, v0.16b, v1.16b
               	mov	x0, #0x3                // =3
               	umov	w2, v0.b[0]
               	mul	x2, x2, x0
               	mov	v1.b[0], w2
               	umov	w2, v0.b[1]
               	mul	x2, x2, x0
               	mov	v1.b[1], w2
               	umov	w2, v0.b[2]
               	mul	x2, x2, x0
               	mov	v1.b[2], w2
               	umov	w2, v0.b[3]
               	mul	x2, x2, x0
               	mov	v1.b[3], w2
               	umov	w2, v0.b[4]
               	mul	x2, x2, x0
               	mov	v1.b[4], w2
               	umov	w2, v0.b[5]
               	mul	x2, x2, x0
               	mov	v1.b[5], w2
               	umov	w2, v0.b[6]
               	mul	x2, x2, x0
               	mov	v1.b[6], w2
               	umov	w2, v0.b[7]
               	mul	x2, x2, x0
               	mov	v1.b[7], w2
               	umov	w2, v0.b[8]
               	mul	x2, x2, x0
               	mov	v1.b[8], w2
               	umov	w2, v0.b[9]
               	mul	x2, x2, x0
               	mov	v1.b[9], w2
               	umov	w2, v0.b[10]
               	mul	x2, x2, x0
               	mov	v1.b[10], w2
               	umov	w2, v0.b[11]
               	mul	x2, x2, x0
               	mov	v1.b[11], w2
               	umov	w2, v0.b[12]
               	mul	x2, x2, x0
               	mov	v1.b[12], w2
               	umov	w2, v0.b[13]
               	mul	x2, x2, x0
               	mov	v1.b[13], w2
               	umov	w2, v0.b[14]
               	mul	x2, x2, x0
               	mov	v1.b[14], w2
               	umov	w2, v0.b[15]
               	mul	x0, x2, x0
               	mov	v0.16b, v1.16b
               	mov	v0.b[15], w0
               	ldr	q1, [sp]
               	sub	v0.16b, v0.16b, v1.16b
               	str	q0, [sp, #0x140]
               	mov	x0, #0x0                // =0
               	ldrb	w2, [x4, x0]
               	ldrb	w3, [x5, x0]
               	add	x3, x2, x3
               	and	x3, x3, #0xff
               	add	x3, x3, x3, lsl #1
               	and	x3, x3, #0xff
               	sub	x2, x3, x2
               	and	x2, x2, #0xff
               	strb	w2, [x1, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x2, sp, #0x140
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x4, sp, #0xa0
               	ldrsw	x0, [sp, #0xa0]
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x5555, lsl #16
               	mul	x0, x0, x17
               	asr	x0, x0, #32
               	add	x0, x0, x0, lsr #63
               	fmov	s0, w0
               	ldrsw	x0, [sp, #0xa4]
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x5555, lsl #16
               	mul	x0, x0, x17
               	asr	x0, x0, #32
               	add	x0, x0, x0, lsr #63
               	mov	v0.s[1], w0
               	ldrsw	x0, [sp, #0xa8]
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x5555, lsl #16
               	mul	x0, x0, x17
               	asr	x0, x0, #32
               	add	x0, x0, x0, lsr #63
               	mov	v0.s[2], w0
               	ldrsw	x0, [sp, #0xac]
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x5555, lsl #16
               	mul	x0, x0, x17
               	asr	x0, x0, #32
               	add	x0, x0, x0, lsr #63
               	mov	v0.s[3], w0
               	neg	v0.4s, v0.4s
               	add	x5, sp, #0xb0
               	ldr	q1, [sp, #0xb0]
               	add	v0.4s, v0.4s, v1.4s
               	str	q0, [sp, #0x140]
               	mov	x0, #0x0                // =0
               	mov	x6, #0x5556             // =21846
               	movk	x6, #0x5555, lsl #16
               	ldrsw	x2, [x4, x0, lsl #2]
               	mul	x2, x2, x6
               	asr	x2, x2, #32
               	add	x2, x2, x2, lsr #63
               	ldrsw	x3, [x5, x0, lsl #2]
               	sub	x2, x3, x2
               	str	w2, [x1, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	add	x2, sp, #0x140
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x5, sp
               	ldr	q0, [sp]
               	shl	v1.16b, v0.16b, #0x1
               	sshr	v0.16b, v0.16b, #0x7
               	mov	x0, #0x1b               // =27
               	smov	x2, v0.b[0]
               	and	x2, x2, x0
               	mov	v2.b[0], w2
               	smov	x2, v0.b[1]
               	and	x2, x2, x0
               	mov	v2.b[1], w2
               	smov	x2, v0.b[2]
               	and	x2, x2, x0
               	mov	v2.b[2], w2
               	smov	x2, v0.b[3]
               	and	x2, x2, x0
               	mov	v2.b[3], w2
               	smov	x2, v0.b[4]
               	and	x2, x2, x0
               	mov	v2.b[4], w2
               	smov	x2, v0.b[5]
               	and	x2, x2, x0
               	mov	v2.b[5], w2
               	smov	x2, v0.b[6]
               	and	x2, x2, x0
               	mov	v2.b[6], w2
               	smov	x2, v0.b[7]
               	and	x2, x2, x0
               	mov	v2.b[7], w2
               	smov	x2, v0.b[8]
               	and	x2, x2, x0
               	mov	v2.b[8], w2
               	smov	x2, v0.b[9]
               	and	x2, x2, x0
               	mov	v2.b[9], w2
               	smov	x2, v0.b[10]
               	and	x2, x2, x0
               	mov	v2.b[10], w2
               	smov	x2, v0.b[11]
               	and	x2, x2, x0
               	mov	v2.b[11], w2
               	smov	x2, v0.b[12]
               	and	x2, x2, x0
               	mov	v2.b[12], w2
               	smov	x2, v0.b[13]
               	and	x2, x2, x0
               	mov	v2.b[13], w2
               	smov	x2, v0.b[14]
               	and	x2, x2, x0
               	mov	v2.b[14], w2
               	smov	x2, v0.b[15]
               	and	x0, x2, x0
               	mov	v0.16b, v2.16b
               	mov	v0.b[15], w0
               	eor	v0.16b, v1.16b, v0.16b
               	str	q0, [sp, #0x140]
               	mov	x0, #0x0                // =0
               	ldrb	w2, [x5, x0]
               	sxtb	x3, w2
               	mov	x4, #0x1b               // =27
               	and	x3, x4, x3, asr #7
               	lsl	x2, x2, #1
               	and	x2, x2, #0xff
               	eor	x2, x2, x3
               	strb	w2, [x1, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x2, sp, #0x140
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x4, sp
               	add	x5, sp, #0x20
               	ldr	q0, [sp]
               	ldr	q1, [sp, #0x20]
               	add	v0.16b, v0.16b, v1.16b
               	str	q0, [sp, #0x140]
               	mov	x0, #0x0                // =0
               	ldrb	w2, [x4, x0]
               	ldrb	w3, [x5, x0]
               	add	x2, x2, x3
               	and	x2, x2, #0xff
               	strb	w2, [x1, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x2, sp, #0x140
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x2, sp, #0x160
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	add	x3, sp, #0x100
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x3]
               	add	x4, sp, #0x140
               	mov	x0, #0x0                // =0
               	mov	x5, #0x42               // =66
               	movk	x5, #0x28, lsl #16
               	str	w5, [sp, #0x140]
               	mov	x5, #0x1d               // =29
               	movk	x5, #0x16, lsl #16
               	str	w5, [sp, #0x144]
               	mov	x5, #0x201              // =513
               	movk	x5, #0x403, lsl #16
               	str	w5, [sp, #0x148]
               	mov	x5, #0x605              // =1541
               	movk	x5, #0x807, lsl #16
               	str	w5, [sp, #0x14c]
               	add	x5, sp, #0x120
               	ldp	x16, x17, [x4]
               	stp	x16, x17, [x5]
               	ldrb	w4, [x2, x0]
               	ldrb	w5, [x3, x0]
               	sdiv	w4, w4, w5
               	and	x4, x4, #0xff
               	strb	w4, [x1, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x2, sp, #0x120
               	add	x1, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	ldrb	w4, [x1, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x4, sp, #0x160
               	add	x5, sp, #0x100
               	add	x0, sp, #0x140
               	ldrsb	x2, [sp, #0x160]
               	ldrsb	x3, [sp, #0x100]
               	sdiv	x2, x2, x3
               	strb	w2, [sp, #0x140]
               	ldrsb	x2, [sp, #0x161]
               	ldrsb	x3, [sp, #0x101]
               	sdiv	x2, x2, x3
               	strb	w2, [sp, #0x141]
               	ldrsb	x2, [sp, #0x162]
               	ldrsb	x3, [sp, #0x102]
               	sdiv	x2, x2, x3
               	strb	w2, [sp, #0x142]
               	ldrsb	x2, [sp, #0x163]
               	ldrsb	x3, [sp, #0x103]
               	sdiv	x2, x2, x3
               	strb	w2, [sp, #0x143]
               	ldrsb	x2, [sp, #0x164]
               	ldrsb	x3, [sp, #0x104]
               	sdiv	x2, x2, x3
               	strb	w2, [sp, #0x144]
               	ldrsb	x2, [sp, #0x165]
               	ldrsb	x3, [sp, #0x105]
               	sdiv	x2, x2, x3
               	strb	w2, [sp, #0x145]
               	ldrsb	x2, [sp, #0x166]
               	ldrsb	x3, [sp, #0x106]
               	sdiv	x2, x2, x3
               	strb	w2, [sp, #0x146]
               	ldrsb	x2, [sp, #0x167]
               	ldrsb	x3, [sp, #0x107]
               	sdiv	x2, x2, x3
               	strb	w2, [sp, #0x147]
               	ldrsb	x2, [sp, #0x168]
               	ldrsb	x3, [sp, #0x108]
               	sdiv	x2, x2, x3
               	strb	w2, [sp, #0x148]
               	ldrsb	x2, [sp, #0x169]
               	ldrsb	x3, [sp, #0x109]
               	sdiv	x2, x2, x3
               	strb	w2, [sp, #0x149]
               	ldrsb	x2, [sp, #0x16a]
               	ldrsb	x3, [sp, #0x10a]
               	sdiv	x2, x2, x3
               	strb	w2, [sp, #0x14a]
               	ldrsb	x2, [sp, #0x16b]
               	ldrsb	x3, [sp, #0x10b]
               	sdiv	x2, x2, x3
               	strb	w2, [sp, #0x14b]
               	ldrsb	x2, [sp, #0x16c]
               	ldrsb	x3, [sp, #0x10c]
               	sdiv	x2, x2, x3
               	strb	w2, [sp, #0x14c]
               	ldrsb	x2, [sp, #0x16d]
               	ldrsb	x3, [sp, #0x10d]
               	sdiv	x2, x2, x3
               	strb	w2, [sp, #0x14d]
               	ldrsb	x2, [sp, #0x16e]
               	ldrsb	x3, [sp, #0x10e]
               	sdiv	x2, x2, x3
               	strb	w2, [sp, #0x14e]
               	ldrsb	x2, [sp, #0x16f]
               	ldrsb	x3, [sp, #0x10f]
               	sdiv	x2, x2, x3
               	strb	w2, [sp, #0x14f]
               	add	x2, sp, #0x120
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	mov	x0, #0x0                // =0
               	ldrsb	x2, [x4, x0]
               	ldrsb	x3, [x5, x0]
               	sdiv	w2, w2, w3
               	strb	w2, [x1, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x1, sp, #0x120
               	add	x2, sp, #0x1a0
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x1, x0]
               	ldrb	w4, [x2, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x68               // =104
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x67               // =103
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x5f               // =95
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x5e               // =94
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x5d               // =93
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x5c               // =92
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x5b               // =91
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x5a               // =90
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x59               // =89
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x58               // =88
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x57               // =87
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x56               // =86
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x55               // =85
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x54               // =84
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x53               // =83
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x52               // =82
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x51               // =81
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x50               // =80
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x4f               // =79
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x4e               // =78
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x4d               // =77
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x4c               // =76
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x4b               // =75
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x4a               // =74
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x49               // =73
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x60               // =96
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x48               // =72
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x66               // =102
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x65               // =101
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x64               // =100
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x63               // =99
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x62               // =98
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x61               // =97
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x47               // =71
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x46               // =70
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x45               // =69
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x44               // =68
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x43               // =67
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x42               // =66
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x41               // =65
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x40               // =64
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x3f               // =63
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x3e               // =62
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x3d               // =61
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x3c               // =60
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x3b               // =59
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x3a               // =58
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x39               // =57
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x38               // =56
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x37               // =55
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x36               // =54
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x35               // =53
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x34               // =52
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x33               // =51
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x32               // =50
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x31               // =49
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x30               // =48
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x2f               // =47
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x2e               // =46
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x2d               // =45
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x2c               // =44
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x2b               // =43
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x2a               // =42
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x29               // =41
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x28               // =40
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x27               // =39
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x26               // =38
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x25               // =37
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x24               // =36
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x23               // =35
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x22               // =34
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x21               // =33
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x20               // =32
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1f               // =31
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1e               // =30
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1d               // =29
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1c               // =28
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1b               // =27
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1a               // =26
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x19               // =25
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x18               // =24
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x17               // =23
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x16               // =22
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x15               // =21
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x14               // =20
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x13               // =19
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x12               // =18
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x11               // =17
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x10               // =16
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0xf                // =15
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0xe                // =14
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0xd                // =13
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0xc                // =12
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0xb                // =11
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0xa                // =10
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x9                // =9
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x8                // =8
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x7                // =7
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x6                // =6
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
