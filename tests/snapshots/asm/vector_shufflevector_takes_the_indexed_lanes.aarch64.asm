
vector_shufflevector_takes_the_indexed_lanes.aarch64:	file format elf64-littleaarch64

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

<zip>:
               	umov	w0, v0.b[0]
               	mov	v2.b[0], w0
               	umov	w0, v1.b[0]
               	mov	v2.b[1], w0
               	umov	w0, v0.b[1]
               	mov	v2.b[2], w0
               	umov	w0, v1.b[1]
               	mov	v2.b[3], w0
               	umov	w0, v0.b[2]
               	mov	v2.b[4], w0
               	umov	w0, v1.b[2]
               	mov	v2.b[5], w0
               	umov	w0, v0.b[3]
               	mov	v2.b[6], w0
               	umov	w0, v1.b[3]
               	mov	v2.b[7], w0
               	umov	w0, v0.b[4]
               	mov	v2.b[8], w0
               	umov	w0, v1.b[4]
               	mov	v2.b[9], w0
               	umov	w0, v0.b[5]
               	mov	v2.b[10], w0
               	umov	w0, v1.b[5]
               	mov	v2.b[11], w0
               	umov	w0, v0.b[6]
               	mov	v2.b[12], w0
               	umov	w0, v1.b[6]
               	mov	v2.b[13], w0
               	umov	w0, v0.b[7]
               	mov	v0.16b, v2.16b
               	mov	v0.b[14], w0
               	umov	w0, v1.b[7]
               	mov	v0.b[15], w0
               	ret

<rev>:
               	mov	w0, v0.s[3]
               	fmov	s1, w0
               	mov	w0, v0.s[2]
               	mov	v1.s[1], w0
               	mov	w0, v0.s[1]
               	mov	v1.s[2], w0
               	mov	w0, v0.s[0]
               	mov	v0.16b, v1.16b
               	mov	v0.s[3], w0
               	ret

