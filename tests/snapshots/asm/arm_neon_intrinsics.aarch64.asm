
arm_neon_intrinsics.aarch64:	file format elf64-littleaarch64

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
               	sub	sp, sp, #0x50
               	mov	x1, sp
               	mov	x0, #0x2607             // =9735
               	add	x2, sp, #0x10
               	mov	x3, #0xc6c3             // =50883
               	mov	x4, #0x201              // =513
               	strh	w0, [sp]
               	strh	w3, [sp, #0x10]
               	strh	w4, [sp, #0x20]
               	mov	x0, #0x6445             // =25669
               	mov	x3, #0xccc9             // =52425
               	mov	x4, #0xa05              // =2565
               	strh	w0, [sp, #0x2]
               	strh	w3, [sp, #0x12]
               	strh	w4, [sp, #0x22]
               	mov	x0, #0xa283             // =41603
               	mov	x3, #0xdad7             // =56023
               	mov	x4, #0x1a11             // =6673
               	strh	w0, [sp, #0x4]
               	strh	w3, [sp, #0x14]
               	strh	w4, [sp, #0x24]
               	mov	x0, #0xe0c1             // =57537
               	mov	x3, #0xe0dd             // =57565
               	mov	x4, #0x3225             // =12837
               	strh	w0, [sp, #0x6]
               	strh	w3, [sp, #0x16]
               	strh	w4, [sp, #0x26]
               	mov	x0, #0x1eff             // =7935
               	mov	x3, #0xeeeb             // =61163
               	mov	x4, #0x5241             // =21057
               	strh	w0, [sp, #0x8]
               	strh	w3, [sp, #0x18]
               	strh	w4, [sp, #0x28]
               	mov	x0, #0x5c3d             // =23613
               	mov	x3, #0xf4f1             // =62705
               	mov	x4, #0x7a65             // =31333
               	strh	w0, [sp, #0xa]
               	strh	w3, [sp, #0x1a]
               	strh	w4, [sp, #0x2a]
               	mov	x0, #0x9a7b             // =39547
               	mov	x3, #0x82ff             // =33535
               	mov	x4, #0xaa91             // =43665
               	strh	w0, [sp, #0xc]
               	strh	w3, [sp, #0x1c]
               	strh	w4, [sp, #0x2c]
               	mov	x0, #0xd8b9             // =55481
               	mov	x3, #0x8885             // =34949
               	mov	x4, #0xe2c5             // =58053
               	strh	w0, [sp, #0xe]
               	strh	w3, [sp, #0x1e]
               	strh	w4, [sp, #0x2e]
               	movi	v2.16b, #0x1d
               	ldp	q0, q1, [sp]
               	eor	v3.16b, v0.16b, v1.16b
               	sshr	v4.16b, v0.16b, #0x7
               	shl	v0.16b, v0.16b, #0x1
               	and	v2.16b, v4.16b, v2.16b
               	eor	v0.16b, v0.16b, v2.16b
               	eor	v0.16b, v0.16b, v1.16b
               	add	x3, sp, #0x30
               	str	q3, [sp, #0x30]
               	mov	x0, #0x0                // =0
               	ldrb	w4, [x3, x0]
               	ldrb	w5, [x1, x0]
               	ldrb	w6, [x2, x0]
               	eor	x5, x5, x6
               	cmp	w4, w5
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x5, sp, #0x30
               	str	q0, [sp, #0x30]
               	mov	x3, #0x0                // =0
               	mov	x0, x3
               	ldrb	w6, [x5, x0]
               	ldrb	w4, [x1, x0]
               	tst	x4, #0x80
               	mov	x16, #0x1d              // =29
               	csel	x7, x16, x3, ne
               	eor	x4, x7, x4, lsl #1
               	and	x4, x4, #0xff
               	ldrb	w7, [x2, x0]
               	eor	x4, x4, x7
               	cmp	w6, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x1, sp, #0x40
               	mov	x0, #0xb02              // =2818
               	strh	w0, [sp, #0x40]
               	mov	x0, #0x1d14             // =7444
               	strh	w0, [sp, #0x42]
               	mov	x0, #0x2f26             // =12070
               	strh	w0, [sp, #0x44]
               	mov	x0, #0x4138             // =16696
               	strh	w0, [sp, #0x46]
               	mov	x0, #0x534a             // =21322
               	strh	w0, [sp, #0x48]
               	mov	x0, #0x655c             // =25948
               	strh	w0, [sp, #0x4a]
               	mov	x0, #0x776e             // =30574
               	strh	w0, [sp, #0x4c]
               	mov	x0, #0x8980             // =35200
               	strh	w0, [sp, #0x4e]
               	ldr	q0, [sp, #0x40]
               	add	x2, sp, #0x20
               	ldr	q1, [sp, #0x20]
               	movi	v2.16b, #0xf
               	and	v1.16b, v1.16b, v2.16b
               	tbl	v0.16b, { v0.16b }, v1.16b
               	add	x3, sp, #0x30
               	str	q0, [sp, #0x30]
               	mov	x0, #0x0                // =0
               	ldrb	w4, [x3, x0]
               	ldrb	w5, [x2, x0]
               	and	x5, x5, #0xf
               	ldrb	w5, [x1, x5]
               	cmp	w4, w5
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	ldr	q0, [sp]
               	add	x3, sp, #0x10
               	ldr	q1, [sp, #0x10]
               	pmul	v0.16b, v0.16b, v1.16b
               	str	q0, [sp, #0x30]
               	mov	x2, #0x0                // =0
               	mov	x7, sp
               	add	x8, sp, #0x30
               	mov	x0, #0x0                // =0
               	ldrb	w6, [x7, x2]
               	mov	x1, x0
               	b	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.ge	<addr>
               	ldrb	w4, [x3, x2]
               	mov	x5, #0x1                // =1
               	lsl	x5, x5, x0
               	sxtw	x5, w5
               	and	x4, x4, x5
               	cbz	x4, <addr>
               	lsl	x4, x6, x0
               	and	x4, x4, #0xff
               	eor	x1, x1, x4
               	b	<addr>
               	ldrb	w0, [x8, x2]
               	cmp	w0, w1
               	b.ne	<addr>
               	add	x2, x2, #0x1
               	cmp	w2, #0x10
               	b.lt	<addr>
               	mov	x1, sp
               	ldr	q0, [sp]
               	add	x2, sp, #0x10
               	ldr	q1, [sp, #0x10]
               	eor	v0.16b, v0.16b, v1.16b
               	add	x3, sp, #0x30
               	str	q0, [sp, #0x30]
               	mov	x0, #0x0                // =0
               	ldrb	w4, [x3, x0]
               	ldrb	w5, [x1, x0]
               	ldrb	w6, [x2, x0]
               	eor	x5, x5, x6
               	cmp	w4, w5
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x0, #0x2a               // =42
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x50
               	ldp	x29, x30, [sp], #0x10
               	ret
