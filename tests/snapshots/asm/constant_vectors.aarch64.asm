
constant_vectors.aarch64:	file format elf64-littleaarch64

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

<integers>:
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
               	ldr	x1, [x0]
               	str	x1, [sp, #0x10]
               	ldr	x0, [x0, #0x8]
               	str	x0, [sp, #0x18]
               	ldrb	w0, [sp]
               	ldrb	w1, [sp, #0x10]
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w0, [sp, #0x1]
               	ldrb	w1, [sp, #0x11]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2]
               	ldrb	w1, [sp, #0x12]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x3]
               	ldrb	w1, [sp, #0x13]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4]
               	ldrb	w1, [sp, #0x14]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x5]
               	ldrb	w1, [sp, #0x15]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x6]
               	ldrb	w1, [sp, #0x16]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x7]
               	ldrb	w1, [sp, #0x17]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x8]
               	ldrb	w1, [sp, #0x18]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x9]
               	ldrb	w1, [sp, #0x19]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xa]
               	ldrb	w1, [sp, #0x1a]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xb]
               	ldrb	w1, [sp, #0x1b]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xc]
               	ldrb	w1, [sp, #0x1c]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xd]
               	ldrb	w1, [sp, #0x1d]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xe]
               	ldrb	w1, [sp, #0x1e]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xf]
               	ldrb	w1, [sp, #0x1f]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldr	q5, [sp]
               	add	v4.16b, v0.16b, v5.16b
               	str	q4, [sp, #0x20]
               	ldr	q4, [sp, #0x10]
               	add	v4.16b, v0.16b, v4.16b
               	str	q4, [sp, #0x30]
               	ldrb	w0, [sp, #0x20]
               	umov	w1, v4.b[0]
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w0, [sp, #0x21]
               	umov	w1, v4.b[1]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x22]
               	umov	w1, v4.b[2]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x23]
               	umov	w1, v4.b[3]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x24]
               	umov	w1, v4.b[4]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x25]
               	ldrb	w1, [sp, #0x35]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x26]
               	ldrb	w1, [sp, #0x36]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x27]
               	ldrb	w1, [sp, #0x37]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x28]
               	ldrb	w1, [sp, #0x38]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x29]
               	ldrb	w1, [sp, #0x39]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2a]
               	ldrb	w1, [sp, #0x3a]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2b]
               	ldrb	w1, [sp, #0x3b]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2c]
               	ldrb	w1, [sp, #0x3c]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2d]
               	ldrb	w1, [sp, #0x3d]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2e]
               	ldrb	w1, [sp, #0x3e]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2f]
               	ldrb	w1, [sp, #0x3f]
               	cmp	w0, w1
               	b.ne	<addr>
               	sub	v4.16b, v5.16b, v0.16b
               	str	q4, [sp, #0x20]
               	ldr	q4, [sp, #0x10]
               	sub	v4.16b, v4.16b, v0.16b
               	str	q4, [sp, #0x30]
               	ldrb	w0, [sp, #0x20]
               	umov	w1, v4.b[0]
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w0, [sp, #0x21]
               	umov	w1, v4.b[1]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x22]
               	umov	w1, v4.b[2]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x23]
               	umov	w1, v4.b[3]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x24]
               	umov	w1, v4.b[4]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x25]
               	ldrb	w1, [sp, #0x35]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x26]
               	ldrb	w1, [sp, #0x36]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x27]
               	ldrb	w1, [sp, #0x37]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x28]
               	ldrb	w1, [sp, #0x38]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x29]
               	ldrb	w1, [sp, #0x39]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2a]
               	ldrb	w1, [sp, #0x3a]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2b]
               	ldrb	w1, [sp, #0x3b]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2c]
               	ldrb	w1, [sp, #0x3c]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2d]
               	ldrb	w1, [sp, #0x3d]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2e]
               	ldrb	w1, [sp, #0x3e]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2f]
               	ldrb	w1, [sp, #0x3f]
               	cmp	w0, w1
               	b.ne	<addr>
               	sub	v4.16b, v0.16b, v5.16b
               	str	q4, [sp, #0x20]
               	ldr	q4, [sp, #0x10]
               	sub	v4.16b, v0.16b, v4.16b
               	str	q4, [sp, #0x30]
               	ldrb	w0, [sp, #0x20]
               	umov	w1, v4.b[0]
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w0, [sp, #0x21]
               	umov	w1, v4.b[1]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x22]
               	umov	w1, v4.b[2]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x23]
               	umov	w1, v4.b[3]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x24]
               	umov	w1, v4.b[4]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x25]
               	ldrb	w1, [sp, #0x35]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x26]
               	ldrb	w1, [sp, #0x36]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x27]
               	ldrb	w1, [sp, #0x37]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x28]
               	ldrb	w1, [sp, #0x38]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x29]
               	ldrb	w1, [sp, #0x39]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2a]
               	ldrb	w1, [sp, #0x3a]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2b]
               	ldrb	w1, [sp, #0x3b]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2c]
               	ldrb	w1, [sp, #0x3c]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2d]
               	ldrb	w1, [sp, #0x3d]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2e]
               	ldrb	w1, [sp, #0x3e]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2f]
               	ldrb	w1, [sp, #0x3f]
               	cmp	w0, w1
               	b.ne	<addr>
               	mul	v4.16b, v5.16b, v0.16b
               	str	q4, [sp, #0x20]
               	ldr	q4, [sp, #0x10]
               	mul	v4.16b, v4.16b, v0.16b
               	str	q4, [sp, #0x30]
               	ldrb	w0, [sp, #0x20]
               	umov	w1, v4.b[0]
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w0, [sp, #0x21]
               	umov	w1, v4.b[1]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x22]
               	umov	w1, v4.b[2]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x23]
               	umov	w1, v4.b[3]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x24]
               	umov	w1, v4.b[4]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x25]
               	ldrb	w1, [sp, #0x35]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x26]
               	ldrb	w1, [sp, #0x36]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x27]
               	ldrb	w1, [sp, #0x37]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x28]
               	ldrb	w1, [sp, #0x38]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x29]
               	ldrb	w1, [sp, #0x39]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2a]
               	ldrb	w1, [sp, #0x3a]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2b]
               	ldrb	w1, [sp, #0x3b]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2c]
               	ldrb	w1, [sp, #0x3c]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2d]
               	ldrb	w1, [sp, #0x3d]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2e]
               	ldrb	w1, [sp, #0x3e]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2f]
               	ldrb	w1, [sp, #0x3f]
               	cmp	w0, w1
               	b.ne	<addr>
               	mov	x0, sp
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	x1, [x0]
               	str	x1, [sp, #0x10]
               	ldr	x0, [x0, #0x8]
               	str	x0, [sp, #0x18]
               	ldrb	w0, [sp]
               	ldrb	w1, [sp, #0x10]
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w0, [sp, #0x1]
               	ldrb	w1, [sp, #0x11]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2]
               	ldrb	w1, [sp, #0x12]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x3]
               	ldrb	w1, [sp, #0x13]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4]
               	ldrb	w1, [sp, #0x14]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x5]
               	ldrb	w1, [sp, #0x15]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x6]
               	ldrb	w1, [sp, #0x16]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x7]
               	ldrb	w1, [sp, #0x17]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x8]
               	ldrb	w1, [sp, #0x18]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x9]
               	ldrb	w1, [sp, #0x19]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xa]
               	ldrb	w1, [sp, #0x1a]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xb]
               	ldrb	w1, [sp, #0x1b]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xc]
               	ldrb	w1, [sp, #0x1c]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xd]
               	ldrb	w1, [sp, #0x1d]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xe]
               	ldrb	w1, [sp, #0x1e]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xf]
               	ldrb	w1, [sp, #0x1f]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldr	q5, [sp]
               	add	v4.16b, v0.16b, v5.16b
               	str	q4, [sp, #0x20]
               	ldr	q4, [sp, #0x10]
               	add	v4.16b, v0.16b, v4.16b
               	str	q4, [sp, #0x30]
               	ldrb	w0, [sp, #0x20]
               	umov	w1, v4.b[0]
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w0, [sp, #0x21]
               	umov	w1, v4.b[1]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x22]
               	umov	w1, v4.b[2]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x23]
               	umov	w1, v4.b[3]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x24]
               	umov	w1, v4.b[4]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x25]
               	ldrb	w1, [sp, #0x35]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x26]
               	ldrb	w1, [sp, #0x36]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x27]
               	ldrb	w1, [sp, #0x37]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x28]
               	ldrb	w1, [sp, #0x38]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x29]
               	ldrb	w1, [sp, #0x39]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2a]
               	ldrb	w1, [sp, #0x3a]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2b]
               	ldrb	w1, [sp, #0x3b]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2c]
               	ldrb	w1, [sp, #0x3c]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2d]
               	ldrb	w1, [sp, #0x3d]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2e]
               	ldrb	w1, [sp, #0x3e]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2f]
               	ldrb	w1, [sp, #0x3f]
               	cmp	w0, w1
               	b.ne	<addr>
               	sub	v4.16b, v5.16b, v0.16b
               	str	q4, [sp, #0x20]
               	ldr	q4, [sp, #0x10]
               	sub	v4.16b, v4.16b, v0.16b
               	str	q4, [sp, #0x30]
               	ldrb	w0, [sp, #0x20]
               	umov	w1, v4.b[0]
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w0, [sp, #0x21]
               	umov	w1, v4.b[1]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x22]
               	umov	w1, v4.b[2]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x23]
               	umov	w1, v4.b[3]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x24]
               	umov	w1, v4.b[4]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x25]
               	ldrb	w1, [sp, #0x35]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x26]
               	ldrb	w1, [sp, #0x36]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x27]
               	ldrb	w1, [sp, #0x37]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x28]
               	ldrb	w1, [sp, #0x38]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x29]
               	ldrb	w1, [sp, #0x39]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2a]
               	ldrb	w1, [sp, #0x3a]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2b]
               	ldrb	w1, [sp, #0x3b]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2c]
               	ldrb	w1, [sp, #0x3c]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2d]
               	ldrb	w1, [sp, #0x3d]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2e]
               	ldrb	w1, [sp, #0x3e]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2f]
               	ldrb	w1, [sp, #0x3f]
               	cmp	w0, w1
               	b.ne	<addr>
               	sub	v4.16b, v0.16b, v5.16b
               	str	q4, [sp, #0x20]
               	ldr	q4, [sp, #0x10]
               	sub	v4.16b, v0.16b, v4.16b
               	str	q4, [sp, #0x30]
               	ldrb	w0, [sp, #0x20]
               	umov	w1, v4.b[0]
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w0, [sp, #0x21]
               	umov	w1, v4.b[1]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x22]
               	umov	w1, v4.b[2]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x23]
               	umov	w1, v4.b[3]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x24]
               	umov	w1, v4.b[4]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x25]
               	ldrb	w1, [sp, #0x35]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x26]
               	ldrb	w1, [sp, #0x36]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x27]
               	ldrb	w1, [sp, #0x37]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x28]
               	ldrb	w1, [sp, #0x38]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x29]
               	ldrb	w1, [sp, #0x39]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2a]
               	ldrb	w1, [sp, #0x3a]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2b]
               	ldrb	w1, [sp, #0x3b]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2c]
               	ldrb	w1, [sp, #0x3c]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2d]
               	ldrb	w1, [sp, #0x3d]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2e]
               	ldrb	w1, [sp, #0x3e]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2f]
               	ldrb	w1, [sp, #0x3f]
               	cmp	w0, w1
               	b.ne	<addr>
               	mul	v4.16b, v5.16b, v0.16b
               	str	q4, [sp, #0x20]
               	ldr	q4, [sp, #0x10]
               	mul	v0.16b, v4.16b, v0.16b
               	str	q0, [sp, #0x30]
               	ldrb	w0, [sp, #0x20]
               	umov	w1, v0.b[0]
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w0, [sp, #0x21]
               	umov	w1, v0.b[1]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x22]
               	umov	w1, v0.b[2]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x23]
               	umov	w1, v0.b[3]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x24]
               	umov	w1, v0.b[4]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x25]
               	ldrb	w1, [sp, #0x35]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x26]
               	ldrb	w1, [sp, #0x36]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x27]
               	ldrb	w1, [sp, #0x37]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x28]
               	ldrb	w1, [sp, #0x38]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x29]
               	ldrb	w1, [sp, #0x39]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2a]
               	ldrb	w1, [sp, #0x3a]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2b]
               	ldrb	w1, [sp, #0x3b]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2c]
               	ldrb	w1, [sp, #0x3c]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2d]
               	ldrb	w1, [sp, #0x3d]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2e]
               	ldrb	w1, [sp, #0x3e]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2f]
               	ldrb	w1, [sp, #0x3f]
               	cmp	w0, w1
               	b.ne	<addr>
               	mov	x0, sp
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	x1, [x0]
               	str	x1, [sp, #0x10]
               	ldr	x0, [x0, #0x8]
               	str	x0, [sp, #0x18]
               	ldrb	w0, [sp]
               	ldrb	w1, [sp, #0x10]
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w0, [sp, #0x1]
               	ldrb	w1, [sp, #0x11]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2]
               	ldrb	w1, [sp, #0x12]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x3]
               	ldrb	w1, [sp, #0x13]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4]
               	ldrb	w1, [sp, #0x14]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x5]
               	ldrb	w1, [sp, #0x15]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x6]
               	ldrb	w1, [sp, #0x16]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x7]
               	ldrb	w1, [sp, #0x17]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x8]
               	ldrb	w1, [sp, #0x18]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x9]
               	ldrb	w1, [sp, #0x19]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xa]
               	ldrb	w1, [sp, #0x1a]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xb]
               	ldrb	w1, [sp, #0x1b]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xc]
               	ldrb	w1, [sp, #0x1c]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xd]
               	ldrb	w1, [sp, #0x1d]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xe]
               	ldrb	w1, [sp, #0x1e]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xf]
               	ldrb	w1, [sp, #0x1f]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldr	q4, [sp]
               	add	v0.4s, v1.4s, v4.4s
               	str	q0, [sp, #0x20]
               	ldr	q0, [sp, #0x10]
               	add	v0.4s, v1.4s, v0.4s
               	str	q0, [sp, #0x30]
               	ldrb	w0, [sp, #0x20]
               	umov	w1, v0.b[0]
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w0, [sp, #0x21]
               	umov	w1, v0.b[1]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x22]
               	umov	w1, v0.b[2]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x23]
               	umov	w1, v0.b[3]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x24]
               	umov	w1, v0.b[4]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x25]
               	ldrb	w1, [sp, #0x35]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x26]
               	ldrb	w1, [sp, #0x36]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x27]
               	ldrb	w1, [sp, #0x37]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x28]
               	ldrb	w1, [sp, #0x38]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x29]
               	ldrb	w1, [sp, #0x39]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2a]
               	ldrb	w1, [sp, #0x3a]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2b]
               	ldrb	w1, [sp, #0x3b]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2c]
               	ldrb	w1, [sp, #0x3c]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2d]
               	ldrb	w1, [sp, #0x3d]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2e]
               	ldrb	w1, [sp, #0x3e]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2f]
               	ldrb	w1, [sp, #0x3f]
               	cmp	w0, w1
               	b.ne	<addr>
               	sub	v0.4s, v4.4s, v1.4s
               	str	q0, [sp, #0x20]
               	ldr	q0, [sp, #0x10]
               	sub	v0.4s, v0.4s, v1.4s
               	str	q0, [sp, #0x30]
               	ldrb	w0, [sp, #0x20]
               	umov	w1, v0.b[0]
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w0, [sp, #0x21]
               	umov	w1, v0.b[1]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x22]
               	umov	w1, v0.b[2]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x23]
               	umov	w1, v0.b[3]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x24]
               	umov	w1, v0.b[4]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x25]
               	ldrb	w1, [sp, #0x35]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x26]
               	ldrb	w1, [sp, #0x36]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x27]
               	ldrb	w1, [sp, #0x37]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x28]
               	ldrb	w1, [sp, #0x38]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x29]
               	ldrb	w1, [sp, #0x39]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2a]
               	ldrb	w1, [sp, #0x3a]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2b]
               	ldrb	w1, [sp, #0x3b]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2c]
               	ldrb	w1, [sp, #0x3c]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2d]
               	ldrb	w1, [sp, #0x3d]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2e]
               	ldrb	w1, [sp, #0x3e]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2f]
               	ldrb	w1, [sp, #0x3f]
               	cmp	w0, w1
               	b.ne	<addr>
               	sub	v0.4s, v1.4s, v4.4s
               	str	q0, [sp, #0x20]
               	ldr	q0, [sp, #0x10]
               	sub	v0.4s, v1.4s, v0.4s
               	str	q0, [sp, #0x30]
               	ldrb	w0, [sp, #0x20]
               	umov	w1, v0.b[0]
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w0, [sp, #0x21]
               	umov	w1, v0.b[1]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x22]
               	umov	w1, v0.b[2]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x23]
               	umov	w1, v0.b[3]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x24]
               	umov	w1, v0.b[4]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x25]
               	ldrb	w1, [sp, #0x35]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x26]
               	ldrb	w1, [sp, #0x36]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x27]
               	ldrb	w1, [sp, #0x37]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x28]
               	ldrb	w1, [sp, #0x38]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x29]
               	ldrb	w1, [sp, #0x39]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2a]
               	ldrb	w1, [sp, #0x3a]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2b]
               	ldrb	w1, [sp, #0x3b]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2c]
               	ldrb	w1, [sp, #0x3c]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2d]
               	ldrb	w1, [sp, #0x3d]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2e]
               	ldrb	w1, [sp, #0x3e]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2f]
               	ldrb	w1, [sp, #0x3f]
               	cmp	w0, w1
               	b.ne	<addr>
               	mul	v0.4s, v4.4s, v1.4s
               	str	q0, [sp, #0x20]
               	ldr	q0, [sp, #0x10]
               	mul	v0.4s, v0.4s, v1.4s
               	str	q0, [sp, #0x30]
               	ldrb	w0, [sp, #0x20]
               	umov	w1, v0.b[0]
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w0, [sp, #0x21]
               	umov	w1, v0.b[1]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x22]
               	umov	w1, v0.b[2]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x23]
               	umov	w1, v0.b[3]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x24]
               	umov	w1, v0.b[4]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x25]
               	ldrb	w1, [sp, #0x35]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x26]
               	ldrb	w1, [sp, #0x36]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x27]
               	ldrb	w1, [sp, #0x37]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x28]
               	ldrb	w1, [sp, #0x38]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x29]
               	ldrb	w1, [sp, #0x39]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2a]
               	ldrb	w1, [sp, #0x3a]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2b]
               	ldrb	w1, [sp, #0x3b]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2c]
               	ldrb	w1, [sp, #0x3c]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2d]
               	ldrb	w1, [sp, #0x3d]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2e]
               	ldrb	w1, [sp, #0x3e]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2f]
               	ldrb	w1, [sp, #0x3f]
               	cmp	w0, w1
               	b.ne	<addr>
               	mov	x0, sp
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	x1, [x0]
               	str	x1, [sp, #0x10]
               	ldr	x0, [x0, #0x8]
               	str	x0, [sp, #0x18]
               	ldrb	w0, [sp]
               	ldrb	w1, [sp, #0x10]
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w0, [sp, #0x1]
               	ldrb	w1, [sp, #0x11]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2]
               	ldrb	w1, [sp, #0x12]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x3]
               	ldrb	w1, [sp, #0x13]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4]
               	ldrb	w1, [sp, #0x14]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x5]
               	ldrb	w1, [sp, #0x15]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x6]
               	ldrb	w1, [sp, #0x16]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x7]
               	ldrb	w1, [sp, #0x17]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x8]
               	ldrb	w1, [sp, #0x18]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x9]
               	ldrb	w1, [sp, #0x19]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xa]
               	ldrb	w1, [sp, #0x1a]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xb]
               	ldrb	w1, [sp, #0x1b]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xc]
               	ldrb	w1, [sp, #0x1c]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xd]
               	ldrb	w1, [sp, #0x1d]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xe]
               	ldrb	w1, [sp, #0x1e]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xf]
               	ldrb	w1, [sp, #0x1f]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldr	q4, [sp]
               	add	v0.4s, v1.4s, v4.4s
               	str	q0, [sp, #0x20]
               	ldr	q0, [sp, #0x10]
               	add	v0.4s, v1.4s, v0.4s
               	str	q0, [sp, #0x30]
               	ldrb	w0, [sp, #0x20]
               	umov	w1, v0.b[0]
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w0, [sp, #0x21]
               	umov	w1, v0.b[1]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x22]
               	umov	w1, v0.b[2]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x23]
               	umov	w1, v0.b[3]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x24]
               	umov	w1, v0.b[4]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x25]
               	ldrb	w1, [sp, #0x35]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x26]
               	ldrb	w1, [sp, #0x36]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x27]
               	ldrb	w1, [sp, #0x37]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x28]
               	ldrb	w1, [sp, #0x38]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x29]
               	ldrb	w1, [sp, #0x39]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2a]
               	ldrb	w1, [sp, #0x3a]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2b]
               	ldrb	w1, [sp, #0x3b]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2c]
               	ldrb	w1, [sp, #0x3c]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2d]
               	ldrb	w1, [sp, #0x3d]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2e]
               	ldrb	w1, [sp, #0x3e]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2f]
               	ldrb	w1, [sp, #0x3f]
               	cmp	w0, w1
               	b.ne	<addr>
               	sub	v0.4s, v4.4s, v1.4s
               	str	q0, [sp, #0x20]
               	ldr	q0, [sp, #0x10]
               	sub	v0.4s, v0.4s, v1.4s
               	str	q0, [sp, #0x30]
               	ldrb	w0, [sp, #0x20]
               	umov	w1, v0.b[0]
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w0, [sp, #0x21]
               	umov	w1, v0.b[1]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x22]
               	umov	w1, v0.b[2]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x23]
               	umov	w1, v0.b[3]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x24]
               	umov	w1, v0.b[4]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x25]
               	ldrb	w1, [sp, #0x35]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x26]
               	ldrb	w1, [sp, #0x36]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x27]
               	ldrb	w1, [sp, #0x37]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x28]
               	ldrb	w1, [sp, #0x38]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x29]
               	ldrb	w1, [sp, #0x39]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2a]
               	ldrb	w1, [sp, #0x3a]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2b]
               	ldrb	w1, [sp, #0x3b]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2c]
               	ldrb	w1, [sp, #0x3c]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2d]
               	ldrb	w1, [sp, #0x3d]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2e]
               	ldrb	w1, [sp, #0x3e]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2f]
               	ldrb	w1, [sp, #0x3f]
               	cmp	w0, w1
               	b.ne	<addr>
               	sub	v0.4s, v1.4s, v4.4s
               	str	q0, [sp, #0x20]
               	ldr	q0, [sp, #0x10]
               	sub	v0.4s, v1.4s, v0.4s
               	str	q0, [sp, #0x30]
               	ldrb	w0, [sp, #0x20]
               	umov	w1, v0.b[0]
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w0, [sp, #0x21]
               	umov	w1, v0.b[1]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x22]
               	umov	w1, v0.b[2]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x23]
               	umov	w1, v0.b[3]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x24]
               	umov	w1, v0.b[4]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x25]
               	ldrb	w1, [sp, #0x35]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x26]
               	ldrb	w1, [sp, #0x36]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x27]
               	ldrb	w1, [sp, #0x37]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x28]
               	ldrb	w1, [sp, #0x38]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x29]
               	ldrb	w1, [sp, #0x39]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2a]
               	ldrb	w1, [sp, #0x3a]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2b]
               	ldrb	w1, [sp, #0x3b]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2c]
               	ldrb	w1, [sp, #0x3c]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2d]
               	ldrb	w1, [sp, #0x3d]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2e]
               	ldrb	w1, [sp, #0x3e]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2f]
               	ldrb	w1, [sp, #0x3f]
               	cmp	w0, w1
               	b.ne	<addr>
               	mul	v0.4s, v4.4s, v1.4s
               	str	q0, [sp, #0x20]
               	ldr	q0, [sp, #0x10]
               	mul	v0.4s, v0.4s, v1.4s
               	str	q0, [sp, #0x30]
               	ldrb	w0, [sp, #0x20]
               	umov	w1, v0.b[0]
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w0, [sp, #0x21]
               	umov	w1, v0.b[1]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x22]
               	umov	w1, v0.b[2]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x23]
               	umov	w1, v0.b[3]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x24]
               	umov	w1, v0.b[4]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x25]
               	ldrb	w1, [sp, #0x35]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x26]
               	ldrb	w1, [sp, #0x36]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x27]
               	ldrb	w1, [sp, #0x37]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x28]
               	ldrb	w1, [sp, #0x38]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x29]
               	ldrb	w1, [sp, #0x39]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2a]
               	ldrb	w1, [sp, #0x3a]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2b]
               	ldrb	w1, [sp, #0x3b]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2c]
               	ldrb	w1, [sp, #0x3c]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2d]
               	ldrb	w1, [sp, #0x3d]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2e]
               	ldrb	w1, [sp, #0x3e]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2f]
               	ldrb	w1, [sp, #0x3f]
               	cmp	w0, w1
               	b.ne	<addr>
               	mov	x0, sp
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	x1, [x0]
               	str	x1, [sp, #0x10]
               	ldr	x0, [x0, #0x8]
               	str	x0, [sp, #0x18]
               	ldrb	w0, [sp]
               	ldrb	w1, [sp, #0x10]
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w0, [sp, #0x1]
               	ldrb	w1, [sp, #0x11]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2]
               	ldrb	w1, [sp, #0x12]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x3]
               	ldrb	w1, [sp, #0x13]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4]
               	ldrb	w1, [sp, #0x14]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x5]
               	ldrb	w1, [sp, #0x15]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x6]
               	ldrb	w1, [sp, #0x16]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x7]
               	ldrb	w1, [sp, #0x17]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x8]
               	ldrb	w1, [sp, #0x18]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x9]
               	ldrb	w1, [sp, #0x19]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xa]
               	ldrb	w1, [sp, #0x1a]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xb]
               	ldrb	w1, [sp, #0x1b]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xc]
               	ldrb	w1, [sp, #0x1c]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xd]
               	ldrb	w1, [sp, #0x1d]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xe]
               	ldrb	w1, [sp, #0x1e]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xf]
               	ldrb	w1, [sp, #0x1f]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldr	q4, [sp]
               	add	v0.4s, v1.4s, v4.4s
               	str	q0, [sp, #0x20]
               	ldr	q0, [sp, #0x10]
               	add	v0.4s, v1.4s, v0.4s
               	str	q0, [sp, #0x30]
               	ldrb	w0, [sp, #0x20]
               	umov	w1, v0.b[0]
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w0, [sp, #0x21]
               	umov	w1, v0.b[1]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x22]
               	umov	w1, v0.b[2]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x23]
               	umov	w1, v0.b[3]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x24]
               	umov	w1, v0.b[4]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x25]
               	ldrb	w1, [sp, #0x35]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x26]
               	ldrb	w1, [sp, #0x36]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x27]
               	ldrb	w1, [sp, #0x37]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x28]
               	ldrb	w1, [sp, #0x38]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x29]
               	ldrb	w1, [sp, #0x39]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2a]
               	ldrb	w1, [sp, #0x3a]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2b]
               	ldrb	w1, [sp, #0x3b]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2c]
               	ldrb	w1, [sp, #0x3c]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2d]
               	ldrb	w1, [sp, #0x3d]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2e]
               	ldrb	w1, [sp, #0x3e]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2f]
               	ldrb	w1, [sp, #0x3f]
               	cmp	w0, w1
               	b.ne	<addr>
               	sub	v0.4s, v4.4s, v1.4s
               	str	q0, [sp, #0x20]
               	ldr	q0, [sp, #0x10]
               	sub	v0.4s, v0.4s, v1.4s
               	str	q0, [sp, #0x30]
               	ldrb	w0, [sp, #0x20]
               	umov	w1, v0.b[0]
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w0, [sp, #0x21]
               	umov	w1, v0.b[1]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x22]
               	umov	w1, v0.b[2]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x23]
               	umov	w1, v0.b[3]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x24]
               	umov	w1, v0.b[4]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x25]
               	ldrb	w1, [sp, #0x35]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x26]
               	ldrb	w1, [sp, #0x36]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x27]
               	ldrb	w1, [sp, #0x37]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x28]
               	ldrb	w1, [sp, #0x38]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x29]
               	ldrb	w1, [sp, #0x39]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2a]
               	ldrb	w1, [sp, #0x3a]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2b]
               	ldrb	w1, [sp, #0x3b]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2c]
               	ldrb	w1, [sp, #0x3c]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2d]
               	ldrb	w1, [sp, #0x3d]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2e]
               	ldrb	w1, [sp, #0x3e]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2f]
               	ldrb	w1, [sp, #0x3f]
               	cmp	w0, w1
               	b.ne	<addr>
               	sub	v0.4s, v1.4s, v4.4s
               	str	q0, [sp, #0x20]
               	ldr	q0, [sp, #0x10]
               	sub	v0.4s, v1.4s, v0.4s
               	str	q0, [sp, #0x30]
               	ldrb	w0, [sp, #0x20]
               	umov	w1, v0.b[0]
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w0, [sp, #0x21]
               	umov	w1, v0.b[1]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x22]
               	umov	w1, v0.b[2]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x23]
               	umov	w1, v0.b[3]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x24]
               	umov	w1, v0.b[4]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x25]
               	ldrb	w1, [sp, #0x35]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x26]
               	ldrb	w1, [sp, #0x36]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x27]
               	ldrb	w1, [sp, #0x37]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x28]
               	ldrb	w1, [sp, #0x38]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x29]
               	ldrb	w1, [sp, #0x39]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2a]
               	ldrb	w1, [sp, #0x3a]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2b]
               	ldrb	w1, [sp, #0x3b]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2c]
               	ldrb	w1, [sp, #0x3c]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2d]
               	ldrb	w1, [sp, #0x3d]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2e]
               	ldrb	w1, [sp, #0x3e]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2f]
               	ldrb	w1, [sp, #0x3f]
               	cmp	w0, w1
               	b.ne	<addr>
               	mul	v0.4s, v4.4s, v1.4s
               	str	q0, [sp, #0x20]
               	ldr	q0, [sp, #0x10]
               	mul	v0.4s, v0.4s, v1.4s
               	str	q0, [sp, #0x30]
               	ldrb	w0, [sp, #0x20]
               	umov	w1, v0.b[0]
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w0, [sp, #0x21]
               	umov	w1, v0.b[1]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x22]
               	umov	w1, v0.b[2]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x23]
               	umov	w1, v0.b[3]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x24]
               	umov	w1, v0.b[4]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x25]
               	ldrb	w1, [sp, #0x35]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x26]
               	ldrb	w1, [sp, #0x36]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x27]
               	ldrb	w1, [sp, #0x37]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x28]
               	ldrb	w1, [sp, #0x38]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x29]
               	ldrb	w1, [sp, #0x39]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2a]
               	ldrb	w1, [sp, #0x3a]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2b]
               	ldrb	w1, [sp, #0x3b]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2c]
               	ldrb	w1, [sp, #0x3c]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2d]
               	ldrb	w1, [sp, #0x3d]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2e]
               	ldrb	w1, [sp, #0x3e]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2f]
               	ldrb	w1, [sp, #0x3f]
               	cmp	w0, w1
               	b.ne	<addr>
               	mov	x0, sp
               	stp	xzr, xzr, [x0]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	x1, [x0]
               	str	x1, [sp, #0x10]
               	ldr	x0, [x0, #0x8]
               	str	x0, [sp, #0x18]
               	ldrb	w0, [sp]
               	ldrb	w1, [sp, #0x10]
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x6                // =6
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w0, [sp, #0x1]
               	ldrb	w1, [sp, #0x11]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2]
               	ldrb	w1, [sp, #0x12]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x3]
               	ldrb	w1, [sp, #0x13]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4]
               	ldrb	w1, [sp, #0x14]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x5]
               	ldrb	w1, [sp, #0x15]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x6]
               	ldrb	w1, [sp, #0x16]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x7]
               	ldrb	w1, [sp, #0x17]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x8]
               	ldrb	w1, [sp, #0x18]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x9]
               	ldrb	w1, [sp, #0x19]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xa]
               	ldrb	w1, [sp, #0x1a]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xb]
               	ldrb	w1, [sp, #0x1b]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xc]
               	ldrb	w1, [sp, #0x1c]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xd]
               	ldrb	w1, [sp, #0x1d]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xe]
               	ldrb	w1, [sp, #0x1e]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xf]
               	ldrb	w1, [sp, #0x1f]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldr	q4, [sp]
               	add	v0.4s, v1.4s, v4.4s
               	str	q0, [sp, #0x20]
               	ldr	q0, [sp, #0x10]
               	add	v0.4s, v1.4s, v0.4s
               	str	q0, [sp, #0x30]
               	ldrb	w0, [sp, #0x20]
               	umov	w1, v0.b[0]
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x6                // =6
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w0, [sp, #0x21]
               	umov	w1, v0.b[1]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x22]
               	umov	w1, v0.b[2]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x23]
               	umov	w1, v0.b[3]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x24]
               	umov	w1, v0.b[4]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x25]
               	ldrb	w1, [sp, #0x35]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x26]
               	ldrb	w1, [sp, #0x36]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x27]
               	ldrb	w1, [sp, #0x37]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x28]
               	ldrb	w1, [sp, #0x38]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x29]
               	ldrb	w1, [sp, #0x39]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2a]
               	ldrb	w1, [sp, #0x3a]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2b]
               	ldrb	w1, [sp, #0x3b]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2c]
               	ldrb	w1, [sp, #0x3c]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2d]
               	ldrb	w1, [sp, #0x3d]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2e]
               	ldrb	w1, [sp, #0x3e]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2f]
               	ldrb	w1, [sp, #0x3f]
               	cmp	w0, w1
               	b.ne	<addr>
               	sub	v0.4s, v4.4s, v1.4s
               	str	q0, [sp, #0x20]
               	ldr	q0, [sp, #0x10]
               	sub	v0.4s, v0.4s, v1.4s
               	str	q0, [sp, #0x30]
               	ldrb	w0, [sp, #0x20]
               	umov	w1, v0.b[0]
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x6                // =6
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w0, [sp, #0x21]
               	umov	w1, v0.b[1]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x22]
               	umov	w1, v0.b[2]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x23]
               	umov	w1, v0.b[3]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x24]
               	umov	w1, v0.b[4]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x25]
               	ldrb	w1, [sp, #0x35]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x26]
               	ldrb	w1, [sp, #0x36]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x27]
               	ldrb	w1, [sp, #0x37]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x28]
               	ldrb	w1, [sp, #0x38]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x29]
               	ldrb	w1, [sp, #0x39]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2a]
               	ldrb	w1, [sp, #0x3a]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2b]
               	ldrb	w1, [sp, #0x3b]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2c]
               	ldrb	w1, [sp, #0x3c]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2d]
               	ldrb	w1, [sp, #0x3d]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2e]
               	ldrb	w1, [sp, #0x3e]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2f]
               	ldrb	w1, [sp, #0x3f]
               	cmp	w0, w1
               	b.ne	<addr>
               	sub	v0.4s, v1.4s, v4.4s
               	str	q0, [sp, #0x20]
               	ldr	q0, [sp, #0x10]
               	sub	v0.4s, v1.4s, v0.4s
               	str	q0, [sp, #0x30]
               	ldrb	w0, [sp, #0x20]
               	umov	w1, v0.b[0]
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x6                // =6
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w0, [sp, #0x21]
               	umov	w1, v0.b[1]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x22]
               	umov	w1, v0.b[2]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x23]
               	umov	w1, v0.b[3]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x24]
               	umov	w1, v0.b[4]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x25]
               	ldrb	w1, [sp, #0x35]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x26]
               	ldrb	w1, [sp, #0x36]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x27]
               	ldrb	w1, [sp, #0x37]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x28]
               	ldrb	w1, [sp, #0x38]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x29]
               	ldrb	w1, [sp, #0x39]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2a]
               	ldrb	w1, [sp, #0x3a]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2b]
               	ldrb	w1, [sp, #0x3b]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2c]
               	ldrb	w1, [sp, #0x3c]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2d]
               	ldrb	w1, [sp, #0x3d]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2e]
               	ldrb	w1, [sp, #0x3e]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2f]
               	ldrb	w1, [sp, #0x3f]
               	cmp	w0, w1
               	b.ne	<addr>
               	mul	v0.4s, v4.4s, v1.4s
               	str	q0, [sp, #0x20]
               	ldr	q0, [sp, #0x10]
               	mul	v0.4s, v0.4s, v1.4s
               	str	q0, [sp, #0x30]
               	ldrb	w0, [sp, #0x20]
               	umov	w1, v0.b[0]
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x6                // =6
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w0, [sp, #0x21]
               	umov	w1, v0.b[1]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x22]
               	umov	w1, v0.b[2]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x23]
               	umov	w1, v0.b[3]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x24]
               	umov	w1, v0.b[4]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x25]
               	ldrb	w1, [sp, #0x35]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x26]
               	ldrb	w1, [sp, #0x36]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x27]
               	ldrb	w1, [sp, #0x37]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x28]
               	ldrb	w1, [sp, #0x38]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x29]
               	ldrb	w1, [sp, #0x39]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2a]
               	ldrb	w1, [sp, #0x3a]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2b]
               	ldrb	w1, [sp, #0x3b]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2c]
               	ldrb	w1, [sp, #0x3c]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2d]
               	ldrb	w1, [sp, #0x3d]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2e]
               	ldrb	w1, [sp, #0x3e]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2f]
               	ldrb	w1, [sp, #0x3f]
               	cmp	w0, w1
               	b.ne	<addr>
               	mov	x0, sp
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	x1, [x0]
               	str	x1, [sp, #0x10]
               	ldr	x0, [x0, #0x8]
               	str	x0, [sp, #0x18]
               	ldrb	w0, [sp]
               	ldrb	w1, [sp, #0x10]
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x7                // =7
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w0, [sp, #0x1]
               	ldrb	w1, [sp, #0x11]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2]
               	ldrb	w1, [sp, #0x12]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x3]
               	ldrb	w1, [sp, #0x13]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4]
               	ldrb	w1, [sp, #0x14]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x5]
               	ldrb	w1, [sp, #0x15]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x6]
               	ldrb	w1, [sp, #0x16]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x7]
               	ldrb	w1, [sp, #0x17]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x8]
               	ldrb	w1, [sp, #0x18]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x9]
               	ldrb	w1, [sp, #0x19]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xa]
               	ldrb	w1, [sp, #0x1a]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xb]
               	ldrb	w1, [sp, #0x1b]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xc]
               	ldrb	w1, [sp, #0x1c]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xd]
               	ldrb	w1, [sp, #0x1d]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xe]
               	ldrb	w1, [sp, #0x1e]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xf]
               	ldrb	w1, [sp, #0x1f]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldr	q1, [sp]
               	add	v0.2d, v2.2d, v1.2d
               	str	q0, [sp, #0x20]
               	ldr	q0, [sp, #0x10]
               	add	v0.2d, v2.2d, v0.2d
               	str	q0, [sp, #0x30]
               	ldrb	w0, [sp, #0x20]
               	umov	w1, v0.b[0]
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x7                // =7
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w0, [sp, #0x21]
               	umov	w1, v0.b[1]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x22]
               	umov	w1, v0.b[2]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x23]
               	umov	w1, v0.b[3]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x24]
               	umov	w1, v0.b[4]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x25]
               	ldrb	w1, [sp, #0x35]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x26]
               	ldrb	w1, [sp, #0x36]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x27]
               	ldrb	w1, [sp, #0x37]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x28]
               	ldrb	w1, [sp, #0x38]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x29]
               	ldrb	w1, [sp, #0x39]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2a]
               	ldrb	w1, [sp, #0x3a]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2b]
               	ldrb	w1, [sp, #0x3b]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2c]
               	ldrb	w1, [sp, #0x3c]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2d]
               	ldrb	w1, [sp, #0x3d]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2e]
               	ldrb	w1, [sp, #0x3e]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2f]
               	ldrb	w1, [sp, #0x3f]
               	cmp	w0, w1
               	b.ne	<addr>
               	sub	v0.2d, v1.2d, v2.2d
               	str	q0, [sp, #0x20]
               	ldr	q0, [sp, #0x10]
               	sub	v0.2d, v0.2d, v2.2d
               	str	q0, [sp, #0x30]
               	ldrb	w0, [sp, #0x20]
               	umov	w1, v0.b[0]
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x7                // =7
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w0, [sp, #0x21]
               	umov	w1, v0.b[1]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x22]
               	umov	w1, v0.b[2]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x23]
               	umov	w1, v0.b[3]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x24]
               	umov	w1, v0.b[4]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x25]
               	ldrb	w1, [sp, #0x35]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x26]
               	ldrb	w1, [sp, #0x36]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x27]
               	ldrb	w1, [sp, #0x37]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x28]
               	ldrb	w1, [sp, #0x38]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x29]
               	ldrb	w1, [sp, #0x39]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2a]
               	ldrb	w1, [sp, #0x3a]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2b]
               	ldrb	w1, [sp, #0x3b]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2c]
               	ldrb	w1, [sp, #0x3c]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2d]
               	ldrb	w1, [sp, #0x3d]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2e]
               	ldrb	w1, [sp, #0x3e]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2f]
               	ldrb	w1, [sp, #0x3f]
               	cmp	w0, w1
               	b.ne	<addr>
               	sub	v0.2d, v2.2d, v1.2d
               	str	q0, [sp, #0x20]
               	ldr	q0, [sp, #0x10]
               	sub	v0.2d, v2.2d, v0.2d
               	str	q0, [sp, #0x30]
               	ldrb	w0, [sp, #0x20]
               	umov	w1, v0.b[0]
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x7                // =7
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w0, [sp, #0x21]
               	umov	w1, v0.b[1]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x22]
               	umov	w1, v0.b[2]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x23]
               	umov	w1, v0.b[3]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x24]
               	umov	w1, v0.b[4]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x25]
               	ldrb	w1, [sp, #0x35]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x26]
               	ldrb	w1, [sp, #0x36]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x27]
               	ldrb	w1, [sp, #0x37]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x28]
               	ldrb	w1, [sp, #0x38]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x29]
               	ldrb	w1, [sp, #0x39]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2a]
               	ldrb	w1, [sp, #0x3a]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2b]
               	ldrb	w1, [sp, #0x3b]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2c]
               	ldrb	w1, [sp, #0x3c]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2d]
               	ldrb	w1, [sp, #0x3d]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2e]
               	ldrb	w1, [sp, #0x3e]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2f]
               	ldrb	w1, [sp, #0x3f]
               	cmp	w0, w1
               	b.ne	<addr>
               	mov	x0, v2.d[0]
               	mov	x17, #0xcdef            // =52719
               	movk	x17, #0x89ab, lsl #16
               	movk	x17, #0x4567, lsl #32
               	movk	x17, #0x123, lsl #48
               	mul	x0, x0, x17
               	stp	x0, xzr, [sp, #0x20]
               	ldr	x0, [sp, #0x10]
               	mov	x1, v2.d[0]
               	mul	x0, x0, x1
               	ldr	x1, [sp, #0x18]
               	mov	x2, v2.d[1]
               	mul	x1, x1, x2
               	stp	x0, x1, [sp, #0x30]
               	ldrb	w0, [sp, #0x20]
               	ldrb	w1, [sp, #0x30]
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x7                // =7
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w0, [sp, #0x21]
               	ldrb	w1, [sp, #0x31]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x22]
               	ldrb	w1, [sp, #0x32]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x23]
               	ldrb	w1, [sp, #0x33]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x24]
               	ldrb	w1, [sp, #0x34]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x25]
               	ldrb	w1, [sp, #0x35]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x26]
               	ldrb	w1, [sp, #0x36]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x27]
               	ldrb	w1, [sp, #0x37]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x28]
               	ldrb	w1, [sp, #0x38]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x29]
               	ldrb	w1, [sp, #0x39]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2a]
               	ldrb	w1, [sp, #0x3a]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2b]
               	ldrb	w1, [sp, #0x3b]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2c]
               	ldrb	w1, [sp, #0x3c]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2d]
               	ldrb	w1, [sp, #0x3d]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2e]
               	ldrb	w1, [sp, #0x3e]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2f]
               	ldrb	w1, [sp, #0x3f]
               	cmp	w0, w1
               	b.ne	<addr>
               	mov	x0, sp
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	x1, [x0]
               	str	x1, [sp, #0x10]
               	ldr	x0, [x0, #0x8]
               	str	x0, [sp, #0x18]
               	ldrb	w0, [sp]
               	ldrb	w1, [sp, #0x10]
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x8                // =8
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w0, [sp, #0x1]
               	ldrb	w1, [sp, #0x11]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2]
               	ldrb	w1, [sp, #0x12]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x3]
               	ldrb	w1, [sp, #0x13]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4]
               	ldrb	w1, [sp, #0x14]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x5]
               	ldrb	w1, [sp, #0x15]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x6]
               	ldrb	w1, [sp, #0x16]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x7]
               	ldrb	w1, [sp, #0x17]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x8]
               	ldrb	w1, [sp, #0x18]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x9]
               	ldrb	w1, [sp, #0x19]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xa]
               	ldrb	w1, [sp, #0x1a]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xb]
               	ldrb	w1, [sp, #0x1b]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xc]
               	ldrb	w1, [sp, #0x1c]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xd]
               	ldrb	w1, [sp, #0x1d]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xe]
               	ldrb	w1, [sp, #0x1e]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xf]
               	ldrb	w1, [sp, #0x1f]
               	cmp	w0, w1
               	b.ne	<addr>
               	add	x1, sp, #0x20
               	ldr	q1, [sp]
               	add	v0.2d, v2.2d, v1.2d
               	str	q0, [sp, #0x20]
               	add	x2, sp, #0x30
               	ldr	q0, [sp, #0x10]
               	add	v0.2d, v2.2d, v0.2d
               	str	q0, [sp, #0x30]
               	ldrb	w0, [sp, #0x20]
               	umov	w3, v0.b[0]
               	cmp	w0, w3
               	b.eq	<addr>
               	mov	x0, #0x8                // =8
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w0, [sp, #0x21]
               	umov	w3, v0.b[1]
               	cmp	w0, w3
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x22]
               	umov	w3, v0.b[2]
               	cmp	w0, w3
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x23]
               	umov	w3, v0.b[3]
               	cmp	w0, w3
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x24]
               	umov	w3, v0.b[4]
               	cmp	w0, w3
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x25]
               	ldrb	w3, [sp, #0x35]
               	cmp	w0, w3
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x26]
               	ldrb	w3, [sp, #0x36]
               	cmp	w0, w3
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x27]
               	ldrb	w3, [sp, #0x37]
               	cmp	w0, w3
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x28]
               	ldrb	w3, [sp, #0x38]
               	cmp	w0, w3
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x29]
               	ldrb	w3, [sp, #0x39]
               	cmp	w0, w3
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2a]
               	ldrb	w3, [sp, #0x3a]
               	cmp	w0, w3
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2b]
               	ldrb	w3, [sp, #0x3b]
               	cmp	w0, w3
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2c]
               	ldrb	w3, [sp, #0x3c]
               	cmp	w0, w3
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2d]
               	ldrb	w3, [sp, #0x3d]
               	cmp	w0, w3
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2e]
               	ldrb	w3, [sp, #0x3e]
               	cmp	w0, w3
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2f]
               	ldrb	w3, [sp, #0x3f]
               	cmp	w0, w3
               	b.ne	<addr>
               	sub	v0.2d, v1.2d, v2.2d
               	str	q0, [sp, #0x20]
               	ldr	q0, [sp, #0x10]
               	sub	v0.2d, v0.2d, v2.2d
               	str	q0, [sp, #0x30]
               	ldrb	w0, [sp, #0x20]
               	umov	w3, v0.b[0]
               	cmp	w0, w3
               	b.eq	<addr>
               	mov	x0, #0x8                // =8
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w0, [sp, #0x21]
               	umov	w3, v0.b[1]
               	cmp	w0, w3
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x22]
               	umov	w3, v0.b[2]
               	cmp	w0, w3
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x23]
               	umov	w3, v0.b[3]
               	cmp	w0, w3
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x24]
               	umov	w3, v0.b[4]
               	cmp	w0, w3
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x25]
               	ldrb	w3, [sp, #0x35]
               	cmp	w0, w3
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x26]
               	ldrb	w3, [sp, #0x36]
               	cmp	w0, w3
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x27]
               	ldrb	w3, [sp, #0x37]
               	cmp	w0, w3
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x28]
               	ldrb	w3, [sp, #0x38]
               	cmp	w0, w3
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x29]
               	ldrb	w3, [sp, #0x39]
               	cmp	w0, w3
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2a]
               	ldrb	w3, [sp, #0x3a]
               	cmp	w0, w3
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2b]
               	ldrb	w3, [sp, #0x3b]
               	cmp	w0, w3
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2c]
               	ldrb	w3, [sp, #0x3c]
               	cmp	w0, w3
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2d]
               	ldrb	w3, [sp, #0x3d]
               	cmp	w0, w3
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2e]
               	ldrb	w3, [sp, #0x3e]
               	cmp	w0, w3
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2f]
               	ldrb	w3, [sp, #0x3f]
               	cmp	w0, w3
               	b.ne	<addr>
               	sub	v0.2d, v2.2d, v1.2d
               	str	q0, [sp, #0x20]
               	ldr	q0, [sp, #0x10]
               	sub	v0.2d, v2.2d, v0.2d
               	str	q0, [sp, #0x30]
               	ldrb	w0, [sp, #0x20]
               	umov	w3, v0.b[0]
               	cmp	w0, w3
               	b.eq	<addr>
               	mov	x0, #0x8                // =8
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w0, [sp, #0x21]
               	umov	w3, v0.b[1]
               	cmp	w0, w3
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x22]
               	umov	w3, v0.b[2]
               	cmp	w0, w3
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x23]
               	umov	w3, v0.b[3]
               	cmp	w0, w3
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x24]
               	umov	w3, v0.b[4]
               	cmp	w0, w3
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x25]
               	ldrb	w3, [sp, #0x35]
               	cmp	w0, w3
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x26]
               	ldrb	w3, [sp, #0x36]
               	cmp	w0, w3
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x27]
               	ldrb	w3, [sp, #0x37]
               	cmp	w0, w3
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x28]
               	ldrb	w3, [sp, #0x38]
               	cmp	w0, w3
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x29]
               	ldrb	w3, [sp, #0x39]
               	cmp	w0, w3
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2a]
               	ldrb	w3, [sp, #0x3a]
               	cmp	w0, w3
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2b]
               	ldrb	w3, [sp, #0x3b]
               	cmp	w0, w3
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2c]
               	ldrb	w3, [sp, #0x3c]
               	cmp	w0, w3
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2d]
               	ldrb	w3, [sp, #0x3d]
               	cmp	w0, w3
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2e]
               	ldrb	w3, [sp, #0x3e]
               	cmp	w0, w3
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2f]
               	ldrb	w3, [sp, #0x3f]
               	cmp	w0, w3
               	b.ne	<addr>
               	mov	x0, #0x0                // =0
               	mov	x3, v2.d[1]
               	mov	x17, #0xcdef            // =52719
               	movk	x17, #0x89ab, lsl #16
               	movk	x17, #0x4567, lsl #32
               	movk	x17, #0x123, lsl #48
               	mul	x3, x3, x17
               	stp	x0, x3, [sp, #0x20]
               	ldr	x3, [sp, #0x10]
               	mov	x4, v2.d[0]
               	mul	x3, x3, x4
               	ldr	x4, [sp, #0x18]
               	mov	x5, v2.d[1]
               	mul	x4, x4, x5
               	stp	x3, x4, [sp, #0x30]
               	ldrb	w3, [x1, x0]
               	ldrb	w4, [x2, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x1, sp
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x2, sp, #0x10
               	ldr	x3, [x0]
               	str	x3, [sp, #0x10]
               	ldr	x0, [x0, #0x8]
               	str	x0, [sp, #0x18]
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x1, x0]
               	ldrb	w4, [x2, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x1, sp, #0x20
               	ldr	q0, [sp]
               	add	v0.2d, v2.2d, v0.2d
               	str	q0, [sp, #0x20]
               	add	x2, sp, #0x30
               	ldr	q0, [sp, #0x10]
               	add	v0.2d, v2.2d, v0.2d
               	str	q0, [sp, #0x30]
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x1, x0]
               	ldrb	w4, [x2, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x1, sp, #0x20
               	ldr	q0, [sp]
               	sub	v0.2d, v0.2d, v2.2d
               	str	q0, [sp, #0x20]
               	add	x2, sp, #0x30
               	ldr	q0, [sp, #0x10]
               	sub	v0.2d, v0.2d, v2.2d
               	str	q0, [sp, #0x30]
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x1, x0]
               	ldrb	w4, [x2, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x1, sp, #0x20
               	ldr	q0, [sp]
               	sub	v0.2d, v2.2d, v0.2d
               	str	q0, [sp, #0x20]
               	add	x2, sp, #0x30
               	ldr	q0, [sp, #0x10]
               	sub	v0.2d, v2.2d, v0.2d
               	str	q0, [sp, #0x30]
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x1, x0]
               	ldrb	w4, [x2, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x1, sp, #0x20
               	mov	x0, v2.d[0]
               	neg	x2, x0
               	mov	x0, #0x0                // =0
               	stp	x2, x0, [sp, #0x20]
               	add	x2, sp, #0x30
               	ldr	x3, [sp, #0x10]
               	mov	x4, v2.d[0]
               	mul	x3, x3, x4
               	ldr	x4, [sp, #0x18]
               	mov	x5, v2.d[1]
               	mul	x4, x4, x5
               	stp	x3, x4, [sp, #0x30]
               	ldrb	w3, [x1, x0]
               	ldrb	w4, [x2, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x1, sp
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x2, sp, #0x10
               	ldr	x3, [x0]
               	str	x3, [sp, #0x10]
               	ldr	x0, [x0, #0x8]
               	str	x0, [sp, #0x18]
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x1, x0]
               	ldrb	w4, [x2, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x1, sp, #0x20
               	ldr	q0, [sp]
               	add	v0.2d, v2.2d, v0.2d
               	str	q0, [sp, #0x20]
               	add	x2, sp, #0x30
               	ldr	q0, [sp, #0x10]
               	add	v0.2d, v2.2d, v0.2d
               	str	q0, [sp, #0x30]
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x1, x0]
               	ldrb	w4, [x2, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x1, sp, #0x20
               	ldr	q0, [sp]
               	sub	v0.2d, v0.2d, v2.2d
               	str	q0, [sp, #0x20]
               	add	x2, sp, #0x30
               	ldr	q0, [sp, #0x10]
               	sub	v0.2d, v0.2d, v2.2d
               	str	q0, [sp, #0x30]
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x1, x0]
               	ldrb	w4, [x2, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x1, sp, #0x20
               	ldr	q0, [sp]
               	sub	v0.2d, v2.2d, v0.2d
               	str	q0, [sp, #0x20]
               	add	x2, sp, #0x30
               	ldr	q0, [sp, #0x10]
               	sub	v0.2d, v2.2d, v0.2d
               	str	q0, [sp, #0x30]
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x1, x0]
               	ldrb	w4, [x2, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x1, sp, #0x20
               	mov	x0, v2.d[0]
               	mov	x17, #0xff00ff00ff00ff  // =71777214294589695
               	mul	x2, x0, x17
               	mov	x0, #0x0                // =0
               	stp	x2, x0, [sp, #0x20]
               	add	x2, sp, #0x30
               	ldr	x3, [sp, #0x10]
               	mov	x4, v2.d[0]
               	mul	x3, x3, x4
               	ldr	x4, [sp, #0x18]
               	mov	x5, v2.d[1]
               	mul	x4, x4, x5
               	stp	x3, x4, [sp, #0x30]
               	ldrb	w3, [x1, x0]
               	ldrb	w4, [x2, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	adrp	x0, <page>
               	add	x2, sp, #0x48
               	ldr	x1, [x0, #0xb0]
               	str	x1, [sp, #0x48]
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	mov	x0, #0x0                // =0
               	ldrb	w4, [x3, x0]
               	ldrb	w5, [x2, x0]
               	cmp	w4, w5
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lt	<addr>
               	add	x2, sp, #0x40
               	adrp	x0, <page>
               	ldr	d0, [x0, #0x90]
               	add	v0.4h, v3.4h, v0.4h
               	str	d0, [sp, #0x40]
               	add	x3, sp, #0x48
               	fmov	d0, x1
               	add	v0.4h, v3.4h, v0.4h
               	str	d0, [sp, #0x48]
               	mov	x0, #0x0                // =0
               	ldrb	w4, [x2, x0]
               	ldrb	w5, [x3, x0]
               	cmp	w4, w5
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lt	<addr>
               	add	x2, sp, #0x40
               	adrp	x0, <page>
               	ldr	d0, [x0, #0x90]
               	sub	v0.4h, v0.4h, v3.4h
               	str	d0, [sp, #0x40]
               	add	x3, sp, #0x48
               	fmov	d0, x1
               	sub	v0.4h, v0.4h, v3.4h
               	str	d0, [sp, #0x48]
               	mov	x0, #0x0                // =0
               	ldrb	w4, [x2, x0]
               	ldrb	w5, [x3, x0]
               	cmp	w4, w5
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lt	<addr>
               	add	x2, sp, #0x40
               	adrp	x0, <page>
               	ldr	d0, [x0, #0x90]
               	sub	v0.4h, v3.4h, v0.4h
               	str	d0, [sp, #0x40]
               	add	x3, sp, #0x48
               	fmov	d0, x1
               	sub	v0.4h, v3.4h, v0.4h
               	str	d0, [sp, #0x48]
               	mov	x0, #0x0                // =0
               	ldrb	w4, [x2, x0]
               	ldrb	w5, [x3, x0]
               	cmp	w4, w5
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lt	<addr>
               	add	x2, sp, #0x40
               	adrp	x0, <page>
               	ldr	d0, [x0, #0x90]
               	mul	v0.4h, v0.4h, v3.4h
               	str	d0, [sp, #0x40]
               	add	x3, sp, #0x48
               	fmov	d0, x1
               	mul	v0.4h, v0.4h, v3.4h
               	str	d0, [sp, #0x48]
               	mov	x0, #0x0                // =0
               	ldrb	w1, [x2, x0]
               	ldrb	w4, [x3, x0]
               	cmp	w1, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lt	<addr>
               	adrp	x0, <page>
               	add	x2, sp, #0x48
               	ldr	x1, [x0, #0xb8]
               	str	x1, [sp, #0x48]
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	mov	x0, #0x0                // =0
               	ldrb	w4, [x3, x0]
               	ldrb	w5, [x2, x0]
               	cmp	w4, w5
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lt	<addr>
               	add	x2, sp, #0x40
               	adrp	x0, <page>
               	ldr	d0, [x0, #0x98]
               	add	v0.4h, v3.4h, v0.4h
               	str	d0, [sp, #0x40]
               	add	x3, sp, #0x48
               	fmov	d0, x1
               	add	v0.4h, v3.4h, v0.4h
               	str	d0, [sp, #0x48]
               	mov	x0, #0x0                // =0
               	ldrb	w4, [x2, x0]
               	ldrb	w5, [x3, x0]
               	cmp	w4, w5
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lt	<addr>
               	add	x2, sp, #0x40
               	adrp	x0, <page>
               	ldr	d0, [x0, #0x98]
               	sub	v0.4h, v0.4h, v3.4h
               	str	d0, [sp, #0x40]
               	add	x3, sp, #0x48
               	fmov	d0, x1
               	sub	v0.4h, v0.4h, v3.4h
               	str	d0, [sp, #0x48]
               	mov	x0, #0x0                // =0
               	ldrb	w4, [x2, x0]
               	ldrb	w5, [x3, x0]
               	cmp	w4, w5
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lt	<addr>
               	add	x2, sp, #0x40
               	adrp	x0, <page>
               	ldr	d0, [x0, #0x98]
               	sub	v0.4h, v3.4h, v0.4h
               	str	d0, [sp, #0x40]
               	add	x3, sp, #0x48
               	fmov	d0, x1
               	sub	v0.4h, v3.4h, v0.4h
               	str	d0, [sp, #0x48]
               	mov	x0, #0x0                // =0
               	ldrb	w4, [x2, x0]
               	ldrb	w5, [x3, x0]
               	cmp	w4, w5
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lt	<addr>
               	add	x2, sp, #0x40
               	adrp	x0, <page>
               	ldr	d0, [x0, #0x98]
               	mul	v0.4h, v0.4h, v3.4h
               	str	d0, [sp, #0x40]
               	add	x3, sp, #0x48
               	fmov	d0, x1
               	mul	v0.4h, v0.4h, v3.4h
               	str	d0, [sp, #0x48]
               	mov	x0, #0x0                // =0
               	ldrb	w1, [x2, x0]
               	ldrb	w4, [x3, x0]
               	cmp	w1, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0xc                // =12
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0xc                // =12
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0xc                // =12
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0xc                // =12
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0xc                // =12
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0xb                // =11
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0xb                // =11
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0xb                // =11
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0xb                // =11
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0xb                // =11
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0xa                // =10
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0xa                // =10
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0xa                // =10
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0xa                // =10
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0xa                // =10
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x9                // =9
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x9                // =9
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x9                // =9
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x9                // =9
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x9                // =9
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x8                // =8
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret

<wide>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x80
               	mov	x2, sp
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	add	x3, sp, #0x20
               	ldr	x4, [x1]
               	str	x4, [sp, #0x20]
               	ldr	x4, [x1, #0x8]
               	str	x4, [sp, #0x28]
               	ldr	x4, [x1, #0x10]
               	str	x4, [sp, #0x30]
               	ldr	x1, [x1, #0x18]
               	str	x1, [sp, #0x38]
               	mov	x1, #0x0                // =0
               	ldrb	w4, [x2, x1]
               	ldrb	w5, [x3, x1]
               	cmp	w4, w5
               	b.ne	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, #0x20
               	b.lt	<addr>
               	add	x2, sp, #0x40
               	ldr	q0, [x0]
               	ldr	q1, [sp]
               	add	v0.4s, v0.4s, v1.4s
               	ldr	q1, [x0, #0x10]
               	ldr	q2, [sp, #0x10]
               	add	v1.4s, v1.4s, v2.4s
               	stp	q0, q1, [sp, #0x40]
               	add	x3, sp, #0x60
               	ldr	q0, [x0]
               	ldr	q1, [sp, #0x20]
               	add	v0.4s, v0.4s, v1.4s
               	ldr	q1, [x0, #0x10]
               	ldr	q2, [sp, #0x30]
               	add	v1.4s, v1.4s, v2.4s
               	stp	q0, q1, [sp, #0x60]
               	mov	x1, #0x0                // =0
               	ldrb	w4, [x2, x1]
               	ldrb	w5, [x3, x1]
               	cmp	w4, w5
               	b.ne	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, #0x20
               	b.lt	<addr>
               	add	x2, sp, #0x40
               	ldr	q0, [sp]
               	ldr	q1, [x0]
               	sub	v0.4s, v0.4s, v1.4s
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [x0, #0x10]
               	sub	v1.4s, v1.4s, v2.4s
               	stp	q0, q1, [sp, #0x40]
               	add	x3, sp, #0x60
               	ldr	q0, [sp, #0x20]
               	ldr	q1, [x0]
               	sub	v0.4s, v0.4s, v1.4s
               	ldr	q1, [sp, #0x30]
               	ldr	q2, [x0, #0x10]
               	sub	v1.4s, v1.4s, v2.4s
               	stp	q0, q1, [sp, #0x60]
               	mov	x1, #0x0                // =0
               	ldrb	w4, [x2, x1]
               	ldrb	w5, [x3, x1]
               	cmp	w4, w5
               	b.ne	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, #0x20
               	b.lt	<addr>
               	add	x2, sp, #0x40
               	ldr	q0, [x0]
               	ldr	q1, [sp]
               	sub	v0.4s, v0.4s, v1.4s
               	ldr	q1, [x0, #0x10]
               	ldr	q2, [sp, #0x10]
               	sub	v1.4s, v1.4s, v2.4s
               	stp	q0, q1, [sp, #0x40]
               	add	x3, sp, #0x60
               	ldr	q0, [x0]
               	ldr	q1, [sp, #0x20]
               	sub	v0.4s, v0.4s, v1.4s
               	ldr	q1, [x0, #0x10]
               	ldr	q2, [sp, #0x30]
               	sub	v1.4s, v1.4s, v2.4s
               	stp	q0, q1, [sp, #0x60]
               	mov	x1, #0x0                // =0
               	ldrb	w4, [x2, x1]
               	ldrb	w5, [x3, x1]
               	cmp	w4, w5
               	b.ne	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, #0x20
               	b.lt	<addr>
               	add	x2, sp, #0x40
               	ldr	q0, [sp]
               	ldr	q1, [x0]
               	mul	v0.4s, v0.4s, v1.4s
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [x0, #0x10]
               	mul	v1.4s, v1.4s, v2.4s
               	stp	q0, q1, [sp, #0x40]
               	add	x3, sp, #0x60
               	ldr	q0, [sp, #0x20]
               	ldr	q1, [x0]
               	mul	v0.4s, v0.4s, v1.4s
               	ldr	q1, [sp, #0x30]
               	ldr	q2, [x0, #0x10]
               	mul	v1.4s, v1.4s, v2.4s
               	stp	q0, q1, [sp, #0x60]
               	mov	x1, #0x0                // =0
               	ldrb	w4, [x2, x1]
               	ldrb	w5, [x3, x1]
               	cmp	w4, w5
               	b.ne	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, #0x20
               	b.lt	<addr>
               	mov	x2, sp
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	add	x3, sp, #0x20
               	ldr	x4, [x1]
               	str	x4, [sp, #0x20]
               	ldr	x4, [x1, #0x8]
               	str	x4, [sp, #0x28]
               	ldr	x4, [x1, #0x10]
               	str	x4, [sp, #0x30]
               	ldr	x1, [x1, #0x18]
               	str	x1, [sp, #0x38]
               	mov	x1, #0x0                // =0
               	ldrb	w4, [x2, x1]
               	ldrb	w5, [x3, x1]
               	cmp	w4, w5
               	b.ne	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, #0x20
               	b.lt	<addr>
               	add	x2, sp, #0x40
               	ldr	q0, [x0]
               	ldr	q1, [sp]
               	add	v0.4s, v0.4s, v1.4s
               	ldr	q1, [x0, #0x10]
               	ldr	q2, [sp, #0x10]
               	add	v1.4s, v1.4s, v2.4s
               	stp	q0, q1, [sp, #0x40]
               	add	x3, sp, #0x60
               	ldr	q0, [x0]
               	ldr	q1, [sp, #0x20]
               	add	v0.4s, v0.4s, v1.4s
               	ldr	q1, [x0, #0x10]
               	ldr	q2, [sp, #0x30]
               	add	v1.4s, v1.4s, v2.4s
               	stp	q0, q1, [sp, #0x60]
               	mov	x1, #0x0                // =0
               	ldrb	w4, [x2, x1]
               	ldrb	w5, [x3, x1]
               	cmp	w4, w5
               	b.ne	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, #0x20
               	b.lt	<addr>
               	add	x2, sp, #0x40
               	ldr	q0, [sp]
               	ldr	q1, [x0]
               	sub	v0.4s, v0.4s, v1.4s
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [x0, #0x10]
               	sub	v1.4s, v1.4s, v2.4s
               	stp	q0, q1, [sp, #0x40]
               	add	x3, sp, #0x60
               	ldr	q0, [sp, #0x20]
               	ldr	q1, [x0]
               	sub	v0.4s, v0.4s, v1.4s
               	ldr	q1, [sp, #0x30]
               	ldr	q2, [x0, #0x10]
               	sub	v1.4s, v1.4s, v2.4s
               	stp	q0, q1, [sp, #0x60]
               	mov	x1, #0x0                // =0
               	ldrb	w4, [x2, x1]
               	ldrb	w5, [x3, x1]
               	cmp	w4, w5
               	b.ne	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, #0x20
               	b.lt	<addr>
               	add	x2, sp, #0x40
               	ldr	q0, [x0]
               	ldr	q1, [sp]
               	sub	v0.4s, v0.4s, v1.4s
               	ldr	q1, [x0, #0x10]
               	ldr	q2, [sp, #0x10]
               	sub	v1.4s, v1.4s, v2.4s
               	stp	q0, q1, [sp, #0x40]
               	add	x3, sp, #0x60
               	ldr	q0, [x0]
               	ldr	q1, [sp, #0x20]
               	sub	v0.4s, v0.4s, v1.4s
               	ldr	q1, [x0, #0x10]
               	ldr	q2, [sp, #0x30]
               	sub	v1.4s, v1.4s, v2.4s
               	stp	q0, q1, [sp, #0x60]
               	mov	x1, #0x0                // =0
               	ldrb	w4, [x2, x1]
               	ldrb	w5, [x3, x1]
               	cmp	w4, w5
               	b.ne	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, #0x20
               	b.lt	<addr>
               	add	x2, sp, #0x40
               	ldr	q0, [sp]
               	ldr	q1, [x0]
               	mul	v0.4s, v0.4s, v1.4s
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [x0, #0x10]
               	mul	v1.4s, v1.4s, v2.4s
               	stp	q0, q1, [sp, #0x40]
               	add	x3, sp, #0x60
               	ldr	q0, [sp, #0x20]
               	ldr	q1, [x0]
               	mul	v0.4s, v0.4s, v1.4s
               	ldr	q1, [sp, #0x30]
               	ldr	q2, [x0, #0x10]
               	mul	v1.4s, v1.4s, v2.4s
               	stp	q0, q1, [sp, #0x60]
               	mov	x1, #0x0                // =0
               	ldrb	w4, [x2, x1]
               	ldrb	w5, [x3, x1]
               	cmp	w4, w5
               	b.ne	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, #0x20
               	b.lt	<addr>
               	mov	x2, sp
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	add	x3, sp, #0x20
               	ldr	x4, [x1]
               	str	x4, [sp, #0x20]
               	ldr	x4, [x1, #0x8]
               	str	x4, [sp, #0x28]
               	ldr	x4, [x1, #0x10]
               	str	x4, [sp, #0x30]
               	ldr	x1, [x1, #0x18]
               	str	x1, [sp, #0x38]
               	mov	x1, #0x0                // =0
               	ldrb	w4, [x2, x1]
               	ldrb	w5, [x3, x1]
               	cmp	w4, w5
               	b.ne	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, #0x20
               	b.lt	<addr>
               	add	x2, sp, #0x40
               	ldr	q0, [x0]
               	ldr	q1, [sp]
               	add	v0.4s, v0.4s, v1.4s
               	ldr	q1, [x0, #0x10]
               	ldr	q2, [sp, #0x10]
               	add	v1.4s, v1.4s, v2.4s
               	stp	q0, q1, [sp, #0x40]
               	add	x3, sp, #0x60
               	ldr	q0, [x0]
               	ldr	q1, [sp, #0x20]
               	add	v0.4s, v0.4s, v1.4s
               	ldr	q1, [x0, #0x10]
               	ldr	q2, [sp, #0x30]
               	add	v1.4s, v1.4s, v2.4s
               	stp	q0, q1, [sp, #0x60]
               	mov	x1, #0x0                // =0
               	ldrb	w4, [x2, x1]
               	ldrb	w5, [x3, x1]
               	cmp	w4, w5
               	b.ne	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, #0x20
               	b.lt	<addr>
               	add	x2, sp, #0x40
               	ldr	q0, [sp]
               	ldr	q1, [x0]
               	sub	v0.4s, v0.4s, v1.4s
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [x0, #0x10]
               	sub	v1.4s, v1.4s, v2.4s
               	stp	q0, q1, [sp, #0x40]
               	add	x3, sp, #0x60
               	ldr	q0, [sp, #0x20]
               	ldr	q1, [x0]
               	sub	v0.4s, v0.4s, v1.4s
               	ldr	q1, [sp, #0x30]
               	ldr	q2, [x0, #0x10]
               	sub	v1.4s, v1.4s, v2.4s
               	stp	q0, q1, [sp, #0x60]
               	mov	x1, #0x0                // =0
               	ldrb	w4, [x2, x1]
               	ldrb	w5, [x3, x1]
               	cmp	w4, w5
               	b.ne	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, #0x20
               	b.lt	<addr>
               	add	x2, sp, #0x40
               	ldr	q0, [x0]
               	ldr	q1, [sp]
               	sub	v0.4s, v0.4s, v1.4s
               	ldr	q1, [x0, #0x10]
               	ldr	q2, [sp, #0x10]
               	sub	v1.4s, v1.4s, v2.4s
               	stp	q0, q1, [sp, #0x40]
               	add	x3, sp, #0x60
               	ldr	q0, [x0]
               	ldr	q1, [sp, #0x20]
               	sub	v0.4s, v0.4s, v1.4s
               	ldr	q1, [x0, #0x10]
               	ldr	q2, [sp, #0x30]
               	sub	v1.4s, v1.4s, v2.4s
               	stp	q0, q1, [sp, #0x60]
               	mov	x1, #0x0                // =0
               	ldrb	w4, [x2, x1]
               	ldrb	w5, [x3, x1]
               	cmp	w4, w5
               	b.ne	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, #0x20
               	b.lt	<addr>
               	add	x1, sp, #0x40
               	ldr	q0, [sp]
               	ldr	q1, [x0]
               	mul	v0.4s, v0.4s, v1.4s
               	ldr	q1, [sp, #0x10]
               	ldr	q2, [x0, #0x10]
               	mul	v1.4s, v1.4s, v2.4s
               	stp	q0, q1, [sp, #0x40]
               	add	x2, sp, #0x60
               	ldr	q0, [sp, #0x20]
               	ldr	q1, [x0]
               	mul	v0.4s, v0.4s, v1.4s
               	ldr	q1, [sp, #0x30]
               	ldr	q2, [x0, #0x10]
               	mul	v1.4s, v1.4s, v2.4s
               	stp	q0, q1, [sp, #0x60]
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x1, x0]
               	ldrb	w4, [x2, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x20
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x17               // =23
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x17               // =23
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x17               // =23
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x17               // =23
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x17               // =23
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x16               // =22
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x16               // =22
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x16               // =22
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x16               // =22
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x16               // =22
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x15               // =21
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x15               // =21
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x15               // =21
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x15               // =21
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x15               // =21
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret

<floats>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x40
               	mov	x0, sp
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	x1, [x0]
               	str	x1, [sp, #0x10]
               	ldr	x0, [x0, #0x8]
               	str	x0, [sp, #0x18]
               	ldrb	w0, [sp]
               	ldrb	w1, [sp, #0x10]
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x1f               // =31
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w0, [sp, #0x1]
               	ldrb	w1, [sp, #0x11]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2]
               	ldrb	w1, [sp, #0x12]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x3]
               	ldrb	w1, [sp, #0x13]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4]
               	ldrb	w1, [sp, #0x14]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x5]
               	ldrb	w1, [sp, #0x15]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x6]
               	ldrb	w1, [sp, #0x16]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x7]
               	ldrb	w1, [sp, #0x17]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x8]
               	ldrb	w1, [sp, #0x18]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x9]
               	ldrb	w1, [sp, #0x19]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xa]
               	ldrb	w1, [sp, #0x1a]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xb]
               	ldrb	w1, [sp, #0x1b]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xc]
               	ldrb	w1, [sp, #0x1c]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xd]
               	ldrb	w1, [sp, #0x1d]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xe]
               	ldrb	w1, [sp, #0x1e]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xf]
               	ldrb	w1, [sp, #0x1f]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldr	q2, [sp]
               	fadd	v1.2d, v0.2d, v2.2d
               	str	q1, [sp, #0x20]
               	ldr	q1, [sp, #0x10]
               	fadd	v1.2d, v0.2d, v1.2d
               	str	q1, [sp, #0x30]
               	ldrb	w0, [sp, #0x20]
               	umov	w1, v1.b[0]
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x1f               // =31
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w0, [sp, #0x21]
               	umov	w1, v1.b[1]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x22]
               	umov	w1, v1.b[2]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x23]
               	umov	w1, v1.b[3]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x24]
               	umov	w1, v1.b[4]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x25]
               	ldrb	w1, [sp, #0x35]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x26]
               	ldrb	w1, [sp, #0x36]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x27]
               	ldrb	w1, [sp, #0x37]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x28]
               	ldrb	w1, [sp, #0x38]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x29]
               	ldrb	w1, [sp, #0x39]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2a]
               	ldrb	w1, [sp, #0x3a]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2b]
               	ldrb	w1, [sp, #0x3b]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2c]
               	ldrb	w1, [sp, #0x3c]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2d]
               	ldrb	w1, [sp, #0x3d]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2e]
               	ldrb	w1, [sp, #0x3e]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2f]
               	ldrb	w1, [sp, #0x3f]
               	cmp	w0, w1
               	b.ne	<addr>
               	fsub	v1.2d, v2.2d, v0.2d
               	str	q1, [sp, #0x20]
               	ldr	q1, [sp, #0x10]
               	fsub	v1.2d, v1.2d, v0.2d
               	str	q1, [sp, #0x30]
               	ldrb	w0, [sp, #0x20]
               	umov	w1, v1.b[0]
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x1f               // =31
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w0, [sp, #0x21]
               	umov	w1, v1.b[1]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x22]
               	umov	w1, v1.b[2]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x23]
               	umov	w1, v1.b[3]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x24]
               	umov	w1, v1.b[4]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x25]
               	ldrb	w1, [sp, #0x35]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x26]
               	ldrb	w1, [sp, #0x36]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x27]
               	ldrb	w1, [sp, #0x37]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x28]
               	ldrb	w1, [sp, #0x38]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x29]
               	ldrb	w1, [sp, #0x39]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2a]
               	ldrb	w1, [sp, #0x3a]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2b]
               	ldrb	w1, [sp, #0x3b]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2c]
               	ldrb	w1, [sp, #0x3c]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2d]
               	ldrb	w1, [sp, #0x3d]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2e]
               	ldrb	w1, [sp, #0x3e]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2f]
               	ldrb	w1, [sp, #0x3f]
               	cmp	w0, w1
               	b.ne	<addr>
               	fsub	v1.2d, v0.2d, v2.2d
               	str	q1, [sp, #0x20]
               	ldr	q1, [sp, #0x10]
               	fsub	v1.2d, v0.2d, v1.2d
               	str	q1, [sp, #0x30]
               	ldrb	w0, [sp, #0x20]
               	umov	w1, v1.b[0]
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x1f               // =31
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w0, [sp, #0x21]
               	umov	w1, v1.b[1]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x22]
               	umov	w1, v1.b[2]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x23]
               	umov	w1, v1.b[3]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x24]
               	umov	w1, v1.b[4]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x25]
               	ldrb	w1, [sp, #0x35]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x26]
               	ldrb	w1, [sp, #0x36]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x27]
               	ldrb	w1, [sp, #0x37]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x28]
               	ldrb	w1, [sp, #0x38]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x29]
               	ldrb	w1, [sp, #0x39]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2a]
               	ldrb	w1, [sp, #0x3a]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2b]
               	ldrb	w1, [sp, #0x3b]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2c]
               	ldrb	w1, [sp, #0x3c]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2d]
               	ldrb	w1, [sp, #0x3d]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2e]
               	ldrb	w1, [sp, #0x3e]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2f]
               	ldrb	w1, [sp, #0x3f]
               	cmp	w0, w1
               	b.ne	<addr>
               	fmul	v1.2d, v2.2d, v0.2d
               	str	q1, [sp, #0x20]
               	ldr	q1, [sp, #0x10]
               	fmul	v1.2d, v1.2d, v0.2d
               	str	q1, [sp, #0x30]
               	ldrb	w0, [sp, #0x20]
               	umov	w1, v1.b[0]
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x1f               // =31
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w0, [sp, #0x21]
               	umov	w1, v1.b[1]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x22]
               	umov	w1, v1.b[2]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x23]
               	umov	w1, v1.b[3]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x24]
               	umov	w1, v1.b[4]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x25]
               	ldrb	w1, [sp, #0x35]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x26]
               	ldrb	w1, [sp, #0x36]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x27]
               	ldrb	w1, [sp, #0x37]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x28]
               	ldrb	w1, [sp, #0x38]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x29]
               	ldrb	w1, [sp, #0x39]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2a]
               	ldrb	w1, [sp, #0x3a]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2b]
               	ldrb	w1, [sp, #0x3b]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2c]
               	ldrb	w1, [sp, #0x3c]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2d]
               	ldrb	w1, [sp, #0x3d]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2e]
               	ldrb	w1, [sp, #0x3e]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2f]
               	ldrb	w1, [sp, #0x3f]
               	cmp	w0, w1
               	b.ne	<addr>
               	mov	x0, sp
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	x1, [x0]
               	str	x1, [sp, #0x10]
               	ldr	x0, [x0, #0x8]
               	str	x0, [sp, #0x18]
               	ldrb	w0, [sp]
               	ldrb	w1, [sp, #0x10]
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x20               // =32
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w0, [sp, #0x1]
               	ldrb	w1, [sp, #0x11]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2]
               	ldrb	w1, [sp, #0x12]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x3]
               	ldrb	w1, [sp, #0x13]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4]
               	ldrb	w1, [sp, #0x14]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x5]
               	ldrb	w1, [sp, #0x15]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x6]
               	ldrb	w1, [sp, #0x16]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x7]
               	ldrb	w1, [sp, #0x17]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x8]
               	ldrb	w1, [sp, #0x18]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x9]
               	ldrb	w1, [sp, #0x19]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xa]
               	ldrb	w1, [sp, #0x1a]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xb]
               	ldrb	w1, [sp, #0x1b]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xc]
               	ldrb	w1, [sp, #0x1c]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xd]
               	ldrb	w1, [sp, #0x1d]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xe]
               	ldrb	w1, [sp, #0x1e]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xf]
               	ldrb	w1, [sp, #0x1f]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldr	q2, [sp]
               	fadd	v1.2d, v0.2d, v2.2d
               	str	q1, [sp, #0x20]
               	ldr	q1, [sp, #0x10]
               	fadd	v1.2d, v0.2d, v1.2d
               	str	q1, [sp, #0x30]
               	ldrb	w0, [sp, #0x20]
               	umov	w1, v1.b[0]
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x20               // =32
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w0, [sp, #0x21]
               	umov	w1, v1.b[1]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x22]
               	umov	w1, v1.b[2]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x23]
               	umov	w1, v1.b[3]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x24]
               	umov	w1, v1.b[4]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x25]
               	ldrb	w1, [sp, #0x35]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x26]
               	ldrb	w1, [sp, #0x36]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x27]
               	ldrb	w1, [sp, #0x37]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x28]
               	ldrb	w1, [sp, #0x38]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x29]
               	ldrb	w1, [sp, #0x39]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2a]
               	ldrb	w1, [sp, #0x3a]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2b]
               	ldrb	w1, [sp, #0x3b]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2c]
               	ldrb	w1, [sp, #0x3c]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2d]
               	ldrb	w1, [sp, #0x3d]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2e]
               	ldrb	w1, [sp, #0x3e]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2f]
               	ldrb	w1, [sp, #0x3f]
               	cmp	w0, w1
               	b.ne	<addr>
               	fsub	v1.2d, v2.2d, v0.2d
               	str	q1, [sp, #0x20]
               	ldr	q1, [sp, #0x10]
               	fsub	v1.2d, v1.2d, v0.2d
               	str	q1, [sp, #0x30]
               	ldrb	w0, [sp, #0x20]
               	umov	w1, v1.b[0]
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x20               // =32
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w0, [sp, #0x21]
               	umov	w1, v1.b[1]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x22]
               	umov	w1, v1.b[2]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x23]
               	umov	w1, v1.b[3]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x24]
               	umov	w1, v1.b[4]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x25]
               	ldrb	w1, [sp, #0x35]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x26]
               	ldrb	w1, [sp, #0x36]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x27]
               	ldrb	w1, [sp, #0x37]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x28]
               	ldrb	w1, [sp, #0x38]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x29]
               	ldrb	w1, [sp, #0x39]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2a]
               	ldrb	w1, [sp, #0x3a]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2b]
               	ldrb	w1, [sp, #0x3b]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2c]
               	ldrb	w1, [sp, #0x3c]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2d]
               	ldrb	w1, [sp, #0x3d]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2e]
               	ldrb	w1, [sp, #0x3e]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2f]
               	ldrb	w1, [sp, #0x3f]
               	cmp	w0, w1
               	b.ne	<addr>
               	fsub	v1.2d, v0.2d, v2.2d
               	str	q1, [sp, #0x20]
               	ldr	q1, [sp, #0x10]
               	fsub	v1.2d, v0.2d, v1.2d
               	str	q1, [sp, #0x30]
               	ldrb	w0, [sp, #0x20]
               	umov	w1, v1.b[0]
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x20               // =32
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w0, [sp, #0x21]
               	umov	w1, v1.b[1]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x22]
               	umov	w1, v1.b[2]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x23]
               	umov	w1, v1.b[3]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x24]
               	umov	w1, v1.b[4]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x25]
               	ldrb	w1, [sp, #0x35]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x26]
               	ldrb	w1, [sp, #0x36]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x27]
               	ldrb	w1, [sp, #0x37]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x28]
               	ldrb	w1, [sp, #0x38]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x29]
               	ldrb	w1, [sp, #0x39]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2a]
               	ldrb	w1, [sp, #0x3a]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2b]
               	ldrb	w1, [sp, #0x3b]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2c]
               	ldrb	w1, [sp, #0x3c]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2d]
               	ldrb	w1, [sp, #0x3d]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2e]
               	ldrb	w1, [sp, #0x3e]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2f]
               	ldrb	w1, [sp, #0x3f]
               	cmp	w0, w1
               	b.ne	<addr>
               	fmul	v1.2d, v2.2d, v0.2d
               	str	q1, [sp, #0x20]
               	ldr	q1, [sp, #0x10]
               	fmul	v1.2d, v1.2d, v0.2d
               	str	q1, [sp, #0x30]
               	ldrb	w0, [sp, #0x20]
               	umov	w1, v1.b[0]
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x20               // =32
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w0, [sp, #0x21]
               	umov	w1, v1.b[1]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x22]
               	umov	w1, v1.b[2]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x23]
               	umov	w1, v1.b[3]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x24]
               	umov	w1, v1.b[4]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x25]
               	ldrb	w1, [sp, #0x35]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x26]
               	ldrb	w1, [sp, #0x36]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x27]
               	ldrb	w1, [sp, #0x37]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x28]
               	ldrb	w1, [sp, #0x38]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x29]
               	ldrb	w1, [sp, #0x39]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2a]
               	ldrb	w1, [sp, #0x3a]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2b]
               	ldrb	w1, [sp, #0x3b]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2c]
               	ldrb	w1, [sp, #0x3c]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2d]
               	ldrb	w1, [sp, #0x3d]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2e]
               	ldrb	w1, [sp, #0x3e]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2f]
               	ldrb	w1, [sp, #0x3f]
               	cmp	w0, w1
               	b.ne	<addr>
               	mov	x0, sp
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	x1, [x0]
               	str	x1, [sp, #0x10]
               	ldr	x0, [x0, #0x8]
               	str	x0, [sp, #0x18]
               	ldrb	w0, [sp]
               	ldrb	w1, [sp, #0x10]
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x21               // =33
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w0, [sp, #0x1]
               	ldrb	w1, [sp, #0x11]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2]
               	ldrb	w1, [sp, #0x12]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x3]
               	ldrb	w1, [sp, #0x13]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x4]
               	ldrb	w1, [sp, #0x14]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x5]
               	ldrb	w1, [sp, #0x15]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x6]
               	ldrb	w1, [sp, #0x16]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x7]
               	ldrb	w1, [sp, #0x17]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x8]
               	ldrb	w1, [sp, #0x18]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x9]
               	ldrb	w1, [sp, #0x19]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xa]
               	ldrb	w1, [sp, #0x1a]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xb]
               	ldrb	w1, [sp, #0x1b]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xc]
               	ldrb	w1, [sp, #0x1c]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xd]
               	ldrb	w1, [sp, #0x1d]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xe]
               	ldrb	w1, [sp, #0x1e]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0xf]
               	ldrb	w1, [sp, #0x1f]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldr	q2, [sp]
               	fadd	v1.2d, v0.2d, v2.2d
               	str	q1, [sp, #0x20]
               	ldr	q1, [sp, #0x10]
               	fadd	v1.2d, v0.2d, v1.2d
               	str	q1, [sp, #0x30]
               	ldrb	w0, [sp, #0x20]
               	umov	w1, v1.b[0]
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x21               // =33
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w0, [sp, #0x21]
               	umov	w1, v1.b[1]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x22]
               	umov	w1, v1.b[2]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x23]
               	umov	w1, v1.b[3]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x24]
               	umov	w1, v1.b[4]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x25]
               	ldrb	w1, [sp, #0x35]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x26]
               	ldrb	w1, [sp, #0x36]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x27]
               	ldrb	w1, [sp, #0x37]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x28]
               	ldrb	w1, [sp, #0x38]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x29]
               	ldrb	w1, [sp, #0x39]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2a]
               	ldrb	w1, [sp, #0x3a]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2b]
               	ldrb	w1, [sp, #0x3b]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2c]
               	ldrb	w1, [sp, #0x3c]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2d]
               	ldrb	w1, [sp, #0x3d]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2e]
               	ldrb	w1, [sp, #0x3e]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2f]
               	ldrb	w1, [sp, #0x3f]
               	cmp	w0, w1
               	b.ne	<addr>
               	fsub	v1.2d, v2.2d, v0.2d
               	str	q1, [sp, #0x20]
               	ldr	q1, [sp, #0x10]
               	fsub	v1.2d, v1.2d, v0.2d
               	str	q1, [sp, #0x30]
               	ldrb	w0, [sp, #0x20]
               	umov	w1, v1.b[0]
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x21               // =33
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w0, [sp, #0x21]
               	umov	w1, v1.b[1]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x22]
               	umov	w1, v1.b[2]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x23]
               	umov	w1, v1.b[3]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x24]
               	umov	w1, v1.b[4]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x25]
               	ldrb	w1, [sp, #0x35]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x26]
               	ldrb	w1, [sp, #0x36]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x27]
               	ldrb	w1, [sp, #0x37]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x28]
               	ldrb	w1, [sp, #0x38]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x29]
               	ldrb	w1, [sp, #0x39]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2a]
               	ldrb	w1, [sp, #0x3a]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2b]
               	ldrb	w1, [sp, #0x3b]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2c]
               	ldrb	w1, [sp, #0x3c]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2d]
               	ldrb	w1, [sp, #0x3d]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2e]
               	ldrb	w1, [sp, #0x3e]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2f]
               	ldrb	w1, [sp, #0x3f]
               	cmp	w0, w1
               	b.ne	<addr>
               	fsub	v1.2d, v0.2d, v2.2d
               	str	q1, [sp, #0x20]
               	ldr	q1, [sp, #0x10]
               	fsub	v1.2d, v0.2d, v1.2d
               	str	q1, [sp, #0x30]
               	ldrb	w0, [sp, #0x20]
               	umov	w1, v1.b[0]
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x21               // =33
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w0, [sp, #0x21]
               	umov	w1, v1.b[1]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x22]
               	umov	w1, v1.b[2]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x23]
               	umov	w1, v1.b[3]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x24]
               	umov	w1, v1.b[4]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x25]
               	ldrb	w1, [sp, #0x35]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x26]
               	ldrb	w1, [sp, #0x36]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x27]
               	ldrb	w1, [sp, #0x37]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x28]
               	ldrb	w1, [sp, #0x38]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x29]
               	ldrb	w1, [sp, #0x39]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2a]
               	ldrb	w1, [sp, #0x3a]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2b]
               	ldrb	w1, [sp, #0x3b]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2c]
               	ldrb	w1, [sp, #0x3c]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2d]
               	ldrb	w1, [sp, #0x3d]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2e]
               	ldrb	w1, [sp, #0x3e]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2f]
               	ldrb	w1, [sp, #0x3f]
               	cmp	w0, w1
               	b.ne	<addr>
               	fmul	v1.2d, v2.2d, v0.2d
               	str	q1, [sp, #0x20]
               	ldr	q1, [sp, #0x10]
               	fmul	v0.2d, v1.2d, v0.2d
               	str	q0, [sp, #0x30]
               	ldrb	w0, [sp, #0x20]
               	umov	w1, v0.b[0]
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x21               // =33
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w0, [sp, #0x21]
               	umov	w1, v0.b[1]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x22]
               	umov	w1, v0.b[2]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x23]
               	umov	w1, v0.b[3]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x24]
               	umov	w1, v0.b[4]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x25]
               	ldrb	w1, [sp, #0x35]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x26]
               	ldrb	w1, [sp, #0x36]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x27]
               	ldrb	w1, [sp, #0x37]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x28]
               	ldrb	w1, [sp, #0x38]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x29]
               	ldrb	w1, [sp, #0x39]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2a]
               	ldrb	w1, [sp, #0x3a]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2b]
               	ldrb	w1, [sp, #0x3b]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2c]
               	ldrb	w1, [sp, #0x3c]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2d]
               	ldrb	w1, [sp, #0x3d]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2e]
               	ldrb	w1, [sp, #0x3e]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2f]
               	ldrb	w1, [sp, #0x3f]
               	cmp	w0, w1
               	b.ne	<addr>
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret

<many>:
               	mov	x1, #0x0                // =0
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	adrp	x6, <page>
               	add	x6, x6, <lo12>
               	adrp	x7, <page>
               	add	x7, x7, <lo12>
               	adrp	x8, <page>
               	add	x8, x8, <lo12>
               	adrp	x9, <page>
               	add	x9, x9, <lo12>
               	adrp	x10, <page>
               	add	x10, x10, <lo12>
               	adrp	x11, <page>
               	add	x11, x11, <lo12>
               	adrp	x12, <page>
               	add	x12, x12, <lo12>
               	adrp	x13, <page>
               	add	x13, x13, <lo12>
               	ldr	q1, [x2]
               	ldr	q2, [x3]
               	ldr	q3, [x4]
               	ldr	q4, [x5]
               	ldr	q5, [x6]
               	ldr	q6, [x7]
               	ldr	q7, [x8]
               	ldr	q19, [x9]
               	ldr	q20, [x10]
               	ldr	q21, [x11]
               	ldr	q22, [x12]
               	ldr	q23, [x13]
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	ldr	q24, [x2]
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	ldr	q25, [x2]
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	ldr	q26, [x2]
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	ldr	q27, [x2]
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	ldr	q28, [x2]
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	ldr	q29, [x2]
               	cmp	w1, w0
               	b.ge	<addr>
               	eor	v30.16b, v0.16b, v1.16b
               	shl	v0.4s, v0.4s, #0x3
               	add	v0.4s, v30.4s, v0.4s
               	eor	v30.16b, v0.16b, v2.16b
               	shl	v0.4s, v0.4s, #0x3
               	add	v0.4s, v30.4s, v0.4s
               	eor	v30.16b, v0.16b, v3.16b
               	shl	v0.4s, v0.4s, #0x3
               	add	v0.4s, v30.4s, v0.4s
               	eor	v30.16b, v0.16b, v4.16b
               	shl	v0.4s, v0.4s, #0x3
               	add	v0.4s, v30.4s, v0.4s
               	eor	v30.16b, v0.16b, v5.16b
               	shl	v0.4s, v0.4s, #0x3
               	add	v0.4s, v30.4s, v0.4s
               	eor	v30.16b, v0.16b, v6.16b
               	shl	v0.4s, v0.4s, #0x3
               	add	v0.4s, v30.4s, v0.4s
               	eor	v30.16b, v0.16b, v7.16b
               	shl	v0.4s, v0.4s, #0x3
               	add	v0.4s, v30.4s, v0.4s
               	eor	v30.16b, v0.16b, v19.16b
               	shl	v0.4s, v0.4s, #0x3
               	add	v0.4s, v30.4s, v0.4s
               	eor	v30.16b, v0.16b, v20.16b
               	shl	v0.4s, v0.4s, #0x3
               	add	v0.4s, v30.4s, v0.4s
               	eor	v30.16b, v0.16b, v21.16b
               	shl	v0.4s, v0.4s, #0x3
               	add	v0.4s, v30.4s, v0.4s
               	eor	v30.16b, v0.16b, v22.16b
               	shl	v0.4s, v0.4s, #0x3
               	add	v0.4s, v30.4s, v0.4s
               	eor	v30.16b, v0.16b, v23.16b
               	shl	v0.4s, v0.4s, #0x3
               	add	v0.4s, v30.4s, v0.4s
               	eor	v30.16b, v0.16b, v24.16b
               	shl	v0.4s, v0.4s, #0x3
               	add	v0.4s, v30.4s, v0.4s
               	eor	v30.16b, v0.16b, v25.16b
               	shl	v0.4s, v0.4s, #0x3
               	add	v0.4s, v30.4s, v0.4s
               	eor	v30.16b, v0.16b, v26.16b
               	shl	v0.4s, v0.4s, #0x3
               	add	v0.4s, v30.4s, v0.4s
               	eor	v30.16b, v0.16b, v27.16b
               	shl	v0.4s, v0.4s, #0x3
               	add	v0.4s, v30.4s, v0.4s
               	eor	v30.16b, v0.16b, v28.16b
               	shl	v0.4s, v0.4s, #0x3
               	add	v0.4s, v30.4s, v0.4s
               	eor	v30.16b, v0.16b, v29.16b
               	shl	v0.4s, v0.4s, #0x3
               	add	v0.4s, v30.4s, v0.4s
               	add	x1, x1, #0x1
               	cmp	w1, w0
               	b.lt	<addr>
               	ret

<many_lanes>:
               	mov	x7, #0x0                // =0
               	mov	x3, #0x7                // =7
               	cmp	w7, w0
               	b.ge	<addr>
               	mov	x1, #0x1                // =1
               	add	x2, x1, #0x1
               	add	x4, x1, x1, lsl #1
               	mul	x5, x1, x3
               	mov	w6, v0.s[0]
               	eor	x1, x6, x1
               	mov	w6, v0.s[0]
               	add	x1, x1, x6, lsl #3
               	mov	v1.16b, v0.16b
               	mov	v1.s[0], w1
               	mov	w1, v0.s[1]
               	eor	x1, x1, x2
               	mov	w6, v0.s[1]
               	add	x1, x1, x6, lsl #3
               	mov	v1.s[1], w1
               	mov	w1, v0.s[2]
               	eor	x1, x1, x4
               	mov	w4, v0.s[2]
               	add	x1, x1, x4, lsl #3
               	mov	v1.s[2], w1
               	mov	w1, v0.s[3]
               	eor	x1, x1, x5
               	mov	w4, v0.s[3]
               	add	x1, x1, x4, lsl #3
               	mov	v0.16b, v1.16b
               	mov	v0.s[3], w1
               	mov	x1, x2
               	cmp	w1, #0x12
               	b.ls	<addr>
               	add	x7, x7, #0x1
               	cmp	w7, w0
               	b.lt	<addr>
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x60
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
               	ldr	d3, [x0, #0x280]
               	bl	<addr>
               	cbz	w0, <addr>
               	add	sp, sp, #0x60
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, sp
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	add	x0, sp, #0x30
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	bl	<addr>
               	cbz	w0, <addr>
               	add	sp, sp, #0x60
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	q0, [x0]
               	bl	<addr>
               	cbz	w0, <addr>
               	add	sp, sp, #0x60
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	q1, [x0]
               	str	q1, [sp, #0x50]
               	mov	v0.16b, v1.16b
               	mov	x0, #0x5                // =5
               	bl	<addr>
               	ldr	q1, [sp, #0x50]
               	str	q0, [sp, #0x20]
               	mov	v0.16b, v1.16b
               	mov	x0, #0x5                // =5
               	bl	<addr>
               	str	q0, [sp]
               	ldrb	w0, [sp, #0x20]
               	umov	w1, v0.b[0]
               	cmp	w0, w1
               	b.eq	<addr>
               	mov	x0, #0x29               // =41
               	add	sp, sp, #0x60
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w0, [sp, #0x21]
               	umov	w1, v0.b[1]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x22]
               	umov	w1, v0.b[2]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x23]
               	umov	w1, v0.b[3]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x24]
               	umov	w1, v0.b[4]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x25]
               	ldrb	w1, [sp, #0x5]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x26]
               	ldrb	w1, [sp, #0x6]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x27]
               	ldrb	w1, [sp, #0x7]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x28]
               	ldrb	w1, [sp, #0x8]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x29]
               	ldrb	w1, [sp, #0x9]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2a]
               	ldrb	w1, [sp, #0xa]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2b]
               	ldrb	w1, [sp, #0xb]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2c]
               	ldrb	w1, [sp, #0xc]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2d]
               	ldrb	w1, [sp, #0xd]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2e]
               	ldrb	w1, [sp, #0xe]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x2f]
               	ldrb	w1, [sp, #0xf]
               	cmp	w0, w1
               	b.ne	<addr>
               	mov	x0, #0x2a               // =42
               	add	sp, sp, #0x60
               	ldp	x29, x30, [sp], #0x10
               	ret