<cat>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	x8, [sp, #0x8]
               	ldr	x0, [sp, #0x8]
               	mov	w1, v0.s[0]
               	mov	w2, v0.s[1]
               	mov	w3, v0.s[2]
               	mov	w4, v0.s[3]
               	mov	w5, v1.s[0]
               	mov	w6, v1.s[1]
               	mov	w7, v1.s[2]
               	mov	w8, v1.s[3]
               	stp	w1, w2, [x0]
               	stp	w3, w4, [x0, #0x8]
               	stp	w5, w6, [x0, #0x10]
               	stp	w7, w8, [x0, #0x18]
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<lo>:
               	mov	w0, v1.s[3]
               	fmov	s1, w0
               	mov	w0, v0.s[0]
               	mov	v0.16b, v1.16b
               	mov	v0.s[1], w0
               	ret

<fsh>:
               	mov	w0, v1.s[0]
               	fmov	s2, w0
               	mov	w0, v0.s[2]
               	mov	v0.16b, v2.16b
               	mov	v0.s[2], w0
               	mov	w0, v1.s[1]
               	mov	v0.s[3], w0
               	ret

<main>:
               	stp	x20, x21, [sp, #-0xb0]!
               	stp	x22, x23, [sp, #0x10]
               	stp	x24, x25, [sp, #0x20]
               	stp	x26, x27, [sp, #0x30]
               	str	x28, [sp, #0x40]
               	stp	x29, x30, [sp, #0xa0]
               	add	x29, sp, #0xa0
               	adrp	x16, <page>
               	ldr	q0, [x16, #0x30]
               	adrp	x16, <page>
               	ldr	q1, [x16, #0x40]
               	bl	<addr>
               	umov	w0, v0.b[0]
               	mov	x1, #0x1f               // =31
               	umov	w2, v0.b[1]
               	madd	x0, x0, x1, x2
               	mov	x1, #0x1f               // =31
               	umov	w2, v0.b[2]
               	madd	x0, x0, x1, x2
               	mov	x1, #0x1f               // =31
               	umov	w2, v0.b[3]
               	madd	x0, x0, x1, x2
               	mov	x1, #0x1f               // =31
               	umov	w2, v0.b[4]
               	madd	x0, x0, x1, x2
               	mov	x1, #0x1f               // =31
               	umov	w2, v0.b[5]
               	madd	x0, x0, x1, x2
               	mov	x1, #0x1f               // =31
               	umov	w2, v0.b[6]
               	madd	x0, x0, x1, x2
               	mov	x1, #0x1f               // =31
               	umov	w2, v0.b[7]
               	madd	x0, x0, x1, x2
               	mov	x1, #0x1f               // =31
               	umov	w2, v0.b[8]
               	madd	x0, x0, x1, x2
               	mov	x1, #0x1f               // =31
               	umov	w2, v0.b[9]
               	madd	x0, x0, x1, x2
               	mov	x1, #0x1f               // =31
               	umov	w2, v0.b[10]
               	madd	x0, x0, x1, x2
               	mov	x1, #0x1f               // =31
               	umov	w2, v0.b[11]
               	madd	x0, x0, x1, x2
               	mov	x1, #0x1f               // =31
               	umov	w2, v0.b[12]
               	madd	x0, x0, x1, x2
               	mov	x1, #0x1f               // =31
               	umov	w2, v0.b[13]
               	madd	x0, x0, x1, x2
               	mov	x1, #0x1f               // =31
               	umov	w2, v0.b[14]
               	madd	x0, x0, x1, x2
               	mov	x1, #0x1f               // =31
               	umov	w2, v0.b[15]
               	madd	x20, x0, x1, x2
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	q1, [x0]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	q2, [x0]
               	str	q1, [sp, #0x90]
               	str	q2, [sp, #0x80]
               	mov	v0.16b, v1.16b
               	bl	<addr>
               	ldr	q1, [sp, #0x90]
               	ldr	q2, [sp, #0x80]
               	mov	v3.16b, v0.16b
               	str	q1, [sp, #0x90]
               	str	q2, [sp, #0x80]
               	str	q3, [sp, #0x70]
               	mov	v0.16b, v1.16b
               	mov	v1.16b, v2.16b
               	add	x8, sp, #0x50
               	bl	<addr>
               	ldr	q1, [sp, #0x90]
               	ldr	q2, [sp, #0x80]
               	ldr	q3, [sp, #0x70]
               	ldp	w21, w22, [sp, #0x50]
               	ldp	w23, w24, [sp, #0x58]
               	ldp	w25, w26, [sp, #0x60]
               	ldp	w27, w28, [sp, #0x68]
               	str	q3, [sp, #0x70]
               	mov	v0.16b, v1.16b
               	mov	v1.16b, v2.16b
               	bl	<addr>
               	ldr	q3, [sp, #0x70]
               	mov	x0, #0x1f               // =31
               	smov	x1, v3.s[0]
               	madd	x0, x20, x0, x1
               	mov	x1, #0x1f               // =31
               	smov	x2, v3.s[1]
               	madd	x0, x0, x1, x2
               	mov	x1, #0x1f               // =31
               	smov	x2, v3.s[2]
               	madd	x0, x0, x1, x2
               	mov	x1, #0x1f               // =31
               	smov	x2, v3.s[3]
               	madd	x0, x0, x1, x2
               	mov	x1, #0x1f               // =31
               	madd	x0, x0, x1, x21
               	mov	x1, #0x1f               // =31
               	madd	x0, x0, x1, x22
               	mov	x1, #0x1f               // =31
               	madd	x0, x0, x1, x23
               	mov	x1, #0x1f               // =31
               	madd	x0, x0, x1, x24
               	mov	x1, #0x1f               // =31
               	madd	x0, x0, x1, x25
               	mov	x1, #0x1f               // =31
               	madd	x0, x0, x1, x26
               	mov	x1, #0x1f               // =31
               	madd	x0, x0, x1, x27
               	mov	x1, #0x1f               // =31
               	madd	x0, x0, x1, x28
               	mov	x1, #0x1f               // =31
               	smov	x2, v0.s[0]
               	madd	x0, x0, x1, x2
               	mov	x1, #0x1f               // =31
               	smov	x2, v0.s[1]
               	madd	x20, x0, x1, x2
               	adrp	x0, <page>
               	mov	x16, #0x3fc00000        // =1069547520
               	fmov	d0, x16
               	ldr	s1, [x0, #0x20]
               	mov	v0.s[1], v1.s[0]
               	mov	x0, #0x40600000         // =1080033280
               	fmov	d17, x0
               	mov	v0.s[2], v17.s[0]
               	mov	x0, #0x40900000         // =1083179008
               	fmov	d17, x0
               	mov	v0.s[3], v17.s[0]
               	mov	x1, #0xc0000000         // =3221225472
               	fmov	s1, s1
               	fmov	d17, x1
               	mov	v1.s[1], v17.s[0]
               	mov	x0, #0x41100000         // =1091567616
               	fmov	d17, x0
               	mov	v1.s[3], v17.s[0]
               	bl	<addr>
               	mov	x0, #0x1f               // =31
               	mov	w1, v0.s[0]
               	madd	x0, x20, x0, x1
               	mov	x1, #0x1f               // =31
               	mov	w2, v0.s[2]
               	madd	x0, x0, x1, x2
               	mov	x1, #0x1f               // =31
               	mov	w2, v0.s[3]
               	madd	x0, x0, x1, x2
               	mov	x17, #0xf746            // =63302
               	movk	x17, #0xcd89, lsl #16
               	cmp	w0, w17
               	mov	x17, #0x1               // =1
               	csel	x0, xzr, x17, eq
               	ldp	x29, x30, [sp, #0xa0]
               	ldr	x28, [sp, #0x40]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0xb0
               	ret
