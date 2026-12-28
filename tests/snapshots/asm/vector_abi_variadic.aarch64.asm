
vector_abi_variadic.aarch64:	file format elf64-littleaarch64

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

<lane_sum>:
               	sub	sp, sp, #0xc0
               	str	x0, [sp]
               	str	x1, [sp, #0x8]
               	str	x2, [sp, #0x10]
               	str	x3, [sp, #0x18]
               	str	x4, [sp, #0x20]
               	str	x5, [sp, #0x28]
               	str	x6, [sp, #0x30]
               	str	x7, [sp, #0x38]
               	str	q0, [sp, #0x40]
               	str	q1, [sp, #0x50]
               	str	q2, [sp, #0x60]
               	str	q3, [sp, #0x70]
               	str	q4, [sp, #0x80]
               	str	q5, [sp, #0x90]
               	str	q6, [sp, #0xa0]
               	str	q7, [sp, #0xb0]
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x20
               	mov	x0, #0x0                // =0
               	mov	x2, sp
               	add	x1, x29, #0x10
               	mov	x16, x2
               	add	x17, x29, #0xd0
               	str	x17, [x16]
               	add	x17, x29, #0x50
               	str	x17, [x16, #0x8]
               	add	x17, x29, #0xd0
               	str	x17, [x16, #0x10]
               	mov	x17, #-0x38             // =-56
               	str	w17, [x16, #0x18]
               	mov	x17, #-0x80             // =-128
               	str	w17, [x16, #0x1c]
               	mov	x1, x0
               	ldrsw	x3, [x29, #0x10]
               	cmp	w0, w3
               	b.ge	<addr>
               	mov	x17, x2
               	str	x9, [sp, #-0x10]!
               	ldrsw	x16, [x17, #0x1c]
               	cmp	x16, #0x0
               	b.ge	<addr>
               	ldr	x9, [x17, #0x10]
               	add	x9, x9, x16
               	add	x16, x16, #0x10
               	str	w16, [x17, #0x1c]
               	cmp	x16, #0x0
               	b.gt	<addr>
               	mov	x16, x9
               	b	<addr>
               	ldr	x16, [x17]
               	add	x16, x16, #0xf
               	and	x16, x16, #0xfffffffffffffff0
               	add	x9, x16, #0x10
               	str	x9, [x17]
               	ldr	x9, [sp], #0x10
               	mov	x3, x16
               	ldr	q0, [x3]
               	umov	w3, v0.b[0]
               	umov	w4, v0.b[15]
               	add	x3, x3, x4
               	add	x1, x1, x3
               	add	x0, x0, #0x1
               	ldrsw	x3, [x29, #0x10]
               	cmp	w0, w3
               	b.lt	<addr>
               	mov	x0, sp
               	mov	x0, x1
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	add	sp, sp, #0xc0
               	ret

<lane_sum8>:
               	sub	sp, sp, #0xc0
               	str	x0, [sp]
               	str	x1, [sp, #0x8]
               	str	x2, [sp, #0x10]
               	str	x3, [sp, #0x18]
               	str	x4, [sp, #0x20]
               	str	x5, [sp, #0x28]
               	str	x6, [sp, #0x30]
               	str	x7, [sp, #0x38]
               	str	q0, [sp, #0x40]
               	str	q1, [sp, #0x50]
               	str	q2, [sp, #0x60]
               	str	q3, [sp, #0x70]
               	str	q4, [sp, #0x80]
               	str	q5, [sp, #0x90]
               	str	q6, [sp, #0xa0]
               	str	q7, [sp, #0xb0]
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x20
               	mov	x0, #0x0                // =0
               	mov	x2, sp
               	add	x1, x29, #0x10
               	mov	x16, x2
               	add	x17, x29, #0xd0
               	str	x17, [x16]
               	add	x17, x29, #0x50
               	str	x17, [x16, #0x8]
               	add	x17, x29, #0xd0
               	str	x17, [x16, #0x10]
               	mov	x17, #-0x38             // =-56
               	str	w17, [x16, #0x18]
               	mov	x17, #-0x80             // =-128
               	str	w17, [x16, #0x1c]
               	mov	x1, x0
               	ldrsw	x3, [x29, #0x10]
               	cmp	w0, w3
               	b.ge	<addr>
               	mov	x17, x2
               	str	x9, [sp, #-0x10]!
               	ldrsw	x16, [x17, #0x1c]
               	cmp	x16, #0x0
               	b.ge	<addr>
               	ldr	x9, [x17, #0x10]
               	add	x9, x9, x16
               	add	x16, x16, #0x10
               	str	w16, [x17, #0x1c]
               	cmp	x16, #0x0
               	b.gt	<addr>
               	mov	x16, x9
               	b	<addr>
               	ldr	x16, [x17]
               	add	x9, x16, #0x8
               	str	x9, [x17]
               	ldr	x9, [sp], #0x10
               	mov	x3, x16
               	ldr	d0, [x3]
               	umov	w3, v0.b[0]
               	umov	w4, v0.b[7]
               	add	x3, x3, x4
               	add	x1, x1, x3
               	add	x0, x0, #0x1
               	ldrsw	x3, [x29, #0x10]
               	cmp	w0, w3
               	b.lt	<addr>
               	mov	x0, sp
               	mov	x0, x1
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	add	sp, sp, #0xc0
               	ret

<interleaved>:
               	sub	sp, sp, #0xc0
               	str	x0, [sp]
               	str	x1, [sp, #0x8]
               	str	x2, [sp, #0x10]
               	str	x3, [sp, #0x18]
               	str	x4, [sp, #0x20]
               	str	x5, [sp, #0x28]
               	str	x6, [sp, #0x30]
               	str	x7, [sp, #0x38]
               	str	q0, [sp, #0x40]
               	str	q1, [sp, #0x50]
               	str	q2, [sp, #0x60]
               	str	q3, [sp, #0x70]
               	str	q4, [sp, #0x80]
               	str	q5, [sp, #0x90]
               	str	q6, [sp, #0xa0]
               	str	q7, [sp, #0xb0]
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x20
               	mov	x0, #0x0                // =0
               	mov	x1, sp
               	add	x2, x29, #0x10
               	mov	x16, x1
               	add	x17, x29, #0xd0
               	str	x17, [x16]
               	add	x17, x29, #0x50
               	str	x17, [x16, #0x8]
               	add	x17, x29, #0xd0
               	str	x17, [x16, #0x10]
               	mov	x17, #-0x38             // =-56
               	str	w17, [x16, #0x18]
               	mov	x17, #-0x80             // =-128
               	str	w17, [x16, #0x1c]
               	mov	x2, sp
               	movi	d0, #0000000000000000
               	ldrsw	x3, [x29, #0x10]
               	cmp	w0, w3
               	b.ge	<addr>
               	mov	x17, x1
               	str	x9, [sp, #-0x10]!
               	ldrsw	x16, [x17, #0x18]
               	cmp	x16, #0x0
               	b.ge	<addr>
               	ldr	x9, [x17, #0x8]
               	add	x9, x9, x16
               	add	x16, x16, #0x8
               	str	w16, [x17, #0x18]
               	cmp	x16, #0x0
               	b.gt	<addr>
               	mov	x16, x9
               	b	<addr>
               	ldr	x16, [x17]
               	add	x9, x16, #0x8
               	str	x9, [x17]
               	ldr	x9, [sp], #0x10
               	mov	x3, x16
               	ldrsw	x3, [x3]
               	mov	x17, x1
               	str	x9, [sp, #-0x10]!
               	ldrsw	x16, [x17, #0x1c]
               	cmp	x16, #0x0
               	b.ge	<addr>
               	ldr	x9, [x17, #0x10]
               	add	x9, x9, x16
               	add	x16, x16, #0x10
               	str	w16, [x17, #0x1c]
               	cmp	x16, #0x0
               	b.gt	<addr>
               	mov	x16, x9
               	b	<addr>
               	ldr	x16, [x17]
               	add	x9, x16, #0x8
               	str	x9, [x17]
               	ldr	x9, [sp], #0x10
               	mov	x4, x16
               	ldr	d1, [x4]
               	mov	x17, x2
               	str	x9, [sp, #-0x10]!
               	ldrsw	x16, [x17, #0x1c]
               	cmp	x16, #0x0
               	b.ge	<addr>
               	ldr	x9, [x17, #0x10]
               	add	x9, x9, x16
               	add	x16, x16, #0x10
               	str	w16, [x17, #0x1c]
               	cmp	x16, #0x0
               	b.gt	<addr>
               	mov	x16, x9
               	b	<addr>
               	ldr	x16, [x17]
               	add	x16, x16, #0xf
               	and	x16, x16, #0xfffffffffffffff0
               	add	x9, x16, #0x10
               	str	x9, [x17]
               	ldr	x9, [sp], #0x10
               	mov	x4, x16
               	ldr	q2, [x4]
               	scvtf	d3, x3
               	fadd	d1, d3, d1
               	umov	w3, v2.b[3]
               	scvtf	d2, x3
               	fadd	d1, d1, d2
               	fadd	d0, d0, d1
               	add	x0, x0, #0x1
               	ldrsw	x3, [x29, #0x10]
               	cmp	w0, w3
               	b.lt	<addr>
               	mov	x0, sp
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	add	sp, sp, #0xc0
               	ret

<bank_edge>:
               	sub	sp, sp, #0xc0
               	str	x0, [sp]
               	str	x1, [sp, #0x8]
               	str	x2, [sp, #0x10]
               	str	x3, [sp, #0x18]
               	str	x4, [sp, #0x20]
               	str	x5, [sp, #0x28]
               	str	x6, [sp, #0x30]
               	str	x7, [sp, #0x38]
               	str	q0, [sp, #0x40]
               	str	q1, [sp, #0x50]
               	str	q2, [sp, #0x60]
               	str	q3, [sp, #0x70]
               	str	q4, [sp, #0x80]
               	str	q5, [sp, #0x90]
               	str	q6, [sp, #0xa0]
               	str	q7, [sp, #0xb0]
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x20
               	mov	x0, #0x0                // =0
               	mov	x1, sp
               	add	x2, x29, #0x10
               	mov	x16, x1
               	add	x17, x29, #0xd0
               	str	x17, [x16]
               	add	x17, x29, #0x50
               	str	x17, [x16, #0x8]
               	add	x17, x29, #0xd0
               	str	x17, [x16, #0x10]
               	mov	x17, #-0x38             // =-56
               	str	w17, [x16, #0x18]
               	mov	x17, #-0x80             // =-128
               	str	w17, [x16, #0x1c]
               	movi	d0, #0000000000000000
               	ldrsw	x2, [x29, #0x10]
               	cmp	w0, w2
               	b.ge	<addr>
               	mov	x17, x1
               	str	x9, [sp, #-0x10]!
               	ldrsw	x16, [x17, #0x1c]
               	cmp	x16, #0x0
               	b.ge	<addr>
               	ldr	x9, [x17, #0x10]
               	add	x9, x9, x16
               	add	x16, x16, #0x10
               	str	w16, [x17, #0x1c]
               	cmp	x16, #0x0
               	b.gt	<addr>
               	mov	x16, x9
               	b	<addr>
               	ldr	x16, [x17]
               	add	x9, x16, #0x8
               	str	x9, [x17]
               	ldr	x9, [sp], #0x10
               	mov	x2, x16
               	ldr	d2, [x2]
               	mov	x17, x1
               	str	x9, [sp, #-0x10]!
               	ldrsw	x16, [x17, #0x1c]
               	cmp	x16, #0x0
               	b.ge	<addr>
               	ldr	x9, [x17, #0x10]
               	add	x9, x9, x16
               	add	x16, x16, #0x10
               	str	w16, [x17, #0x1c]
               	cmp	x16, #0x0
               	b.gt	<addr>
               	mov	x16, x9
               	b	<addr>
               	ldr	x16, [x17]
               	add	x9, x16, #0x8
               	str	x9, [x17]
               	ldr	x9, [sp], #0x10
               	mov	x2, x16
               	ldr	d1, [x2]
               	umov	w2, v1.b[0]
               	umov	w3, v1.b[7]
               	add	x2, x2, x3
               	sxtw	x2, w2
               	scvtf	d1, x2
               	fadd	d1, d2, d1
               	fadd	d0, d0, d1
               	add	x0, x0, #0x1
               	ldrsw	x2, [x29, #0x10]
               	cmp	w0, w2
               	b.lt	<addr>
               	mov	x0, sp
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	add	sp, sp, #0xc0
               	ret

<ramp>:
               	and	x0, x0, #0xff
               	mov	v0.b[0], w0
               	add	x1, x0, #0x1
               	and	x1, x1, #0xff
               	mov	v0.b[1], w1
               	add	x1, x0, #0x2
               	and	x1, x1, #0xff
               	mov	v0.b[2], w1
               	add	x1, x0, #0x3
               	and	x1, x1, #0xff
               	mov	v0.b[3], w1
               	add	x1, x0, #0x4
               	and	x1, x1, #0xff
               	mov	v0.b[4], w1
               	add	x1, x0, #0x5
               	and	x1, x1, #0xff
               	mov	v0.b[5], w1
               	add	x1, x0, #0x6
               	and	x1, x1, #0xff
               	mov	v0.b[6], w1
               	add	x1, x0, #0x7
               	and	x1, x1, #0xff
               	mov	v0.b[7], w1
               	add	x1, x0, #0x8
               	and	x1, x1, #0xff
               	mov	v0.b[8], w1
               	add	x1, x0, #0x9
               	and	x1, x1, #0xff
               	mov	v0.b[9], w1
               	add	x1, x0, #0xa
               	and	x1, x1, #0xff
               	mov	v0.b[10], w1
               	add	x1, x0, #0xb
               	and	x1, x1, #0xff
               	mov	v0.b[11], w1
               	add	x1, x0, #0xc
               	and	x1, x1, #0xff
               	mov	v0.b[12], w1
               	add	x1, x0, #0xd
               	and	x1, x1, #0xff
               	mov	v0.b[13], w1
               	add	x1, x0, #0xe
               	and	x1, x1, #0xff
               	mov	v0.b[14], w1
               	add	x0, x0, #0xf
               	and	x0, x0, #0xff
               	mov	v0.b[15], w0
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x100
               	mov	x0, #0x1                // =1
               	bl	<addr>
               	str	q0, [sp, #0x20]
               	mov	x0, #0x3                // =3
               	bl	<addr>
               	str	q0, [sp, #0x30]
               	add	x7, sp, #0x30
               	add	x0, sp, #0x20
               	ldr	q0, [x0]
               	ldr	q1, [x7]
               	mov	x0, #0x2                // =2
               	bl	<addr>
               	cmp	w0, #0x26
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	mov	x0, #0x2                // =2
               	bl	<addr>
               	str	q0, [sp, #0x50]
               	mov	x0, #0x3                // =3
               	bl	<addr>
               	str	q0, [sp, #0x60]
               	mov	x0, #0x4                // =4
               	bl	<addr>
               	str	q0, [sp, #0x70]
               	mov	x0, #0x5                // =5
               	bl	<addr>
               	str	q0, [sp, #0x80]
               	mov	x0, #0x6                // =6
               	bl	<addr>
               	str	q0, [sp, #0x90]
               	mov	x0, #0x7                // =7
               	bl	<addr>
               	str	q0, [sp, #0xa0]
               	mov	x0, #0x8                // =8
               	bl	<addr>
               	str	q0, [sp, #0xb0]
               	mov	x0, #0x9                // =9
               	bl	<addr>
               	str	q0, [sp, #0x20]
               	mov	x0, #0xa                // =10
               	bl	<addr>
               	str	q0, [sp, #0x30]
               	add	x7, sp, #0x30
               	add	x0, sp, #0x40
               	add	x1, sp, #0x50
               	add	x2, sp, #0x60
               	add	x3, sp, #0x70
               	add	x4, sp, #0x80
               	add	x5, sp, #0x90
               	add	x6, sp, #0xa0
               	add	x8, sp, #0xb0
               	add	x9, sp, #0x20
               	mov	x16, x9
               	ldr	x17, [x16]
               	str	x17, [sp]
               	ldr	x17, [x16, #0x8]
               	str	x17, [sp, #0x8]
               	mov	x16, x7
               	ldr	x17, [x16]
               	str	x17, [sp, #0x10]
               	ldr	x17, [x16, #0x8]
               	str	x17, [sp, #0x18]
               	ldr	q0, [x0]
               	ldr	q1, [x1]
               	ldr	q2, [x2]
               	ldr	q3, [x3]
               	ldr	q4, [x4]
               	ldr	q5, [x5]
               	ldr	q6, [x6]
               	ldr	q7, [x8]
               	mov	x0, #0xa                // =10
               	bl	<addr>
               	cmp	w0, #0x104
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x7, sp, #0xf8
               	mov	x0, #0x605              // =1541
               	strh	w0, [sp, #0xf8]
               	mov	x0, #0x807              // =2055
               	strh	w0, [sp, #0xfa]
               	mov	x0, #0xa09              // =2569
               	strh	w0, [sp, #0xfc]
               	mov	x0, #0xc0b              // =3083
               	strh	w0, [sp, #0xfe]
               	ldr	d0, [x7]
               	mov	x0, #0x1                // =1
               	bl	<addr>
               	cmp	w0, #0x11
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0xa                // =10
               	bl	<addr>
               	str	q0, [sp, #0x20]
               	mov	x0, #0x14               // =20
               	bl	<addr>
               	str	q0, [sp, #0x30]
               	add	x7, sp, #0x30
               	fmov	d0, #0.50000000
               	add	x0, sp, #0x20
               	fmov	d2, #0.25000000
               	ldr	q1, [x0]
               	ldr	q3, [x7]
               	mov	x0, #0x2                // =2
               	mov	x1, #0x7                // =7
               	mov	x2, #0x9                // =9
               	bl	<addr>
               	adrp	x16, <page>
               	ldr	d1, [x16]
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret
               	fmov	d0, #0.25000000
               	add	x7, sp, #0xc8
               	mov	x0, #0x201              // =513
               	movk	x0, #0x403, lsl #16
               	movk	x0, #0x605, lsl #32
               	movk	x0, #0x807, lsl #48
               	str	x0, [sp, #0xc8]
               	fmov	d2, #0.50000000
               	add	x0, sp, #0xd0
               	mov	x1, #0x302              // =770
               	movk	x1, #0x504, lsl #16
               	movk	x1, #0x706, lsl #32
               	movk	x1, #0x908, lsl #48
               	str	x1, [sp, #0xd0]
               	fmov	d4, #0.75000000
               	add	x1, sp, #0xd8
               	mov	x2, #0x403              // =1027
               	movk	x2, #0x605, lsl #16
               	movk	x2, #0x807, lsl #32
               	movk	x2, #0xa09, lsl #48
               	str	x2, [sp, #0xd8]
               	fmov	d6, #1.00000000
               	add	x2, sp, #0xe0
               	mov	x3, #0x504              // =1284
               	movk	x3, #0x706, lsl #16
               	movk	x3, #0x908, lsl #32
               	movk	x3, #0xb0a, lsl #48
               	str	x3, [sp, #0xe0]
               	fmov	d1, #1.25000000
               	add	x3, sp, #0xe8
               	mov	x4, #0x605              // =1541
               	movk	x4, #0x807, lsl #16
               	movk	x4, #0xa09, lsl #32
               	movk	x4, #0xc0b, lsl #48
               	str	x4, [sp, #0xe8]
               	fmov	d3, #1.50000000
               	add	x4, sp, #0xf8
               	mov	x5, #0x706              // =1798
               	movk	x5, #0x908, lsl #16
               	movk	x5, #0xb0a, lsl #32
               	movk	x5, #0xd0c, lsl #48
               	str	x5, [sp, #0xf8]
               	str	d1, [sp]
               	str	d3, [sp, #0x10]
               	mov	x16, x3
               	ldr	x17, [x16]
               	str	x17, [sp, #0x8]
               	mov	x16, x4
               	ldr	x17, [x16]
               	str	x17, [sp, #0x18]
               	ldr	d1, [x7]
               	ldr	d3, [x0]
               	ldr	d5, [x1]
               	ldr	d7, [x2]
               	mov	x0, #0x6                // =6
               	bl	<addr>
               	adrp	x16, <page>
               	ldr	d1, [x16, #0x8]
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret
