
loop_idiom_transfer.aarch64:	file format elf64-littleaarch64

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
               	sub	sp, sp, #0x40
               	mov	x1, sp
               	mov	x0, #0x7f7f7f7f7f7f7f7f // =9187201950435737471
               	stp	x0, x0, [sp, #0x10]
               	stp	x0, x0, [sp, #0x20]
               	stp	x0, x0, [sp, #0x30]
               	mov	x0, #0x202020202020202  // =144680345676153346
               	stp	x0, x0, [sp]
               	mov	x0, #0x0                // =0
               	ldrb	w2, [x1, x0]
               	cmp	w2, #0x2
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	ldrb	w0, [sp, #0x10]
               	cmp	w0, #0x7f
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, sp
               	mov	x0, #0x7f7f7f7f7f7f7f7f // =9187201950435737471
               	stp	x0, x0, [sp]
               	stp	x0, x0, [sp, #0x10]
               	stp	x0, x0, [sp, #0x20]
               	stp	x0, x0, [sp, #0x30]
               	mov	x0, #0x0                // =0
               	ldrb	w2, [x1, x0]
               	cmp	w2, #0x7f
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x40
               	b.lt	<addr>
               	mov	x1, sp
               	mov	x0, #0x7f7f7f7f7f7f7f7f // =9187201950435737471
               	stp	x0, x0, [sp]
               	stp	x0, x0, [sp, #0x10]
               	stp	x0, x0, [sp, #0x20]
               	stp	x0, x0, [sp, #0x30]
               	mov	x0, #0x0                // =0
               	ldrb	w2, [x1, x0]
               	cmp	w2, #0x7f
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x40
               	b.lt	<addr>
               	mov	x1, sp
               	mov	x0, #0x7f7f7f7f7f7f7f7f // =9187201950435737471
               	stp	x0, x0, [sp, #0x8]
               	stp	x0, x0, [sp, #0x18]
               	stp	x0, x0, [sp, #0x28]
               	str	x0, [sp, #0x38]
               	mov	x0, #0x303030303030303  // =217020518514230019
               	str	x0, [sp]
               	mov	x0, #0x303              // =771
               	movk	x0, #0x303, lsl #16
               	str	w0, [sp, #0x8]
               	mov	x0, #0x0                // =0
               	ldrb	w2, [x1, x0]
               	cmp	w2, #0x3
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0xc
               	b.lt	<addr>
               	ldrb	w0, [sp, #0xc]
               	cmp	w0, #0x7f
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, sp
               	mov	x0, #0x7f7f7f7f7f7f7f7f // =9187201950435737471
               	stp	x0, x0, [sp, #0x10]
               	stp	x0, x0, [sp, #0x20]
               	stp	x0, x0, [sp, #0x30]
               	mov	x0, #0x7f7f             // =32639
               	movk	x0, #0x7f7f, lsl #16
               	movk	x0, #0x505, lsl #32
               	movk	x0, #0x505, lsl #48
               	str	x0, [sp]
               	mov	x0, #0x505              // =1285
               	movk	x0, #0x505, lsl #16
               	movk	x0, #0x7f7f, lsl #32
               	movk	x0, #0x7f7f, lsl #48
               	str	x0, [sp, #0x8]
               	ldrb	w0, [sp, #0x3]
               	cmp	w0, #0x7f
               	b.ne	<addr>
               	add	x1, x1, #0x4
               	mov	x0, #0x0                // =0
               	ldrb	w2, [x1, x0]
               	cmp	w2, #0x5
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lt	<addr>
               	ldrb	w0, [sp, #0xc]
               	cmp	w0, #0x7f
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x0, #-0x1               // =-1
               	str	x0, [x1, #0x28]
               	str	x0, [x1, #0x30]
               	str	x0, [x1, #0x38]
               	stp	xzr, xzr, [x1]
               	stp	xzr, xzr, [x1, #0x10]
               	str	xzr, [x1, #0x20]
               	mov	x2, #0x0                // =0
               	mov	x0, x2
               	ldrsw	x3, [x1, x0, lsl #2]
               	cmp	w0, #0xa
               	mov	x17, #-0x1              // =-1
               	csel	x4, x2, x17, lt
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x1, #0x40               // =64
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	mov	x0, #0x0                // =0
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
               	movi	v2.16b, #0x1
               	movi	v3.2d, #0000000000000000
               	add	v4.16b, v0.16b, v2.16b
               	str	q4, [x2, x0]
               	str	q3, [x3, x0]
               	add	v0.16b, v0.16b, v1.16b
               	add	x0, x0, #0x10
               	cmp	x0, x1
               	b.ne	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	ldr	x16, [x0, #0x20]
               	str	x16, [x2, #0x20]
               	mov	x1, #0x0                // =0
               	mov	x0, x1
               	ldrb	w3, [x2, x0]
               	add	x4, x0, #0x1
               	cmp	w0, #0x28
               	csel	x4, x4, x1, lt
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x40
               	b.lt	<addr>
               	mov	x1, sp
               	stp	xzr, xzr, [x1]
               	stp	xzr, xzr, [x1, #0x10]
               	stp	xzr, xzr, [x1, #0x20]
               	stp	xzr, xzr, [x1, #0x30]
               	mov	x0, #0x101010101010101  // =72340172838076673
               	str	x0, [sp]
               	mov	x0, #0x1                // =1
               	strb	w0, [sp, #0x8]
               	mov	x0, #0x0                // =0
               	ldrb	w2, [x1, x0]
               	cmp	w2, #0x1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x9
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x9                // =9
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x7                // =7
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x6                // =6
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
