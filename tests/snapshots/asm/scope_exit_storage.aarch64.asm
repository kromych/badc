
scope_exit_storage.aarch64:	file format elf64-littleaarch64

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

<fill>:
               	mov	x3, #0x200              // =512
               	mov	x2, #0x0                // =0
               	movi	v0.2d, #0000000000000000
               	mov	x4, #0x1                // =1
               	mov	v0.b[1], w4
               	mov	x4, #0x2                // =2
               	mov	v0.b[2], w4
               	mov	x4, #0x3                // =3
               	mov	v0.b[3], w4
               	mov	x4, #0x4                // =4
               	mov	v0.b[4], w4
               	mov	x4, #0x5                // =5
               	mov	v0.b[5], w4
               	mov	x4, #0x6                // =6
               	mov	v0.b[6], w4
               	mov	x4, #0x7                // =7
               	mov	v0.b[7], w4
               	mov	x4, #0x8                // =8
               	mov	v0.b[8], w4
               	mov	x4, #0x9                // =9
               	mov	v0.b[9], w4
               	mov	x4, #0xa                // =10
               	mov	v0.b[10], w4
               	mov	x4, #0xb                // =11
               	mov	v0.b[11], w4
               	mov	x4, #0xc                // =12
               	mov	v0.b[12], w4
               	mov	x4, #0xd                // =13
               	mov	v0.b[13], w4
               	mov	x4, #0xe                // =14
               	mov	v0.b[14], w4
               	mov	x4, #0xf                // =15
               	mov	v0.b[15], w4
               	movi	v1.16b, #0x10
               	mov	x17, #0x1f              // =31
               	mul	x4, x1, x17
               	dup	v2.16b, w4
               	movi	v3.2d, #0xffffffffffffffff
               	add	v4.16b, v2.16b, v0.16b
               	and	v4.16b, v4.16b, v3.16b
               	add	x4, x0, x2
               	str	q4, [x4]
               	add	v0.16b, v0.16b, v1.16b
               	add	x2, x2, #0x10
               	cmp	x2, x3
               	b.ne	<addr>
               	str	w1, [x0, #0x200]
               	mvn	x1, x1
               	str	w1, [x0, #0x204]
               	adrp	x0, <page>
               	ldr	w1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	ret

<intact>:
               	mov	x2, #0x0                // =0
               	mov	x3, #0x1f               // =31
               	mul	x3, x1, x3
               	ldrb	w4, [x0, x2]
               	add	x5, x3, x2
               	and	x5, x5, #0xff
               	cmp	w4, w5
               	b.ne	<addr>
               	add	x2, x2, #0x1
               	cmp	w2, #0x200
               	b.lt	<addr>
               	ldr	w2, [x0, #0x200]
               	cmp	w2, w1
               	mov	x2, #0x0                // =0
               	b.ne	<addr>
               	ldr	w0, [x0, #0x204]
               	mvn	x1, x1
               	cmp	w0, w1
               	cset	x2, eq
               	mov	x0, x2
               	ret
               	mov	x0, #0x0                // =0
               	ret

<release>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	ldr	x0, [x0]
               	cbz	x0, <addr>
               	ldr	w1, [x0, #0x200]
               	bl	<addr>
               	cbz	w0, <addr>
               	adrp	x0, <page>
               	ldr	w1, [x0, #0x24]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x24]
               	ldp	x29, x30, [sp], #0x10
               	ret

<crc_shape>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x230
               	cbnz	w0, <addr>
               	sub	x0, x29, #0x230
               	mov	x1, #0x7                // =7
               	bl	<addr>
               	sub	x0, x29, #0x230
               	stur	x0, [x29, #-0x10]
               	cbz	x0, <addr>
               	mov	x1, #0x7                // =7
               	bl	<addr>
               	cmp	w0, #0x0
               	mov	x17, #0x1               // =1
               	csel	x16, xzr, x17, ne
               	str	x16, [sp, #0x218]
               	sub	x0, x29, #0x10
               	bl	<addr>
               	ldr	x16, [sp, #0x218]
               	mov	x0, x16
               	add	sp, sp, #0x230
               	ldp	x29, x30, [sp], #0x10
               	ret
               	sub	x0, x29, #0x10
               	bl	<addr>
               	sub	x0, x29, #0x230
               	mov	x1, #0x9                // =9
               	bl	<addr>
               	sub	x0, x29, #0x230
               	mov	x1, #0x9                // =9
               	bl	<addr>
               	cmp	w0, #0x0
               	mov	x17, #0x3               // =3
               	csel	x0, xzr, x17, ne
               	add	sp, sp, #0x230
               	ldp	x29, x30, [sp], #0x10
               	ret
               	cmp	w0, #0x1
               	b.ne	<addr>
               	sub	x0, x29, #0x230
               	mov	x1, #0x8                // =8
               	bl	<addr>
               	sub	x0, x29, #0x230
               	stur	x0, [x29, #-0x8]
               	cbz	x0, <addr>
               	mov	x1, #0x8                // =8
               	bl	<addr>
               	cmp	w0, #0x0
               	mov	x17, #0x2               // =2
               	csel	x16, xzr, x17, ne
               	str	x16, [sp, #0x218]
               	sub	x0, x29, #0x8
               	bl	<addr>
               	ldr	x16, [sp, #0x218]
               	mov	x0, x16
               	add	sp, sp, #0x230
               	ldp	x29, x30, [sp], #0x10
               	ret
               	sub	x0, x29, #0x8
               	bl	<addr>
               	b	<addr>

<loop_exits>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x430
               	stp	x20, x21, [sp]
               	sub	x0, x29, #0x420
               	mov	x1, #0x64               // =100
               	bl	<addr>
               	mov	x20, #0x0               // =0
               	b	<addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0x6
               	b.ge	<addr>
               	add	x21, x20, #0x65
               	mov	x1, x21
               	sub	x0, x29, #0x210
               	bl	<addr>
               	mov	x1, x21
               	sub	x0, x29, #0x210
               	bl	<addr>
               	cbz	w0, <addr>
               	cmp	w20, #0x1
               	b.eq	<addr>
               	cmp	w20, #0x3
               	b.ne	<addr>
               	sub	x0, x29, #0x210
               	mov	x1, #0x78               // =120
               	bl	<addr>
               	sub	x0, x29, #0x210
               	mov	x1, #0x78               // =120
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x0, #0xb                // =11
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x430
               	ldp	x29, x30, [sp], #0x10
               	ret
               	sub	x0, x29, #0x420
               	mov	x1, #0x64               // =100
               	bl	<addr>
               	cmp	w0, #0x0
               	mov	x17, #0xc               // =12
               	csel	x0, xzr, x17, ne
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x430
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0xa                // =10
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x430
               	ldp	x29, x30, [sp], #0x10
               	ret

<goto_exits>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x440
               	stp	x20, x21, [sp]
               	str	x22, [sp, #0x10]
               	mov	x22, x0
               	sub	x0, x29, #0x420
               	mov	x1, #0x82               // =130
               	bl	<addr>
               	mov	x20, #0x0               // =0
               	b	<addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0x3
               	b.ge	<addr>
               	add	x21, x20, #0x83
               	mov	x1, x21
               	sub	x0, x29, #0x210
               	bl	<addr>
               	mov	x1, x21
               	sub	x0, x29, #0x210
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x0, #0x14               // =20
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x440
               	ldp	x29, x30, [sp], #0x10
               	ret
               	cbz	w22, <addr>
               	sub	x0, x29, #0x210
               	mov	x1, #0x8c               // =140
               	bl	<addr>
               	sub	x0, x29, #0x210
               	mov	x1, #0x8c               // =140
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x0, #0x16               // =22
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x440
               	ldp	x29, x30, [sp], #0x10
               	ret
               	sub	x0, x29, #0x420
               	mov	x1, #0x82               // =130
               	bl	<addr>
               	cmp	w0, #0x0
               	mov	x17, #0x17              // =23
               	csel	x0, xzr, x17, ne
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x440
               	ldp	x29, x30, [sp], #0x10
               	ret
               	sub	x0, x29, #0x210
               	mov	x1, #0x85               // =133
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x0, #0x15               // =21
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x440
               	ldp	x29, x30, [sp], #0x10
               	ret

<switch_exits>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x430
               	str	x20, [sp]
               	mov	x20, x0
               	sub	x0, x29, #0x420
               	mov	x1, #0x96               // =150
               	bl	<addr>
               	cmp	w20, #0x1
               	b.lt	<addr>
               	cmp	w20, #0x1
               	b.eq	<addr>
               	sub	x0, x29, #0x420
               	mov	x1, #0x96               // =150
               	bl	<addr>
               	cmp	w0, #0x0
               	mov	x17, #0x20              // =32
               	csel	x0, xzr, x17, ne
               	ldr	x20, [sp]
               	add	sp, sp, #0x430
               	ldp	x29, x30, [sp], #0x10
               	ret
               	sub	x0, x29, #0x210
               	mov	x1, #0x98               // =152
               	bl	<addr>
               	sub	x0, x29, #0x210
               	mov	x1, #0x98               // =152
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x0, #0x1f               // =31
               	ldr	x20, [sp]
               	add	sp, sp, #0x430
               	ldp	x29, x30, [sp], #0x10
               	ret
               	sub	x0, x29, #0x210
               	mov	x1, #0x97               // =151
               	bl	<addr>
               	sub	x0, x29, #0x210
               	mov	x1, #0x97               // =151
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x0, #0x1e               // =30
               	ldr	x20, [sp]
               	add	sp, sp, #0x430
               	ldp	x29, x30, [sp], #0x10
               	ret

<vla_exits>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	mov	x2, #0x800              // =2048
               	mov	x3, #0x2000             // =8192
               	mov	x1, #0x0                // =0
               	adrp	x6, <page>
               	mov	x0, x1
               	b	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, w3
               	b.ge	<addr>
               	mov	x5, sp
               	add	x17, x2, #0xf
               	and	x17, x17, #0xfffffffffffffff0
               	mov	x7, sp
               	sub	x7, x7, x17
               	lsr	x17, x17, #12
               	cbz	x17, <addr>
               	sub	sp, sp, #0x1, lsl #12   // =0x1000
               	str	xzr, [sp]
               	subs	x17, x17, #0x1
               	b.ne	<addr>
               	mov	sp, x7
               	and	x4, x1, #0xff
               	strb	w4, [x7]
               	str	w4, [x6, #0x28]
               	tbz	w1, #0x0, <addr>
               	mov	sp, x5
               	b	<addr>
               	add	x0, x0, #0x1
               	mov	sp, x5
               	b	<addr>
               	mov	x1, #0x0                // =0
               	adrp	x5, <page>
               	mov	x6, sp
               	add	x17, x2, #0xf
               	and	x17, x17, #0xfffffffffffffff0
               	mov	x7, sp
               	sub	x7, x7, x17
               	lsr	x17, x17, #12
               	cbz	x17, <addr>
               	sub	sp, sp, #0x1, lsl #12   // =0x1000
               	str	xzr, [sp]
               	subs	x17, x17, #0x1
               	b.ne	<addr>
               	mov	sp, x7
               	and	x4, x1, #0xff
               	strb	w4, [x7, #0x7ff]
               	str	w4, [x5, #0x28]
               	add	x0, x0, #0x1
               	mov	sp, x6
               	add	x1, x1, #0x1
               	cmp	w1, w3
               	b.lt	<addr>
               	mov	x1, #0x0                // =0
               	adrp	x6, <page>
               	b	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, w3
               	b.ge	<addr>
               	mov	x5, sp
               	add	x17, x2, #0xf
               	and	x17, x17, #0xfffffffffffffff0
               	mov	x7, sp
               	sub	x7, x7, x17
               	lsr	x17, x17, #12
               	cbz	x17, <addr>
               	sub	sp, sp, #0x1, lsl #12   // =0x1000
               	str	xzr, [sp]
               	subs	x17, x17, #0x1
               	b.ne	<addr>
               	mov	sp, x7
               	and	x4, x1, #0xff
               	strb	w4, [x7]
               	str	w4, [x6, #0x28]
               	tbz	w1, #0x0, <addr>
               	mov	sp, x5
               	b	<addr>
               	add	x0, x0, #0x1
               	mov	sp, x5
               	b	<addr>
               	mov	sp, x29
               	ldp	x29, x30, [sp], #0x10
               	ret

<touch>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x40
               	and	x0, x0, #0xff
               	sturb	w0, [x29, #-0x40]
               	ldurb	w1, [x29, #-0x40]
               	sub	x0, x1, x0
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret

<vla_entered_by_goto>:
               	stp	x20, x21, [sp, #-0x40]!
               	str	x22, [sp, #0x10]
               	stp	x29, x30, [sp, #0x30]
               	add	x29, sp, #0x30
               	mov	x21, #0x800             // =2048
               	mov	x20, #0x0               // =0
               	mov	x0, x20
               	b	<addr>
               	add	x22, x0, #0x2
               	mov	x1, sp
               	add	x17, x21, #0xf
               	and	x17, x17, #0xfffffffffffffff0
               	mov	x2, sp
               	sub	x2, x2, x17
               	lsr	x17, x17, #12
               	cbz	x17, <addr>
               	sub	sp, sp, #0x1, lsl #12   // =0x1000
               	str	xzr, [sp]
               	subs	x17, x17, #0x1
               	b.ne	<addr>
               	mov	sp, x2
               	mov	x0, #0x5                // =5
               	strb	w0, [x2]
               	adrp	x2, <page>
               	str	w0, [x2, #0x28]
               	mov	sp, x1
               	mov	x0, x20
               	bl	<addr>
               	add	x0, x22, x0
               	add	x20, x20, #0x1
               	cmp	w20, #0x3e8
               	b.ge	<addr>
               	cbz	w20, <addr>
               	tbnz	w20, #0x0, <addr>
               	add	x0, x0, #0x1
               	b	<addr>
               	sub	sp, x29, #0x30
               	ldp	x29, x30, [sp, #0x30]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x40
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	mov	x0, #0x0                // =0
               	mov	x1, #0x7                // =7
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	mov	x1, #0x7                // =7
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	mov	x0, #0x2                // =2
               	mov	x1, #0x7                // =7
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	adrp	x0, <page>
               	ldr	w0, [x0, #0x24]
               	cmp	w0, #0x2
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x6                // =6
               	bl	<addr>
               	cbz	w0, <addr>
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	mov	x0, #0x0                // =0
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	mov	x0, #0x2                // =2
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	mov	x0, #0x800              // =2048
               	mov	x1, #0x2000             // =8192
               	bl	<addr>
               	mov	x17, #0x4000            // =16384
               	cmp	w0, w17
               	b.eq	<addr>
               	mov	x0, #0x28               // =40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x800              // =2048
               	mov	x1, #0x3e8              // =1000
               	bl	<addr>
               	cmp	w0, #0x9c3
               	b.eq	<addr>
               	mov	x0, #0x29               // =41
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp], #0x10
               	ret
