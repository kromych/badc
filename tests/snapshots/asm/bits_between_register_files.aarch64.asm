
bits_between_register_files.aarch64:	file format elf64-littleaarch64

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

<pair>:
               	ldr	d0, [x1]
               	ldr	d1, [x2]
               	add	v2.8b, v0.8b, v1.8b
               	sub	v0.8b, v0.8b, v1.8b
               	str	d2, [x0]
               	str	d0, [x0, #0x8]
               	ret

<flip>:
               	fmov	x0, d0
               	eor	x0, x0, #0x8000000000000000
               	fmov	d0, x0
               	ret

<bits>:
               	fmov	x0, d0
               	ret

<from>:
               	fmov	d0, x0
               	ret

<store_from>:
               	str	x1, [x0]
               	ret

<store_bits>:
               	str	d0, [x0]
               	ret

<cast_bits>:
               	fmov	x0, d0
               	ret

<mix>:
               	mov	x3, #0x3ff0000000000000 // =4607182418800017408
               	mov	x2, #0x0                // =0
               	cmp	w2, w1
               	b.ge	<addr>
               	eor	x3, x3, x2, lsl #40
               	fmov	d0, x3
               	ldr	d1, [x0, x2, lsl #3]
               	fadd	d0, d0, d1
               	fmov	x3, d0
               	add	x2, x2, #0x1
               	cmp	w2, w1
               	b.lt	<addr>
               	fmov	d0, x3
               	ret

<copy_bits>:
               	fmov	x0, d0
               	ret

<copy_from>:
               	fmov	d0, x0
               	ret

<copy_float_bits>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	s0, [sp, #0x8]
               	ldr	w0, [sp, #0x8]
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x1a0
               	str	d8, [sp]
               	stp	x20, x21, [sp, #0x10]
               	str	x22, [sp, #0x20]
               	adrp	x16, <page>
               	ldr	d0, [x16, #0x38]
               	str	d0, [sp, #0xa8]
               	ldr	d8, [sp, #0xa8]
               	add	x20, sp, #0x48
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	x16, [x0]
               	str	x16, [x20]
               	add	x21, sp, #0x50
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	x16, [x0]
               	str	x16, [x21]
               	add	x22, sp, #0x70
               	mov	x0, x22
               	mov	x2, x21
               	mov	x1, x20
               	bl	<addr>
               	mov	x0, #0x0                // =0
               	add	x2, sp, #0x50
               	add	x3, x22, #0x8
               	ldrsb	x4, [x22, x0]
               	ldrsb	x1, [x20, x0]
               	ldrsb	x5, [x21, x0]
               	add	x5, x1, x5
               	sxtb	x5, w5
               	cmp	w4, w5
               	b.ne	<addr>
               	ldrsb	x4, [x3, x0]
               	ldrsb	x5, [x2, x0]
               	sub	x1, x1, x5
               	sxtb	x1, w1
               	cmp	w4, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lt	<addr>
               	fmov	d0, d8
               	bl	<addr>
               	fneg	d1, d8
               	fcmp	d0, d1
               	b.ne	<addr>
               	mov	x16, #-0x8000000000000000 // =-9223372036854775808
               	fmov	d0, x16
               	bl	<addr>
               	fmov	d1, d0
               	movi	d0, #0000000000000000
               	fcmp	d1, d0
               	b.ne	<addr>
               	bl	<addr>
               	str	d0, [sp, #0xb0]
               	add	x0, sp, #0xa0
               	add	x1, sp, #0xb0
               	ldr	x16, [x1]
               	str	x16, [x0]
               	ldr	x0, [sp, #0xa0]
               	mov	x17, #-0x8000000000000000 // =-9223372036854775808
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	ldr	x22, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp]
               	add	sp, sp, #0x1a0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	fmov	d0, d8
               	bl	<addr>
               	str	d8, [sp, #0xb8]
               	add	x1, sp, #0xa0
               	add	x2, sp, #0xb8
               	ldr	x16, [x2]
               	str	x16, [x1]
               	ldr	x1, [sp, #0xa0]
               	cmp	x0, x1
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	ldr	x22, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp]
               	add	sp, sp, #0x1a0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #-0x3fffffffffffffff // =-4611686018427387903
               	bl	<addr>
               	str	d0, [sp, #0xc0]
               	add	x0, sp, #0xa0
               	add	x1, sp, #0xc0
               	ldr	x16, [x1]
               	str	x16, [x0]
               	ldr	x0, [sp, #0xa0]
               	mov	x17, #-0x3fffffffffffffff // =-4611686018427387903
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	ldr	x22, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp]
               	add	sp, sp, #0x1a0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, sp, #0x58
               	mov	x1, #0x123              // =291
               	movk	x1, #0x7ff8, lsl #48
               	bl	<addr>
               	ldr	d0, [sp, #0x58]
               	str	d0, [sp, #0xc8]
               	add	x0, sp, #0xa0
               	add	x1, sp, #0xc8
               	ldr	x16, [x1]
               	str	x16, [x0]
               	ldr	x0, [sp, #0xa0]
               	mov	x17, #0x123             // =291
               	movk	x17, #0x7ff8, lsl #48
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x6                // =6
               	ldr	x22, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp]
               	add	sp, sp, #0x1a0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	fmov	d0, d8
               	add	x0, sp, #0x60
               	bl	<addr>
               	ldr	x0, [sp, #0x60]
               	str	d8, [sp, #0xd0]
               	add	x1, sp, #0xa0
               	add	x2, sp, #0xd0
               	ldr	x16, [x2]
               	str	x16, [x1]
               	ldr	x1, [sp, #0xa0]
               	cmp	x0, x1
               	b.eq	<addr>
               	mov	x0, #0x7                // =7
               	ldr	x22, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp]
               	add	sp, sp, #0x1a0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	fmov	d0, d8
               	bl	<addr>
               	str	d8, [sp, #0xd8]
               	add	x1, sp, #0xa0
               	add	x2, sp, #0xd8
               	ldr	x16, [x2]
               	str	x16, [x1]
               	ldr	x1, [sp, #0xa0]
               	cmp	x0, x1
               	b.eq	<addr>
               	mov	x0, #0x8                // =8
               	ldr	x22, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp]
               	add	sp, sp, #0x1a0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, sp, #0x80
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldr	x16, [x1, #0x20]
               	str	x16, [x0, #0x20]
               	mov	x0, #0x3ff0000000000000 // =4607182418800017408
               	str	x0, [sp, #0xe0]
               	add	x0, sp, #0x68
               	add	x1, sp, #0xe0
               	ldr	x16, [x1]
               	str	x16, [x0]
               	ldr	d0, [sp, #0x68]
               	str	d0, [sp, #0xe8]
               	add	x1, sp, #0xe8
               	ldr	x16, [x1]
               	str	x16, [x0]
               	ldr	x1, [sp, #0x68]
               	fmov	d0, x1
               	ldr	d1, [sp, #0x80]
               	fadd	d0, d0, d1
               	str	d0, [sp, #0xf0]
               	add	x1, sp, #0xf0
               	ldr	x16, [x1]
               	str	x16, [x0]
               	ldr	x1, [sp, #0x68]
               	str	x1, [sp, #0xf8]
               	add	x1, sp, #0xf8
               	ldr	x16, [x1]
               	str	x16, [x0]
               	ldr	d0, [sp, #0x68]
               	fmov	x1, d0
               	eor	x1, x1, #0x10000000000
               	str	x1, [sp, #0x100]
               	add	x1, sp, #0x100
               	ldr	x16, [x1]
               	str	x16, [x0]
               	ldr	d0, [sp, #0x68]
               	str	d0, [sp, #0x108]
               	add	x1, sp, #0x108
               	ldr	x16, [x1]
               	str	x16, [x0]
               	ldr	x1, [sp, #0x68]
               	fmov	d0, x1
               	ldr	d1, [sp, #0x88]
               	fadd	d0, d0, d1
               	str	d0, [sp, #0x110]
               	add	x1, sp, #0x110
               	ldr	x16, [x1]
               	str	x16, [x0]
               	ldr	x1, [sp, #0x68]
               	str	x1, [sp, #0x118]
               	add	x1, sp, #0x118
               	ldr	x16, [x1]
               	str	x16, [x0]
               	ldr	d0, [sp, #0x68]
               	fmov	x1, d0
               	eor	x1, x1, #0x20000000000
               	str	x1, [sp, #0x120]
               	add	x1, sp, #0x120
               	ldr	x16, [x1]
               	str	x16, [x0]
               	ldr	d0, [sp, #0x68]
               	str	d0, [sp, #0x128]
               	add	x1, sp, #0x128
               	ldr	x16, [x1]
               	str	x16, [x0]
               	ldr	x1, [sp, #0x68]
               	fmov	d0, x1
               	ldr	d1, [sp, #0x90]
               	fadd	d0, d0, d1
               	str	d0, [sp, #0x130]
               	add	x1, sp, #0x130
               	ldr	x16, [x1]
               	str	x16, [x0]
               	ldr	x1, [sp, #0x68]
               	str	x1, [sp, #0x138]
               	add	x1, sp, #0x138
               	ldr	x16, [x1]
               	str	x16, [x0]
               	ldr	d0, [sp, #0x68]
               	fmov	x1, d0
               	eor	x1, x1, #0x30000000000
               	str	x1, [sp, #0x140]
               	add	x1, sp, #0x140
               	ldr	x16, [x1]
               	str	x16, [x0]
               	ldr	d0, [sp, #0x68]
               	str	d0, [sp, #0x148]
               	add	x1, sp, #0x148
               	ldr	x16, [x1]
               	str	x16, [x0]
               	ldr	x1, [sp, #0x68]
               	fmov	d0, x1
               	ldr	d1, [sp, #0x98]
               	fadd	d0, d0, d1
               	str	d0, [sp, #0x150]
               	add	x1, sp, #0x150
               	ldr	x16, [x1]
               	str	x16, [x0]
               	ldr	x1, [sp, #0x68]
               	str	x1, [sp, #0x158]
               	add	x1, sp, #0x158
               	ldr	x16, [x1]
               	str	x16, [x0]
               	ldr	d0, [sp, #0x68]
               	fmov	x0, d0
               	eor	x0, x0, #0x40000000000
               	str	x0, [sp, #0x160]
               	add	x0, sp, #0x68
               	add	x1, sp, #0x160
               	ldr	x16, [x1]
               	str	x16, [x0]
               	ldr	d0, [sp, #0x68]
               	str	d0, [sp, #0x168]
               	add	x1, sp, #0x168
               	ldr	x16, [x1]
               	str	x16, [x0]
               	ldr	x1, [sp, #0x68]
               	fmov	d0, x1
               	ldr	d1, [sp, #0xa0]
               	fadd	d0, d0, d1
               	str	d0, [sp, #0x170]
               	add	x1, sp, #0x170
               	ldr	x16, [x1]
               	str	x16, [x0]
               	ldr	x1, [sp, #0x68]
               	str	x1, [sp, #0x178]
               	add	x1, sp, #0x178
               	ldr	x16, [x1]
               	str	x16, [x0]
               	ldr	d16, [sp, #0x68]
               	str	d16, [sp, #0x38]
               	add	x0, sp, #0x80
               	mov	x1, #0x5                // =5
               	bl	<addr>
               	str	d0, [sp, #0x180]
               	add	x0, sp, #0x68
               	add	x1, sp, #0x180
               	ldr	x16, [x1]
               	str	x16, [x0]
               	ldr	x1, [sp, #0x68]
               	ldr	d16, [sp, #0x38]
               	str	d16, [sp, #0x188]
               	add	x2, sp, #0x188
               	ldr	x16, [x2]
               	str	x16, [x0]
               	ldr	x0, [sp, #0x68]
               	cmp	x1, x0
               	b.eq	<addr>
               	mov	x0, #0x9                // =9
               	ldr	x22, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp]
               	add	sp, sp, #0x1a0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	fmov	d0, d8
               	bl	<addr>
               	str	d8, [sp, #0x190]
               	add	x1, sp, #0x68
               	add	x2, sp, #0x190
               	ldr	x16, [x2]
               	str	x16, [x1]
               	ldr	x1, [sp, #0x68]
               	cmp	x0, x1
               	b.eq	<addr>
               	mov	x0, #0xa                // =10
               	ldr	x22, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp]
               	add	sp, sp, #0x1a0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #-0x7fffffffffffffff // =-9223372036854775807
               	bl	<addr>
               	str	d0, [sp, #0x198]
               	add	x0, sp, #0x68
               	add	x1, sp, #0x198
               	ldr	x16, [x1]
               	str	x16, [x0]
               	ldr	x0, [sp, #0x68]
               	mov	x17, #-0x7fffffffffffffff // =-9223372036854775807
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0xb                // =11
               	ldr	x22, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp]
               	add	sp, sp, #0x1a0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	fmov	s0, #-1.50000000
               	bl	<addr>
               	mov	x17, #0xbfc00000        // =3217031168
               	cmp	w0, w17
               	b.eq	<addr>
               	mov	x0, #0xc                // =12
               	ldr	x22, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp]
               	add	sp, sp, #0x1a0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	ldr	x22, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp]
               	add	sp, sp, #0x1a0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x2                // =2
               	ldr	x22, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp]
               	add	sp, sp, #0x1a0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	ldr	x22, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp]
               	add	sp, sp, #0x1a0
               	ldp	x29, x30, [sp], #0x10
               	ret
