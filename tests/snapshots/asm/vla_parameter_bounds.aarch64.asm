
vla_parameter_bounds.aarch64:	file format elf64-littleaarch64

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

<pointer>:
               	sxtw	x11, w0
               	sxtw	x1, w1
               	lsl	x10, x1, #2
               	mul	x12, x11, x10
               	mov	x7, #0x0                // =0
               	and	x4, x1, #0xfffffffffffffffc
               	lsl	x8, x4, #2
               	movi	v1.2d, #0000000000000000
               	mov	x0, x7
               	cmp	w7, w11
               	b.ge	<addr>
               	mov	x3, #0x0                // =0
               	madd	x6, x7, x10, x2
               	cmp	w1, #0x8
               	b.lt	<addr>
               	madd	x5, x7, x10, x2
               	mov	x3, #0x0                // =0
               	mov	v0.16b, v1.16b
               	ldr	q2, [x5, x3]
               	add	v0.4s, v0.4s, v2.4s
               	add	x3, x3, #0x10
               	cmp	x3, x8
               	b.ne	<addr>
               	addv	s0, v0.4s
               	smov	x3, v0.s[0]
               	add	x0, x0, x3
               	mov	x3, x4
               	cmp	w3, w1
               	b.ge	<addr>
               	ldrsw	x5, [x6, x3, lsl #2]
               	add	x0, x0, x5
               	add	x3, x3, #0x1
               	cmp	w3, w1
               	b.lt	<addr>
               	add	x7, x7, #0x1
               	cmp	w7, w11
               	b.lt	<addr>
               	mul	x2, x11, x1
               	sxtw	x2, w2
               	lsl	x2, x2, #2
               	cmp	x12, x2
               	b.ne	<addr>
               	lsl	x1, x1, #2
               	cmp	x10, x1
               	b.ne	<addr>
               	ret
               	mov	x0, #-0x1               // =-1
               	b	<addr>

<rows>:
               	sxtw	x0, w0
               	sxtw	x3, w3
               	sxtw	x1, w1
               	lsl	x5, x1, #2
               	mul	x4, x0, x5
               	mul	x6, x0, x1
               	sxtw	x6, w6
               	lsl	x6, x6, #2
               	cmp	x4, x6
               	b.ne	<addr>
               	madd	x3, x3, x4, x2
               	sub	x0, x0, #0x1
               	sxtw	x0, w0
               	madd	x0, x0, x5, x3
               	sub	x1, x1, #0x1
               	ldrsw	x0, [x0, w1, sxtw #2]
               	add	x1, x2, x4
               	sub	x1, x1, x2
               	add	x0, x0, x1, asr #2
               	ret
               	mov	x0, #-0x1               // =-1
               	ret

<mixed>:
               	sxtw	x0, w0
               	lsl	x2, x0, #2
               	add	x3, x2, x2, lsl #1
               	add	x4, x0, x0, lsl #1
               	sxtw	x4, w4
               	lsl	x4, x4, #2
               	cmp	x3, x4
               	b.ne	<addr>
               	add	x1, x1, x3
               	add	x1, x1, x2, lsl #1
               	sub	x0, x0, #0x1
               	ldrsw	x0, [x1, w0, sxtw #2]
               	ret
               	mov	x0, #-0x1               // =-1
               	b	<addr>

<unnamed>:
               	sxtw	x0, w0
               	sxtw	x1, w1
               	lsl	x3, x1, #2
               	mul	x4, x0, x3
               	mul	x5, x0, x1
               	sxtw	x5, w5
               	lsl	x5, x5, #2
               	cmp	x4, x5
               	b.ne	<addr>
               	sub	x0, x0, #0x1
               	sxtw	x0, w0
               	madd	x0, x0, x3, x2
               	sub	x1, x1, #0x1
               	ldrsw	x0, [x0, w1, sxtw #2]
               	ret
               	mov	x0, #-0x1               // =-1
               	b	<addr>

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x60
               	mov	x0, #0x100000000        // =4294967296
               	str	x0, [sp]
               	mov	x0, #0x2                // =2
               	movk	x0, #0x3, lsl #32
               	str	x0, [sp, #0x8]
               	mov	x0, #0xa                // =10
               	movk	x0, #0xb, lsl #32
               	str	x0, [sp, #0x10]
               	mov	x0, #0xc                // =12
               	movk	x0, #0xd, lsl #32
               	str	x0, [sp, #0x18]
               	mov	x0, #0x14               // =20
               	movk	x0, #0x15, lsl #32
               	str	x0, [sp, #0x20]
               	mov	x0, #0x16               // =22
               	movk	x0, #0x17, lsl #32
               	str	x0, [sp, #0x28]
               	mov	x0, #0x64               // =100
               	movk	x0, #0x65, lsl #32
               	str	x0, [sp, #0x30]
               	mov	x0, #0x66               // =102
               	movk	x0, #0x67, lsl #32
               	str	x0, [sp, #0x38]
               	mov	x0, #0x6e               // =110
               	movk	x0, #0x6f, lsl #32
               	str	x0, [sp, #0x40]
               	mov	x0, #0x70               // =112
               	movk	x0, #0x71, lsl #32
               	str	x0, [sp, #0x48]
               	mov	x0, #0x78               // =120
               	movk	x0, #0x79, lsl #32
               	str	x0, [sp, #0x50]
               	mov	x0, #0x7a               // =122
               	movk	x0, #0x7b, lsl #32
               	str	x0, [sp, #0x58]
               	mov	x0, sp
               	add	x1, x0, #0x30
               	sub	x0, x1, x0
               	asr	x0, x0, #2
               	add	x0, x0, #0x7b
               	cmp	w0, #0x87
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x60
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x60
               	ldp	x29, x30, [sp], #0x10
               	ret
