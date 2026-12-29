
gcc_vector_bitwise_ops.aarch64:	file format elf64-littleaarch64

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

<same16>:
               	umov	w1, v0.b[0]
               	ldrb	w2, [x0]
               	cmp	x1, x2
               	b.eq	<addr>
               	mov	x0, #0x0                // =0
               	ret
               	umov	w1, v0.b[1]
               	ldrb	w2, [x0, #0x1]
               	cmp	x1, x2
               	b.ne	<addr>
               	umov	w1, v0.b[2]
               	ldrb	w2, [x0, #0x2]
               	cmp	x1, x2
               	b.ne	<addr>
               	umov	w1, v0.b[3]
               	ldrb	w2, [x0, #0x3]
               	cmp	x1, x2
               	b.ne	<addr>
               	umov	w1, v0.b[4]
               	ldrb	w2, [x0, #0x4]
               	cmp	x1, x2
               	b.ne	<addr>
               	umov	w1, v0.b[5]
               	ldrb	w2, [x0, #0x5]
               	cmp	x1, x2
               	b.ne	<addr>
               	umov	w1, v0.b[6]
               	ldrb	w2, [x0, #0x6]
               	cmp	x1, x2
               	b.ne	<addr>
               	umov	w1, v0.b[7]
               	ldrb	w2, [x0, #0x7]
               	cmp	x1, x2
               	b.ne	<addr>
               	umov	w1, v0.b[8]
               	ldrb	w2, [x0, #0x8]
               	cmp	x1, x2
               	b.ne	<addr>
               	umov	w1, v0.b[9]
               	ldrb	w2, [x0, #0x9]
               	cmp	x1, x2
               	b.ne	<addr>
               	umov	w1, v0.b[10]
               	ldrb	w2, [x0, #0xa]
               	cmp	x1, x2
               	b.ne	<addr>
               	umov	w1, v0.b[11]
               	ldrb	w2, [x0, #0xb]
               	cmp	x1, x2
               	b.ne	<addr>
               	umov	w1, v0.b[12]
               	ldrb	w2, [x0, #0xc]
               	cmp	x1, x2
               	b.ne	<addr>
               	umov	w1, v0.b[13]
               	ldrb	w2, [x0, #0xd]
               	cmp	x1, x2
               	b.ne	<addr>
               	umov	w1, v0.b[14]
               	ldrb	w2, [x0, #0xe]
               	cmp	x1, x2
               	b.ne	<addr>
               	umov	w1, v0.b[15]
               	ldrb	w0, [x0, #0xf]
               	cmp	x1, x0
               	b.ne	<addr>
               	mov	x0, #0x1                // =1
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x50
               	mov	x0, sp
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	q1, [x0]
               	mov	x0, #0xff               // =255
               	strb	w0, [sp, #0x20]
               	strb	wzr, [sp, #0x30]
               	strb	w0, [sp, #0x40]
               	mov	x1, #0xfe               // =254
               	strb	w1, [sp, #0x21]
               	mov	x1, #0x1                // =1
               	strb	w1, [sp, #0x31]
               	strb	w0, [sp, #0x41]
               	mov	x1, #0xfd               // =253
               	strb	w1, [sp, #0x22]
               	mov	x1, #0x2                // =2
               	strb	w1, [sp, #0x32]
               	strb	w0, [sp, #0x42]
               	mov	x1, #0xfc               // =252
               	strb	w1, [sp, #0x23]
               	mov	x1, #0x3                // =3
               	strb	w1, [sp, #0x33]
               	strb	w0, [sp, #0x43]
               	mov	x0, #0x4                // =4
               	strb	w0, [sp, #0x24]
               	strb	wzr, [sp, #0x34]
               	strb	w0, [sp, #0x44]
               	mov	x0, #0x5                // =5
               	strb	w0, [sp, #0x25]
               	strb	wzr, [sp, #0x35]
               	strb	w0, [sp, #0x45]
               	mov	x0, #0x6                // =6
               	strb	w0, [sp, #0x26]
               	strb	wzr, [sp, #0x36]
               	strb	w0, [sp, #0x46]
               	mov	x0, #0x7                // =7
               	strb	w0, [sp, #0x27]
               	strb	wzr, [sp, #0x37]
               	strb	w0, [sp, #0x47]
               	mov	x0, #0xf8               // =248
               	strb	w0, [sp, #0x28]
               	strb	wzr, [sp, #0x38]
               	strb	w0, [sp, #0x48]
               	mov	x0, #0xf9               // =249
               	strb	w0, [sp, #0x29]
               	strb	wzr, [sp, #0x39]
               	strb	w0, [sp, #0x49]
               	mov	x0, #0xfa               // =250
               	strb	w0, [sp, #0x2a]
               	strb	wzr, [sp, #0x3a]
               	strb	w0, [sp, #0x4a]
               	mov	x0, #0xfb               // =251
               	strb	w0, [sp, #0x2b]
               	strb	wzr, [sp, #0x3b]
               	strb	w0, [sp, #0x4b]
               	mov	x0, #0x3                // =3
               	strb	w0, [sp, #0x2c]
               	mov	x0, #0xc                // =12
               	strb	w0, [sp, #0x3c]
               	mov	x0, #0xf                // =15
               	strb	w0, [sp, #0x4c]
               	mov	x1, #0x2                // =2
               	strb	w1, [sp, #0x2d]
               	mov	x1, #0xd                // =13
               	strb	w1, [sp, #0x3d]
               	strb	w0, [sp, #0x4d]
               	mov	x1, #0x1                // =1
               	strb	w1, [sp, #0x2e]
               	mov	x1, #0xe                // =14
               	strb	w1, [sp, #0x3e]
               	strb	w0, [sp, #0x4e]
               	strb	wzr, [sp, #0x2f]
               	strb	w0, [sp, #0x3f]
               	strb	w0, [sp, #0x4f]
               	ldr	q0, [sp]
               	eor	v0.16b, v0.16b, v1.16b
               	str	q1, [sp, #0x10]
               	add	x0, sp, #0x20
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	q0, [sp]
               	ldr	q17, [sp, #0x10]
               	and	v0.16b, v0.16b, v17.16b
               	add	x0, sp, #0x30
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	q0, [sp]
               	ldr	q17, [sp, #0x10]
               	orr	v0.16b, v0.16b, v17.16b
               	add	x0, sp, #0x40
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	q1, [sp]
               	ldr	q0, [sp, #0x10]
               	eor	v1.16b, v1.16b, v0.16b
               	eor	v0.16b, v1.16b, v0.16b
               	mov	x0, sp
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	q0, [sp]
               	ldr	q17, [sp, #0x10]
               	eor	v0.16b, v0.16b, v17.16b
               	add	x0, sp, #0x20
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	q0, [sp]
               	ldr	q17, [sp, #0x10]
               	and	v0.16b, v0.16b, v17.16b
               	add	x0, sp, #0x30
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x0, #0x6                // =6
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	q0, [sp]
               	ldr	q17, [sp, #0x10]
               	orr	v0.16b, v0.16b, v17.16b
               	add	x0, sp, #0x40
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x0, #0x7                // =7
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	q0, [sp]
               	ldr	q17, [sp, #0x10]
               	eor	v0.16b, v0.16b, v17.16b
               	add	x0, sp, #0x20
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x0, #0x8                // =8
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x16, <page>
               	ldr	q0, [x16, #0x20]
               	adrp	x16, <page>
               	ldr	q1, [x16, #0x30]
               	eor	v0.16b, v0.16b, v1.16b
               	umov	w0, v0.b[0]
               	cmp	x0, #0xc9
               	b.eq	<addr>
               	mov	x0, #0xa                // =10
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	umov	w0, v0.b[1]
               	cmp	x0, #0xcf
               	b.ne	<addr>
               	umov	w0, v0.b[2]
               	cmp	x0, #0xc9
               	b.ne	<addr>
               	umov	w0, v0.b[3]
               	cmp	x0, #0xd3
               	b.ne	<addr>
               	umov	w0, v0.b[4]
               	cmp	x0, #0xd9
               	b.ne	<addr>
               	umov	w0, v0.b[5]
               	cmp	x0, #0xe7
               	b.ne	<addr>
               	umov	w0, v0.b[6]
               	cmp	x0, #0xe9
               	b.ne	<addr>
               	umov	w0, v0.b[7]
               	cmp	x0, #0xf3
               	b.ne	<addr>
               	umov	w0, v0.b[8]
               	cmp	x0, #0xf9
               	b.ne	<addr>
               	umov	w0, v0.b[9]
               	cmp	x0, #0xff
               	b.ne	<addr>
               	umov	w0, v0.b[10]
               	cmp	x0, #0xf9
               	b.ne	<addr>
               	umov	w0, v0.b[11]
               	cmp	x0, #0xf3
               	b.ne	<addr>
               	umov	w0, v0.b[12]
               	cmp	x0, #0xe9
               	b.ne	<addr>
               	umov	w0, v0.b[13]
               	cmp	x0, #0xe7
               	b.ne	<addr>
               	umov	w0, v0.b[14]
               	cmp	x0, #0xd9
               	b.ne	<addr>
               	umov	w0, v0.b[15]
               	cmp	x0, #0xd3
               	b.ne	<addr>
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
