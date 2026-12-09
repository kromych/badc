
loop_idiom_version.aarch64:	file format elf64-littleaarch64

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

<blocked3>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x20
               	cmp	w2, #0x2
               	b.ls	<addr>
               	sub	x4, x0, x1
               	mov	w3, w2
               	mov	x17, #0xaaab            // =43691
               	movk	x17, #0xaaaa, lsl #16
               	mul	x3, x3, x17
               	lsr	x3, x3, #33
               	add	x3, x3, x3, lsl #1
               	cmp	x4, x3
               	b.lo	<addr>
               	str	x0, [sp, #0x18]
               	str	x1, [sp, #0x10]
               	str	x2, [sp, #0x8]
               	mov	x2, x3
               	bl	<addr>
               	mov	x3, x0
               	ldr	x0, [sp, #0x18]
               	ldr	x1, [sp, #0x10]
               	ldr	x2, [sp, #0x8]
               	mov	w3, w2
               	mov	x17, #0xaaab            // =43691
               	movk	x17, #0xaaaa, lsl #16
               	mul	x2, x3, x17
               	lsr	x2, x2, #33
               	add	x2, x2, x2, lsl #1
               	add	x0, x0, x2
               	add	x1, x1, x2
               	sub	x2, x3, x2
               	cbz	w2, <addr>
               	add	x0, x0, #0x1
               	ldrb	w3, [x1], #0x1
               	sturb	w3, [x0, #-0x1]
               	sub	x2, x2, #0x1
               	cbnz	w2, <addr>
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w3, [x1]
               	strb	w3, [x0]
               	ldrb	w3, [x1, #0x1]
               	strb	w3, [x0, #0x1]
               	ldrb	w3, [x1, #0x2]
               	strb	w3, [x0, #0x2]
               	add	x0, x0, #0x3
               	add	x1, x1, #0x3
               	sub	x2, x2, #0x3
               	cmp	w2, #0x2
               	b.hi	<addr>
               	b	<addr>

<main>:
               	stp	x20, x21, [sp, #-0xc0]!
               	stp	x22, x23, [sp, #0x10]
               	stp	x24, x25, [sp, #0x20]
               	stp	x26, x27, [sp, #0x30]
               	str	x28, [sp, #0x40]
               	stp	x29, x30, [sp, #0xb0]
               	add	x29, sp, #0xb0
               	mov	x16, #0x0               // =0
               	str	x16, [sp, #0x78]
               	movi	v3.16b, #0x10
               	movi	v4.16b, #0x1
               	str	q3, [sp, #0x60]
               	str	q4, [sp, #0x50]
               	ldr	x1, [sp, #0x78]
               	cmp	w1, #0x8
               	b.ge	<addr>
               	mov	x16, #0x0               // =0
               	str	x16, [sp, #0x70]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x25, x0, x1
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x27, x0, x1
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x24, x0, x1
               	ldr	x1, [sp, #0x70]
               	cmp	w1, #0x8
               	b.ge	<addr>
               	mov	x20, #0x0               // =0
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x28, x0, x1
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x23, x0, x1
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x26, x0, x1
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x22, x0, x1
               	mov	x2, #0x40               // =64
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	mov	x1, #0x0                // =0
               	movi	v0.2d, #0000000000000000
               	mov	x0, #0x1                // =1
               	mov	v0.b[1], w0
               	mov	x0, #0x2                // =2
               	mov	v0.b[2], w0
               	mov	x0, #0x3                // =3
               	mov	v0.b[3], w0
               	mov	x0, #0x4                // =4
               	mov	v0.b[4], w0
               	mov	x0, #0x5                // =5
               	mov	v0.b[5], w0
               	mov	x0, #0x6                // =6
               	mov	v0.b[6], w0
               	mov	x0, #0x7                // =7
               	mov	v0.b[7], w0
               	mov	x0, #0x8                // =8
               	mov	v0.b[8], w0
               	mov	x0, #0x9                // =9
               	mov	v0.b[9], w0
               	mov	x0, #0xa                // =10
               	mov	v0.b[10], w0
               	mov	x0, #0xb                // =11
               	mov	v0.b[11], w0
               	mov	x0, #0xc                // =12
               	mov	v0.b[12], w0
               	mov	x0, #0xd                // =13
               	mov	v0.b[13], w0
               	mov	x0, #0xe                // =14
               	mov	v0.b[14], w0
               	mov	x0, #0xf                // =15
               	mov	v1.16b, v0.16b
               	mov	v1.b[15], w0
               	add	v0.16b, v1.16b, v4.16b
               	add	x0, x4, x1
               	str	q0, [x0]
               	add	x0, x3, x1
               	str	q0, [x0]
               	add	v1.16b, v1.16b, v3.16b
               	add	x1, x1, #0x10
               	cmp	x1, x2
               	b.ne	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	x17, [sp, #0x78]
               	add	x0, x0, x17
               	mov	x1, x28
               	mov	x2, x20
               	bl	<addr>
               	ldr	q3, [sp, #0x60]
               	ldr	q4, [sp, #0x50]
               	str	wzr, [sp, #0xa0]
               	b	<addr>
               	ldrsw	x1, [sp, #0xa0]
               	ldrsw	x0, [sp, #0xa0]
               	ldrb	w0, [x23, x0]
               	strb	w0, [x25, x1]
               	ldrsw	x0, [sp, #0xa0]
               	add	x0, x0, #0x1
               	str	w0, [sp, #0xa0]
               	ldrsw	x0, [sp, #0xa0]
               	cmp	w0, w20
               	b.lt	<addr>
               	adrp	x21, <page>
               	add	x21, x21, <lo12>
               	mov	x0, x21
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x40               // =64
               	bl	<addr>
               	sxtw	x0, w0
               	ldr	q3, [sp, #0x60]
               	ldr	q4, [sp, #0x50]
               	cbnz	x0, <addr>
               	mov	x2, #0x40               // =64
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	mov	x1, #0x0                // =0
               	movi	v0.2d, #0000000000000000
               	mov	x0, #0x1                // =1
               	mov	v0.b[1], w0
               	mov	x0, #0x2                // =2
               	mov	v0.b[2], w0
               	mov	x0, #0x3                // =3
               	mov	v0.b[3], w0
               	mov	x0, #0x4                // =4
               	mov	v0.b[4], w0
               	mov	x0, #0x5                // =5
               	mov	v0.b[5], w0
               	mov	x0, #0x6                // =6
               	mov	v0.b[6], w0
               	mov	x0, #0x7                // =7
               	mov	v0.b[7], w0
               	mov	x0, #0x8                // =8
               	mov	v0.b[8], w0
               	mov	x0, #0x9                // =9
               	mov	v0.b[9], w0
               	mov	x0, #0xa                // =10
               	mov	v0.b[10], w0
               	mov	x0, #0xb                // =11
               	mov	v0.b[11], w0
               	mov	x0, #0xc                // =12
               	mov	v0.b[12], w0
               	mov	x0, #0xd                // =13
               	mov	v0.b[13], w0
               	mov	x0, #0xe                // =14
               	mov	v0.b[14], w0
               	mov	x0, #0xf                // =15
               	mov	v1.16b, v0.16b
               	mov	v1.b[15], w0
               	add	v0.16b, v1.16b, v4.16b
               	add	x0, x21, x1
               	str	q0, [x0]
               	add	x0, x3, x1
               	str	q0, [x0]
               	add	v1.16b, v1.16b, v3.16b
               	add	x1, x1, #0x10
               	cmp	x1, x2
               	b.ne	<addr>
               	cmp	w20, #0x0
               	b.ls	<addr>
               	sub	x0, x27, x26
               	cmp	x0, x20
               	b.lo	<addr>
               	mov	x0, x27
               	mov	x2, x20
               	mov	x1, x26
               	bl	<addr>
               	ldr	q3, [sp, #0x60]
               	ldr	q4, [sp, #0x50]
               	str	wzr, [sp, #0xa8]
               	b	<addr>
               	ldrsw	x1, [sp, #0xa8]
               	ldrsw	x0, [sp, #0xa8]
               	ldrb	w0, [x22, x0]
               	strb	w0, [x24, x1]
               	ldrsw	x0, [sp, #0xa8]
               	add	x0, x0, #0x1
               	str	w0, [sp, #0xa8]
               	ldrsw	x0, [sp, #0xa8]
               	cmp	w0, w20
               	b.lt	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x40               // =64
               	bl	<addr>
               	sxtw	x0, w0
               	ldr	q3, [sp, #0x60]
               	ldr	q4, [sp, #0x50]
               	cbz	x0, <addr>
               	b	<addr>
               	mov	x3, x27
               	mov	x1, x20
               	mov	x2, x26
               	cmp	w1, #0x0
               	b.ls	<addr>
               	ldrb	w0, [x2]
               	strb	w0, [x3]
               	add	x3, x3, #0x1
               	add	x2, x2, #0x1
               	sub	x1, x1, #0x1
               	cmp	w1, #0x0
               	b.hi	<addr>
               	b	<addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0x14
               	b.ls	<addr>
               	ldr	x16, [sp, #0x70]
               	add	x16, x16, #0x1
               	str	x16, [sp, #0x70]
               	ldr	x1, [sp, #0x70]
               	cmp	w1, #0x8
               	b.lt	<addr>
               	ldr	x16, [sp, #0x78]
               	add	x16, x16, #0x1
               	str	x16, [sp, #0x78]
               	ldr	x1, [sp, #0x78]
               	cmp	w1, #0x8
               	b.lt	<addr>
               	mov	x27, #0x0               // =0
               	movi	v4.16b, #0x10
               	movi	v3.16b, #0x1
               	str	q4, [sp, #0x60]
               	str	q3, [sp, #0x50]
               	mov	x25, #0x0               // =0
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x24, x0, x27
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x22, x0, x27
               	mov	x20, #0x0               // =0
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x23, x0, x25
               	sub	x26, x24, x23
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x21, x0, x25
               	mov	x2, #0x40               // =64
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	mov	x1, #0x0                // =0
               	movi	v0.2d, #0000000000000000
               	mov	x0, #0x1                // =1
               	mov	v0.b[1], w0
               	mov	x0, #0x2                // =2
               	mov	v0.b[2], w0
               	mov	x0, #0x3                // =3
               	mov	v0.b[3], w0
               	mov	x0, #0x4                // =4
               	mov	v0.b[4], w0
               	mov	x0, #0x5                // =5
               	mov	v0.b[5], w0
               	mov	x0, #0x6                // =6
               	mov	v0.b[6], w0
               	mov	x0, #0x7                // =7
               	mov	v0.b[7], w0
               	mov	x0, #0x8                // =8
               	mov	v0.b[8], w0
               	mov	x0, #0x9                // =9
               	mov	v0.b[9], w0
               	mov	x0, #0xa                // =10
               	mov	v0.b[10], w0
               	mov	x0, #0xb                // =11
               	mov	v0.b[11], w0
               	mov	x0, #0xc                // =12
               	mov	v0.b[12], w0
               	mov	x0, #0xd                // =13
               	mov	v0.b[13], w0
               	mov	x0, #0xe                // =14
               	mov	v0.b[14], w0
               	mov	x0, #0xf                // =15
               	mov	v1.16b, v0.16b
               	mov	v1.b[15], w0
               	add	v0.16b, v1.16b, v3.16b
               	add	x0, x4, x1
               	str	q0, [x0]
               	add	x0, x3, x1
               	str	q0, [x0]
               	add	v1.16b, v1.16b, v4.16b
               	add	x1, x1, #0x10
               	cmp	x1, x2
               	b.ne	<addr>
               	mov	x0, #0x0                // =0
               	cmp	w20, #0x0
               	b.le	<addr>
               	cmp	x26, x20
               	b.lo	<addr>
               	mov	x0, x24
               	mov	x2, x20
               	mov	x1, x23
               	bl	<addr>
               	ldr	q4, [sp, #0x60]
               	ldr	q3, [sp, #0x50]
               	str	wzr, [sp, #0x88]
               	b	<addr>
               	ldrsw	x1, [sp, #0x88]
               	ldrsw	x0, [sp, #0x88]
               	ldrb	w0, [x21, x0]
               	strb	w0, [x22, x1]
               	ldrsw	x0, [sp, #0x88]
               	add	x0, x0, #0x1
               	str	w0, [sp, #0x88]
               	ldrsw	x0, [sp, #0x88]
               	cmp	w0, w20
               	b.lt	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x40               // =64
               	bl	<addr>
               	sxtw	x0, w0
               	ldr	q4, [sp, #0x60]
               	ldr	q3, [sp, #0x50]
               	cbz	x0, <addr>
               	b	<addr>
               	ldrb	w1, [x23, x0]
               	strb	w1, [x24, x0]
               	add	x0, x0, #0x1
               	cmp	w0, w20
               	b.lt	<addr>
               	b	<addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0x14
               	b.le	<addr>
               	add	x25, x25, #0x1
               	cmp	w25, #0x8
               	b.lt	<addr>
               	add	x27, x27, #0x1
               	cmp	w27, #0x8
               	b.lt	<addr>
               	mov	x2, #0x40               // =64
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x1, #0x0                // =0
               	movi	v0.2d, #0000000000000000
               	mov	x0, #0x1                // =1
               	mov	v0.b[1], w0
               	mov	x0, #0x2                // =2
               	mov	v0.b[2], w0
               	mov	x0, #0x3                // =3
               	mov	v0.b[3], w0
               	mov	x0, #0x4                // =4
               	mov	v0.b[4], w0
               	mov	x0, #0x5                // =5
               	mov	v0.b[5], w0
               	mov	x0, #0x6                // =6
               	mov	v0.b[6], w0
               	mov	x0, #0x7                // =7
               	mov	v0.b[7], w0
               	mov	x0, #0x8                // =8
               	mov	v0.b[8], w0
               	mov	x0, #0x9                // =9
               	mov	v0.b[9], w0
               	mov	x0, #0xa                // =10
               	mov	v0.b[10], w0
               	mov	x0, #0xb                // =11
               	mov	v0.b[11], w0
               	mov	x0, #0xc                // =12
               	mov	v0.b[12], w0
               	mov	x0, #0xd                // =13
               	mov	v0.b[13], w0
               	mov	x0, #0xe                // =14
               	mov	v0.b[14], w0
               	mov	x0, #0xf                // =15
               	mov	v1.16b, v0.16b
               	mov	v1.b[15], w0
               	movi	v4.16b, #0x10
               	movi	v3.16b, #0x1
               	add	v0.16b, v1.16b, v3.16b
               	add	x0, x3, x1
               	str	q0, [x0]
               	add	x0, x4, x1
               	str	q0, [x0]
               	add	v1.16b, v1.16b, v4.16b
               	add	x1, x1, #0x10
               	cmp	x1, x2
               	b.ne	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x40               // =64
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x4                // =4
               	ldp	x29, x30, [sp, #0xb0]
               	ldr	x28, [sp, #0x40]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0xc0
               	ret
               	mov	x27, #0x0               // =0
               	movi	v3.16b, #0x10
               	movi	v4.16b, #0x1
               	str	q3, [sp, #0x60]
               	str	q4, [sp, #0x50]
               	mov	x20, #0x0               // =0
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x26, x0, x27
               	sub	x28, x0, x26
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x24, x0, x27
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x25, x0, x27
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x23, x0, x27
               	mov	x2, #0x40               // =64
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	mov	x1, #0x0                // =0
               	movi	v0.2d, #0000000000000000
               	mov	x0, #0x1                // =1
               	mov	v0.b[1], w0
               	mov	x0, #0x2                // =2
               	mov	v0.b[2], w0
               	mov	x0, #0x3                // =3
               	mov	v0.b[3], w0
               	mov	x0, #0x4                // =4
               	mov	v0.b[4], w0
               	mov	x0, #0x5                // =5
               	mov	v0.b[5], w0
               	mov	x0, #0x6                // =6
               	mov	v0.b[6], w0
               	mov	x0, #0x7                // =7
               	mov	v0.b[7], w0
               	mov	x0, #0x8                // =8
               	mov	v0.b[8], w0
               	mov	x0, #0x9                // =9
               	mov	v0.b[9], w0
               	mov	x0, #0xa                // =10
               	mov	v0.b[10], w0
               	mov	x0, #0xb                // =11
               	mov	v0.b[11], w0
               	mov	x0, #0xc                // =12
               	mov	v0.b[12], w0
               	mov	x0, #0xd                // =13
               	mov	v0.b[13], w0
               	mov	x0, #0xe                // =14
               	mov	v0.b[14], w0
               	mov	x0, #0xf                // =15
               	mov	v1.16b, v0.16b
               	mov	v1.b[15], w0
               	add	v0.16b, v1.16b, v4.16b
               	add	x0, x4, x1
               	str	q0, [x0]
               	add	x0, x3, x1
               	str	q0, [x0]
               	add	v1.16b, v1.16b, v3.16b
               	add	x1, x1, #0x10
               	cmp	x1, x2
               	b.ne	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	mov	x0, #0x0                // =0
               	cmp	w20, #0x0
               	b.le	<addr>
               	cmp	x28, x20
               	b.lo	<addr>
               	mov	x0, x2
               	mov	x2, x20
               	mov	x1, x26
               	bl	<addr>
               	ldr	q3, [sp, #0x60]
               	ldr	q4, [sp, #0x50]
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	str	wzr, [sp, #0x90]
               	b	<addr>
               	ldrsw	x1, [sp, #0x90]
               	ldrsw	x0, [sp, #0x90]
               	ldrb	w0, [x24, x0]
               	strb	w0, [x2, x1]
               	ldrsw	x0, [sp, #0x90]
               	add	x0, x0, #0x1
               	str	w0, [sp, #0x90]
               	ldrsw	x0, [sp, #0x90]
               	cmp	w0, w20
               	b.lt	<addr>
               	adrp	x22, <page>
               	add	x22, x22, <lo12>
               	adrp	x21, <page>
               	add	x21, x21, <lo12>
               	mov	x0, x22
               	mov	x1, x21
               	mov	x2, #0x40               // =64
               	bl	<addr>
               	sxtw	x0, w0
               	ldr	q3, [sp, #0x60]
               	ldr	q4, [sp, #0x50]
               	cbnz	x0, <addr>
               	mov	x2, #0x40               // =64
               	mov	x1, #0x0                // =0
               	movi	v0.2d, #0000000000000000
               	mov	x0, #0x1                // =1
               	mov	v0.b[1], w0
               	mov	x0, #0x2                // =2
               	mov	v0.b[2], w0
               	mov	x0, #0x3                // =3
               	mov	v0.b[3], w0
               	mov	x0, #0x4                // =4
               	mov	v0.b[4], w0
               	mov	x0, #0x5                // =5
               	mov	v0.b[5], w0
               	mov	x0, #0x6                // =6
               	mov	v0.b[6], w0
               	mov	x0, #0x7                // =7
               	mov	v0.b[7], w0
               	mov	x0, #0x8                // =8
               	mov	v0.b[8], w0
               	mov	x0, #0x9                // =9
               	mov	v0.b[9], w0
               	mov	x0, #0xa                // =10
               	mov	v0.b[10], w0
               	mov	x0, #0xb                // =11
               	mov	v0.b[11], w0
               	mov	x0, #0xc                // =12
               	mov	v0.b[12], w0
               	mov	x0, #0xd                // =13
               	mov	v0.b[13], w0
               	mov	x0, #0xe                // =14
               	mov	v0.b[14], w0
               	mov	x0, #0xf                // =15
               	mov	v1.16b, v0.16b
               	mov	v1.b[15], w0
               	add	v0.16b, v1.16b, v4.16b
               	add	x0, x22, x1
               	str	q0, [x0]
               	add	x0, x21, x1
               	str	q0, [x0]
               	add	v1.16b, v1.16b, v3.16b
               	add	x1, x1, #0x10
               	cmp	x1, x2
               	b.ne	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	mov	x0, #0x0                // =0
               	cmp	w20, #0x0
               	b.le	<addr>
               	sub	x1, x25, x2
               	cmp	x1, x20
               	b.lo	<addr>
               	mov	x0, x25
               	mov	x1, x2
               	mov	x2, x20
               	bl	<addr>
               	ldr	q3, [sp, #0x60]
               	ldr	q4, [sp, #0x50]
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	str	wzr, [sp, #0x98]
               	b	<addr>
               	ldrsw	x1, [sp, #0x98]
               	ldrsw	x0, [sp, #0x98]
               	ldrb	w0, [x2, x0]
               	strb	w0, [x23, x1]
               	ldrsw	x0, [sp, #0x98]
               	add	x0, x0, #0x1
               	str	w0, [sp, #0x98]
               	ldrsw	x0, [sp, #0x98]
               	cmp	w0, w20
               	b.lt	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x40               // =64
               	bl	<addr>
               	sxtw	x0, w0
               	ldr	q3, [sp, #0x60]
               	ldr	q4, [sp, #0x50]
               	cbz	x0, <addr>
               	b	<addr>
               	ldrb	w1, [x2, x0]
               	strb	w1, [x25, x0]
               	add	x0, x0, #0x1
               	cmp	w0, w20
               	b.lt	<addr>
               	b	<addr>
               	ldrb	w1, [x26, x0]
               	strb	w1, [x2, x0]
               	add	x0, x0, #0x1
               	cmp	w0, w20
               	b.lt	<addr>
               	b	<addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0x14
               	b.le	<addr>
               	add	x27, x27, #0x1
               	cmp	w27, #0x8
               	b.lt	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	add	x5, x2, #0x20
               	mov	x3, #0x40               // =64
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x1, #0x0                // =0
               	movi	v0.2d, #0000000000000000
               	mov	x0, #0x1                // =1
               	mov	v0.b[1], w0
               	mov	x0, #0x2                // =2
               	mov	v0.b[2], w0
               	mov	x0, #0x3                // =3
               	mov	v0.b[3], w0
               	mov	x0, #0x4                // =4
               	mov	v0.b[4], w0
               	mov	x0, #0x5                // =5
               	mov	v0.b[5], w0
               	mov	x0, #0x6                // =6
               	mov	v0.b[6], w0
               	mov	x0, #0x7                // =7
               	mov	v0.b[7], w0
               	mov	x0, #0x8                // =8
               	mov	v0.b[8], w0
               	mov	x0, #0x9                // =9
               	mov	v0.b[9], w0
               	mov	x0, #0xa                // =10
               	mov	v0.b[10], w0
               	mov	x0, #0xb                // =11
               	mov	v0.b[11], w0
               	mov	x0, #0xc                // =12
               	mov	v0.b[12], w0
               	mov	x0, #0xd                // =13
               	mov	v0.b[13], w0
               	mov	x0, #0xe                // =14
               	mov	v0.b[14], w0
               	mov	x0, #0xf                // =15
               	mov	v1.16b, v0.16b
               	mov	v1.b[15], w0
               	movi	v4.16b, #0x10
               	movi	v3.16b, #0x1
               	add	v0.16b, v1.16b, v3.16b
               	add	x0, x2, x1
               	str	q0, [x0]
               	add	x0, x4, x1
               	str	q0, [x0]
               	add	v1.16b, v1.16b, v4.16b
               	add	x1, x1, #0x10
               	cmp	x1, x3
               	b.ne	<addr>
               	mov	x0, x2
               	mov	x1, x5
               	mov	x2, #0x9                // =9
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x1, x0, #0x9
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x0, x0, #0x20
               	add	x2, x0, #0x9
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x0, x0, #0x9
               	cmp	x1, x0
               	b.ne	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x1, x0, #0x29
               	cmp	x2, x1
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	ldp	x29, x30, [sp, #0xb0]
               	ldr	x28, [sp, #0x40]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0xc0
               	ret
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	add	x1, x1, #0x20
               	mov	x2, #0x9                // =9
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldrb	w1, [x0, #0x9]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldrb	w0, [x0, #0x9]
               	cmp	w1, w0
               	b.eq	<addr>
               	mov	x0, #0x6                // =6
               	ldp	x29, x30, [sp, #0xb0]
               	ldr	x28, [sp, #0x40]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0xc0
               	ret
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	mov	x0, #0x304              // =772
               	movk	x0, #0x102, lsl #16
               	str	w0, [x2]
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	str	w0, [x3]
               	mov	x0, #0x608              // =1544
               	movk	x0, #0x204, lsl #16
               	str	w0, [x2, #0x4]
               	str	w0, [x3, #0x4]
               	mov	x0, #0x90c              // =2316
               	movk	x0, #0x306, lsl #16
               	str	w0, [x2, #0x8]
               	str	w0, [x3, #0x8]
               	mov	x0, #0xc10              // =3088
               	movk	x0, #0x408, lsl #16
               	str	w0, [x2, #0xc]
               	str	w0, [x3, #0xc]
               	mov	x0, #0xf14              // =3860
               	movk	x0, #0x50a, lsl #16
               	str	w0, [x2, #0x10]
               	str	w0, [x3, #0x10]
               	mov	x0, #0x1218             // =4632
               	movk	x0, #0x60c, lsl #16
               	str	w0, [x2, #0x14]
               	str	w0, [x3, #0x14]
               	mov	x0, #0x151c             // =5404
               	movk	x0, #0x70e, lsl #16
               	str	w0, [x2, #0x18]
               	str	w0, [x3, #0x18]
               	mov	x0, #0x1820             // =6176
               	movk	x0, #0x810, lsl #16
               	str	w0, [x2, #0x1c]
               	str	w0, [x3, #0x1c]
               	mov	x0, #0x1b24             // =6948
               	movk	x0, #0x912, lsl #16
               	str	w0, [x2, #0x20]
               	str	w0, [x3, #0x20]
               	mov	x0, #0x1e28             // =7720
               	movk	x0, #0xa14, lsl #16
               	str	w0, [x2, #0x24]
               	str	w0, [x3, #0x24]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x212c             // =8492
               	movk	x1, #0xb16, lsl #16
               	str	w1, [x0, #0x28]
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	str	w1, [x3, #0x28]
               	mov	x1, #0x2430             // =9264
               	movk	x1, #0xc18, lsl #16
               	str	w1, [x0, #0x2c]
               	str	w1, [x3, #0x2c]
               	mov	x1, #0x2734             // =10036
               	movk	x1, #0xd1a, lsl #16
               	str	w1, [x0, #0x30]
               	str	w1, [x3, #0x30]
               	mov	x1, #0x2a38             // =10808
               	movk	x1, #0xe1c, lsl #16
               	str	w1, [x0, #0x34]
               	str	w1, [x3, #0x34]
               	mov	x1, #0x2d3c             // =11580
               	movk	x1, #0xf1e, lsl #16
               	str	w1, [x0, #0x38]
               	str	w1, [x3, #0x38]
               	mov	x1, #0x3040             // =12352
               	movk	x1, #0x1020, lsl #16
               	str	w1, [x0, #0x3c]
               	str	w1, [x3, #0x3c]
               	add	x1, x0, #0x20
               	mov	x2, #0x20               // =32
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x1, x0, #0x20
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x2, #0x20               // =32
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x7                // =7
               	ldp	x29, x30, [sp, #0xb0]
               	ldr	x28, [sp, #0x40]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0xc0
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	mov	x2, #0x40               // =64
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x8                // =8
               	ldp	x29, x30, [sp, #0xb0]
               	ldr	x28, [sp, #0x40]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0xc0
               	ret
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0xb0]
               	ldr	x28, [sp, #0x40]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0xc0
               	ret
               	mov	x0, #0xa                // =10
               	ldp	x29, x30, [sp, #0xb0]
               	ldr	x28, [sp, #0x40]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0xc0
               	ret
               	mov	x0, #0x9                // =9
               	ldp	x29, x30, [sp, #0xb0]
               	ldr	x28, [sp, #0x40]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0xc0
               	ret
               	mov	x0, #0x3                // =3
               	ldp	x29, x30, [sp, #0xb0]
               	ldr	x28, [sp, #0x40]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0xc0
               	ret
               	mov	x0, #0x2                // =2
               	ldp	x29, x30, [sp, #0xb0]
               	ldr	x28, [sp, #0x40]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0xc0
               	ret
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp, #0xb0]
               	ldr	x28, [sp, #0x40]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0xc0
               	ret
