
vector_shufflevector_takes_the_indexed_lanes.aarch64:	file format elf64-littleaarch64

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
               	sub	sp, sp, #0x30
               	str	x8, [sp, #0x28]
               	mov	x0, sp
               	mov	w1, v0.s[0]
               	str	w1, [sp]
               	mov	w1, v0.s[1]
               	str	w1, [sp, #0x4]
               	mov	w1, v0.s[2]
               	str	w1, [sp, #0x8]
               	mov	w1, v0.s[3]
               	str	w1, [sp, #0xc]
               	mov	w1, v1.s[0]
               	str	w1, [sp, #0x10]
               	mov	w1, v1.s[1]
               	str	w1, [sp, #0x14]
               	mov	w1, v1.s[2]
               	str	w1, [sp, #0x18]
               	mov	w1, v1.s[3]
               	str	w1, [sp, #0x1c]
               	mov	x16, x0
               	ldr	x17, [sp, #0x28]
               	ldp	x0, x1, [x16]
               	stp	x0, x1, [x17]
               	ldp	x0, x1, [x16, #0x10]
               	stp	x0, x1, [x17, #0x10]
               	mov	x0, x17
               	add	sp, sp, #0x30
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
               	stp	x20, x21, [sp, #-0xc0]!
               	stp	x22, x23, [sp, #0x10]
               	stp	x24, x25, [sp, #0x20]
               	stp	x26, x27, [sp, #0x30]
               	str	x28, [sp, #0x40]
               	stp	x29, x30, [sp, #0xb0]
               	add	x29, sp, #0xb0
               	mov	x0, #0x100              // =256
               	mov	x1, #0x6564             // =25956
               	strh	w0, [sp, #0x50]
               	strh	w1, [sp, #0x60]
               	mov	x0, #0x302              // =770
               	mov	x1, #0x6766             // =26470
               	strh	w0, [sp, #0x52]
               	strh	w1, [sp, #0x62]
               	mov	x0, #0x504              // =1284
               	mov	x1, #0x6968             // =26984
               	strh	w0, [sp, #0x54]
               	strh	w1, [sp, #0x64]
               	mov	x0, #0x706              // =1798
               	mov	x1, #0x6b6a             // =27498
               	strh	w0, [sp, #0x56]
               	strh	w1, [sp, #0x66]
               	mov	x0, #0x908              // =2312
               	mov	x1, #0x6d6c             // =28012
               	strh	w0, [sp, #0x58]
               	strh	w1, [sp, #0x68]
               	mov	x0, #0xb0a              // =2826
               	add	x7, sp, #0x60
               	mov	x1, #0x6f6e             // =28526
               	add	x2, sp, #0x50
               	strh	w0, [sp, #0x5a]
               	strh	w1, [sp, #0x6a]
               	mov	x0, #0xd0c              // =3340
               	mov	x1, #0x7170             // =29040
               	strh	w0, [sp, #0x5c]
               	strh	w1, [sp, #0x6c]
               	mov	x0, #0xf0e              // =3854
               	mov	x1, #0x7372             // =29554
               	strh	w0, [sp, #0x5e]
               	strh	w1, [sp, #0x6e]
               	ldr	q0, [x2]
               	ldr	q1, [x7]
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
               	add	x7, sp, #0x80
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x7]
               	add	x0, sp, #0x50
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	q0, [x7]
               	bl	<addr>
               	mov	v1.16b, v0.16b
               	add	x7, sp, #0x80
               	add	x0, sp, #0x50
               	str	q1, [sp, #0x90]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	add	x8, sp, #0x60
               	bl	<addr>
               	ldr	q1, [sp, #0x90]
               	ldr	w21, [sp, #0x60]
               	ldr	w22, [sp, #0x64]
               	ldr	w23, [sp, #0x68]
               	ldr	w24, [sp, #0x6c]
               	ldr	w25, [sp, #0x70]
               	ldr	w26, [sp, #0x74]
               	ldr	w27, [sp, #0x78]
               	ldr	w28, [sp, #0x7c]
               	add	x7, sp, #0x80
               	add	x0, sp, #0x50
               	str	q1, [sp, #0x90]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	ldr	q1, [sp, #0x90]
               	mov	x0, #0x1f               // =31
               	smov	x1, v1.s[0]
               	madd	x0, x20, x0, x1
               	mov	x1, #0x1f               // =31
               	smov	x2, v1.s[1]
               	madd	x0, x0, x1, x2
               	mov	x1, #0x1f               // =31
               	smov	x2, v1.s[2]
               	madd	x0, x0, x1, x2
               	mov	x1, #0x1f               // =31
               	smov	x2, v1.s[3]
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
               	add	x0, sp, #0xa8
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldr	w16, [x1]
               	str	w16, [x0]
               	fmov	s0, #1.50000000
               	add	x7, sp, #0x50
               	str	s0, [sp, #0x50]
               	ldr	s0, [sp, #0xa8]
               	str	s0, [sp, #0x54]
               	fmov	s1, #3.50000000
               	str	s1, [sp, #0x58]
               	fmov	s1, #4.50000000
               	str	s1, [sp, #0x5c]
               	add	x0, sp, #0x60
               	str	s0, [sp, #0x60]
               	fmov	s0, #-2.00000000
               	str	s0, [sp, #0x64]
               	str	wzr, [sp, #0x68]
               	fmov	s0, #9.00000000
               	str	s0, [sp, #0x6c]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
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
               	ldp	x29, x30, [sp, #0xb0]
               	ldr	x28, [sp, #0x40]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0xc0
               	ret
