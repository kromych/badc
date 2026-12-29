
arm_neon_structure_loads_and_stores_on_seeded_bytes.aarch64:	file format elf64-littleaarch64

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

<mix>:
               	mov	x2, #0x0                // =0
               	mov	x4, #0x1b3              // =435
               	movk	x4, #0x100, lsl #32
               	adrp	x3, <page>
               	cmp	x2, x1
               	b.hs	<addr>
               	ldr	x5, [x3, #0x18]
               	ldrb	w6, [x0, x2]
               	eor	x5, x5, x6
               	mul	x5, x5, x4
               	str	x5, [x3, #0x18]
               	add	x2, x2, #0x1
               	cmp	x2, x1
               	b.lo	<addr>
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x1, lsl #12   // =0x1000
               	str	xzr, [sp]
               	sub	sp, sp, #0x1, lsl #12   // =0x1000
               	str	xzr, [sp]
               	sub	sp, sp, #0x1, lsl #12   // =0x1000
               	str	xzr, [sp]
               	sub	sp, sp, #0x1, lsl #12   // =0x1000
               	str	xzr, [sp]
               	sub	sp, sp, #0xc80
               	stp	x20, x21, [sp]
               	stp	x22, x23, [sp, #0x10]
               	stp	x24, x25, [sp, #0x20]
               	stp	x26, x27, [sp, #0x30]
               	str	x28, [sp, #0x40]
               	mov	x22, #0x0               // =0
               	mov	x1, #0x0                // =0
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	adrp	x2, <page>
               	ldr	x0, [x2, #0x10]
               	eor	x0, x0, x0, lsl #13
               	eor	x0, x0, x0, lsr #7
               	eor	x0, x0, x0, lsl #17
               	str	x0, [x2, #0x10]
               	strb	w0, [x3, x1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x200
               	b.lt	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x0                // =0
               	mov	x2, #0x200              // =512
               	bl	<addr>
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	ldr	d1, [x3]
               	ldr	d0, [x3, #0x8]
               	uzp1	v2.8b, v1.8b, v0.8b
               	uzp2	v1.8b, v1.8b, v0.8b
               	str	d2, [sp, #0x3470]
               	str	d1, [sp, #0x3478]
               	add	x1, x3, #0x1
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x800
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0x800
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x480
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldrsb	x2, [x3, #0x3]
               	ldr	x16, [sp, #0x3258]
               	and	x1, x16, #0xffffffffffffff00
               	and	x0, x2, #0xff
               	orr	x0, x1, x0
               	and	x1, x0, #0xffffffffffff00ff
               	and	x0, x2, #0xff
               	orr	x0, x1, x0, lsl #8
               	and	x1, x0, #0xffffffffff00ffff
               	and	x0, x2, #0xff
               	orr	x0, x1, x0, lsl #16
               	and	x1, x0, #0xffffffff00ffffff
               	and	x0, x2, #0xff
               	orr	x0, x1, x0, lsl #24
               	ldrsb	x2, [x3, #0x3]
               	and	x1, x0, #0xffffff00ffffffff
               	and	x0, x2, #0xff
               	orr	x0, x1, x0, lsl #32
               	and	x1, x0, #0xffff00ffffffffff
               	and	x0, x2, #0xff
               	orr	x0, x1, x0, lsl #40
               	and	x1, x0, #0xff00ffffffffffff
               	and	x0, x2, #0xff
               	orr	x0, x1, x0, lsl #48
               	and	x0, x0, #0xffffffffffffff
               	orr	x4, x0, x2, lsl #56
               	ldrsb	x2, [x3, #0x4]
               	ldr	x16, [sp, #0x3250]
               	and	x1, x16, #0xffffffffffffff00
               	and	x0, x2, #0xff
               	orr	x0, x1, x0
               	and	x1, x0, #0xffffffffffff00ff
               	and	x0, x2, #0xff
               	orr	x0, x1, x0, lsl #8
               	and	x1, x0, #0xffffffffff00ffff
               	and	x0, x2, #0xff
               	orr	x0, x1, x0, lsl #16
               	and	x1, x0, #0xffffffff00ffffff
               	and	x0, x2, #0xff
               	orr	x0, x1, x0, lsl #24
               	ldrsb	x2, [x3, #0x4]
               	and	x1, x0, #0xffffff00ffffffff
               	and	x0, x2, #0xff
               	orr	x0, x1, x0, lsl #32
               	and	x1, x0, #0xffff00ffffffffff
               	and	x0, x2, #0xff
               	orr	x0, x1, x0, lsl #40
               	and	x1, x0, #0xff00ffffffffffff
               	and	x0, x2, #0xff
               	orr	x0, x1, x0, lsl #48
               	and	x0, x0, #0xffffffffffffff
               	orr	x2, x0, x2, lsl #56
               	str	x4, [sp, #0x3490]
               	str	x2, [sp, #0x3498]
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0x470
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x4b0
               	str	x4, [sp, #0x3258]
               	str	x2, [sp, #0x3250]
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x3, x3, #0x5
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x4b0
               	add	x2, x0, x1, lsl #3
               	ldrsb	x0, [x3, x1]
               	strb	w0, [x2, #0x7]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0x4b0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x4a0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0x4a0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x830
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	d1, [sp, #0x34a0]
               	ldr	d0, [sp, #0x34a8]
               	zip1	v0.8b, v1.8b, v0.8b
               	str	d0, [x5]
               	ldr	d1, [sp, #0x3830]
               	ldr	d0, [sp, #0x3838]
               	zip2	v0.8b, v1.8b, v0.8b
               	str	d0, [x5, #0x8]
               	add	x2, x5, #0x10
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0x490
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x840
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x840
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0x480
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x4c0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x3, x5, #0x20
               	mov	x1, #0x0                // =0
               	add	x2, sp, #0x3, lsl #12   // =0x3000
               	add	x2, x2, #0x4c0
               	lsl	x0, x1, #3
               	ldrsb	x0, [x2, x0]
               	strb	w0, [x3, x1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x1, #0x0                // =0
               	adrp	x3, <page>
               	ldr	x2, [x3, #0x18]
               	ldrb	w0, [x4, x1]
               	eor	x0, x2, x0
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x3, #0x18]
               	add	x1, x1, #0x1
               	cmp	w1, #0x200
               	b.lo	<addr>
               	add	x4, sp, #0x3, lsl #12   // =0x3000
               	add	x4, x4, #0x470
               	mov	x1, #0x0                // =0
               	adrp	x3, <page>
               	ldr	x2, [x3, #0x18]
               	ldrb	w0, [x4, x1]
               	eor	x0, x2, x0
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x3, #0x18]
               	add	x1, x1, #0x1
               	cmp	w1, #0x10
               	b.lo	<addr>
               	add	x4, sp, #0x3, lsl #12   // =0x3000
               	add	x4, x4, #0x480
               	mov	x1, #0x0                // =0
               	adrp	x3, <page>
               	ldr	x2, [x3, #0x18]
               	ldrb	w0, [x4, x1]
               	eor	x0, x2, x0
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x3, #0x18]
               	add	x1, x1, #0x1
               	cmp	w1, #0x10
               	b.lo	<addr>
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x1, #0x0                // =0
               	sub	x2, x29, #0xda8
               	add	x0, x1, x1, lsl #1
               	ldrsb	x0, [x3, x0]
               	strb	w0, [x2, x1]
               	sub	x0, x29, #0xda8
               	add	x2, x0, #0x8
               	add	x0, x1, x1, lsl #1
               	add	x0, x0, #0x1
               	ldrsb	x0, [x3, x0]
               	strb	w0, [x2, x1]
               	sub	x0, x29, #0xda8
               	add	x2, x0, #0x10
               	add	x0, x1, x1, lsl #1
               	add	x0, x0, #0x2
               	ldrsb	x0, [x3, x0]
               	strb	w0, [x2, x1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x8
               	b.lt	<addr>
               	ldr	x0, [sp, #0x3ed8]
               	ldr	x1, [sp, #0x3ee0]
               	ldr	x2, [sp, #0x3ee8]
               	str	x0, [sp, #0x39b0]
               	str	x1, [sp, #0x39b8]
               	str	x2, [sp, #0x39c0]
               	add	x1, x3, #0x1
               	sub	x0, x29, #0xdf0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	sub	x1, x29, #0xdf0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x9c8
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	ldrsb	x2, [x3, #0x3]
               	ldr	x16, [sp, #0x3270]
               	and	x1, x16, #0xffffffffffffff00
               	and	x0, x2, #0xff
               	orr	x0, x1, x0
               	and	x1, x0, #0xffffffffffff00ff
               	and	x0, x2, #0xff
               	orr	x0, x1, x0, lsl #8
               	and	x1, x0, #0xffffffffff00ffff
               	and	x0, x2, #0xff
               	orr	x0, x1, x0, lsl #16
               	and	x1, x0, #0xffffffff00ffffff
               	and	x0, x2, #0xff
               	orr	x0, x1, x0, lsl #24
               	ldrsb	x2, [x3, #0x3]
               	and	x1, x0, #0xffffff00ffffffff
               	and	x0, x2, #0xff
               	orr	x0, x1, x0, lsl #32
               	and	x1, x0, #0xffff00ffffffffff
               	and	x0, x2, #0xff
               	orr	x0, x1, x0, lsl #40
               	and	x1, x0, #0xff00ffffffffffff
               	and	x0, x2, #0xff
               	orr	x0, x1, x0, lsl #48
               	and	x0, x0, #0xffffffffffffff
               	orr	x6, x0, x2, lsl #56
               	ldrsb	x2, [x3, #0x4]
               	ldr	x16, [sp, #0x3268]
               	and	x1, x16, #0xffffffffffffff00
               	and	x0, x2, #0xff
               	orr	x0, x1, x0
               	and	x1, x0, #0xffffffffffff00ff
               	and	x0, x2, #0xff
               	orr	x0, x1, x0, lsl #8
               	and	x1, x0, #0xffffffffff00ffff
               	and	x0, x2, #0xff
               	orr	x0, x1, x0, lsl #16
               	and	x1, x0, #0xffffffff00ffffff
               	and	x0, x2, #0xff
               	orr	x0, x1, x0, lsl #24
               	ldrsb	x2, [x3, #0x4]
               	and	x1, x0, #0xffffff00ffffffff
               	and	x0, x2, #0xff
               	orr	x0, x1, x0, lsl #32
               	and	x1, x0, #0xffff00ffffffffff
               	and	x0, x2, #0xff
               	orr	x0, x1, x0, lsl #40
               	and	x1, x0, #0xff00ffffffffffff
               	and	x0, x2, #0xff
               	orr	x0, x1, x0, lsl #48
               	and	x0, x0, #0xffffffffffffff
               	orr	x5, x0, x2, lsl #56
               	ldrsb	x2, [x3, #0x5]
               	ldr	x16, [sp, #0x3260]
               	and	x1, x16, #0xffffffffffffff00
               	and	x0, x2, #0xff
               	orr	x0, x1, x0
               	and	x1, x0, #0xffffffffffff00ff
               	and	x0, x2, #0xff
               	orr	x0, x1, x0, lsl #8
               	and	x1, x0, #0xffffffffff00ffff
               	and	x0, x2, #0xff
               	orr	x0, x1, x0, lsl #16
               	and	x1, x0, #0xffffffff00ffffff
               	and	x0, x2, #0xff
               	orr	x0, x1, x0, lsl #24
               	ldrsb	x2, [x3, #0x5]
               	and	x1, x0, #0xffffff00ffffffff
               	and	x0, x2, #0xff
               	orr	x0, x1, x0, lsl #32
               	and	x1, x0, #0xffff00ffffffffff
               	and	x0, x2, #0xff
               	orr	x0, x1, x0, lsl #40
               	and	x1, x0, #0xff00ffffffffffff
               	and	x0, x2, #0xff
               	orr	x0, x1, x0, lsl #48
               	and	x0, x0, #0xffffffffffffff
               	orr	x2, x0, x2, lsl #56
               	str	x6, [sp, #0x39e0]
               	str	x5, [sp, #0x39e8]
               	str	x2, [sp, #0x39f0]
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0x9b0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0xa10
               	str	x6, [sp, #0x3270]
               	str	x5, [sp, #0x3268]
               	str	x2, [sp, #0x3260]
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	add	x3, x3, #0x5
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0xa10
               	add	x2, x0, x1, lsl #3
               	ldrsb	x0, [x3, x1]
               	strb	w0, [x2, #0x7]
               	add	x1, x1, #0x1
               	cmp	w1, #0x3
               	b.lt	<addr>
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0xa10
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x9f8
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0x9f8
               	sub	x0, x29, #0xd90
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	mov	x1, #0x0                // =0
               	add	x2, x1, x1, lsl #1
               	sub	x0, x29, #0xd90
               	ldrsb	x0, [x0, x1]
               	strb	w0, [x4, x2]
               	add	x0, x1, x1, lsl #1
               	add	x2, x0, #0x1
               	sub	x0, x29, #0xd90
               	add	x0, x0, #0x8
               	ldrsb	x0, [x0, x1]
               	strb	w0, [x4, x2]
               	add	x0, x1, x1, lsl #1
               	add	x2, x0, #0x2
               	sub	x0, x29, #0xd90
               	add	x0, x0, #0x10
               	ldrsb	x0, [x0, x1]
               	strb	w0, [x4, x2]
               	add	x1, x1, #0x1
               	cmp	w1, #0x8
               	b.lt	<addr>
               	add	x2, x4, #0x18
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0x9e0
               	sub	x0, x29, #0xd78
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	sub	x0, x29, #0xd78
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldr	x16, [x0, #0x10]
               	str	x16, [x2, #0x10]
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0x9c8
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0xa28
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	add	x3, x4, #0x30
               	mov	x1, #0x0                // =0
               	add	x2, sp, #0x3, lsl #12   // =0x3000
               	add	x2, x2, #0xa28
               	lsl	x0, x1, #3
               	ldrsb	x0, [x2, x0]
               	strb	w0, [x3, x1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x3
               	b.lt	<addr>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x1, #0x0                // =0
               	adrp	x3, <page>
               	ldr	x2, [x3, #0x18]
               	ldrb	w0, [x4, x1]
               	eor	x0, x2, x0
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x3, #0x18]
               	add	x1, x1, #0x1
               	cmp	w1, #0x200
               	b.lo	<addr>
               	add	x4, sp, #0x3, lsl #12   // =0x3000
               	add	x4, x4, #0x9b0
               	mov	x1, #0x0                // =0
               	adrp	x3, <page>
               	ldr	x2, [x3, #0x18]
               	ldrb	w0, [x4, x1]
               	eor	x0, x2, x0
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x3, #0x18]
               	add	x1, x1, #0x1
               	cmp	w1, #0x18
               	b.lo	<addr>
               	add	x4, sp, #0x3, lsl #12   // =0x3000
               	add	x4, x4, #0x9c8
               	mov	x1, #0x0                // =0
               	adrp	x3, <page>
               	ldr	x2, [x3, #0x18]
               	ldrb	w0, [x4, x1]
               	eor	x0, x2, x0
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x3, #0x18]
               	add	x1, x1, #0x1
               	cmp	w1, #0x18
               	b.lo	<addr>
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	adrp	x6, <page>
               	add	x6, x6, <lo12>
               	ldr	d2, [x5]
               	ldr	d0, [x5, #0x8]
               	ldr	d3, [x5, #0x10]
               	ldr	d1, [x5, #0x18]
               	uzp1	v4.8b, v2.8b, v0.8b
               	uzp2	v2.8b, v2.8b, v0.8b
               	uzp1	v0.8b, v3.8b, v1.8b
               	uzp2	v1.8b, v3.8b, v1.8b
               	uzp1	v6.8b, v4.8b, v0.8b
               	uzp1	v5.8b, v2.8b, v1.8b
               	uzp2	v3.8b, v4.8b, v0.8b
               	uzp2	v1.8b, v2.8b, v1.8b
               	str	d6, [sp, #0x4100]
               	str	d5, [sp, #0x4108]
               	str	d3, [sp, #0x4110]
               	str	d1, [sp, #0x4118]
               	add	x1, x5, #0x1
               	sub	x0, x29, #0x420
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	sub	x1, x29, #0x420
               	sub	x0, x29, #0xb60
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x3, x5, #0x3
               	mov	x0, #0x0                // =0
               	sub	x4, x29, #0x360
               	lsl	x2, x0, #3
               	ldrsb	x1, [x3, x0]
               	strb	w1, [x4, x2]
               	sub	x1, x29, #0x360
               	add	x2, x1, x0, lsl #3
               	ldrsb	x1, [x3, x0]
               	strb	w1, [x2, #0x1]
               	sub	x1, x29, #0x360
               	add	x2, x1, x0, lsl #3
               	ldrsb	x1, [x3, x0]
               	strb	w1, [x2, #0x2]
               	sub	x1, x29, #0x360
               	add	x2, x1, x0, lsl #3
               	ldrsb	x1, [x3, x0]
               	strb	w1, [x2, #0x3]
               	sub	x1, x29, #0x360
               	add	x2, x1, x0, lsl #3
               	ldrsb	x1, [x3, x0]
               	strb	w1, [x2, #0x4]
               	sub	x1, x29, #0x360
               	add	x2, x1, x0, lsl #3
               	ldrsb	x1, [x3, x0]
               	strb	w1, [x2, #0x5]
               	sub	x1, x29, #0x360
               	add	x2, x1, x0, lsl #3
               	ldrsb	x1, [x3, x0]
               	strb	w1, [x2, #0x6]
               	sub	x1, x29, #0x360
               	add	x2, x1, x0, lsl #3
               	ldrsb	x1, [x3, x0]
               	strb	w1, [x2, #0x7]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	ldr	x0, [sp, #0x4920]
               	ldr	x1, [sp, #0x4928]
               	ldr	x2, [sp, #0x4930]
               	ldr	x3, [sp, #0x4938]
               	str	x0, [sp, #0x4140]
               	str	x1, [sp, #0x4148]
               	str	x2, [sp, #0x4150]
               	str	x3, [sp, #0x4158]
               	sub	x1, x29, #0xb80
               	sub	x0, x29, #0xb00
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x3, x5, #0x5
               	mov	x1, #0x0                // =0
               	sub	x0, x29, #0xb00
               	add	x2, x0, x1, lsl #3
               	ldrsb	x0, [x3, x1]
               	strb	w0, [x2, #0x7]
               	add	x1, x1, #0x1
               	cmp	w1, #0x4
               	b.lt	<addr>
               	sub	x1, x29, #0xb00
               	sub	x0, x29, #0xb20
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	sub	x1, x29, #0xb20
               	sub	x0, x29, #0x340
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldr	d1, [sp, #0x4160]
               	ldr	d0, [sp, #0x4170]
               	zip1	v3.8b, v1.8b, v0.8b
               	ldr	d1, [sp, #0x4940]
               	ldr	d0, [sp, #0x4950]
               	zip2	v4.8b, v1.8b, v0.8b
               	ldr	d1, [sp, #0x4948]
               	ldr	d0, [sp, #0x4958]
               	zip1	v2.8b, v1.8b, v0.8b
               	zip2	v1.8b, v1.8b, v0.8b
               	zip1	v0.8b, v3.8b, v2.8b
               	str	d0, [x6]
               	zip2	v0.8b, v3.8b, v2.8b
               	str	d0, [x6, #0x8]
               	zip1	v0.8b, v4.8b, v1.8b
               	str	d0, [x6, #0x10]
               	zip2	v0.8b, v4.8b, v1.8b
               	str	d0, [x6, #0x18]
               	add	x2, x6, #0x20
               	sub	x1, x29, #0xb40
               	sub	x0, x29, #0x320
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	sub	x0, x29, #0x320
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	sub	x1, x29, #0xb60
               	sub	x0, x29, #0xae0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x3, x6, #0x40
               	mov	x1, #0x0                // =0
               	sub	x2, x29, #0xae0
               	lsl	x0, x1, #3
               	ldrsb	x0, [x2, x0]
               	strb	w0, [x3, x1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x4
               	b.lt	<addr>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x1, #0x0                // =0
               	adrp	x3, <page>
               	ldr	x2, [x3, #0x18]
               	ldrb	w0, [x4, x1]
               	eor	x0, x2, x0
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x3, #0x18]
               	add	x1, x1, #0x1
               	cmp	w1, #0x200
               	b.lo	<addr>
               	sub	x4, x29, #0xb80
               	mov	x1, #0x0                // =0
               	adrp	x3, <page>
               	ldr	x2, [x3, #0x18]
               	ldrb	w0, [x4, x1]
               	eor	x0, x2, x0
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x3, #0x18]
               	add	x1, x1, #0x1
               	cmp	w1, #0x20
               	b.lo	<addr>
               	sub	x4, x29, #0xb60
               	mov	x1, #0x0                // =0
               	adrp	x3, <page>
               	ldr	x2, [x3, #0x18]
               	ldrb	w0, [x4, x1]
               	eor	x0, x2, x0
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x3, #0x18]
               	add	x1, x1, #0x1
               	cmp	w1, #0x20
               	b.lo	<addr>
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	adrp	x6, <page>
               	add	x6, x6, <lo12>
               	ldr	q1, [x5]
               	ldr	q0, [x5, #0x10]
               	uzp1	v2.16b, v1.16b, v0.16b
               	uzp2	v1.16b, v1.16b, v0.16b
               	str	q2, [sp, #0x50]
               	str	q1, [sp, #0x60]
               	add	x1, x5, #0x1
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xba0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0xba0
               	add	x0, sp, #0x70
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x2, x5, #0x3
               	mov	x0, #0x0                // =0
               	add	x4, sp, #0x1, lsl #12   // =0x1000
               	add	x4, x4, #0xfc0
               	lsl	x3, x0, #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x4, x3]
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0xfc0
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0x1]
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0xfc0
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0x2]
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0xfc0
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0x3]
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0xfc0
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0x4]
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0xfc0
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0x5]
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0xfc0
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0x6]
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0xfc0
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0x7]
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0xfc0
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0x8]
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0xfc0
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0x9]
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0xfc0
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0xa]
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0xfc0
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0xb]
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0xfc0
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0xc]
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0xfc0
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0xd]
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0xfc0
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0xe]
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0xfc0
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0xf]
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	ldr	q0, [sp, #0x1fc0]
               	ldr	q1, [sp, #0x1fd0]
               	str	q0, [sp, #0x90]
               	str	q1, [sp, #0xa0]
               	add	x1, sp, #0x50
               	add	x0, sp, #0xb0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x3, x5, #0x5
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0xb0
               	add	x2, x0, x1, lsl #4
               	ldrsb	x0, [x3, x1]
               	strb	w0, [x2, #0xf]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	ldr	q2, [sp, #0xb0]
               	ldr	q1, [sp, #0xc0]
               	zip1	v0.16b, v2.16b, v1.16b
               	str	q0, [x6]
               	zip2	v0.16b, v2.16b, v1.16b
               	str	q0, [x6, #0x10]
               	add	x2, x6, #0x20
               	add	x1, sp, #0x90
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xfe0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xfe0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	add	x1, sp, #0x70
               	add	x0, sp, #0xd0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x3, x6, #0x40
               	mov	x1, #0x0                // =0
               	add	x2, sp, #0xd0
               	lsl	x0, x1, #4
               	ldrsb	x0, [x2, x0]
               	strb	w0, [x3, x1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x1, #0x0                // =0
               	adrp	x3, <page>
               	ldr	x2, [x3, #0x18]
               	ldrb	w0, [x4, x1]
               	eor	x0, x2, x0
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x3, #0x18]
               	add	x1, x1, #0x1
               	cmp	w1, #0x200
               	b.lo	<addr>
               	add	x4, sp, #0x50
               	mov	x1, #0x0                // =0
               	adrp	x3, <page>
               	ldr	x2, [x3, #0x18]
               	ldrb	w0, [x4, x1]
               	eor	x0, x2, x0
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x3, #0x18]
               	add	x1, x1, #0x1
               	cmp	w1, #0x20
               	b.lo	<addr>
               	add	x4, sp, #0x70
               	mov	x1, #0x0                // =0
               	adrp	x3, <page>
               	ldr	x2, [x3, #0x18]
               	ldrb	w0, [x4, x1]
               	eor	x0, x2, x0
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x3, #0x18]
               	add	x1, x1, #0x1
               	cmp	w1, #0x20
               	b.lo	<addr>
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	adrp	x6, <page>
               	add	x6, x6, <lo12>
               	mov	x1, #0x0                // =0
               	add	x2, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x1, x1, lsl #1
               	ldrsb	x0, [x5, x0]
               	strb	w0, [x2, x1]
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x2, x0, #0x10
               	add	x0, x1, x1, lsl #1
               	add	x0, x0, #0x1
               	ldrsb	x0, [x5, x0]
               	strb	w0, [x2, x1]
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x2, x0, #0x20
               	add	x0, x1, x1, lsl #1
               	add	x0, x0, #0x2
               	ldrsb	x0, [x5, x0]
               	strb	w0, [x2, x1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x10
               	b.lt	<addr>
               	ldr	q0, [sp, #0x2000]
               	ldr	q1, [sp, #0x2010]
               	ldr	q2, [sp, #0x2020]
               	str	q0, [sp, #0xf0]
               	str	q1, [sp, #0x100]
               	str	q2, [sp, #0x110]
               	add	x1, x5, #0x1
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xbc0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0xbc0
               	add	x0, sp, #0x120
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x2, x5, #0x3
               	mov	x0, #0x0                // =0
               	add	x4, sp, #0x2, lsl #12   // =0x2000
               	add	x4, x4, #0x30
               	lsl	x3, x0, #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x4, x3]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x30
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0x1]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x30
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0x2]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x30
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0x3]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x30
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0x4]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x30
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0x5]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x30
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0x6]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x30
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0x7]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x30
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0x8]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x30
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0x9]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x30
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0xa]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x30
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0xb]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x30
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0xc]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x30
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0xd]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x30
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0xe]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x30
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0xf]
               	add	x0, x0, #0x1
               	cmp	w0, #0x3
               	b.lt	<addr>
               	ldr	q0, [sp, #0x2030]
               	ldr	q1, [sp, #0x2040]
               	ldr	q2, [sp, #0x2050]
               	str	q0, [sp, #0x150]
               	str	q1, [sp, #0x160]
               	str	q2, [sp, #0x170]
               	add	x1, sp, #0xf0
               	add	x0, sp, #0x180
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x3, x5, #0x5
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x180
               	add	x2, x0, x1, lsl #4
               	ldrsb	x0, [x3, x1]
               	strb	w0, [x2, #0xf]
               	add	x1, x1, #0x1
               	cmp	w1, #0x3
               	b.lt	<addr>
               	add	x1, sp, #0x180
               	add	x0, sp, #0x1b0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x1, sp, #0x1b0
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x60
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	mov	x1, #0x0                // =0
               	add	x2, x1, x1, lsl #1
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x60
               	ldrsb	x0, [x0, x1]
               	strb	w0, [x6, x2]
               	add	x0, x1, x1, lsl #1
               	add	x2, x0, #0x1
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x60
               	add	x0, x0, #0x10
               	ldrsb	x0, [x0, x1]
               	strb	w0, [x6, x2]
               	add	x0, x1, x1, lsl #1
               	add	x2, x0, #0x2
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x60
               	add	x0, x0, #0x20
               	ldrsb	x0, [x0, x1]
               	strb	w0, [x6, x2]
               	add	x1, x1, #0x1
               	cmp	w1, #0x10
               	b.lt	<addr>
               	add	x2, x6, #0x30
               	add	x1, sp, #0x150
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x90
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x90
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x2, #0x20]
               	add	x1, sp, #0x120
               	add	x0, sp, #0x1e0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x3, x6, #0x60
               	mov	x1, #0x0                // =0
               	add	x2, sp, #0x1e0
               	lsl	x0, x1, #4
               	ldrsb	x0, [x2, x0]
               	strb	w0, [x3, x1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x3
               	b.lt	<addr>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x1, #0x0                // =0
               	adrp	x3, <page>
               	ldr	x2, [x3, #0x18]
               	ldrb	w0, [x4, x1]
               	eor	x0, x2, x0
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x3, #0x18]
               	add	x1, x1, #0x1
               	cmp	w1, #0x200
               	b.lo	<addr>
               	add	x4, sp, #0xf0
               	mov	x1, #0x0                // =0
               	adrp	x3, <page>
               	ldr	x2, [x3, #0x18]
               	ldrb	w0, [x4, x1]
               	eor	x0, x2, x0
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x3, #0x18]
               	add	x1, x1, #0x1
               	cmp	w1, #0x30
               	b.lo	<addr>
               	add	x4, sp, #0x120
               	mov	x1, #0x0                // =0
               	adrp	x3, <page>
               	ldr	x2, [x3, #0x18]
               	ldrb	w0, [x4, x1]
               	eor	x0, x2, x0
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x3, #0x18]
               	add	x1, x1, #0x1
               	cmp	w1, #0x30
               	b.lo	<addr>
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	adrp	x6, <page>
               	add	x6, x6, <lo12>
               	ldr	q2, [x5]
               	ldr	q0, [x5, #0x10]
               	ldr	q3, [x5, #0x20]
               	ldr	q1, [x5, #0x30]
               	uzp1	v4.16b, v2.16b, v0.16b
               	uzp2	v2.16b, v2.16b, v0.16b
               	uzp1	v0.16b, v3.16b, v1.16b
               	uzp2	v1.16b, v3.16b, v1.16b
               	uzp1	v6.16b, v4.16b, v0.16b
               	uzp1	v5.16b, v2.16b, v1.16b
               	uzp2	v3.16b, v4.16b, v0.16b
               	uzp2	v1.16b, v2.16b, v1.16b
               	str	q6, [sp, #0x210]
               	str	q5, [sp, #0x220]
               	str	q3, [sp, #0x230]
               	str	q1, [sp, #0x240]
               	add	x1, x5, #0x1
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xbf0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0xbf0
               	add	x0, sp, #0x250
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x2, x5, #0x3
               	mov	x0, #0x0                // =0
               	add	x4, sp, #0x2, lsl #12   // =0x2000
               	add	x4, x4, #0xc0
               	lsl	x3, x0, #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x4, x3]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0xc0
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0x1]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0xc0
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0x2]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0xc0
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0x3]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0xc0
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0x4]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0xc0
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0x5]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0xc0
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0x6]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0xc0
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0x7]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0xc0
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0x8]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0xc0
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0x9]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0xc0
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0xa]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0xc0
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0xb]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0xc0
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0xc]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0xc0
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0xd]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0xc0
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0xe]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0xc0
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0xf]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	ldr	q0, [sp, #0x20c0]
               	ldr	q1, [sp, #0x20d0]
               	ldr	q2, [sp, #0x20e0]
               	ldr	q3, [sp, #0x20f0]
               	str	q0, [sp, #0x290]
               	str	q1, [sp, #0x2a0]
               	str	q2, [sp, #0x2b0]
               	str	q3, [sp, #0x2c0]
               	add	x1, sp, #0x210
               	add	x0, sp, #0x2d0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x3, x5, #0x5
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x2d0
               	add	x2, x0, x1, lsl #4
               	ldrsb	x0, [x3, x1]
               	strb	w0, [x2, #0xf]
               	add	x1, x1, #0x1
               	cmp	w1, #0x4
               	b.lt	<addr>
               	ldr	q1, [sp, #0x2d0]
               	ldr	q3, [sp, #0x2e0]
               	ldr	q0, [sp, #0x2f0]
               	ldr	q2, [sp, #0x300]
               	zip1	v4.16b, v1.16b, v0.16b
               	zip2	v5.16b, v1.16b, v0.16b
               	zip1	v1.16b, v3.16b, v2.16b
               	zip2	v2.16b, v3.16b, v2.16b
               	zip1	v0.16b, v4.16b, v1.16b
               	str	q0, [x6]
               	zip2	v0.16b, v4.16b, v1.16b
               	str	q0, [x6, #0x10]
               	zip1	v0.16b, v5.16b, v2.16b
               	str	q0, [x6, #0x20]
               	zip2	v0.16b, v5.16b, v2.16b
               	str	q0, [x6, #0x30]
               	add	x2, x6, #0x40
               	add	x1, sp, #0x290
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x100
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x100
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x2, #0x20]
               	ldp	x16, x17, [x0, #0x30]
               	stp	x16, x17, [x2, #0x30]
               	add	x1, sp, #0x250
               	add	x0, sp, #0x310
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x3, x6, #0x80
               	mov	x1, #0x0                // =0
               	add	x2, sp, #0x310
               	lsl	x0, x1, #4
               	ldrsb	x0, [x2, x0]
               	strb	w0, [x3, x1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x4
               	b.lt	<addr>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x1, #0x0                // =0
               	adrp	x3, <page>
               	ldr	x2, [x3, #0x18]
               	ldrb	w0, [x4, x1]
               	eor	x0, x2, x0
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x3, #0x18]
               	add	x1, x1, #0x1
               	cmp	w1, #0x200
               	b.lo	<addr>
               	add	x4, sp, #0x210
               	mov	x1, #0x0                // =0
               	adrp	x3, <page>
               	ldr	x2, [x3, #0x18]
               	ldrb	w0, [x4, x1]
               	eor	x0, x2, x0
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x3, #0x18]
               	add	x1, x1, #0x1
               	cmp	w1, #0x40
               	b.lo	<addr>
               	add	x4, sp, #0x250
               	mov	x1, #0x0                // =0
               	adrp	x3, <page>
               	ldr	x2, [x3, #0x18]
               	ldrb	w0, [x4, x1]
               	eor	x0, x2, x0
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x3, #0x18]
               	add	x1, x1, #0x1
               	cmp	w1, #0x40
               	b.lo	<addr>
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	ldr	d1, [x3]
               	ldr	d0, [x3, #0x8]
               	uzp1	v2.8b, v1.8b, v0.8b
               	uzp2	v1.8b, v1.8b, v0.8b
               	str	d2, [sp, #0x34d0]
               	str	d1, [sp, #0x34d8]
               	add	x1, x3, #0x1
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x810
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0x810
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x4e0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldrb	w1, [x3, #0x3]
               	ldr	x16, [sp, #0x3280]
               	and	x0, x16, #0xffffffffffffff00
               	orr	x0, x0, x1
               	and	x0, x0, #0xffffffffffff00ff
               	orr	x0, x0, x1, lsl #8
               	and	x0, x0, #0xffffffffff00ffff
               	orr	x0, x0, x1, lsl #16
               	and	x0, x0, #0xffffffff00ffffff
               	orr	x0, x0, x1, lsl #24
               	and	x0, x0, #0xffffff00ffffffff
               	orr	x0, x0, x1, lsl #32
               	ldrb	w1, [x3, #0x3]
               	and	x0, x0, #0xffff00ffffffffff
               	orr	x0, x0, x1, lsl #40
               	and	x0, x0, #0xff00ffffffffffff
               	orr	x0, x0, x1, lsl #48
               	and	x0, x0, #0xffffffffffffff
               	orr	x4, x0, x1, lsl #56
               	ldrb	w1, [x3, #0x4]
               	ldr	x16, [sp, #0x3278]
               	and	x0, x16, #0xffffffffffffff00
               	orr	x0, x0, x1
               	and	x0, x0, #0xffffffffffff00ff
               	orr	x0, x0, x1, lsl #8
               	and	x0, x0, #0xffffffffff00ffff
               	orr	x0, x0, x1, lsl #16
               	and	x0, x0, #0xffffffff00ffffff
               	orr	x0, x0, x1, lsl #24
               	and	x0, x0, #0xffffff00ffffffff
               	orr	x0, x0, x1, lsl #32
               	ldrb	w1, [x3, #0x4]
               	and	x0, x0, #0xffff00ffffffffff
               	orr	x0, x0, x1, lsl #40
               	and	x0, x0, #0xff00ffffffffffff
               	orr	x0, x0, x1, lsl #48
               	and	x0, x0, #0xffffffffffffff
               	orr	x2, x0, x1, lsl #56
               	str	x4, [sp, #0x34f0]
               	str	x2, [sp, #0x34f8]
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0x4d0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x510
               	str	x4, [sp, #0x3280]
               	str	x2, [sp, #0x3278]
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x3, x3, #0x5
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x510
               	add	x2, x0, x1, lsl #3
               	ldrb	w0, [x3, x1]
               	strb	w0, [x2, #0x7]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0x510
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x500
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0x500
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x850
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	d1, [sp, #0x3500]
               	ldr	d0, [sp, #0x3508]
               	zip1	v0.8b, v1.8b, v0.8b
               	str	d0, [x5]
               	ldr	d1, [sp, #0x3850]
               	ldr	d0, [sp, #0x3858]
               	zip2	v0.8b, v1.8b, v0.8b
               	str	d0, [x5, #0x8]
               	add	x2, x5, #0x10
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0x4f0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x860
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x860
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0x4e0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x520
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x3, x5, #0x20
               	mov	x1, #0x0                // =0
               	add	x2, sp, #0x3, lsl #12   // =0x3000
               	add	x2, x2, #0x520
               	lsl	x0, x1, #3
               	ldrb	w0, [x2, x0]
               	strb	w0, [x3, x1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x1, #0x0                // =0
               	adrp	x3, <page>
               	ldr	x2, [x3, #0x18]
               	ldrb	w0, [x4, x1]
               	eor	x0, x2, x0
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x3, #0x18]
               	add	x1, x1, #0x1
               	cmp	w1, #0x200
               	b.lo	<addr>
               	add	x4, sp, #0x3, lsl #12   // =0x3000
               	add	x4, x4, #0x4d0
               	mov	x1, #0x0                // =0
               	adrp	x3, <page>
               	ldr	x2, [x3, #0x18]
               	ldrb	w0, [x4, x1]
               	eor	x0, x2, x0
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x3, #0x18]
               	add	x1, x1, #0x1
               	cmp	w1, #0x10
               	b.lo	<addr>
               	add	x4, sp, #0x3, lsl #12   // =0x3000
               	add	x4, x4, #0x4e0
               	mov	x1, #0x0                // =0
               	adrp	x3, <page>
               	ldr	x2, [x3, #0x18]
               	ldrb	w0, [x4, x1]
               	eor	x0, x2, x0
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x3, #0x18]
               	add	x1, x1, #0x1
               	cmp	w1, #0x10
               	b.lo	<addr>
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x1, #0x0                // =0
               	sub	x2, x29, #0xd60
               	add	x0, x1, x1, lsl #1
               	ldrb	w0, [x3, x0]
               	strb	w0, [x2, x1]
               	sub	x0, x29, #0xd60
               	add	x2, x0, #0x8
               	add	x0, x1, x1, lsl #1
               	add	x0, x0, #0x1
               	ldrb	w0, [x3, x0]
               	strb	w0, [x2, x1]
               	sub	x0, x29, #0xd60
               	add	x2, x0, #0x10
               	add	x0, x1, x1, lsl #1
               	add	x0, x0, #0x2
               	ldrb	w0, [x3, x0]
               	strb	w0, [x2, x1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x8
               	b.lt	<addr>
               	ldr	x0, [sp, #0x3f20]
               	ldr	x1, [sp, #0x3f28]
               	ldr	x2, [sp, #0x3f30]
               	str	x0, [sp, #0x3a40]
               	str	x1, [sp, #0x3a48]
               	str	x2, [sp, #0x3a50]
               	add	x1, x3, #0x1
               	sub	x0, x29, #0xdd8
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	sub	x1, x29, #0xdd8
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0xa58
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	ldrb	w1, [x3, #0x3]
               	ldr	x16, [sp, #0x3298]
               	and	x0, x16, #0xffffffffffffff00
               	orr	x0, x0, x1
               	and	x0, x0, #0xffffffffffff00ff
               	orr	x0, x0, x1, lsl #8
               	and	x0, x0, #0xffffffffff00ffff
               	orr	x0, x0, x1, lsl #16
               	and	x0, x0, #0xffffffff00ffffff
               	orr	x0, x0, x1, lsl #24
               	and	x0, x0, #0xffffff00ffffffff
               	orr	x0, x0, x1, lsl #32
               	ldrb	w1, [x3, #0x3]
               	and	x0, x0, #0xffff00ffffffffff
               	orr	x0, x0, x1, lsl #40
               	and	x0, x0, #0xff00ffffffffffff
               	orr	x0, x0, x1, lsl #48
               	and	x0, x0, #0xffffffffffffff
               	orr	x6, x0, x1, lsl #56
               	ldrb	w1, [x3, #0x4]
               	ldr	x16, [sp, #0x3290]
               	and	x0, x16, #0xffffffffffffff00
               	orr	x0, x0, x1
               	and	x0, x0, #0xffffffffffff00ff
               	orr	x0, x0, x1, lsl #8
               	and	x0, x0, #0xffffffffff00ffff
               	orr	x0, x0, x1, lsl #16
               	and	x0, x0, #0xffffffff00ffffff
               	orr	x0, x0, x1, lsl #24
               	and	x0, x0, #0xffffff00ffffffff
               	orr	x0, x0, x1, lsl #32
               	ldrb	w1, [x3, #0x4]
               	and	x0, x0, #0xffff00ffffffffff
               	orr	x0, x0, x1, lsl #40
               	and	x0, x0, #0xff00ffffffffffff
               	orr	x0, x0, x1, lsl #48
               	and	x0, x0, #0xffffffffffffff
               	orr	x5, x0, x1, lsl #56
               	ldrb	w1, [x3, #0x5]
               	ldr	x16, [sp, #0x3288]
               	and	x0, x16, #0xffffffffffffff00
               	orr	x0, x0, x1
               	and	x0, x0, #0xffffffffffff00ff
               	orr	x0, x0, x1, lsl #8
               	and	x0, x0, #0xffffffffff00ffff
               	orr	x0, x0, x1, lsl #16
               	and	x0, x0, #0xffffffff00ffffff
               	orr	x0, x0, x1, lsl #24
               	and	x0, x0, #0xffffff00ffffffff
               	orr	x0, x0, x1, lsl #32
               	ldrb	w1, [x3, #0x5]
               	and	x0, x0, #0xffff00ffffffffff
               	orr	x0, x0, x1, lsl #40
               	and	x0, x0, #0xff00ffffffffffff
               	orr	x0, x0, x1, lsl #48
               	and	x0, x0, #0xffffffffffffff
               	orr	x2, x0, x1, lsl #56
               	str	x6, [sp, #0x3a70]
               	str	x5, [sp, #0x3a78]
               	str	x2, [sp, #0x3a80]
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0xa40
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0xaa0
               	str	x6, [sp, #0x3298]
               	str	x5, [sp, #0x3290]
               	str	x2, [sp, #0x3288]
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	add	x3, x3, #0x5
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0xaa0
               	add	x2, x0, x1, lsl #3
               	ldrb	w0, [x3, x1]
               	strb	w0, [x2, #0x7]
               	add	x1, x1, #0x1
               	cmp	w1, #0x3
               	b.lt	<addr>
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0xaa0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0xa88
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0xa88
               	sub	x0, x29, #0xd48
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	mov	x1, #0x0                // =0
               	add	x2, x1, x1, lsl #1
               	sub	x0, x29, #0xd48
               	ldrb	w0, [x0, x1]
               	strb	w0, [x4, x2]
               	add	x0, x1, x1, lsl #1
               	add	x2, x0, #0x1
               	sub	x0, x29, #0xd48
               	add	x0, x0, #0x8
               	ldrb	w0, [x0, x1]
               	strb	w0, [x4, x2]
               	add	x0, x1, x1, lsl #1
               	add	x2, x0, #0x2
               	sub	x0, x29, #0xd48
               	add	x0, x0, #0x10
               	ldrb	w0, [x0, x1]
               	strb	w0, [x4, x2]
               	add	x1, x1, #0x1
               	cmp	w1, #0x8
               	b.lt	<addr>
               	add	x2, x4, #0x18
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0xa70
               	sub	x0, x29, #0xd30
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	sub	x0, x29, #0xd30
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldr	x16, [x0, #0x10]
               	str	x16, [x2, #0x10]
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0xa58
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0xab8
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	add	x3, x4, #0x30
               	mov	x1, #0x0                // =0
               	add	x2, sp, #0x3, lsl #12   // =0x3000
               	add	x2, x2, #0xab8
               	lsl	x0, x1, #3
               	ldrb	w0, [x2, x0]
               	strb	w0, [x3, x1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x3
               	b.lt	<addr>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x1, #0x0                // =0
               	adrp	x3, <page>
               	ldr	x2, [x3, #0x18]
               	ldrb	w0, [x4, x1]
               	eor	x0, x2, x0
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x3, #0x18]
               	add	x1, x1, #0x1
               	cmp	w1, #0x200
               	b.lo	<addr>
               	add	x4, sp, #0x3, lsl #12   // =0x3000
               	add	x4, x4, #0xa40
               	mov	x1, #0x0                // =0
               	adrp	x3, <page>
               	ldr	x2, [x3, #0x18]
               	ldrb	w0, [x4, x1]
               	eor	x0, x2, x0
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x3, #0x18]
               	add	x1, x1, #0x1
               	cmp	w1, #0x18
               	b.lo	<addr>
               	add	x4, sp, #0x3, lsl #12   // =0x3000
               	add	x4, x4, #0xa58
               	mov	x1, #0x0                // =0
               	adrp	x3, <page>
               	ldr	x2, [x3, #0x18]
               	ldrb	w0, [x4, x1]
               	eor	x0, x2, x0
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x3, #0x18]
               	add	x1, x1, #0x1
               	cmp	w1, #0x18
               	b.lo	<addr>
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	adrp	x6, <page>
               	add	x6, x6, <lo12>
               	ldr	d2, [x5]
               	ldr	d0, [x5, #0x8]
               	ldr	d3, [x5, #0x10]
               	ldr	d1, [x5, #0x18]
               	uzp1	v4.8b, v2.8b, v0.8b
               	uzp2	v2.8b, v2.8b, v0.8b
               	uzp1	v0.8b, v3.8b, v1.8b
               	uzp2	v1.8b, v3.8b, v1.8b
               	uzp1	v6.8b, v4.8b, v0.8b
               	uzp1	v5.8b, v2.8b, v1.8b
               	uzp2	v3.8b, v4.8b, v0.8b
               	uzp2	v1.8b, v2.8b, v1.8b
               	str	d6, [sp, #0x41c0]
               	str	d5, [sp, #0x41c8]
               	str	d3, [sp, #0x41d0]
               	str	d1, [sp, #0x41d8]
               	add	x1, x5, #0x1
               	sub	x0, x29, #0x400
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	sub	x1, x29, #0x400
               	sub	x0, x29, #0xaa0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x3, x5, #0x3
               	mov	x0, #0x0                // =0
               	sub	x4, x29, #0x300
               	lsl	x2, x0, #3
               	ldrb	w1, [x3, x0]
               	strb	w1, [x4, x2]
               	sub	x1, x29, #0x300
               	add	x2, x1, x0, lsl #3
               	ldrb	w1, [x3, x0]
               	strb	w1, [x2, #0x1]
               	sub	x1, x29, #0x300
               	add	x2, x1, x0, lsl #3
               	ldrb	w1, [x3, x0]
               	strb	w1, [x2, #0x2]
               	sub	x1, x29, #0x300
               	add	x2, x1, x0, lsl #3
               	ldrb	w1, [x3, x0]
               	strb	w1, [x2, #0x3]
               	sub	x1, x29, #0x300
               	add	x2, x1, x0, lsl #3
               	ldrb	w1, [x3, x0]
               	strb	w1, [x2, #0x4]
               	sub	x1, x29, #0x300
               	add	x2, x1, x0, lsl #3
               	ldrb	w1, [x3, x0]
               	strb	w1, [x2, #0x5]
               	sub	x1, x29, #0x300
               	add	x2, x1, x0, lsl #3
               	ldrb	w1, [x3, x0]
               	strb	w1, [x2, #0x6]
               	sub	x1, x29, #0x300
               	add	x2, x1, x0, lsl #3
               	ldrb	w1, [x3, x0]
               	strb	w1, [x2, #0x7]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	ldr	x0, [sp, #0x4980]
               	ldr	x1, [sp, #0x4988]
               	ldr	x2, [sp, #0x4990]
               	ldr	x3, [sp, #0x4998]
               	str	x0, [sp, #0x4200]
               	str	x1, [sp, #0x4208]
               	str	x2, [sp, #0x4210]
               	str	x3, [sp, #0x4218]
               	sub	x1, x29, #0xac0
               	sub	x0, x29, #0xa40
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x3, x5, #0x5
               	mov	x1, #0x0                // =0
               	sub	x0, x29, #0xa40
               	add	x2, x0, x1, lsl #3
               	ldrb	w0, [x3, x1]
               	strb	w0, [x2, #0x7]
               	add	x1, x1, #0x1
               	cmp	w1, #0x4
               	b.lt	<addr>
               	sub	x1, x29, #0xa40
               	sub	x0, x29, #0xa60
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	sub	x1, x29, #0xa60
               	sub	x0, x29, #0x2e0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldr	d1, [sp, #0x4220]
               	ldr	d0, [sp, #0x4230]
               	zip1	v3.8b, v1.8b, v0.8b
               	ldr	d1, [sp, #0x49a0]
               	ldr	d0, [sp, #0x49b0]
               	zip2	v4.8b, v1.8b, v0.8b
               	ldr	d1, [sp, #0x49a8]
               	ldr	d0, [sp, #0x49b8]
               	zip1	v2.8b, v1.8b, v0.8b
               	zip2	v1.8b, v1.8b, v0.8b
               	zip1	v0.8b, v3.8b, v2.8b
               	str	d0, [x6]
               	zip2	v0.8b, v3.8b, v2.8b
               	str	d0, [x6, #0x8]
               	zip1	v0.8b, v4.8b, v1.8b
               	str	d0, [x6, #0x10]
               	zip2	v0.8b, v4.8b, v1.8b
               	str	d0, [x6, #0x18]
               	add	x2, x6, #0x20
               	sub	x1, x29, #0xa80
               	sub	x0, x29, #0x2c0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	sub	x0, x29, #0x2c0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	sub	x1, x29, #0xaa0
               	sub	x0, x29, #0xa20
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x3, x6, #0x40
               	mov	x1, #0x0                // =0
               	sub	x2, x29, #0xa20
               	lsl	x0, x1, #3
               	ldrb	w0, [x2, x0]
               	strb	w0, [x3, x1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x4
               	b.lt	<addr>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x1, #0x0                // =0
               	adrp	x3, <page>
               	ldr	x2, [x3, #0x18]
               	ldrb	w0, [x4, x1]
               	eor	x0, x2, x0
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x3, #0x18]
               	add	x1, x1, #0x1
               	cmp	w1, #0x200
               	b.lo	<addr>
               	sub	x4, x29, #0xac0
               	mov	x1, #0x0                // =0
               	adrp	x3, <page>
               	ldr	x2, [x3, #0x18]
               	ldrb	w0, [x4, x1]
               	eor	x0, x2, x0
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x3, #0x18]
               	add	x1, x1, #0x1
               	cmp	w1, #0x20
               	b.lo	<addr>
               	sub	x4, x29, #0xaa0
               	mov	x1, #0x0                // =0
               	adrp	x3, <page>
               	ldr	x2, [x3, #0x18]
               	ldrb	w0, [x4, x1]
               	eor	x0, x2, x0
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x3, #0x18]
               	add	x1, x1, #0x1
               	cmp	w1, #0x20
               	b.lo	<addr>
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	adrp	x6, <page>
               	add	x6, x6, <lo12>
               	ldr	q1, [x5]
               	ldr	q0, [x5, #0x10]
               	uzp1	v2.16b, v1.16b, v0.16b
               	uzp2	v1.16b, v1.16b, v0.16b
               	str	q2, [sp, #0x350]
               	str	q1, [sp, #0x360]
               	add	x1, x5, #0x1
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xc30
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0xc30
               	add	x0, sp, #0x370
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x2, x5, #0x3
               	mov	x0, #0x0                // =0
               	add	x4, sp, #0x2, lsl #12   // =0x2000
               	add	x4, x4, #0x140
               	lsl	x3, x0, #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x4, x3]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x140
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x1]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x140
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x2]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x140
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x3]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x140
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x4]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x140
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x5]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x140
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x6]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x140
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x7]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x140
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x8]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x140
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x9]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x140
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0xa]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x140
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0xb]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x140
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0xc]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x140
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0xd]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x140
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0xe]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x140
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0xf]
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	ldr	q0, [sp, #0x2140]
               	ldr	q1, [sp, #0x2150]
               	str	q0, [sp, #0x390]
               	str	q1, [sp, #0x3a0]
               	add	x1, sp, #0x350
               	add	x0, sp, #0x3b0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x3, x5, #0x5
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x3b0
               	add	x2, x0, x1, lsl #4
               	ldrb	w0, [x3, x1]
               	strb	w0, [x2, #0xf]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	ldr	q2, [sp, #0x3b0]
               	ldr	q1, [sp, #0x3c0]
               	zip1	v0.16b, v2.16b, v1.16b
               	str	q0, [x6]
               	zip2	v0.16b, v2.16b, v1.16b
               	str	q0, [x6, #0x10]
               	add	x2, x6, #0x20
               	add	x1, sp, #0x390
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x160
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x160
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	add	x1, sp, #0x370
               	add	x0, sp, #0x3d0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x3, x6, #0x40
               	mov	x1, #0x0                // =0
               	add	x2, sp, #0x3d0
               	lsl	x0, x1, #4
               	ldrb	w0, [x2, x0]
               	strb	w0, [x3, x1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x1, #0x0                // =0
               	adrp	x3, <page>
               	ldr	x2, [x3, #0x18]
               	ldrb	w0, [x4, x1]
               	eor	x0, x2, x0
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x3, #0x18]
               	add	x1, x1, #0x1
               	cmp	w1, #0x200
               	b.lo	<addr>
               	add	x4, sp, #0x350
               	mov	x1, #0x0                // =0
               	adrp	x3, <page>
               	ldr	x2, [x3, #0x18]
               	ldrb	w0, [x4, x1]
               	eor	x0, x2, x0
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x3, #0x18]
               	add	x1, x1, #0x1
               	cmp	w1, #0x20
               	b.lo	<addr>
               	add	x4, sp, #0x370
               	mov	x1, #0x0                // =0
               	adrp	x3, <page>
               	ldr	x2, [x3, #0x18]
               	ldrb	w0, [x4, x1]
               	eor	x0, x2, x0
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x3, #0x18]
               	add	x1, x1, #0x1
               	cmp	w1, #0x20
               	b.lo	<addr>
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	adrp	x6, <page>
               	add	x6, x6, <lo12>
               	mov	x1, #0x0                // =0
               	add	x2, sp, #0x2, lsl #12   // =0x2000
               	add	x2, x2, #0x180
               	add	x0, x1, x1, lsl #1
               	ldrb	w0, [x5, x0]
               	strb	w0, [x2, x1]
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x180
               	add	x2, x0, #0x10
               	add	x0, x1, x1, lsl #1
               	add	x0, x0, #0x1
               	ldrb	w0, [x5, x0]
               	strb	w0, [x2, x1]
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x180
               	add	x2, x0, #0x20
               	add	x0, x1, x1, lsl #1
               	add	x0, x0, #0x2
               	ldrb	w0, [x5, x0]
               	strb	w0, [x2, x1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x10
               	b.lt	<addr>
               	ldr	q0, [sp, #0x2180]
               	ldr	q1, [sp, #0x2190]
               	ldr	q2, [sp, #0x21a0]
               	str	q0, [sp, #0x3f0]
               	str	q1, [sp, #0x400]
               	str	q2, [sp, #0x410]
               	add	x1, x5, #0x1
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xc50
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0xc50
               	add	x0, sp, #0x420
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x2, x5, #0x3
               	mov	x0, #0x0                // =0
               	add	x4, sp, #0x2, lsl #12   // =0x2000
               	add	x4, x4, #0x1b0
               	lsl	x3, x0, #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x4, x3]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x1b0
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x1]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x1b0
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x2]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x1b0
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x3]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x1b0
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x4]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x1b0
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x5]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x1b0
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x6]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x1b0
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x7]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x1b0
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x8]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x1b0
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x9]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x1b0
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0xa]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x1b0
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0xb]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x1b0
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0xc]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x1b0
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0xd]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x1b0
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0xe]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x1b0
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0xf]
               	add	x0, x0, #0x1
               	cmp	w0, #0x3
               	b.lt	<addr>
               	ldr	q0, [sp, #0x21b0]
               	ldr	q1, [sp, #0x21c0]
               	ldr	q2, [sp, #0x21d0]
               	str	q0, [sp, #0x450]
               	str	q1, [sp, #0x460]
               	str	q2, [sp, #0x470]
               	add	x1, sp, #0x3f0
               	add	x0, sp, #0x480
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x3, x5, #0x5
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x480
               	add	x2, x0, x1, lsl #4
               	ldrb	w0, [x3, x1]
               	strb	w0, [x2, #0xf]
               	add	x1, x1, #0x1
               	cmp	w1, #0x3
               	b.lt	<addr>
               	add	x1, sp, #0x480
               	add	x0, sp, #0x4b0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x1, sp, #0x4b0
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x1e0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	mov	x1, #0x0                // =0
               	add	x2, x1, x1, lsl #1
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x1e0
               	ldrb	w0, [x0, x1]
               	strb	w0, [x6, x2]
               	add	x0, x1, x1, lsl #1
               	add	x2, x0, #0x1
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x1e0
               	add	x0, x0, #0x10
               	ldrb	w0, [x0, x1]
               	strb	w0, [x6, x2]
               	add	x0, x1, x1, lsl #1
               	add	x2, x0, #0x2
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x1e0
               	add	x0, x0, #0x20
               	ldrb	w0, [x0, x1]
               	strb	w0, [x6, x2]
               	add	x1, x1, #0x1
               	cmp	w1, #0x10
               	b.lt	<addr>
               	add	x2, x6, #0x30
               	add	x1, sp, #0x450
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x210
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x210
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x2, #0x20]
               	add	x1, sp, #0x420
               	add	x0, sp, #0x4e0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x3, x6, #0x60
               	mov	x1, #0x0                // =0
               	add	x2, sp, #0x4e0
               	lsl	x0, x1, #4
               	ldrb	w0, [x2, x0]
               	strb	w0, [x3, x1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x3
               	b.lt	<addr>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x1, #0x0                // =0
               	adrp	x3, <page>
               	ldr	x2, [x3, #0x18]
               	ldrb	w0, [x4, x1]
               	eor	x0, x2, x0
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x3, #0x18]
               	add	x1, x1, #0x1
               	cmp	w1, #0x200
               	b.lo	<addr>
               	add	x4, sp, #0x3f0
               	mov	x1, #0x0                // =0
               	adrp	x3, <page>
               	ldr	x2, [x3, #0x18]
               	ldrb	w0, [x4, x1]
               	eor	x0, x2, x0
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x3, #0x18]
               	add	x1, x1, #0x1
               	cmp	w1, #0x30
               	b.lo	<addr>
               	add	x4, sp, #0x420
               	mov	x1, #0x0                // =0
               	adrp	x3, <page>
               	ldr	x2, [x3, #0x18]
               	ldrb	w0, [x4, x1]
               	eor	x0, x2, x0
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x3, #0x18]
               	add	x1, x1, #0x1
               	cmp	w1, #0x30
               	b.lo	<addr>
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	adrp	x6, <page>
               	add	x6, x6, <lo12>
               	ldr	q2, [x5]
               	ldr	q0, [x5, #0x10]
               	ldr	q3, [x5, #0x20]
               	ldr	q1, [x5, #0x30]
               	uzp1	v4.16b, v2.16b, v0.16b
               	uzp2	v2.16b, v2.16b, v0.16b
               	uzp1	v0.16b, v3.16b, v1.16b
               	uzp2	v1.16b, v3.16b, v1.16b
               	uzp1	v6.16b, v4.16b, v0.16b
               	uzp1	v5.16b, v2.16b, v1.16b
               	uzp2	v3.16b, v4.16b, v0.16b
               	uzp2	v1.16b, v2.16b, v1.16b
               	str	q6, [sp, #0x510]
               	str	q5, [sp, #0x520]
               	str	q3, [sp, #0x530]
               	str	q1, [sp, #0x540]
               	add	x1, x5, #0x1
               	sub	x0, x29, #0x3, lsl #12  // =0x3000
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	sub	x1, x29, #0x3, lsl #12  // =0x3000
               	add	x0, sp, #0x550
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x2, x5, #0x3
               	mov	x0, #0x0                // =0
               	add	x4, sp, #0x2, lsl #12   // =0x2000
               	add	x4, x4, #0x240
               	lsl	x3, x0, #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x4, x3]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x240
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x1]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x240
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x2]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x240
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x3]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x240
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x4]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x240
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x5]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x240
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x6]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x240
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x7]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x240
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x8]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x240
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x9]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x240
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0xa]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x240
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0xb]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x240
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0xc]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x240
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0xd]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x240
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0xe]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x240
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0xf]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	ldr	q0, [sp, #0x2240]
               	ldr	q1, [sp, #0x2250]
               	ldr	q2, [sp, #0x2260]
               	ldr	q3, [sp, #0x2270]
               	str	q0, [sp, #0x590]
               	str	q1, [sp, #0x5a0]
               	str	q2, [sp, #0x5b0]
               	str	q3, [sp, #0x5c0]
               	add	x1, sp, #0x510
               	add	x0, sp, #0x5d0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x3, x5, #0x5
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x5d0
               	add	x2, x0, x1, lsl #4
               	ldrb	w0, [x3, x1]
               	strb	w0, [x2, #0xf]
               	add	x1, x1, #0x1
               	cmp	w1, #0x4
               	b.lt	<addr>
               	ldr	q1, [sp, #0x5d0]
               	ldr	q3, [sp, #0x5e0]
               	ldr	q0, [sp, #0x5f0]
               	ldr	q2, [sp, #0x600]
               	zip1	v4.16b, v1.16b, v0.16b
               	zip2	v5.16b, v1.16b, v0.16b
               	zip1	v1.16b, v3.16b, v2.16b
               	zip2	v2.16b, v3.16b, v2.16b
               	zip1	v0.16b, v4.16b, v1.16b
               	str	q0, [x6]
               	zip2	v0.16b, v4.16b, v1.16b
               	str	q0, [x6, #0x10]
               	zip1	v0.16b, v5.16b, v2.16b
               	str	q0, [x6, #0x20]
               	zip2	v0.16b, v5.16b, v2.16b
               	str	q0, [x6, #0x30]
               	add	x2, x6, #0x40
               	add	x1, sp, #0x590
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x280
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x280
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x2, #0x20]
               	ldp	x16, x17, [x0, #0x30]
               	stp	x16, x17, [x2, #0x30]
               	add	x1, sp, #0x550
               	add	x0, sp, #0x610
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x3, x6, #0x80
               	mov	x1, #0x0                // =0
               	add	x2, sp, #0x610
               	lsl	x0, x1, #4
               	ldrb	w0, [x2, x0]
               	strb	w0, [x3, x1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x4
               	b.lt	<addr>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x1, #0x0                // =0
               	adrp	x3, <page>
               	ldr	x2, [x3, #0x18]
               	ldrb	w0, [x4, x1]
               	eor	x0, x2, x0
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x3, #0x18]
               	add	x1, x1, #0x1
               	cmp	w1, #0x200
               	b.lo	<addr>
               	add	x4, sp, #0x510
               	mov	x1, #0x0                // =0
               	adrp	x3, <page>
               	ldr	x2, [x3, #0x18]
               	ldrb	w0, [x4, x1]
               	eor	x0, x2, x0
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x3, #0x18]
               	add	x1, x1, #0x1
               	cmp	w1, #0x40
               	b.lo	<addr>
               	add	x4, sp, #0x550
               	mov	x1, #0x0                // =0
               	adrp	x3, <page>
               	ldr	x2, [x3, #0x18]
               	ldrb	w0, [x4, x1]
               	eor	x0, x2, x0
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x3, #0x18]
               	add	x1, x1, #0x1
               	cmp	w1, #0x40
               	b.lo	<addr>
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	ldr	d1, [x3]
               	ldr	d0, [x3, #0x8]
               	uzp1	v2.8b, v1.8b, v0.8b
               	uzp2	v1.8b, v1.8b, v0.8b
               	str	d2, [sp, #0x3530]
               	str	d1, [sp, #0x3538]
               	add	x1, x3, #0x1
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x820
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0x820
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x540
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldrb	w1, [x3, #0x3]
               	ldr	x16, [sp, #0x32a8]
               	and	x0, x16, #0xffffffffffffff00
               	orr	x0, x0, x1
               	and	x0, x0, #0xffffffffffff00ff
               	orr	x0, x0, x1, lsl #8
               	and	x0, x0, #0xffffffffff00ffff
               	orr	x0, x0, x1, lsl #16
               	and	x0, x0, #0xffffffff00ffffff
               	orr	x0, x0, x1, lsl #24
               	and	x0, x0, #0xffffff00ffffffff
               	orr	x0, x0, x1, lsl #32
               	ldrb	w1, [x3, #0x3]
               	and	x0, x0, #0xffff00ffffffffff
               	orr	x0, x0, x1, lsl #40
               	and	x0, x0, #0xff00ffffffffffff
               	orr	x0, x0, x1, lsl #48
               	and	x0, x0, #0xffffffffffffff
               	orr	x4, x0, x1, lsl #56
               	ldrb	w1, [x3, #0x4]
               	ldr	x16, [sp, #0x32a0]
               	and	x0, x16, #0xffffffffffffff00
               	orr	x0, x0, x1
               	and	x0, x0, #0xffffffffffff00ff
               	orr	x0, x0, x1, lsl #8
               	and	x0, x0, #0xffffffffff00ffff
               	orr	x0, x0, x1, lsl #16
               	and	x0, x0, #0xffffffff00ffffff
               	orr	x0, x0, x1, lsl #24
               	and	x0, x0, #0xffffff00ffffffff
               	orr	x0, x0, x1, lsl #32
               	ldrb	w1, [x3, #0x4]
               	and	x0, x0, #0xffff00ffffffffff
               	orr	x0, x0, x1, lsl #40
               	and	x0, x0, #0xff00ffffffffffff
               	orr	x0, x0, x1, lsl #48
               	and	x0, x0, #0xffffffffffffff
               	orr	x2, x0, x1, lsl #56
               	str	x4, [sp, #0x3550]
               	str	x2, [sp, #0x3558]
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0x530
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x570
               	str	x4, [sp, #0x32a8]
               	str	x2, [sp, #0x32a0]
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x3, x3, #0x5
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x570
               	add	x2, x0, x1, lsl #3
               	ldrb	w0, [x3, x1]
               	strb	w0, [x2, #0x7]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0x570
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x560
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0x560
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x870
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	d1, [sp, #0x3560]
               	ldr	d0, [sp, #0x3568]
               	zip1	v0.8b, v1.8b, v0.8b
               	str	d0, [x5]
               	ldr	d1, [sp, #0x3870]
               	ldr	d0, [sp, #0x3878]
               	zip2	v0.8b, v1.8b, v0.8b
               	str	d0, [x5, #0x8]
               	add	x2, x5, #0x10
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0x550
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x880
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x880
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0x540
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x580
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x3, x5, #0x20
               	mov	x1, #0x0                // =0
               	add	x2, sp, #0x3, lsl #12   // =0x3000
               	add	x2, x2, #0x580
               	lsl	x0, x1, #3
               	ldrb	w0, [x2, x0]
               	strb	w0, [x3, x1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x1, #0x0                // =0
               	adrp	x3, <page>
               	ldr	x2, [x3, #0x18]
               	ldrb	w0, [x4, x1]
               	eor	x0, x2, x0
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x3, #0x18]
               	add	x1, x1, #0x1
               	cmp	w1, #0x200
               	b.lo	<addr>
               	add	x4, sp, #0x3, lsl #12   // =0x3000
               	add	x4, x4, #0x530
               	mov	x1, #0x0                // =0
               	adrp	x3, <page>
               	ldr	x2, [x3, #0x18]
               	ldrb	w0, [x4, x1]
               	eor	x0, x2, x0
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x3, #0x18]
               	add	x1, x1, #0x1
               	cmp	w1, #0x10
               	b.lo	<addr>
               	add	x4, sp, #0x3, lsl #12   // =0x3000
               	add	x4, x4, #0x540
               	mov	x1, #0x0                // =0
               	adrp	x3, <page>
               	ldr	x2, [x3, #0x18]
               	ldrb	w0, [x4, x1]
               	eor	x0, x2, x0
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x3, #0x18]
               	add	x1, x1, #0x1
               	cmp	w1, #0x10
               	b.lo	<addr>
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x1, #0x0                // =0
               	sub	x2, x29, #0xd18
               	add	x0, x1, x1, lsl #1
               	ldrb	w0, [x3, x0]
               	strb	w0, [x2, x1]
               	sub	x0, x29, #0xd18
               	add	x2, x0, #0x8
               	add	x0, x1, x1, lsl #1
               	add	x0, x0, #0x1
               	ldrb	w0, [x3, x0]
               	strb	w0, [x2, x1]
               	sub	x0, x29, #0xd18
               	add	x2, x0, #0x10
               	add	x0, x1, x1, lsl #1
               	add	x0, x0, #0x2
               	ldrb	w0, [x3, x0]
               	strb	w0, [x2, x1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x8
               	b.lt	<addr>
               	ldr	x0, [sp, #0x3f68]
               	ldr	x1, [sp, #0x3f70]
               	ldr	x2, [sp, #0x3f78]
               	str	x0, [sp, #0x3ad0]
               	str	x1, [sp, #0x3ad8]
               	str	x2, [sp, #0x3ae0]
               	add	x1, x3, #0x1
               	sub	x0, x29, #0xdc0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	sub	x1, x29, #0xdc0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0xae8
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	ldrb	w1, [x3, #0x3]
               	ldr	x16, [sp, #0x32c0]
               	and	x0, x16, #0xffffffffffffff00
               	orr	x0, x0, x1
               	and	x0, x0, #0xffffffffffff00ff
               	orr	x0, x0, x1, lsl #8
               	and	x0, x0, #0xffffffffff00ffff
               	orr	x0, x0, x1, lsl #16
               	and	x0, x0, #0xffffffff00ffffff
               	orr	x0, x0, x1, lsl #24
               	and	x0, x0, #0xffffff00ffffffff
               	orr	x0, x0, x1, lsl #32
               	ldrb	w1, [x3, #0x3]
               	and	x0, x0, #0xffff00ffffffffff
               	orr	x0, x0, x1, lsl #40
               	and	x0, x0, #0xff00ffffffffffff
               	orr	x0, x0, x1, lsl #48
               	and	x0, x0, #0xffffffffffffff
               	orr	x6, x0, x1, lsl #56
               	ldrb	w1, [x3, #0x4]
               	ldr	x16, [sp, #0x32b8]
               	and	x0, x16, #0xffffffffffffff00
               	orr	x0, x0, x1
               	and	x0, x0, #0xffffffffffff00ff
               	orr	x0, x0, x1, lsl #8
               	and	x0, x0, #0xffffffffff00ffff
               	orr	x0, x0, x1, lsl #16
               	and	x0, x0, #0xffffffff00ffffff
               	orr	x0, x0, x1, lsl #24
               	and	x0, x0, #0xffffff00ffffffff
               	orr	x0, x0, x1, lsl #32
               	ldrb	w1, [x3, #0x4]
               	and	x0, x0, #0xffff00ffffffffff
               	orr	x0, x0, x1, lsl #40
               	and	x0, x0, #0xff00ffffffffffff
               	orr	x0, x0, x1, lsl #48
               	and	x0, x0, #0xffffffffffffff
               	orr	x5, x0, x1, lsl #56
               	ldrb	w1, [x3, #0x5]
               	ldr	x16, [sp, #0x32b0]
               	and	x0, x16, #0xffffffffffffff00
               	orr	x0, x0, x1
               	and	x0, x0, #0xffffffffffff00ff
               	orr	x0, x0, x1, lsl #8
               	and	x0, x0, #0xffffffffff00ffff
               	orr	x0, x0, x1, lsl #16
               	and	x0, x0, #0xffffffff00ffffff
               	orr	x0, x0, x1, lsl #24
               	and	x0, x0, #0xffffff00ffffffff
               	orr	x0, x0, x1, lsl #32
               	ldrb	w1, [x3, #0x5]
               	and	x0, x0, #0xffff00ffffffffff
               	orr	x0, x0, x1, lsl #40
               	and	x0, x0, #0xff00ffffffffffff
               	orr	x0, x0, x1, lsl #48
               	and	x0, x0, #0xffffffffffffff
               	orr	x2, x0, x1, lsl #56
               	str	x6, [sp, #0x3b00]
               	str	x5, [sp, #0x3b08]
               	str	x2, [sp, #0x3b10]
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0xad0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0xb30
               	str	x6, [sp, #0x32c0]
               	str	x5, [sp, #0x32b8]
               	str	x2, [sp, #0x32b0]
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	add	x3, x3, #0x5
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0xb30
               	add	x2, x0, x1, lsl #3
               	ldrb	w0, [x3, x1]
               	strb	w0, [x2, #0x7]
               	add	x1, x1, #0x1
               	cmp	w1, #0x3
               	b.lt	<addr>
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0xb30
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0xb18
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0xb18
               	sub	x0, x29, #0xd00
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	mov	x1, #0x0                // =0
               	add	x2, x1, x1, lsl #1
               	sub	x0, x29, #0xd00
               	ldrb	w0, [x0, x1]
               	strb	w0, [x4, x2]
               	add	x0, x1, x1, lsl #1
               	add	x2, x0, #0x1
               	sub	x0, x29, #0xd00
               	add	x0, x0, #0x8
               	ldrb	w0, [x0, x1]
               	strb	w0, [x4, x2]
               	add	x0, x1, x1, lsl #1
               	add	x2, x0, #0x2
               	sub	x0, x29, #0xd00
               	add	x0, x0, #0x10
               	ldrb	w0, [x0, x1]
               	strb	w0, [x4, x2]
               	add	x1, x1, #0x1
               	cmp	w1, #0x8
               	b.lt	<addr>
               	add	x2, x4, #0x18
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0xb00
               	sub	x0, x29, #0xce8
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	sub	x0, x29, #0xce8
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldr	x16, [x0, #0x10]
               	str	x16, [x2, #0x10]
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0xae8
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0xb48
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	add	x3, x4, #0x30
               	mov	x1, #0x0                // =0
               	add	x2, sp, #0x3, lsl #12   // =0x3000
               	add	x2, x2, #0xb48
               	lsl	x0, x1, #3
               	ldrb	w0, [x2, x0]
               	strb	w0, [x3, x1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x3
               	b.lt	<addr>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x1, #0x0                // =0
               	adrp	x3, <page>
               	ldr	x2, [x3, #0x18]
               	ldrb	w0, [x4, x1]
               	eor	x0, x2, x0
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x3, #0x18]
               	add	x1, x1, #0x1
               	cmp	w1, #0x200
               	b.lo	<addr>
               	add	x4, sp, #0x3, lsl #12   // =0x3000
               	add	x4, x4, #0xad0
               	mov	x1, #0x0                // =0
               	adrp	x3, <page>
               	ldr	x2, [x3, #0x18]
               	ldrb	w0, [x4, x1]
               	eor	x0, x2, x0
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x3, #0x18]
               	add	x1, x1, #0x1
               	cmp	w1, #0x18
               	b.lo	<addr>
               	add	x4, sp, #0x3, lsl #12   // =0x3000
               	add	x4, x4, #0xae8
               	mov	x1, #0x0                // =0
               	adrp	x3, <page>
               	ldr	x2, [x3, #0x18]
               	ldrb	w0, [x4, x1]
               	eor	x0, x2, x0
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x3, #0x18]
               	add	x1, x1, #0x1
               	cmp	w1, #0x18
               	b.lo	<addr>
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	adrp	x6, <page>
               	add	x6, x6, <lo12>
               	ldr	d2, [x5]
               	ldr	d0, [x5, #0x8]
               	ldr	d3, [x5, #0x10]
               	ldr	d1, [x5, #0x18]
               	uzp1	v4.8b, v2.8b, v0.8b
               	uzp2	v2.8b, v2.8b, v0.8b
               	uzp1	v0.8b, v3.8b, v1.8b
               	uzp2	v1.8b, v3.8b, v1.8b
               	uzp1	v6.8b, v4.8b, v0.8b
               	uzp1	v5.8b, v2.8b, v1.8b
               	uzp2	v3.8b, v4.8b, v0.8b
               	uzp2	v1.8b, v2.8b, v1.8b
               	str	d6, [sp, #0x4280]
               	str	d5, [sp, #0x4288]
               	str	d3, [sp, #0x4290]
               	str	d1, [sp, #0x4298]
               	add	x1, x5, #0x1
               	sub	x0, x29, #0x3e0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	sub	x1, x29, #0x3e0
               	sub	x0, x29, #0x9e0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x3, x5, #0x3
               	mov	x0, #0x0                // =0
               	sub	x4, x29, #0x2a0
               	lsl	x2, x0, #3
               	ldrb	w1, [x3, x0]
               	strb	w1, [x4, x2]
               	sub	x1, x29, #0x2a0
               	add	x2, x1, x0, lsl #3
               	ldrb	w1, [x3, x0]
               	strb	w1, [x2, #0x1]
               	sub	x1, x29, #0x2a0
               	add	x2, x1, x0, lsl #3
               	ldrb	w1, [x3, x0]
               	strb	w1, [x2, #0x2]
               	sub	x1, x29, #0x2a0
               	add	x2, x1, x0, lsl #3
               	ldrb	w1, [x3, x0]
               	strb	w1, [x2, #0x3]
               	sub	x1, x29, #0x2a0
               	add	x2, x1, x0, lsl #3
               	ldrb	w1, [x3, x0]
               	strb	w1, [x2, #0x4]
               	sub	x1, x29, #0x2a0
               	add	x2, x1, x0, lsl #3
               	ldrb	w1, [x3, x0]
               	strb	w1, [x2, #0x5]
               	sub	x1, x29, #0x2a0
               	add	x2, x1, x0, lsl #3
               	ldrb	w1, [x3, x0]
               	strb	w1, [x2, #0x6]
               	sub	x1, x29, #0x2a0
               	add	x2, x1, x0, lsl #3
               	ldrb	w1, [x3, x0]
               	strb	w1, [x2, #0x7]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	ldr	x0, [sp, #0x49e0]
               	ldr	x1, [sp, #0x49e8]
               	ldr	x2, [sp, #0x49f0]
               	ldr	x3, [sp, #0x49f8]
               	str	x0, [sp, #0x42c0]
               	str	x1, [sp, #0x42c8]
               	str	x2, [sp, #0x42d0]
               	str	x3, [sp, #0x42d8]
               	sub	x1, x29, #0xa00
               	sub	x0, x29, #0x980
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x3, x5, #0x5
               	mov	x1, #0x0                // =0
               	sub	x0, x29, #0x980
               	add	x2, x0, x1, lsl #3
               	ldrb	w0, [x3, x1]
               	strb	w0, [x2, #0x7]
               	add	x1, x1, #0x1
               	cmp	w1, #0x4
               	b.lt	<addr>
               	sub	x1, x29, #0x980
               	sub	x0, x29, #0x9a0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	sub	x1, x29, #0x9a0
               	sub	x0, x29, #0x280
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldr	d1, [sp, #0x42e0]
               	ldr	d0, [sp, #0x42f0]
               	zip1	v3.8b, v1.8b, v0.8b
               	ldr	d1, [sp, #0x4a00]
               	ldr	d0, [sp, #0x4a10]
               	zip2	v4.8b, v1.8b, v0.8b
               	ldr	d1, [sp, #0x4a08]
               	ldr	d0, [sp, #0x4a18]
               	zip1	v2.8b, v1.8b, v0.8b
               	zip2	v1.8b, v1.8b, v0.8b
               	zip1	v0.8b, v3.8b, v2.8b
               	str	d0, [x6]
               	zip2	v0.8b, v3.8b, v2.8b
               	str	d0, [x6, #0x8]
               	zip1	v0.8b, v4.8b, v1.8b
               	str	d0, [x6, #0x10]
               	zip2	v0.8b, v4.8b, v1.8b
               	str	d0, [x6, #0x18]
               	add	x2, x6, #0x20
               	sub	x1, x29, #0x9c0
               	sub	x0, x29, #0x260
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	sub	x0, x29, #0x260
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	sub	x1, x29, #0x9e0
               	sub	x0, x29, #0x960
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x3, x6, #0x40
               	mov	x1, #0x0                // =0
               	sub	x2, x29, #0x960
               	lsl	x0, x1, #3
               	ldrb	w0, [x2, x0]
               	strb	w0, [x3, x1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x4
               	b.lt	<addr>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x1, #0x0                // =0
               	adrp	x3, <page>
               	ldr	x2, [x3, #0x18]
               	ldrb	w0, [x4, x1]
               	eor	x0, x2, x0
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x3, #0x18]
               	add	x1, x1, #0x1
               	cmp	w1, #0x200
               	b.lo	<addr>
               	sub	x4, x29, #0xa00
               	mov	x1, #0x0                // =0
               	adrp	x3, <page>
               	ldr	x2, [x3, #0x18]
               	ldrb	w0, [x4, x1]
               	eor	x0, x2, x0
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x3, #0x18]
               	add	x1, x1, #0x1
               	cmp	w1, #0x20
               	b.lo	<addr>
               	sub	x4, x29, #0x9e0
               	mov	x1, #0x0                // =0
               	adrp	x3, <page>
               	ldr	x2, [x3, #0x18]
               	ldrb	w0, [x4, x1]
               	eor	x0, x2, x0
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x3, #0x18]
               	add	x1, x1, #0x1
               	cmp	w1, #0x20
               	b.lo	<addr>
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	adrp	x6, <page>
               	add	x6, x6, <lo12>
               	ldr	q1, [x5]
               	ldr	q0, [x5, #0x10]
               	uzp1	v2.16b, v1.16b, v0.16b
               	uzp2	v1.16b, v1.16b, v0.16b
               	str	q2, [sp, #0x650]
               	str	q1, [sp, #0x660]
               	add	x1, x5, #0x1
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xcc0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0xcc0
               	add	x0, sp, #0x670
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x2, x5, #0x3
               	mov	x0, #0x0                // =0
               	add	x4, sp, #0x2, lsl #12   // =0x2000
               	add	x4, x4, #0x2c0
               	lsl	x3, x0, #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x4, x3]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x2c0
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x1]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x2c0
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x2]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x2c0
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x3]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x2c0
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x4]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x2c0
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x5]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x2c0
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x6]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x2c0
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x7]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x2c0
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x8]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x2c0
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x9]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x2c0
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0xa]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x2c0
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0xb]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x2c0
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0xc]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x2c0
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0xd]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x2c0
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0xe]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x2c0
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0xf]
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	ldr	q0, [sp, #0x22c0]
               	ldr	q1, [sp, #0x22d0]
               	str	q0, [sp, #0x690]
               	str	q1, [sp, #0x6a0]
               	add	x1, sp, #0x650
               	add	x0, sp, #0x6b0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x3, x5, #0x5
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x6b0
               	add	x2, x0, x1, lsl #4
               	ldrb	w0, [x3, x1]
               	strb	w0, [x2, #0xf]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	ldr	q2, [sp, #0x6b0]
               	ldr	q1, [sp, #0x6c0]
               	zip1	v0.16b, v2.16b, v1.16b
               	str	q0, [x6]
               	zip2	v0.16b, v2.16b, v1.16b
               	str	q0, [x6, #0x10]
               	add	x2, x6, #0x20
               	add	x1, sp, #0x690
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x2e0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x2e0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	add	x1, sp, #0x670
               	add	x0, sp, #0x6d0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x3, x6, #0x40
               	mov	x1, #0x0                // =0
               	add	x2, sp, #0x6d0
               	lsl	x0, x1, #4
               	ldrb	w0, [x2, x0]
               	strb	w0, [x3, x1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x1, #0x0                // =0
               	adrp	x3, <page>
               	ldr	x2, [x3, #0x18]
               	ldrb	w0, [x4, x1]
               	eor	x0, x2, x0
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x3, #0x18]
               	add	x1, x1, #0x1
               	cmp	w1, #0x200
               	b.lo	<addr>
               	add	x4, sp, #0x650
               	mov	x1, #0x0                // =0
               	adrp	x3, <page>
               	ldr	x2, [x3, #0x18]
               	ldrb	w0, [x4, x1]
               	eor	x0, x2, x0
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x3, #0x18]
               	add	x1, x1, #0x1
               	cmp	w1, #0x20
               	b.lo	<addr>
               	add	x4, sp, #0x670
               	mov	x1, #0x0                // =0
               	adrp	x3, <page>
               	ldr	x2, [x3, #0x18]
               	ldrb	w0, [x4, x1]
               	eor	x0, x2, x0
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x3, #0x18]
               	add	x1, x1, #0x1
               	cmp	w1, #0x20
               	b.lo	<addr>
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	adrp	x6, <page>
               	add	x6, x6, <lo12>
               	mov	x1, #0x0                // =0
               	add	x2, sp, #0x2, lsl #12   // =0x2000
               	add	x2, x2, #0x300
               	add	x0, x1, x1, lsl #1
               	ldrb	w0, [x5, x0]
               	strb	w0, [x2, x1]
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x300
               	add	x2, x0, #0x10
               	add	x0, x1, x1, lsl #1
               	add	x0, x0, #0x1
               	ldrb	w0, [x5, x0]
               	strb	w0, [x2, x1]
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x300
               	add	x2, x0, #0x20
               	add	x0, x1, x1, lsl #1
               	add	x0, x0, #0x2
               	ldrb	w0, [x5, x0]
               	strb	w0, [x2, x1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x10
               	b.lt	<addr>
               	ldr	q0, [sp, #0x2300]
               	ldr	q1, [sp, #0x2310]
               	ldr	q2, [sp, #0x2320]
               	str	q0, [sp, #0x6f0]
               	str	q1, [sp, #0x700]
               	str	q2, [sp, #0x710]
               	add	x1, x5, #0x1
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xce0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0xce0
               	add	x0, sp, #0x720
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x2, x5, #0x3
               	mov	x0, #0x0                // =0
               	add	x4, sp, #0x2, lsl #12   // =0x2000
               	add	x4, x4, #0x330
               	lsl	x3, x0, #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x4, x3]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x330
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x1]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x330
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x2]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x330
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x3]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x330
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x4]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x330
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x5]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x330
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x6]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x330
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x7]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x330
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x8]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x330
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x9]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x330
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0xa]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x330
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0xb]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x330
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0xc]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x330
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0xd]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x330
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0xe]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x330
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0xf]
               	add	x0, x0, #0x1
               	cmp	w0, #0x3
               	b.lt	<addr>
               	ldr	q0, [sp, #0x2330]
               	ldr	q1, [sp, #0x2340]
               	ldr	q2, [sp, #0x2350]
               	str	q0, [sp, #0x750]
               	str	q1, [sp, #0x760]
               	str	q2, [sp, #0x770]
               	add	x1, sp, #0x6f0
               	add	x0, sp, #0x780
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x3, x5, #0x5
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x780
               	add	x2, x0, x1, lsl #4
               	ldrb	w0, [x3, x1]
               	strb	w0, [x2, #0xf]
               	add	x1, x1, #0x1
               	cmp	w1, #0x3
               	b.lt	<addr>
               	add	x1, sp, #0x780
               	add	x0, sp, #0x7b0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x1, sp, #0x7b0
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x360
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	mov	x1, #0x0                // =0
               	add	x2, x1, x1, lsl #1
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x360
               	ldrb	w0, [x0, x1]
               	strb	w0, [x6, x2]
               	add	x0, x1, x1, lsl #1
               	add	x2, x0, #0x1
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x360
               	add	x0, x0, #0x10
               	ldrb	w0, [x0, x1]
               	strb	w0, [x6, x2]
               	add	x0, x1, x1, lsl #1
               	add	x2, x0, #0x2
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x360
               	add	x0, x0, #0x20
               	ldrb	w0, [x0, x1]
               	strb	w0, [x6, x2]
               	add	x1, x1, #0x1
               	cmp	w1, #0x10
               	b.lt	<addr>
               	add	x2, x6, #0x30
               	add	x1, sp, #0x750
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x390
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x390
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x2, #0x20]
               	add	x1, sp, #0x720
               	add	x0, sp, #0x7e0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x3, x6, #0x60
               	mov	x1, #0x0                // =0
               	add	x2, sp, #0x7e0
               	lsl	x0, x1, #4
               	ldrb	w0, [x2, x0]
               	strb	w0, [x3, x1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x3
               	b.lt	<addr>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x1, #0x0                // =0
               	adrp	x3, <page>
               	ldr	x2, [x3, #0x18]
               	ldrb	w0, [x4, x1]
               	eor	x0, x2, x0
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x3, #0x18]
               	add	x1, x1, #0x1
               	cmp	w1, #0x200
               	b.lo	<addr>
               	add	x4, sp, #0x6f0
               	mov	x1, #0x0                // =0
               	adrp	x3, <page>
               	ldr	x2, [x3, #0x18]
               	ldrb	w0, [x4, x1]
               	eor	x0, x2, x0
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x3, #0x18]
               	add	x1, x1, #0x1
               	cmp	w1, #0x30
               	b.lo	<addr>
               	add	x4, sp, #0x720
               	mov	x1, #0x0                // =0
               	adrp	x3, <page>
               	ldr	x2, [x3, #0x18]
               	ldrb	w0, [x4, x1]
               	eor	x0, x2, x0
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x3, #0x18]
               	add	x1, x1, #0x1
               	cmp	w1, #0x30
               	b.lo	<addr>
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	adrp	x6, <page>
               	add	x6, x6, <lo12>
               	ldr	q2, [x5]
               	ldr	q0, [x5, #0x10]
               	ldr	q3, [x5, #0x20]
               	ldr	q1, [x5, #0x30]
               	uzp1	v4.16b, v2.16b, v0.16b
               	uzp2	v2.16b, v2.16b, v0.16b
               	uzp1	v0.16b, v3.16b, v1.16b
               	uzp2	v1.16b, v3.16b, v1.16b
               	uzp1	v6.16b, v4.16b, v0.16b
               	uzp1	v5.16b, v2.16b, v1.16b
               	uzp2	v3.16b, v4.16b, v0.16b
               	uzp2	v1.16b, v2.16b, v1.16b
               	str	q6, [sp, #0x810]
               	str	q5, [sp, #0x820]
               	str	q3, [sp, #0x830]
               	str	q1, [sp, #0x840]
               	add	x1, x5, #0x1
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xd10
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0xd10
               	add	x0, sp, #0x850
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x2, x5, #0x3
               	mov	x0, #0x0                // =0
               	add	x4, sp, #0x2, lsl #12   // =0x2000
               	add	x4, x4, #0x3c0
               	lsl	x3, x0, #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x4, x3]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x3c0
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x1]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x3c0
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x2]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x3c0
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x3]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x3c0
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x4]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x3c0
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x5]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x3c0
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x6]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x3c0
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x7]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x3c0
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x8]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x3c0
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x9]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x3c0
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0xa]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x3c0
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0xb]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x3c0
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0xc]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x3c0
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0xd]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x3c0
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0xe]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x3c0
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0xf]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	ldr	q0, [sp, #0x23c0]
               	ldr	q1, [sp, #0x23d0]
               	ldr	q2, [sp, #0x23e0]
               	ldr	q3, [sp, #0x23f0]
               	str	q0, [sp, #0x890]
               	str	q1, [sp, #0x8a0]
               	str	q2, [sp, #0x8b0]
               	str	q3, [sp, #0x8c0]
               	add	x1, sp, #0x810
               	add	x0, sp, #0x8d0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x3, x5, #0x5
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x8d0
               	add	x2, x0, x1, lsl #4
               	ldrb	w0, [x3, x1]
               	strb	w0, [x2, #0xf]
               	add	x1, x1, #0x1
               	cmp	w1, #0x4
               	b.lt	<addr>
               	ldr	q1, [sp, #0x8d0]
               	ldr	q3, [sp, #0x8e0]
               	ldr	q0, [sp, #0x8f0]
               	ldr	q2, [sp, #0x900]
               	zip1	v4.16b, v1.16b, v0.16b
               	zip2	v5.16b, v1.16b, v0.16b
               	zip1	v1.16b, v3.16b, v2.16b
               	zip2	v2.16b, v3.16b, v2.16b
               	zip1	v0.16b, v4.16b, v1.16b
               	str	q0, [x6]
               	zip2	v0.16b, v4.16b, v1.16b
               	str	q0, [x6, #0x10]
               	zip1	v0.16b, v5.16b, v2.16b
               	str	q0, [x6, #0x20]
               	zip2	v0.16b, v5.16b, v2.16b
               	str	q0, [x6, #0x30]
               	add	x2, x6, #0x40
               	add	x1, sp, #0x890
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x400
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x400
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x2, #0x20]
               	ldp	x16, x17, [x0, #0x30]
               	stp	x16, x17, [x2, #0x30]
               	add	x1, sp, #0x850
               	add	x0, sp, #0x910
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x3, x6, #0x80
               	mov	x1, #0x0                // =0
               	add	x2, sp, #0x910
               	lsl	x0, x1, #4
               	ldrb	w0, [x2, x0]
               	strb	w0, [x3, x1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x4
               	b.lt	<addr>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x1, #0x0                // =0
               	adrp	x3, <page>
               	ldr	x2, [x3, #0x18]
               	ldrb	w0, [x4, x1]
               	eor	x0, x2, x0
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x3, #0x18]
               	add	x1, x1, #0x1
               	cmp	w1, #0x200
               	b.lo	<addr>
               	add	x4, sp, #0x810
               	mov	x1, #0x0                // =0
               	adrp	x3, <page>
               	ldr	x2, [x3, #0x18]
               	ldrb	w0, [x4, x1]
               	eor	x0, x2, x0
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x3, #0x18]
               	add	x1, x1, #0x1
               	cmp	w1, #0x40
               	b.lo	<addr>
               	add	x4, sp, #0x850
               	mov	x1, #0x0                // =0
               	adrp	x3, <page>
               	ldr	x2, [x3, #0x18]
               	ldrb	w0, [x4, x1]
               	eor	x0, x2, x0
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x3, #0x18]
               	add	x1, x1, #0x1
               	cmp	w1, #0x40
               	b.lo	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x9, <page>
               	add	x9, x9, <lo12>
               	ldr	d1, [x2]
               	ldr	d0, [x2, #0x8]
               	uzp1	v2.4h, v1.4h, v0.4h
               	uzp2	v1.4h, v1.4h, v0.4h
               	str	d2, [sp, #0x3590]
               	str	d1, [sp, #0x3598]
               	ldrh	w0, [x2, #0x2]
               	ldrh	w1, [x2, #0x4]
               	ldrh	w3, [x2, #0x6]
               	ldrh	w4, [x2, #0x8]
               	ldrh	w5, [x2, #0xa]
               	ldrh	w6, [x2, #0xc]
               	ldrh	w7, [x2, #0xe]
               	ldrh	w8, [x2, #0x10]
               	add	x17, sp, #0x3, lsl #12  // =0x3000
               	strh	w0, [x17, #0x5a0]
               	add	x17, sp, #0x3, lsl #12  // =0x3000
               	strh	w1, [x17, #0x5a2]
               	add	x17, sp, #0x3, lsl #12  // =0x3000
               	strh	w3, [x17, #0x5a4]
               	add	x17, sp, #0x3, lsl #12  // =0x3000
               	strh	w4, [x17, #0x5a6]
               	add	x17, sp, #0x3, lsl #12  // =0x3000
               	strh	w5, [x17, #0x5a8]
               	add	x17, sp, #0x3, lsl #12  // =0x3000
               	strh	w6, [x17, #0x5aa]
               	add	x17, sp, #0x3, lsl #12  // =0x3000
               	strh	w7, [x17, #0x5ac]
               	add	x17, sp, #0x3, lsl #12  // =0x3000
               	strh	w8, [x17, #0x5ae]
               	ldrsh	x3, [x2, #0x6]
               	ldr	x16, [sp, #0x32d0]
               	and	x1, x16, #0xffffffffffff0000
               	and	x0, x3, #0xffff
               	orr	x0, x1, x0
               	and	x1, x0, #0xffffffff0000ffff
               	and	x0, x3, #0xffff
               	orr	x0, x1, x0, lsl #16
               	and	x1, x0, #0xffff0000ffffffff
               	and	x0, x3, #0xffff
               	orr	x0, x1, x0, lsl #32
               	and	x0, x0, #0xffffffffffff
               	orr	x4, x0, x3, lsl #48
               	ldrsh	x3, [x2, #0x8]
               	ldr	x16, [sp, #0x32c8]
               	and	x1, x16, #0xffffffffffff0000
               	and	x0, x3, #0xffff
               	orr	x0, x1, x0
               	and	x1, x0, #0xffffffff0000ffff
               	and	x0, x3, #0xffff
               	orr	x0, x1, x0, lsl #16
               	and	x1, x0, #0xffff0000ffffffff
               	and	x0, x3, #0xffff
               	orr	x0, x1, x0, lsl #32
               	and	x0, x0, #0xffffffffffff
               	orr	x3, x0, x3, lsl #48
               	str	x4, [sp, #0x35b0]
               	str	x3, [sp, #0x35b8]
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0x590
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x5d0
               	str	x4, [sp, #0x32d0]
               	str	x3, [sp, #0x32c8]
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x3, x2, #0xa
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x5d0
               	add	x2, x0, x1, lsl #3
               	ldrsh	x0, [x3, x1, lsl #1]
               	strh	w0, [x2, #0x6]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0x5d0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x5c0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0x5c0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x890
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	d1, [sp, #0x35c0]
               	ldr	d0, [sp, #0x35c8]
               	zip1	v0.4h, v1.4h, v0.4h
               	str	d0, [x9]
               	ldr	d1, [sp, #0x3890]
               	ldr	d0, [sp, #0x3898]
               	zip2	v0.4h, v1.4h, v0.4h
               	str	d0, [x9, #0x8]
               	add	x2, x9, #0x10
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0x5b0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x8a0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x8a0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0x5a0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x5e0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x2, x9, #0x20
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x5e0
               	add	x0, x0, x1, lsl #3
               	ldrsh	x0, [x0]
               	strh	w0, [x2, x1, lsl #1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x1, #0x0                // =0
               	adrp	x3, <page>
               	ldr	x2, [x3, #0x18]
               	ldrb	w0, [x4, x1]
               	eor	x0, x2, x0
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x3, #0x18]
               	add	x1, x1, #0x1
               	cmp	w1, #0x200
               	b.lo	<addr>
               	add	x4, sp, #0x3, lsl #12   // =0x3000
               	add	x4, x4, #0x590
               	mov	x1, #0x0                // =0
               	adrp	x3, <page>
               	ldr	x2, [x3, #0x18]
               	ldrb	w0, [x4, x1]
               	eor	x0, x2, x0
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x3, #0x18]
               	add	x1, x1, #0x1
               	cmp	w1, #0x10
               	b.lo	<addr>
               	add	x4, sp, #0x3, lsl #12   // =0x3000
               	add	x4, x4, #0x5a0
               	mov	x1, #0x0                // =0
               	adrp	x3, <page>
               	ldr	x2, [x3, #0x18]
               	ldrb	w0, [x4, x1]
               	eor	x0, x2, x0
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x3, #0x18]
               	add	x1, x1, #0x1
               	cmp	w1, #0x10
               	b.lo	<addr>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	ldrsh	x0, [x1]
               	ldr	x16, [sp, #0x32e8]
               	and	x2, x16, #0xffffffffffff0000
               	and	x0, x0, #0xffff
               	orr	x3, x2, x0
               	ldrsh	x0, [x1, #0x2]
               	ldr	x16, [sp, #0x32e0]
               	and	x2, x16, #0xffffffffffff0000
               	and	x0, x0, #0xffff
               	orr	x5, x2, x0
               	ldrsh	x0, [x1, #0x4]
               	ldr	x16, [sp, #0x32d8]
               	and	x2, x16, #0xffffffffffff0000
               	and	x0, x0, #0xffff
               	orr	x6, x2, x0
               	ldrsh	x0, [x1, #0x6]
               	and	x2, x3, #0xffffffff0000ffff
               	and	x0, x0, #0xffff
               	orr	x3, x2, x0, lsl #16
               	ldrsh	x0, [x1, #0x8]
               	and	x2, x5, #0xffffffff0000ffff
               	and	x0, x0, #0xffff
               	orr	x5, x2, x0, lsl #16
               	ldrsh	x0, [x1, #0xa]
               	and	x2, x6, #0xffffffff0000ffff
               	and	x0, x0, #0xffff
               	orr	x6, x2, x0, lsl #16
               	ldrsh	x0, [x1, #0xc]
               	and	x2, x3, #0xffff0000ffffffff
               	and	x0, x0, #0xffff
               	orr	x3, x2, x0, lsl #32
               	ldrsh	x0, [x1, #0xe]
               	and	x2, x5, #0xffff0000ffffffff
               	and	x0, x0, #0xffff
               	orr	x5, x2, x0, lsl #32
               	ldrsh	x0, [x1, #0x10]
               	and	x2, x6, #0xffff0000ffffffff
               	and	x0, x0, #0xffff
               	orr	x6, x2, x0, lsl #32
               	ldrsh	x2, [x1, #0x12]
               	and	x0, x3, #0xffffffffffff
               	orr	x21, x0, x2, lsl #48
               	ldrsh	x2, [x1, #0x14]
               	and	x0, x5, #0xffffffffffff
               	orr	x15, x0, x2, lsl #48
               	ldrsh	x2, [x1, #0x16]
               	and	x0, x6, #0xffffffffffff
               	orr	x14, x0, x2, lsl #48
               	str	x21, [sp, #0x3b60]
               	str	x15, [sp, #0x3b68]
               	str	x14, [sp, #0x3b70]
               	ldrh	w0, [x1, #0x2]
               	ldrh	w2, [x1, #0x4]
               	ldrh	w3, [x1, #0x6]
               	ldrh	w5, [x1, #0x8]
               	ldrh	w6, [x1, #0xa]
               	ldrh	w7, [x1, #0xc]
               	ldrh	w8, [x1, #0xe]
               	ldrh	w9, [x1, #0x10]
               	ldrh	w10, [x1, #0x12]
               	ldrh	w11, [x1, #0x14]
               	ldrh	w12, [x1, #0x16]
               	ldrh	w13, [x1, #0x18]
               	add	x17, sp, #0x3, lsl #12  // =0x3000
               	strh	w0, [x17, #0xb78]
               	add	x17, sp, #0x3, lsl #12  // =0x3000
               	strh	w2, [x17, #0xb7a]
               	add	x17, sp, #0x3, lsl #12  // =0x3000
               	strh	w3, [x17, #0xb7c]
               	add	x17, sp, #0x3, lsl #12  // =0x3000
               	strh	w5, [x17, #0xb7e]
               	add	x17, sp, #0x3, lsl #12  // =0x3000
               	strh	w6, [x17, #0xb80]
               	add	x17, sp, #0x3, lsl #12  // =0x3000
               	strh	w7, [x17, #0xb82]
               	add	x17, sp, #0x3, lsl #12  // =0x3000
               	strh	w8, [x17, #0xb84]
               	add	x17, sp, #0x3, lsl #12  // =0x3000
               	strh	w9, [x17, #0xb86]
               	add	x17, sp, #0x3, lsl #12  // =0x3000
               	strh	w10, [x17, #0xb88]
               	add	x17, sp, #0x3, lsl #12  // =0x3000
               	strh	w11, [x17, #0xb8a]
               	add	x17, sp, #0x3, lsl #12  // =0x3000
               	strh	w12, [x17, #0xb8c]
               	add	x17, sp, #0x3, lsl #12  // =0x3000
               	strh	w13, [x17, #0xb8e]
               	ldrsh	x3, [x1, #0x6]
               	ldr	x16, [sp, #0x3300]
               	and	x2, x16, #0xffffffffffff0000
               	and	x0, x3, #0xffff
               	orr	x0, x2, x0
               	and	x2, x0, #0xffffffff0000ffff
               	and	x0, x3, #0xffff
               	orr	x0, x2, x0, lsl #16
               	and	x2, x0, #0xffff0000ffffffff
               	and	x0, x3, #0xffff
               	orr	x0, x2, x0, lsl #32
               	and	x0, x0, #0xffffffffffff
               	orr	x6, x0, x3, lsl #48
               	ldrsh	x3, [x1, #0x8]
               	ldr	x16, [sp, #0x32f8]
               	and	x2, x16, #0xffffffffffff0000
               	and	x0, x3, #0xffff
               	orr	x0, x2, x0
               	and	x2, x0, #0xffffffff0000ffff
               	and	x0, x3, #0xffff
               	orr	x0, x2, x0, lsl #16
               	and	x2, x0, #0xffff0000ffffffff
               	and	x0, x3, #0xffff
               	orr	x0, x2, x0, lsl #32
               	and	x0, x0, #0xffffffffffff
               	orr	x5, x0, x3, lsl #48
               	ldrsh	x3, [x1, #0xa]
               	ldr	x16, [sp, #0x32f0]
               	and	x2, x16, #0xffffffffffff0000
               	and	x0, x3, #0xffff
               	orr	x0, x2, x0
               	and	x2, x0, #0xffffffff0000ffff
               	and	x0, x3, #0xffff
               	orr	x0, x2, x0, lsl #16
               	and	x2, x0, #0xffff0000ffffffff
               	and	x0, x3, #0xffff
               	orr	x0, x2, x0, lsl #32
               	and	x0, x0, #0xffffffffffff
               	orr	x3, x0, x3, lsl #48
               	str	x6, [sp, #0x3b90]
               	str	x5, [sp, #0x3b98]
               	str	x3, [sp, #0x3ba0]
               	add	x2, sp, #0x3, lsl #12   // =0x3000
               	add	x2, x2, #0xb60
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0xba8
               	str	x21, [sp, #0x32e8]
               	str	x15, [sp, #0x32e0]
               	str	x14, [sp, #0x32d8]
               	str	x6, [sp, #0x3300]
               	str	x5, [sp, #0x32f8]
               	str	x3, [sp, #0x32f0]
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldr	x16, [x2, #0x10]
               	str	x16, [x0, #0x10]
               	add	x3, x1, #0xa
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0xba8
               	add	x2, x0, x1, lsl #3
               	ldrsh	x0, [x3, x1, lsl #1]
               	strh	w0, [x2, #0x6]
               	add	x1, x1, #0x1
               	cmp	w1, #0x3
               	b.lt	<addr>
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrh	w0, [x16, #0xba8]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrh	w6, [x16, #0xbaa]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrh	w9, [x16, #0xbac]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrh	w12, [x16, #0xbae]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrh	w2, [x16, #0xbb0]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrh	w5, [x16, #0xbb2]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrh	w8, [x16, #0xbb4]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrh	w11, [x16, #0xbb6]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrh	w1, [x16, #0xbb8]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrh	w3, [x16, #0xbba]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrh	w7, [x16, #0xbbc]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrh	w10, [x16, #0xbbe]
               	strh	w0, [x4]
               	strh	w2, [x4, #0x2]
               	strh	w1, [x4, #0x4]
               	strh	w6, [x4, #0x6]
               	strh	w5, [x4, #0x8]
               	strh	w3, [x4, #0xa]
               	strh	w9, [x4, #0xc]
               	strh	w8, [x4, #0xe]
               	strh	w7, [x4, #0x10]
               	strh	w12, [x4, #0x12]
               	strh	w11, [x4, #0x14]
               	strh	w10, [x4, #0x16]
               	add	x2, x4, #0x18
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0xb90
               	sub	x0, x29, #0xcd0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	sub	x0, x29, #0xcd0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldr	x16, [x0, #0x10]
               	str	x16, [x2, #0x10]
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0xb78
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0xbc0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	add	x2, x4, #0x30
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0xbc0
               	add	x0, x0, x1, lsl #3
               	ldrsh	x0, [x0]
               	strh	w0, [x2, x1, lsl #1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x3
               	b.lt	<addr>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x1, #0x0                // =0
               	adrp	x3, <page>
               	ldr	x2, [x3, #0x18]
               	ldrb	w0, [x4, x1]
               	eor	x0, x2, x0
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x3, #0x18]
               	add	x1, x1, #0x1
               	cmp	w1, #0x200
               	b.lo	<addr>
               	add	x4, sp, #0x3, lsl #12   // =0x3000
               	add	x4, x4, #0xb60
               	mov	x1, #0x0                // =0
               	adrp	x3, <page>
               	ldr	x2, [x3, #0x18]
               	ldrb	w0, [x4, x1]
               	eor	x0, x2, x0
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x3, #0x18]
               	add	x1, x1, #0x1
               	cmp	w1, #0x18
               	b.lo	<addr>
               	add	x4, sp, #0x3, lsl #12   // =0x3000
               	add	x4, x4, #0xb78
               	mov	x1, #0x0                // =0
               	adrp	x3, <page>
               	ldr	x2, [x3, #0x18]
               	ldrb	w0, [x4, x1]
               	eor	x0, x2, x0
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x3, #0x18]
               	add	x1, x1, #0x1
               	cmp	w1, #0x18
               	b.lo	<addr>
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	adrp	x6, <page>
               	add	x6, x6, <lo12>
               	ldr	d2, [x3]
               	ldr	d0, [x3, #0x8]
               	ldr	d3, [x3, #0x10]
               	ldr	d1, [x3, #0x18]
               	uzp1	v4.4h, v2.4h, v0.4h
               	uzp2	v2.4h, v2.4h, v0.4h
               	uzp1	v0.4h, v3.4h, v1.4h
               	uzp2	v1.4h, v3.4h, v1.4h
               	uzp1	v6.4h, v4.4h, v0.4h
               	uzp1	v5.4h, v2.4h, v1.4h
               	uzp2	v3.4h, v4.4h, v0.4h
               	uzp2	v1.4h, v2.4h, v1.4h
               	str	d6, [sp, #0x4340]
               	str	d5, [sp, #0x4348]
               	str	d3, [sp, #0x4350]
               	str	d1, [sp, #0x4358]
               	add	x1, x3, #0x2
               	sub	x0, x29, #0x3c0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	sub	x1, x29, #0x3c0
               	sub	x0, x29, #0x920
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldrsh	x2, [x3, #0x6]
               	ldr	x16, [sp, #0x3320]
               	and	x1, x16, #0xffffffffffff0000
               	and	x0, x2, #0xffff
               	orr	x0, x1, x0
               	and	x1, x0, #0xffffffff0000ffff
               	and	x0, x2, #0xffff
               	orr	x0, x1, x0, lsl #16
               	and	x1, x0, #0xffff0000ffffffff
               	and	x0, x2, #0xffff
               	orr	x0, x1, x0, lsl #32
               	and	x0, x0, #0xffffffffffff
               	orr	x7, x0, x2, lsl #48
               	ldrsh	x2, [x3, #0x8]
               	ldr	x16, [sp, #0x3318]
               	and	x1, x16, #0xffffffffffff0000
               	and	x0, x2, #0xffff
               	orr	x0, x1, x0
               	and	x1, x0, #0xffffffff0000ffff
               	and	x0, x2, #0xffff
               	orr	x0, x1, x0, lsl #16
               	and	x1, x0, #0xffff0000ffffffff
               	and	x0, x2, #0xffff
               	orr	x0, x1, x0, lsl #32
               	and	x0, x0, #0xffffffffffff
               	orr	x5, x0, x2, lsl #48
               	ldrsh	x2, [x3, #0xa]
               	ldr	x16, [sp, #0x3310]
               	and	x1, x16, #0xffffffffffff0000
               	and	x0, x2, #0xffff
               	orr	x0, x1, x0
               	and	x1, x0, #0xffffffff0000ffff
               	and	x0, x2, #0xffff
               	orr	x0, x1, x0, lsl #16
               	and	x1, x0, #0xffff0000ffffffff
               	and	x0, x2, #0xffff
               	orr	x0, x1, x0, lsl #32
               	and	x0, x0, #0xffffffffffff
               	orr	x4, x0, x2, lsl #48
               	ldrsh	x2, [x3, #0xc]
               	ldr	x16, [sp, #0x3308]
               	and	x1, x16, #0xffffffffffff0000
               	and	x0, x2, #0xffff
               	orr	x0, x1, x0
               	and	x1, x0, #0xffffffff0000ffff
               	and	x0, x2, #0xffff
               	orr	x0, x1, x0, lsl #16
               	and	x1, x0, #0xffff0000ffffffff
               	and	x0, x2, #0xffff
               	orr	x0, x1, x0, lsl #32
               	and	x0, x0, #0xffffffffffff
               	orr	x2, x0, x2, lsl #48
               	str	x7, [sp, #0x4380]
               	str	x5, [sp, #0x4388]
               	str	x4, [sp, #0x4390]
               	str	x2, [sp, #0x4398]
               	sub	x1, x29, #0x940
               	sub	x0, x29, #0x8c0
               	str	x7, [sp, #0x3320]
               	str	x5, [sp, #0x3318]
               	str	x4, [sp, #0x3310]
               	str	x2, [sp, #0x3308]
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x3, x3, #0xa
               	mov	x1, #0x0                // =0
               	sub	x0, x29, #0x8c0
               	add	x2, x0, x1, lsl #3
               	ldrsh	x0, [x3, x1, lsl #1]
               	strh	w0, [x2, #0x6]
               	add	x1, x1, #0x1
               	cmp	w1, #0x4
               	b.lt	<addr>
               	sub	x1, x29, #0x8c0
               	sub	x0, x29, #0x8e0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	sub	x1, x29, #0x8e0
               	sub	x0, x29, #0x240
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldr	d1, [sp, #0x43a0]
               	ldr	d0, [sp, #0x43b0]
               	zip1	v3.4h, v1.4h, v0.4h
               	ldr	d1, [sp, #0x4a40]
               	ldr	d0, [sp, #0x4a50]
               	zip2	v4.4h, v1.4h, v0.4h
               	ldr	d1, [sp, #0x4a48]
               	ldr	d0, [sp, #0x4a58]
               	zip1	v2.4h, v1.4h, v0.4h
               	zip2	v1.4h, v1.4h, v0.4h
               	zip1	v0.4h, v3.4h, v2.4h
               	str	d0, [x6]
               	zip2	v0.4h, v3.4h, v2.4h
               	str	d0, [x6, #0x8]
               	zip1	v0.4h, v4.4h, v1.4h
               	str	d0, [x6, #0x10]
               	zip2	v0.4h, v4.4h, v1.4h
               	str	d0, [x6, #0x18]
               	add	x2, x6, #0x20
               	sub	x1, x29, #0x900
               	sub	x0, x29, #0x220
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	sub	x0, x29, #0x220
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	sub	x1, x29, #0x920
               	sub	x0, x29, #0x8a0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x2, x6, #0x40
               	mov	x1, #0x0                // =0
               	sub	x0, x29, #0x8a0
               	add	x0, x0, x1, lsl #3
               	ldrsh	x0, [x0]
               	strh	w0, [x2, x1, lsl #1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x4
               	b.lt	<addr>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x1, #0x0                // =0
               	adrp	x3, <page>
               	ldr	x2, [x3, #0x18]
               	ldrb	w0, [x4, x1]
               	eor	x0, x2, x0
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x3, #0x18]
               	add	x1, x1, #0x1
               	cmp	w1, #0x200
               	b.lo	<addr>
               	sub	x4, x29, #0x940
               	mov	x1, #0x0                // =0
               	adrp	x3, <page>
               	ldr	x2, [x3, #0x18]
               	ldrb	w0, [x4, x1]
               	eor	x0, x2, x0
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x3, #0x18]
               	add	x1, x1, #0x1
               	cmp	w1, #0x20
               	b.lo	<addr>
               	sub	x4, x29, #0x920
               	mov	x1, #0x0                // =0
               	adrp	x3, <page>
               	ldr	x2, [x3, #0x18]
               	ldrb	w0, [x4, x1]
               	eor	x0, x2, x0
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x3, #0x18]
               	add	x1, x1, #0x1
               	cmp	w1, #0x20
               	b.lo	<addr>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	ldr	q1, [x1]
               	ldr	q0, [x1, #0x10]
               	uzp1	v2.8h, v1.8h, v0.8h
               	uzp2	v1.8h, v1.8h, v0.8h
               	str	q2, [sp, #0x950]
               	str	q1, [sp, #0x960]
               	add	x2, x1, #0x2
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xd50
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x2, sp, #0x1, lsl #12   // =0x1000
               	add	x2, x2, #0xd50
               	add	x0, sp, #0x990
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldrsh	x0, [x1, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x440]
               	ldrsh	x0, [x1, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x442]
               	ldrsh	x0, [x1, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x444]
               	ldrsh	x0, [x1, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x446]
               	ldrsh	x0, [x1, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x448]
               	ldrsh	x0, [x1, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x44a]
               	ldrsh	x0, [x1, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x44c]
               	ldrsh	x0, [x1, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x44e]
               	ldrsh	x0, [x1, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x450]
               	ldrsh	x0, [x1, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x452]
               	ldrsh	x0, [x1, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x454]
               	ldrsh	x0, [x1, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x456]
               	ldrsh	x0, [x1, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x458]
               	ldrsh	x0, [x1, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x45a]
               	ldrsh	x0, [x1, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x45c]
               	ldrsh	x0, [x1, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x45e]
               	ldr	q0, [sp, #0x2440]
               	ldr	q1, [sp, #0x2450]
               	str	q0, [sp, #0x9d0]
               	str	q1, [sp, #0x9e0]
               	add	x2, sp, #0x950
               	add	x0, sp, #0x9f0
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x3, x1, #0xa
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x9f0
               	add	x2, x0, x1, lsl #4
               	ldrsh	x0, [x3, x1, lsl #1]
               	strh	w0, [x2, #0xe]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	ldr	q2, [sp, #0x9f0]
               	ldr	q1, [sp, #0xa00]
               	zip1	v0.8h, v2.8h, v1.8h
               	str	q0, [x4]
               	zip2	v0.8h, v2.8h, v1.8h
               	str	q0, [x4, #0x10]
               	add	x2, x4, #0x20
               	add	x1, sp, #0x9d0
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x460
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x460
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	add	x1, sp, #0x990
               	add	x0, sp, #0xa10
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x2, x4, #0x40
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0xa10
               	add	x0, x0, x1, lsl #4
               	ldrsh	x0, [x0]
               	strh	w0, [x2, x1, lsl #1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x1, #0x0                // =0
               	adrp	x3, <page>
               	ldr	x2, [x3, #0x18]
               	ldrb	w0, [x4, x1]
               	eor	x0, x2, x0
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x0, x0, x17
               	str	x0, [x3, #0x18]
               	add	x1, x1, #0x1
               	cmp	w1, #0x200
               	b.lo	<addr>
               	add	x0, sp, #0x950
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	add	x0, sp, #0x990
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x1, #0x0                // =0
               	add	x3, sp, #0x2, lsl #12   // =0x2000
               	add	x3, x3, #0x480
               	add	x0, x1, x1, lsl #1
               	ldrsh	x0, [x2, x0, lsl #1]
               	strh	w0, [x3, x1, lsl #1]
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x480
               	add	x3, x0, #0x10
               	add	x0, x1, x1, lsl #1
               	add	x0, x0, #0x1
               	ldrsh	x0, [x2, x0, lsl #1]
               	strh	w0, [x3, x1, lsl #1]
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x480
               	add	x3, x0, #0x20
               	add	x0, x1, x1, lsl #1
               	add	x0, x0, #0x2
               	ldrsh	x0, [x2, x0, lsl #1]
               	strh	w0, [x3, x1, lsl #1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x8
               	b.lt	<addr>
               	ldr	q0, [sp, #0x2480]
               	ldr	q1, [sp, #0x2490]
               	ldr	q2, [sp, #0x24a0]
               	str	q0, [sp, #0x950]
               	str	q1, [sp, #0x960]
               	str	q2, [sp, #0x970]
               	add	x1, x2, #0x2
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xd70
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0xd70
               	add	x0, sp, #0x990
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldrsh	x0, [x2, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x4b0]
               	ldrsh	x0, [x2, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x4b2]
               	ldrsh	x0, [x2, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x4b4]
               	ldrsh	x0, [x2, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x4b6]
               	ldrsh	x0, [x2, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x4b8]
               	ldrsh	x0, [x2, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x4ba]
               	ldrsh	x0, [x2, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x4bc]
               	ldrsh	x0, [x2, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x4be]
               	ldrsh	x0, [x2, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x4c0]
               	ldrsh	x0, [x2, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x4c2]
               	ldrsh	x0, [x2, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x4c4]
               	ldrsh	x0, [x2, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x4c6]
               	ldrsh	x0, [x2, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x4c8]
               	ldrsh	x0, [x2, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x4ca]
               	ldrsh	x0, [x2, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x4cc]
               	ldrsh	x0, [x2, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x4ce]
               	ldrsh	x0, [x2, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x4d0]
               	ldrsh	x0, [x2, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x4d2]
               	ldrsh	x0, [x2, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x4d4]
               	ldrsh	x0, [x2, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x4d6]
               	ldrsh	x0, [x2, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x4d8]
               	ldrsh	x0, [x2, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x4da]
               	ldrsh	x0, [x2, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x4dc]
               	ldrsh	x0, [x2, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x4de]
               	ldr	q0, [sp, #0x24b0]
               	ldr	q1, [sp, #0x24c0]
               	ldr	q2, [sp, #0x24d0]
               	str	q0, [sp, #0xa30]
               	str	q1, [sp, #0xa40]
               	str	q2, [sp, #0xa50]
               	add	x1, sp, #0x950
               	add	x0, sp, #0xa60
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x3, x2, #0xa
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0xa60
               	add	x2, x0, x1, lsl #4
               	ldrsh	x0, [x3, x1, lsl #1]
               	strh	w0, [x2, #0xe]
               	add	x1, x1, #0x1
               	cmp	w1, #0x3
               	b.lt	<addr>
               	add	x1, sp, #0xa60
               	add	x0, sp, #0xa90
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x1, sp, #0xa90
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x4e0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	mov	x1, #0x0                // =0
               	add	x2, x1, x1, lsl #1
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x4e0
               	ldrsh	x0, [x0, x1, lsl #1]
               	strh	w0, [x4, x2, lsl #1]
               	add	x0, x1, x1, lsl #1
               	add	x2, x0, #0x1
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x4e0
               	add	x0, x0, #0x10
               	ldrsh	x0, [x0, x1, lsl #1]
               	strh	w0, [x4, x2, lsl #1]
               	add	x0, x1, x1, lsl #1
               	add	x2, x0, #0x2
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x4e0
               	add	x0, x0, #0x20
               	ldrsh	x0, [x0, x1, lsl #1]
               	strh	w0, [x4, x2, lsl #1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x8
               	b.lt	<addr>
               	add	x2, x4, #0x30
               	add	x1, sp, #0xa30
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x510
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x510
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x2, #0x20]
               	add	x1, sp, #0x990
               	add	x0, sp, #0xac0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x2, x4, #0x60
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0xac0
               	add	x0, x0, x1, lsl #4
               	ldrsh	x0, [x0]
               	strh	w0, [x2, x1, lsl #1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x3
               	b.lt	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	add	x0, sp, #0x950
               	mov	x1, #0x30               // =48
               	bl	<addr>
               	add	x0, sp, #0x990
               	mov	x1, #0x30               // =48
               	bl	<addr>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	ldr	q2, [x4]
               	ldr	q0, [x4, #0x10]
               	ldr	q3, [x4, #0x20]
               	ldr	q1, [x4, #0x30]
               	uzp1	v4.8h, v2.8h, v0.8h
               	uzp2	v2.8h, v2.8h, v0.8h
               	uzp1	v0.8h, v3.8h, v1.8h
               	uzp2	v1.8h, v3.8h, v1.8h
               	uzp1	v6.8h, v4.8h, v0.8h
               	uzp1	v5.8h, v2.8h, v1.8h
               	uzp2	v3.8h, v4.8h, v0.8h
               	uzp2	v1.8h, v2.8h, v1.8h
               	str	q6, [sp, #0x950]
               	str	q5, [sp, #0x960]
               	str	q3, [sp, #0x970]
               	str	q1, [sp, #0x980]
               	add	x1, x4, #0x2
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xda0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0xda0
               	add	x0, sp, #0x990
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x3, x4, #0x6
               	mov	x0, #0x0                // =0
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x540
               	add	x2, x1, x0, lsl #4
               	ldrsh	x1, [x3, x0, lsl #1]
               	strh	w1, [x2]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x540
               	add	x2, x1, x0, lsl #4
               	ldrsh	x1, [x3, x0, lsl #1]
               	strh	w1, [x2, #0x2]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x540
               	add	x2, x1, x0, lsl #4
               	ldrsh	x1, [x3, x0, lsl #1]
               	strh	w1, [x2, #0x4]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x540
               	add	x2, x1, x0, lsl #4
               	ldrsh	x1, [x3, x0, lsl #1]
               	strh	w1, [x2, #0x6]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x540
               	add	x2, x1, x0, lsl #4
               	ldrsh	x1, [x3, x0, lsl #1]
               	strh	w1, [x2, #0x8]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x540
               	add	x2, x1, x0, lsl #4
               	ldrsh	x1, [x3, x0, lsl #1]
               	strh	w1, [x2, #0xa]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x540
               	add	x2, x1, x0, lsl #4
               	ldrsh	x1, [x3, x0, lsl #1]
               	strh	w1, [x2, #0xc]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x540
               	add	x2, x1, x0, lsl #4
               	ldrsh	x1, [x3, x0, lsl #1]
               	strh	w1, [x2, #0xe]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	ldr	q0, [sp, #0x2540]
               	ldr	q1, [sp, #0x2550]
               	ldr	q2, [sp, #0x2560]
               	ldr	q3, [sp, #0x2570]
               	str	q0, [sp, #0xaf0]
               	str	q1, [sp, #0xb00]
               	str	q2, [sp, #0xb10]
               	str	q3, [sp, #0xb20]
               	add	x1, sp, #0x950
               	add	x0, sp, #0xb30
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x3, x4, #0xa
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0xb30
               	add	x2, x0, x1, lsl #4
               	ldrsh	x0, [x3, x1, lsl #1]
               	strh	w0, [x2, #0xe]
               	add	x1, x1, #0x1
               	cmp	w1, #0x4
               	b.lt	<addr>
               	ldr	q1, [sp, #0xb30]
               	ldr	q3, [sp, #0xb40]
               	ldr	q0, [sp, #0xb50]
               	ldr	q2, [sp, #0xb60]
               	zip1	v4.8h, v1.8h, v0.8h
               	zip2	v5.8h, v1.8h, v0.8h
               	zip1	v1.8h, v3.8h, v2.8h
               	zip2	v2.8h, v3.8h, v2.8h
               	zip1	v0.8h, v4.8h, v1.8h
               	str	q0, [x5]
               	zip2	v0.8h, v4.8h, v1.8h
               	str	q0, [x5, #0x10]
               	zip1	v0.8h, v5.8h, v2.8h
               	str	q0, [x5, #0x20]
               	zip2	v0.8h, v5.8h, v2.8h
               	str	q0, [x5, #0x30]
               	add	x2, x5, #0x40
               	add	x1, sp, #0xaf0
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x580
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x580
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x2, #0x20]
               	ldp	x16, x17, [x0, #0x30]
               	stp	x16, x17, [x2, #0x30]
               	add	x1, sp, #0x990
               	add	x0, sp, #0xb70
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x2, x5, #0x80
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0xb70
               	add	x0, x0, x1, lsl #4
               	ldrsh	x0, [x0]
               	strh	w0, [x2, x1, lsl #1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x4
               	b.lt	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	add	x0, sp, #0x950
               	mov	x1, #0x40               // =64
               	bl	<addr>
               	add	x0, sp, #0x990
               	mov	x1, #0x40               // =64
               	bl	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x9, <page>
               	add	x9, x9, <lo12>
               	ldr	d1, [x2]
               	ldr	d0, [x2, #0x8]
               	uzp1	v2.4h, v1.4h, v0.4h
               	uzp2	v1.4h, v1.4h, v0.4h
               	str	d2, [sp, #0x47b0]
               	str	d1, [sp, #0x47b8]
               	ldrh	w0, [x2, #0x2]
               	ldrh	w1, [x2, #0x4]
               	ldrh	w3, [x2, #0x6]
               	ldrh	w4, [x2, #0x8]
               	ldrh	w5, [x2, #0xa]
               	ldrh	w6, [x2, #0xc]
               	ldrh	w7, [x2, #0xe]
               	ldrh	w8, [x2, #0x10]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	strh	w0, [x17, #0x7d0]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	strh	w1, [x17, #0x7d2]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	strh	w3, [x17, #0x7d4]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	strh	w4, [x17, #0x7d6]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	strh	w5, [x17, #0x7d8]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	strh	w6, [x17, #0x7da]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	strh	w7, [x17, #0x7dc]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	strh	w8, [x17, #0x7de]
               	ldrh	w1, [x2, #0x6]
               	ldr	x16, [sp, #0x3330]
               	and	x0, x16, #0xffffffffffff0000
               	orr	x0, x0, x1
               	and	x0, x0, #0xffffffff0000ffff
               	orr	x0, x0, x1, lsl #16
               	and	x0, x0, #0xffff0000ffffffff
               	orr	x0, x0, x1, lsl #32
               	and	x0, x0, #0xffffffffffff
               	orr	x4, x0, x1, lsl #48
               	ldrh	w1, [x2, #0x8]
               	ldr	x16, [sp, #0x3328]
               	and	x0, x16, #0xffffffffffff0000
               	orr	x0, x0, x1
               	and	x0, x0, #0xffffffff0000ffff
               	orr	x0, x0, x1, lsl #16
               	and	x0, x0, #0xffff0000ffffffff
               	orr	x0, x0, x1, lsl #32
               	and	x0, x0, #0xffffffffffff
               	orr	x3, x0, x1, lsl #48
               	str	x4, [sp, #0x35f0]
               	str	x3, [sp, #0x35f8]
               	sub	x1, x29, #0x4d0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x610
               	str	x4, [sp, #0x3330]
               	str	x3, [sp, #0x3328]
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x3, x2, #0xa
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x610
               	add	x2, x0, x1, lsl #3
               	ldrh	w0, [x3, x1, lsl #1]
               	strh	w0, [x2, #0x6]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0x610
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x600
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0x600
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x8b0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	d1, [sp, #0x3600]
               	ldr	d0, [sp, #0x3608]
               	zip1	v0.4h, v1.4h, v0.4h
               	str	d0, [x9]
               	ldr	d1, [sp, #0x38b0]
               	ldr	d0, [sp, #0x38b8]
               	zip2	v0.4h, v1.4h, v0.4h
               	str	d0, [x9, #0x8]
               	add	x2, x9, #0x10
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0x5f0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x8c0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x8c0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	sub	x1, x29, #0x4b0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x620
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x2, x9, #0x20
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x620
               	add	x0, x0, x1, lsl #3
               	ldrh	w0, [x0]
               	strh	w0, [x2, x1, lsl #1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	sub	x0, x29, #0x4d0
               	mov	x1, #0x10               // =16
               	bl	<addr>
               	sub	x0, x29, #0x4b0
               	mov	x1, #0x10               // =16
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	ldrh	w2, [x0]
               	ldr	x16, [sp, #0x3348]
               	and	x1, x16, #0xffffffffffff0000
               	orr	x3, x1, x2
               	ldrh	w2, [x0, #0x2]
               	ldr	x16, [sp, #0x3340]
               	and	x1, x16, #0xffffffffffff0000
               	orr	x5, x1, x2
               	ldrh	w2, [x0, #0x4]
               	ldr	x16, [sp, #0x3338]
               	and	x1, x16, #0xffffffffffff0000
               	orr	x6, x1, x2
               	ldrh	w2, [x0, #0x6]
               	and	x1, x3, #0xffffffff0000ffff
               	orr	x3, x1, x2, lsl #16
               	ldrh	w2, [x0, #0x8]
               	and	x1, x5, #0xffffffff0000ffff
               	orr	x5, x1, x2, lsl #16
               	ldrh	w2, [x0, #0xa]
               	and	x1, x6, #0xffffffff0000ffff
               	orr	x6, x1, x2, lsl #16
               	ldrh	w2, [x0, #0xc]
               	and	x1, x3, #0xffff0000ffffffff
               	orr	x3, x1, x2, lsl #32
               	ldrh	w2, [x0, #0xe]
               	and	x1, x5, #0xffff0000ffffffff
               	orr	x5, x1, x2, lsl #32
               	ldrh	w2, [x0, #0x10]
               	and	x1, x6, #0xffff0000ffffffff
               	orr	x6, x1, x2, lsl #32
               	ldrh	w2, [x0, #0x12]
               	and	x1, x3, #0xffffffffffff
               	orr	x21, x1, x2, lsl #48
               	ldrh	w2, [x0, #0x14]
               	and	x1, x5, #0xffffffffffff
               	orr	x15, x1, x2, lsl #48
               	ldrh	w2, [x0, #0x16]
               	and	x1, x6, #0xffffffffffff
               	orr	x14, x1, x2, lsl #48
               	str	x21, [sp, #0x47a8]
               	str	x15, [sp, #0x47b0]
               	str	x14, [sp, #0x47b8]
               	ldrh	w1, [x0, #0x2]
               	ldrh	w2, [x0, #0x4]
               	ldrh	w3, [x0, #0x6]
               	ldrh	w5, [x0, #0x8]
               	ldrh	w6, [x0, #0xa]
               	ldrh	w7, [x0, #0xc]
               	ldrh	w8, [x0, #0xe]
               	ldrh	w9, [x0, #0x10]
               	ldrh	w10, [x0, #0x12]
               	ldrh	w11, [x0, #0x14]
               	ldrh	w12, [x0, #0x16]
               	ldrh	w13, [x0, #0x18]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	strh	w1, [x17, #0x7c8]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	strh	w2, [x17, #0x7ca]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	strh	w3, [x17, #0x7cc]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	strh	w5, [x17, #0x7ce]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	strh	w6, [x17, #0x7d0]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	strh	w7, [x17, #0x7d2]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	strh	w8, [x17, #0x7d4]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	strh	w9, [x17, #0x7d6]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	strh	w10, [x17, #0x7d8]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	strh	w11, [x17, #0x7da]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	strh	w12, [x17, #0x7dc]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	strh	w13, [x17, #0x7de]
               	ldrh	w2, [x0, #0x6]
               	ldr	x16, [sp, #0x3360]
               	and	x1, x16, #0xffffffffffff0000
               	orr	x1, x1, x2
               	and	x1, x1, #0xffffffff0000ffff
               	orr	x1, x1, x2, lsl #16
               	and	x1, x1, #0xffff0000ffffffff
               	orr	x1, x1, x2, lsl #32
               	and	x1, x1, #0xffffffffffff
               	orr	x6, x1, x2, lsl #48
               	ldrh	w2, [x0, #0x8]
               	ldr	x16, [sp, #0x3358]
               	and	x1, x16, #0xffffffffffff0000
               	orr	x1, x1, x2
               	and	x1, x1, #0xffffffff0000ffff
               	orr	x1, x1, x2, lsl #16
               	and	x1, x1, #0xffff0000ffffffff
               	orr	x1, x1, x2, lsl #32
               	and	x1, x1, #0xffffffffffff
               	orr	x5, x1, x2, lsl #48
               	ldrh	w2, [x0, #0xa]
               	ldr	x16, [sp, #0x3350]
               	and	x1, x16, #0xffffffffffff0000
               	orr	x1, x1, x2
               	and	x1, x1, #0xffffffff0000ffff
               	orr	x1, x1, x2, lsl #16
               	and	x1, x1, #0xffff0000ffffffff
               	orr	x1, x1, x2, lsl #32
               	and	x1, x1, #0xffffffffffff
               	orr	x3, x1, x2, lsl #48
               	str	x6, [sp, #0x3bd8]
               	str	x5, [sp, #0x3be0]
               	str	x3, [sp, #0x3be8]
               	sub	x2, x29, #0x4d8
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0xbf0
               	str	x21, [sp, #0x3348]
               	str	x15, [sp, #0x3340]
               	str	x14, [sp, #0x3338]
               	str	x6, [sp, #0x3360]
               	str	x5, [sp, #0x3358]
               	str	x3, [sp, #0x3350]
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldr	x16, [x2, #0x10]
               	str	x16, [x1, #0x10]
               	add	x3, x0, #0xa
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0xbf0
               	add	x2, x0, x1, lsl #3
               	ldrh	w0, [x3, x1, lsl #1]
               	strh	w0, [x2, #0x6]
               	add	x1, x1, #0x1
               	cmp	w1, #0x3
               	b.lt	<addr>
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrh	w0, [x16, #0xbf0]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrh	w6, [x16, #0xbf2]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrh	w9, [x16, #0xbf4]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrh	w12, [x16, #0xbf6]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrh	w2, [x16, #0xbf8]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrh	w5, [x16, #0xbfa]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrh	w8, [x16, #0xbfc]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrh	w11, [x16, #0xbfe]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrh	w1, [x16, #0xc00]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrh	w3, [x16, #0xc02]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrh	w7, [x16, #0xc04]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrh	w10, [x16, #0xc06]
               	strh	w0, [x4]
               	strh	w2, [x4, #0x2]
               	strh	w1, [x4, #0x4]
               	strh	w6, [x4, #0x6]
               	strh	w5, [x4, #0x8]
               	strh	w3, [x4, #0xa]
               	strh	w9, [x4, #0xc]
               	strh	w8, [x4, #0xe]
               	strh	w7, [x4, #0x10]
               	strh	w12, [x4, #0x12]
               	strh	w11, [x4, #0x14]
               	strh	w10, [x4, #0x16]
               	add	x2, x4, #0x18
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0xbd8
               	sub	x0, x29, #0xcb8
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	sub	x0, x29, #0xcb8
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldr	x16, [x0, #0x10]
               	str	x16, [x2, #0x10]
               	sub	x1, x29, #0x4b8
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0xc08
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	add	x2, x4, #0x30
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0xc08
               	add	x0, x0, x1, lsl #3
               	ldrh	w0, [x0]
               	strh	w0, [x2, x1, lsl #1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x3
               	b.lt	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	sub	x0, x29, #0x4d8
               	mov	x1, #0x18               // =24
               	bl	<addr>
               	sub	x0, x29, #0x4b8
               	mov	x1, #0x18               // =24
               	bl	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x6, <page>
               	add	x6, x6, <lo12>
               	ldr	d2, [x2]
               	ldr	d0, [x2, #0x8]
               	ldr	d3, [x2, #0x10]
               	ldr	d1, [x2, #0x18]
               	uzp1	v4.4h, v2.4h, v0.4h
               	uzp2	v2.4h, v2.4h, v0.4h
               	uzp1	v0.4h, v3.4h, v1.4h
               	uzp2	v1.4h, v3.4h, v1.4h
               	uzp1	v6.4h, v4.4h, v0.4h
               	uzp1	v5.4h, v2.4h, v1.4h
               	uzp2	v3.4h, v4.4h, v0.4h
               	uzp2	v1.4h, v2.4h, v1.4h
               	str	d6, [sp, #0x47a0]
               	str	d5, [sp, #0x47a8]
               	str	d3, [sp, #0x47b0]
               	str	d1, [sp, #0x47b8]
               	add	x1, x2, #0x2
               	sub	x0, x29, #0x3a0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	sub	x1, x29, #0x3a0
               	sub	x0, x29, #0x4c0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldrh	w1, [x2, #0x6]
               	ldr	x16, [sp, #0x3380]
               	and	x0, x16, #0xffffffffffff0000
               	orr	x0, x0, x1
               	and	x0, x0, #0xffffffff0000ffff
               	orr	x0, x0, x1, lsl #16
               	and	x0, x0, #0xffff0000ffffffff
               	orr	x0, x0, x1, lsl #32
               	and	x0, x0, #0xffffffffffff
               	orr	x7, x0, x1, lsl #48
               	ldrh	w1, [x2, #0x8]
               	ldr	x16, [sp, #0x3378]
               	and	x0, x16, #0xffffffffffff0000
               	orr	x0, x0, x1
               	and	x0, x0, #0xffffffff0000ffff
               	orr	x0, x0, x1, lsl #16
               	and	x0, x0, #0xffff0000ffffffff
               	orr	x0, x0, x1, lsl #32
               	and	x0, x0, #0xffffffffffff
               	orr	x5, x0, x1, lsl #48
               	ldrh	w1, [x2, #0xa]
               	ldr	x16, [sp, #0x3370]
               	and	x0, x16, #0xffffffffffff0000
               	orr	x0, x0, x1
               	and	x0, x0, #0xffffffff0000ffff
               	orr	x0, x0, x1, lsl #16
               	and	x0, x0, #0xffff0000ffffffff
               	orr	x0, x0, x1, lsl #32
               	and	x0, x0, #0xffffffffffff
               	orr	x4, x0, x1, lsl #48
               	ldrh	w1, [x2, #0xc]
               	ldr	x16, [sp, #0x3368]
               	and	x0, x16, #0xffffffffffff0000
               	orr	x0, x0, x1
               	and	x0, x0, #0xffffffff0000ffff
               	orr	x0, x0, x1, lsl #16
               	and	x0, x0, #0xffff0000ffffffff
               	orr	x0, x0, x1, lsl #32
               	and	x0, x0, #0xffffffffffff
               	orr	x3, x0, x1, lsl #48
               	str	x7, [sp, #0x4400]
               	str	x5, [sp, #0x4408]
               	str	x4, [sp, #0x4410]
               	str	x3, [sp, #0x4418]
               	sub	x1, x29, #0x4e0
               	sub	x0, x29, #0x840
               	str	x7, [sp, #0x3380]
               	str	x5, [sp, #0x3378]
               	str	x4, [sp, #0x3370]
               	str	x3, [sp, #0x3368]
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x3, x2, #0xa
               	mov	x1, #0x0                // =0
               	sub	x0, x29, #0x840
               	add	x2, x0, x1, lsl #3
               	ldrh	w0, [x3, x1, lsl #1]
               	strh	w0, [x2, #0x6]
               	add	x1, x1, #0x1
               	cmp	w1, #0x4
               	b.lt	<addr>
               	sub	x1, x29, #0x840
               	sub	x0, x29, #0x860
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	sub	x1, x29, #0x860
               	sub	x0, x29, #0x200
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldr	d1, [sp, #0x4420]
               	ldr	d0, [sp, #0x4430]
               	zip1	v3.4h, v1.4h, v0.4h
               	ldr	d1, [sp, #0x4a80]
               	ldr	d0, [sp, #0x4a90]
               	zip2	v4.4h, v1.4h, v0.4h
               	ldr	d1, [sp, #0x4a88]
               	ldr	d0, [sp, #0x4a98]
               	zip1	v2.4h, v1.4h, v0.4h
               	zip2	v1.4h, v1.4h, v0.4h
               	zip1	v0.4h, v3.4h, v2.4h
               	str	d0, [x6]
               	zip2	v0.4h, v3.4h, v2.4h
               	str	d0, [x6, #0x8]
               	zip1	v0.4h, v4.4h, v1.4h
               	str	d0, [x6, #0x10]
               	zip2	v0.4h, v4.4h, v1.4h
               	str	d0, [x6, #0x18]
               	add	x2, x6, #0x20
               	sub	x1, x29, #0x880
               	sub	x0, x29, #0x1e0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	sub	x0, x29, #0x1e0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	sub	x1, x29, #0x4c0
               	sub	x0, x29, #0x820
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x2, x6, #0x40
               	mov	x1, #0x0                // =0
               	sub	x0, x29, #0x820
               	add	x0, x0, x1, lsl #3
               	ldrh	w0, [x0]
               	strh	w0, [x2, x1, lsl #1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x4
               	b.lt	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	sub	x0, x29, #0x4e0
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	sub	x0, x29, #0x4c0
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	ldr	q1, [x1]
               	ldr	q0, [x1, #0x10]
               	uzp1	v2.8h, v1.8h, v0.8h
               	uzp2	v1.8h, v1.8h, v0.8h
               	str	q2, [sp, #0x950]
               	str	q1, [sp, #0x960]
               	add	x2, x1, #0x2
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xde0
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x2, sp, #0x1, lsl #12   // =0x1000
               	add	x2, x2, #0xde0
               	add	x0, sp, #0x990
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldrh	w0, [x1, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x5c0]
               	ldrh	w0, [x1, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x5c2]
               	ldrh	w0, [x1, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x5c4]
               	ldrh	w0, [x1, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x5c6]
               	ldrh	w0, [x1, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x5c8]
               	ldrh	w0, [x1, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x5ca]
               	ldrh	w0, [x1, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x5cc]
               	ldrh	w0, [x1, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x5ce]
               	ldrh	w0, [x1, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x5d0]
               	ldrh	w0, [x1, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x5d2]
               	ldrh	w0, [x1, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x5d4]
               	ldrh	w0, [x1, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x5d6]
               	ldrh	w0, [x1, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x5d8]
               	ldrh	w0, [x1, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x5da]
               	ldrh	w0, [x1, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x5dc]
               	ldrh	w0, [x1, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x5de]
               	ldr	q0, [sp, #0x25c0]
               	ldr	q1, [sp, #0x25d0]
               	str	q0, [sp, #0xbb0]
               	str	q1, [sp, #0xbc0]
               	add	x2, sp, #0x950
               	add	x0, sp, #0xbd0
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x3, x1, #0xa
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0xbd0
               	add	x2, x0, x1, lsl #4
               	ldrh	w0, [x3, x1, lsl #1]
               	strh	w0, [x2, #0xe]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	ldr	q2, [sp, #0xbd0]
               	ldr	q1, [sp, #0xbe0]
               	zip1	v0.8h, v2.8h, v1.8h
               	str	q0, [x4]
               	zip2	v0.8h, v2.8h, v1.8h
               	str	q0, [x4, #0x10]
               	add	x2, x4, #0x20
               	add	x1, sp, #0xbb0
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x5e0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x5e0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	add	x1, sp, #0x990
               	add	x0, sp, #0xbf0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x2, x4, #0x40
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0xbf0
               	add	x0, x0, x1, lsl #4
               	ldrh	w0, [x0]
               	strh	w0, [x2, x1, lsl #1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	add	x0, sp, #0x950
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	add	x0, sp, #0x990
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x1, #0x0                // =0
               	add	x3, sp, #0x2, lsl #12   // =0x2000
               	add	x3, x3, #0x600
               	add	x0, x1, x1, lsl #1
               	ldrh	w0, [x2, x0, lsl #1]
               	strh	w0, [x3, x1, lsl #1]
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x600
               	add	x3, x0, #0x10
               	add	x0, x1, x1, lsl #1
               	add	x0, x0, #0x1
               	ldrh	w0, [x2, x0, lsl #1]
               	strh	w0, [x3, x1, lsl #1]
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x600
               	add	x3, x0, #0x20
               	add	x0, x1, x1, lsl #1
               	add	x0, x0, #0x2
               	ldrh	w0, [x2, x0, lsl #1]
               	strh	w0, [x3, x1, lsl #1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x8
               	b.lt	<addr>
               	ldr	q0, [sp, #0x2600]
               	ldr	q1, [sp, #0x2610]
               	ldr	q2, [sp, #0x2620]
               	str	q0, [sp, #0x950]
               	str	q1, [sp, #0x960]
               	str	q2, [sp, #0x970]
               	add	x1, x2, #0x2
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xe00
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0xe00
               	add	x0, sp, #0x990
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldrh	w0, [x2, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x630]
               	ldrh	w0, [x2, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x632]
               	ldrh	w0, [x2, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x634]
               	ldrh	w0, [x2, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x636]
               	ldrh	w0, [x2, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x638]
               	ldrh	w0, [x2, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x63a]
               	ldrh	w0, [x2, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x63c]
               	ldrh	w0, [x2, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x63e]
               	ldrh	w0, [x2, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x640]
               	ldrh	w0, [x2, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x642]
               	ldrh	w0, [x2, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x644]
               	ldrh	w0, [x2, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x646]
               	ldrh	w0, [x2, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x648]
               	ldrh	w0, [x2, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x64a]
               	ldrh	w0, [x2, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x64c]
               	ldrh	w0, [x2, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x64e]
               	ldrh	w0, [x2, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x650]
               	ldrh	w0, [x2, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x652]
               	ldrh	w0, [x2, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x654]
               	ldrh	w0, [x2, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x656]
               	ldrh	w0, [x2, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x658]
               	ldrh	w0, [x2, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x65a]
               	ldrh	w0, [x2, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x65c]
               	ldrh	w0, [x2, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x65e]
               	ldr	q0, [sp, #0x2630]
               	ldr	q1, [sp, #0x2640]
               	ldr	q2, [sp, #0x2650]
               	str	q0, [sp, #0xc10]
               	str	q1, [sp, #0xc20]
               	str	q2, [sp, #0xc30]
               	add	x1, sp, #0x950
               	add	x0, sp, #0xc40
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x3, x2, #0xa
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0xc40
               	add	x2, x0, x1, lsl #4
               	ldrh	w0, [x3, x1, lsl #1]
               	strh	w0, [x2, #0xe]
               	add	x1, x1, #0x1
               	cmp	w1, #0x3
               	b.lt	<addr>
               	add	x1, sp, #0xc40
               	add	x0, sp, #0xc70
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x1, sp, #0xc70
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x660
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	mov	x1, #0x0                // =0
               	add	x2, x1, x1, lsl #1
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x660
               	ldrh	w0, [x0, x1, lsl #1]
               	strh	w0, [x4, x2, lsl #1]
               	add	x0, x1, x1, lsl #1
               	add	x2, x0, #0x1
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x660
               	add	x0, x0, #0x10
               	ldrh	w0, [x0, x1, lsl #1]
               	strh	w0, [x4, x2, lsl #1]
               	add	x0, x1, x1, lsl #1
               	add	x2, x0, #0x2
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x660
               	add	x0, x0, #0x20
               	ldrh	w0, [x0, x1, lsl #1]
               	strh	w0, [x4, x2, lsl #1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x8
               	b.lt	<addr>
               	add	x2, x4, #0x30
               	add	x1, sp, #0xc10
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x690
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x690
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x2, #0x20]
               	add	x1, sp, #0x990
               	add	x0, sp, #0xca0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x2, x4, #0x60
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0xca0
               	add	x0, x0, x1, lsl #4
               	ldrh	w0, [x0]
               	strh	w0, [x2, x1, lsl #1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x3
               	b.lt	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	add	x0, sp, #0x950
               	mov	x1, #0x30               // =48
               	bl	<addr>
               	add	x0, sp, #0x990
               	mov	x1, #0x30               // =48
               	bl	<addr>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	ldr	q2, [x4]
               	ldr	q0, [x4, #0x10]
               	ldr	q3, [x4, #0x20]
               	ldr	q1, [x4, #0x30]
               	uzp1	v4.8h, v2.8h, v0.8h
               	uzp2	v2.8h, v2.8h, v0.8h
               	uzp1	v0.8h, v3.8h, v1.8h
               	uzp2	v1.8h, v3.8h, v1.8h
               	uzp1	v6.8h, v4.8h, v0.8h
               	uzp1	v5.8h, v2.8h, v1.8h
               	uzp2	v3.8h, v4.8h, v0.8h
               	uzp2	v1.8h, v2.8h, v1.8h
               	str	q6, [sp, #0x950]
               	str	q5, [sp, #0x960]
               	str	q3, [sp, #0x970]
               	str	q1, [sp, #0x980]
               	add	x1, x4, #0x2
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xe30
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0xe30
               	add	x0, sp, #0x990
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x3, x4, #0x6
               	mov	x0, #0x0                // =0
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x6c0
               	add	x2, x1, x0, lsl #4
               	ldrh	w1, [x3, x0, lsl #1]
               	strh	w1, [x2]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x6c0
               	add	x2, x1, x0, lsl #4
               	ldrh	w1, [x3, x0, lsl #1]
               	strh	w1, [x2, #0x2]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x6c0
               	add	x2, x1, x0, lsl #4
               	ldrh	w1, [x3, x0, lsl #1]
               	strh	w1, [x2, #0x4]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x6c0
               	add	x2, x1, x0, lsl #4
               	ldrh	w1, [x3, x0, lsl #1]
               	strh	w1, [x2, #0x6]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x6c0
               	add	x2, x1, x0, lsl #4
               	ldrh	w1, [x3, x0, lsl #1]
               	strh	w1, [x2, #0x8]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x6c0
               	add	x2, x1, x0, lsl #4
               	ldrh	w1, [x3, x0, lsl #1]
               	strh	w1, [x2, #0xa]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x6c0
               	add	x2, x1, x0, lsl #4
               	ldrh	w1, [x3, x0, lsl #1]
               	strh	w1, [x2, #0xc]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x6c0
               	add	x2, x1, x0, lsl #4
               	ldrh	w1, [x3, x0, lsl #1]
               	strh	w1, [x2, #0xe]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	ldr	q0, [sp, #0x26c0]
               	ldr	q1, [sp, #0x26d0]
               	ldr	q2, [sp, #0x26e0]
               	ldr	q3, [sp, #0x26f0]
               	str	q0, [sp, #0xcd0]
               	str	q1, [sp, #0xce0]
               	str	q2, [sp, #0xcf0]
               	str	q3, [sp, #0xd00]
               	add	x1, sp, #0x950
               	add	x0, sp, #0xd10
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x3, x4, #0xa
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0xd10
               	add	x2, x0, x1, lsl #4
               	ldrh	w0, [x3, x1, lsl #1]
               	strh	w0, [x2, #0xe]
               	add	x1, x1, #0x1
               	cmp	w1, #0x4
               	b.lt	<addr>
               	ldr	q1, [sp, #0xd10]
               	ldr	q3, [sp, #0xd20]
               	ldr	q0, [sp, #0xd30]
               	ldr	q2, [sp, #0xd40]
               	zip1	v4.8h, v1.8h, v0.8h
               	zip2	v5.8h, v1.8h, v0.8h
               	zip1	v1.8h, v3.8h, v2.8h
               	zip2	v2.8h, v3.8h, v2.8h
               	zip1	v0.8h, v4.8h, v1.8h
               	str	q0, [x5]
               	zip2	v0.8h, v4.8h, v1.8h
               	str	q0, [x5, #0x10]
               	zip1	v0.8h, v5.8h, v2.8h
               	str	q0, [x5, #0x20]
               	zip2	v0.8h, v5.8h, v2.8h
               	str	q0, [x5, #0x30]
               	add	x2, x5, #0x40
               	add	x1, sp, #0xcd0
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x700
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x700
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x2, #0x20]
               	ldp	x16, x17, [x0, #0x30]
               	stp	x16, x17, [x2, #0x30]
               	add	x1, sp, #0x990
               	add	x0, sp, #0xd50
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x2, x5, #0x80
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0xd50
               	add	x0, x0, x1, lsl #4
               	ldrh	w0, [x0]
               	strh	w0, [x2, x1, lsl #1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x4
               	b.lt	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	add	x0, sp, #0x950
               	mov	x1, #0x40               // =64
               	bl	<addr>
               	add	x0, sp, #0x990
               	mov	x1, #0x40               // =64
               	bl	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x9, <page>
               	add	x9, x9, <lo12>
               	ldr	d1, [x2]
               	ldr	d0, [x2, #0x8]
               	uzp1	v2.4h, v1.4h, v0.4h
               	uzp2	v1.4h, v1.4h, v0.4h
               	str	d2, [sp, #0x47b0]
               	str	d1, [sp, #0x47b8]
               	ldrh	w0, [x2, #0x2]
               	ldrh	w1, [x2, #0x4]
               	ldrh	w3, [x2, #0x6]
               	ldrh	w4, [x2, #0x8]
               	ldrh	w5, [x2, #0xa]
               	ldrh	w6, [x2, #0xc]
               	ldrh	w7, [x2, #0xe]
               	ldrh	w8, [x2, #0x10]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	strh	w0, [x17, #0x7d0]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	strh	w1, [x17, #0x7d2]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	strh	w3, [x17, #0x7d4]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	strh	w4, [x17, #0x7d6]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	strh	w5, [x17, #0x7d8]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	strh	w6, [x17, #0x7da]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	strh	w7, [x17, #0x7dc]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	strh	w8, [x17, #0x7de]
               	ldrh	w1, [x2, #0x6]
               	ldr	x16, [sp, #0x3390]
               	and	x0, x16, #0xffffffffffff0000
               	orr	x0, x0, x1
               	and	x0, x0, #0xffffffff0000ffff
               	orr	x0, x0, x1, lsl #16
               	and	x0, x0, #0xffff0000ffffffff
               	orr	x0, x0, x1, lsl #32
               	and	x0, x0, #0xffffffffffff
               	orr	x4, x0, x1, lsl #48
               	ldrh	w1, [x2, #0x8]
               	ldr	x16, [sp, #0x3388]
               	and	x0, x16, #0xffffffffffff0000
               	orr	x0, x0, x1
               	and	x0, x0, #0xffffffff0000ffff
               	orr	x0, x0, x1, lsl #16
               	and	x0, x0, #0xffff0000ffffffff
               	orr	x0, x0, x1, lsl #32
               	and	x0, x0, #0xffffffffffff
               	orr	x3, x0, x1, lsl #48
               	str	x4, [sp, #0x3630]
               	str	x3, [sp, #0x3638]
               	sub	x1, x29, #0x4d0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x650
               	str	x4, [sp, #0x3390]
               	str	x3, [sp, #0x3388]
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x3, x2, #0xa
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x650
               	add	x2, x0, x1, lsl #3
               	ldrh	w0, [x3, x1, lsl #1]
               	strh	w0, [x2, #0x6]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0x650
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x640
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0x640
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x8d0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	d1, [sp, #0x3640]
               	ldr	d0, [sp, #0x3648]
               	zip1	v0.4h, v1.4h, v0.4h
               	str	d0, [x9]
               	ldr	d1, [sp, #0x38d0]
               	ldr	d0, [sp, #0x38d8]
               	zip2	v0.4h, v1.4h, v0.4h
               	str	d0, [x9, #0x8]
               	add	x2, x9, #0x10
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0x630
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x8e0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x8e0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	sub	x1, x29, #0x4b0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x660
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x2, x9, #0x20
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x660
               	add	x0, x0, x1, lsl #3
               	ldrh	w0, [x0]
               	strh	w0, [x2, x1, lsl #1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	sub	x0, x29, #0x4d0
               	mov	x1, #0x10               // =16
               	bl	<addr>
               	sub	x0, x29, #0x4b0
               	mov	x1, #0x10               // =16
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	ldrh	w2, [x0]
               	ldr	x16, [sp, #0x33a8]
               	and	x1, x16, #0xffffffffffff0000
               	orr	x3, x1, x2
               	ldrh	w2, [x0, #0x2]
               	ldr	x16, [sp, #0x33a0]
               	and	x1, x16, #0xffffffffffff0000
               	orr	x5, x1, x2
               	ldrh	w2, [x0, #0x4]
               	ldr	x16, [sp, #0x3398]
               	and	x1, x16, #0xffffffffffff0000
               	orr	x6, x1, x2
               	ldrh	w2, [x0, #0x6]
               	and	x1, x3, #0xffffffff0000ffff
               	orr	x3, x1, x2, lsl #16
               	ldrh	w2, [x0, #0x8]
               	and	x1, x5, #0xffffffff0000ffff
               	orr	x5, x1, x2, lsl #16
               	ldrh	w2, [x0, #0xa]
               	and	x1, x6, #0xffffffff0000ffff
               	orr	x6, x1, x2, lsl #16
               	ldrh	w2, [x0, #0xc]
               	and	x1, x3, #0xffff0000ffffffff
               	orr	x3, x1, x2, lsl #32
               	ldrh	w2, [x0, #0xe]
               	and	x1, x5, #0xffff0000ffffffff
               	orr	x5, x1, x2, lsl #32
               	ldrh	w2, [x0, #0x10]
               	and	x1, x6, #0xffff0000ffffffff
               	orr	x6, x1, x2, lsl #32
               	ldrh	w2, [x0, #0x12]
               	and	x1, x3, #0xffffffffffff
               	orr	x21, x1, x2, lsl #48
               	ldrh	w2, [x0, #0x14]
               	and	x1, x5, #0xffffffffffff
               	orr	x15, x1, x2, lsl #48
               	ldrh	w2, [x0, #0x16]
               	and	x1, x6, #0xffffffffffff
               	orr	x14, x1, x2, lsl #48
               	str	x21, [sp, #0x47a8]
               	str	x15, [sp, #0x47b0]
               	str	x14, [sp, #0x47b8]
               	ldrh	w1, [x0, #0x2]
               	ldrh	w2, [x0, #0x4]
               	ldrh	w3, [x0, #0x6]
               	ldrh	w5, [x0, #0x8]
               	ldrh	w6, [x0, #0xa]
               	ldrh	w7, [x0, #0xc]
               	ldrh	w8, [x0, #0xe]
               	ldrh	w9, [x0, #0x10]
               	ldrh	w10, [x0, #0x12]
               	ldrh	w11, [x0, #0x14]
               	ldrh	w12, [x0, #0x16]
               	ldrh	w13, [x0, #0x18]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	strh	w1, [x17, #0x7c8]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	strh	w2, [x17, #0x7ca]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	strh	w3, [x17, #0x7cc]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	strh	w5, [x17, #0x7ce]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	strh	w6, [x17, #0x7d0]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	strh	w7, [x17, #0x7d2]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	strh	w8, [x17, #0x7d4]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	strh	w9, [x17, #0x7d6]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	strh	w10, [x17, #0x7d8]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	strh	w11, [x17, #0x7da]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	strh	w12, [x17, #0x7dc]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	strh	w13, [x17, #0x7de]
               	ldrh	w2, [x0, #0x6]
               	ldr	x16, [sp, #0x33c0]
               	and	x1, x16, #0xffffffffffff0000
               	orr	x1, x1, x2
               	and	x1, x1, #0xffffffff0000ffff
               	orr	x1, x1, x2, lsl #16
               	and	x1, x1, #0xffff0000ffffffff
               	orr	x1, x1, x2, lsl #32
               	and	x1, x1, #0xffffffffffff
               	orr	x6, x1, x2, lsl #48
               	ldrh	w2, [x0, #0x8]
               	ldr	x16, [sp, #0x33b8]
               	and	x1, x16, #0xffffffffffff0000
               	orr	x1, x1, x2
               	and	x1, x1, #0xffffffff0000ffff
               	orr	x1, x1, x2, lsl #16
               	and	x1, x1, #0xffff0000ffffffff
               	orr	x1, x1, x2, lsl #32
               	and	x1, x1, #0xffffffffffff
               	orr	x5, x1, x2, lsl #48
               	ldrh	w2, [x0, #0xa]
               	ldr	x16, [sp, #0x33b0]
               	and	x1, x16, #0xffffffffffff0000
               	orr	x1, x1, x2
               	and	x1, x1, #0xffffffff0000ffff
               	orr	x1, x1, x2, lsl #16
               	and	x1, x1, #0xffff0000ffffffff
               	orr	x1, x1, x2, lsl #32
               	and	x1, x1, #0xffffffffffff
               	orr	x3, x1, x2, lsl #48
               	str	x6, [sp, #0x3c20]
               	str	x5, [sp, #0x3c28]
               	str	x3, [sp, #0x3c30]
               	sub	x2, x29, #0x4d8
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0xc38
               	str	x21, [sp, #0x33a8]
               	str	x15, [sp, #0x33a0]
               	str	x14, [sp, #0x3398]
               	str	x6, [sp, #0x33c0]
               	str	x5, [sp, #0x33b8]
               	str	x3, [sp, #0x33b0]
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldr	x16, [x2, #0x10]
               	str	x16, [x1, #0x10]
               	add	x3, x0, #0xa
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0xc38
               	add	x2, x0, x1, lsl #3
               	ldrh	w0, [x3, x1, lsl #1]
               	strh	w0, [x2, #0x6]
               	add	x1, x1, #0x1
               	cmp	w1, #0x3
               	b.lt	<addr>
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrh	w0, [x16, #0xc38]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrh	w6, [x16, #0xc3a]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrh	w9, [x16, #0xc3c]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrh	w12, [x16, #0xc3e]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrh	w2, [x16, #0xc40]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrh	w5, [x16, #0xc42]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrh	w8, [x16, #0xc44]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrh	w11, [x16, #0xc46]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrh	w1, [x16, #0xc48]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrh	w3, [x16, #0xc4a]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrh	w7, [x16, #0xc4c]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrh	w10, [x16, #0xc4e]
               	strh	w0, [x4]
               	strh	w2, [x4, #0x2]
               	strh	w1, [x4, #0x4]
               	strh	w6, [x4, #0x6]
               	strh	w5, [x4, #0x8]
               	strh	w3, [x4, #0xa]
               	strh	w9, [x4, #0xc]
               	strh	w8, [x4, #0xe]
               	strh	w7, [x4, #0x10]
               	strh	w12, [x4, #0x12]
               	strh	w11, [x4, #0x14]
               	strh	w10, [x4, #0x16]
               	add	x2, x4, #0x18
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0xc20
               	sub	x0, x29, #0xca0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	sub	x0, x29, #0xca0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldr	x16, [x0, #0x10]
               	str	x16, [x2, #0x10]
               	sub	x1, x29, #0x4b8
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0xc50
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	add	x2, x4, #0x30
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0xc50
               	add	x0, x0, x1, lsl #3
               	ldrh	w0, [x0]
               	strh	w0, [x2, x1, lsl #1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x3
               	b.lt	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	sub	x0, x29, #0x4d8
               	mov	x1, #0x18               // =24
               	bl	<addr>
               	sub	x0, x29, #0x4b8
               	mov	x1, #0x18               // =24
               	bl	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x6, <page>
               	add	x6, x6, <lo12>
               	ldr	d2, [x2]
               	ldr	d0, [x2, #0x8]
               	ldr	d3, [x2, #0x10]
               	ldr	d1, [x2, #0x18]
               	uzp1	v4.4h, v2.4h, v0.4h
               	uzp2	v2.4h, v2.4h, v0.4h
               	uzp1	v0.4h, v3.4h, v1.4h
               	uzp2	v1.4h, v3.4h, v1.4h
               	uzp1	v6.4h, v4.4h, v0.4h
               	uzp1	v5.4h, v2.4h, v1.4h
               	uzp2	v3.4h, v4.4h, v0.4h
               	uzp2	v1.4h, v2.4h, v1.4h
               	str	d6, [sp, #0x47a0]
               	str	d5, [sp, #0x47a8]
               	str	d3, [sp, #0x47b0]
               	str	d1, [sp, #0x47b8]
               	add	x1, x2, #0x2
               	sub	x0, x29, #0x380
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	sub	x1, x29, #0x380
               	sub	x0, x29, #0x4c0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldrh	w1, [x2, #0x6]
               	ldr	x16, [sp, #0x33e0]
               	and	x0, x16, #0xffffffffffff0000
               	orr	x0, x0, x1
               	and	x0, x0, #0xffffffff0000ffff
               	orr	x0, x0, x1, lsl #16
               	and	x0, x0, #0xffff0000ffffffff
               	orr	x0, x0, x1, lsl #32
               	and	x0, x0, #0xffffffffffff
               	orr	x7, x0, x1, lsl #48
               	ldrh	w1, [x2, #0x8]
               	ldr	x16, [sp, #0x33d8]
               	and	x0, x16, #0xffffffffffff0000
               	orr	x0, x0, x1
               	and	x0, x0, #0xffffffff0000ffff
               	orr	x0, x0, x1, lsl #16
               	and	x0, x0, #0xffff0000ffffffff
               	orr	x0, x0, x1, lsl #32
               	and	x0, x0, #0xffffffffffff
               	orr	x5, x0, x1, lsl #48
               	ldrh	w1, [x2, #0xa]
               	ldr	x16, [sp, #0x33d0]
               	and	x0, x16, #0xffffffffffff0000
               	orr	x0, x0, x1
               	and	x0, x0, #0xffffffff0000ffff
               	orr	x0, x0, x1, lsl #16
               	and	x0, x0, #0xffff0000ffffffff
               	orr	x0, x0, x1, lsl #32
               	and	x0, x0, #0xffffffffffff
               	orr	x4, x0, x1, lsl #48
               	ldrh	w1, [x2, #0xc]
               	ldr	x16, [sp, #0x33c8]
               	and	x0, x16, #0xffffffffffff0000
               	orr	x0, x0, x1
               	and	x0, x0, #0xffffffff0000ffff
               	orr	x0, x0, x1, lsl #16
               	and	x0, x0, #0xffff0000ffffffff
               	orr	x0, x0, x1, lsl #32
               	and	x0, x0, #0xffffffffffff
               	orr	x3, x0, x1, lsl #48
               	str	x7, [sp, #0x4480]
               	str	x5, [sp, #0x4488]
               	str	x4, [sp, #0x4490]
               	str	x3, [sp, #0x4498]
               	sub	x1, x29, #0x4e0
               	sub	x0, x29, #0x7c0
               	str	x7, [sp, #0x33e0]
               	str	x5, [sp, #0x33d8]
               	str	x4, [sp, #0x33d0]
               	str	x3, [sp, #0x33c8]
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x3, x2, #0xa
               	mov	x1, #0x0                // =0
               	sub	x0, x29, #0x7c0
               	add	x2, x0, x1, lsl #3
               	ldrh	w0, [x3, x1, lsl #1]
               	strh	w0, [x2, #0x6]
               	add	x1, x1, #0x1
               	cmp	w1, #0x4
               	b.lt	<addr>
               	sub	x1, x29, #0x7c0
               	sub	x0, x29, #0x7e0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	sub	x1, x29, #0x7e0
               	sub	x0, x29, #0x1c0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldr	d1, [sp, #0x44a0]
               	ldr	d0, [sp, #0x44b0]
               	zip1	v3.4h, v1.4h, v0.4h
               	ldr	d1, [sp, #0x4ac0]
               	ldr	d0, [sp, #0x4ad0]
               	zip2	v4.4h, v1.4h, v0.4h
               	ldr	d1, [sp, #0x4ac8]
               	ldr	d0, [sp, #0x4ad8]
               	zip1	v2.4h, v1.4h, v0.4h
               	zip2	v1.4h, v1.4h, v0.4h
               	zip1	v0.4h, v3.4h, v2.4h
               	str	d0, [x6]
               	zip2	v0.4h, v3.4h, v2.4h
               	str	d0, [x6, #0x8]
               	zip1	v0.4h, v4.4h, v1.4h
               	str	d0, [x6, #0x10]
               	zip2	v0.4h, v4.4h, v1.4h
               	str	d0, [x6, #0x18]
               	add	x2, x6, #0x20
               	sub	x1, x29, #0x800
               	sub	x0, x29, #0x1a0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	sub	x0, x29, #0x1a0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	sub	x1, x29, #0x4c0
               	sub	x0, x29, #0x7a0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x2, x6, #0x40
               	mov	x1, #0x0                // =0
               	sub	x0, x29, #0x7a0
               	add	x0, x0, x1, lsl #3
               	ldrh	w0, [x0]
               	strh	w0, [x2, x1, lsl #1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x4
               	b.lt	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	sub	x0, x29, #0x4e0
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	sub	x0, x29, #0x4c0
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	ldr	q1, [x1]
               	ldr	q0, [x1, #0x10]
               	uzp1	v2.8h, v1.8h, v0.8h
               	uzp2	v1.8h, v1.8h, v0.8h
               	str	q2, [sp, #0x950]
               	str	q1, [sp, #0x960]
               	add	x2, x1, #0x2
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xe70
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x2, sp, #0x1, lsl #12   // =0x1000
               	add	x2, x2, #0xe70
               	add	x0, sp, #0x990
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldrh	w0, [x1, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x740]
               	ldrh	w0, [x1, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x742]
               	ldrh	w0, [x1, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x744]
               	ldrh	w0, [x1, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x746]
               	ldrh	w0, [x1, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x748]
               	ldrh	w0, [x1, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x74a]
               	ldrh	w0, [x1, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x74c]
               	ldrh	w0, [x1, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x74e]
               	ldrh	w0, [x1, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x750]
               	ldrh	w0, [x1, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x752]
               	ldrh	w0, [x1, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x754]
               	ldrh	w0, [x1, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x756]
               	ldrh	w0, [x1, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x758]
               	ldrh	w0, [x1, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x75a]
               	ldrh	w0, [x1, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x75c]
               	ldrh	w0, [x1, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x75e]
               	ldr	q0, [sp, #0x2740]
               	ldr	q1, [sp, #0x2750]
               	str	q0, [sp, #0xd90]
               	str	q1, [sp, #0xda0]
               	add	x2, sp, #0x950
               	add	x0, sp, #0xdb0
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x3, x1, #0xa
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0xdb0
               	add	x2, x0, x1, lsl #4
               	ldrh	w0, [x3, x1, lsl #1]
               	strh	w0, [x2, #0xe]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	ldr	q2, [sp, #0xdb0]
               	ldr	q1, [sp, #0xdc0]
               	zip1	v0.8h, v2.8h, v1.8h
               	str	q0, [x4]
               	zip2	v0.8h, v2.8h, v1.8h
               	str	q0, [x4, #0x10]
               	add	x2, x4, #0x20
               	add	x1, sp, #0xd90
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x760
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x760
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	add	x1, sp, #0x990
               	add	x0, sp, #0xdd0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x2, x4, #0x40
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0xdd0
               	add	x0, x0, x1, lsl #4
               	ldrh	w0, [x0]
               	strh	w0, [x2, x1, lsl #1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	add	x0, sp, #0x950
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	add	x0, sp, #0x990
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x1, #0x0                // =0
               	add	x3, sp, #0x2, lsl #12   // =0x2000
               	add	x3, x3, #0x780
               	add	x0, x1, x1, lsl #1
               	ldrh	w0, [x2, x0, lsl #1]
               	strh	w0, [x3, x1, lsl #1]
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x780
               	add	x3, x0, #0x10
               	add	x0, x1, x1, lsl #1
               	add	x0, x0, #0x1
               	ldrh	w0, [x2, x0, lsl #1]
               	strh	w0, [x3, x1, lsl #1]
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x780
               	add	x3, x0, #0x20
               	add	x0, x1, x1, lsl #1
               	add	x0, x0, #0x2
               	ldrh	w0, [x2, x0, lsl #1]
               	strh	w0, [x3, x1, lsl #1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x8
               	b.lt	<addr>
               	ldr	q0, [sp, #0x2780]
               	ldr	q1, [sp, #0x2790]
               	ldr	q2, [sp, #0x27a0]
               	str	q0, [sp, #0x950]
               	str	q1, [sp, #0x960]
               	str	q2, [sp, #0x970]
               	add	x1, x2, #0x2
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xe90
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0xe90
               	add	x0, sp, #0x990
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldrh	w0, [x2, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x7b0]
               	ldrh	w0, [x2, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x7b2]
               	ldrh	w0, [x2, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x7b4]
               	ldrh	w0, [x2, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x7b6]
               	ldrh	w0, [x2, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x7b8]
               	ldrh	w0, [x2, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x7ba]
               	ldrh	w0, [x2, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x7bc]
               	ldrh	w0, [x2, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x7be]
               	ldrh	w0, [x2, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x7c0]
               	ldrh	w0, [x2, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x7c2]
               	ldrh	w0, [x2, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x7c4]
               	ldrh	w0, [x2, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x7c6]
               	ldrh	w0, [x2, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x7c8]
               	ldrh	w0, [x2, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x7ca]
               	ldrh	w0, [x2, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x7cc]
               	ldrh	w0, [x2, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x7ce]
               	ldrh	w0, [x2, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x7d0]
               	ldrh	w0, [x2, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x7d2]
               	ldrh	w0, [x2, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x7d4]
               	ldrh	w0, [x2, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x7d6]
               	ldrh	w0, [x2, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x7d8]
               	ldrh	w0, [x2, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x7da]
               	ldrh	w0, [x2, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x7dc]
               	ldrh	w0, [x2, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0x7de]
               	ldr	q0, [sp, #0x27b0]
               	ldr	q1, [sp, #0x27c0]
               	ldr	q2, [sp, #0x27d0]
               	str	q0, [sp, #0xdf0]
               	str	q1, [sp, #0xe00]
               	str	q2, [sp, #0xe10]
               	add	x1, sp, #0x950
               	add	x0, sp, #0xe20
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x3, x2, #0xa
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0xe20
               	add	x2, x0, x1, lsl #4
               	ldrh	w0, [x3, x1, lsl #1]
               	strh	w0, [x2, #0xe]
               	add	x1, x1, #0x1
               	cmp	w1, #0x3
               	b.lt	<addr>
               	add	x1, sp, #0xe20
               	add	x0, sp, #0xe50
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x1, sp, #0xe50
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x7e0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	mov	x1, #0x0                // =0
               	add	x2, x1, x1, lsl #1
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x7e0
               	ldrh	w0, [x0, x1, lsl #1]
               	strh	w0, [x4, x2, lsl #1]
               	add	x0, x1, x1, lsl #1
               	add	x2, x0, #0x1
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x7e0
               	add	x0, x0, #0x10
               	ldrh	w0, [x0, x1, lsl #1]
               	strh	w0, [x4, x2, lsl #1]
               	add	x0, x1, x1, lsl #1
               	add	x2, x0, #0x2
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x7e0
               	add	x0, x0, #0x20
               	ldrh	w0, [x0, x1, lsl #1]
               	strh	w0, [x4, x2, lsl #1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x8
               	b.lt	<addr>
               	add	x2, x4, #0x30
               	add	x1, sp, #0xdf0
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x810
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x810
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x2, #0x20]
               	add	x1, sp, #0x990
               	add	x0, sp, #0xe80
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x2, x4, #0x60
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0xe80
               	add	x0, x0, x1, lsl #4
               	ldrh	w0, [x0]
               	strh	w0, [x2, x1, lsl #1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x3
               	b.lt	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	add	x0, sp, #0x950
               	mov	x1, #0x30               // =48
               	bl	<addr>
               	add	x0, sp, #0x990
               	mov	x1, #0x30               // =48
               	bl	<addr>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	ldr	q2, [x4]
               	ldr	q0, [x4, #0x10]
               	ldr	q3, [x4, #0x20]
               	ldr	q1, [x4, #0x30]
               	uzp1	v4.8h, v2.8h, v0.8h
               	uzp2	v2.8h, v2.8h, v0.8h
               	uzp1	v0.8h, v3.8h, v1.8h
               	uzp2	v1.8h, v3.8h, v1.8h
               	uzp1	v6.8h, v4.8h, v0.8h
               	uzp1	v5.8h, v2.8h, v1.8h
               	uzp2	v3.8h, v4.8h, v0.8h
               	uzp2	v1.8h, v2.8h, v1.8h
               	str	q6, [sp, #0x950]
               	str	q5, [sp, #0x960]
               	str	q3, [sp, #0x970]
               	str	q1, [sp, #0x980]
               	add	x1, x4, #0x2
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xec0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0xec0
               	add	x0, sp, #0x990
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x3, x4, #0x6
               	mov	x0, #0x0                // =0
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x840
               	add	x2, x1, x0, lsl #4
               	ldrh	w1, [x3, x0, lsl #1]
               	strh	w1, [x2]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x840
               	add	x2, x1, x0, lsl #4
               	ldrh	w1, [x3, x0, lsl #1]
               	strh	w1, [x2, #0x2]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x840
               	add	x2, x1, x0, lsl #4
               	ldrh	w1, [x3, x0, lsl #1]
               	strh	w1, [x2, #0x4]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x840
               	add	x2, x1, x0, lsl #4
               	ldrh	w1, [x3, x0, lsl #1]
               	strh	w1, [x2, #0x6]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x840
               	add	x2, x1, x0, lsl #4
               	ldrh	w1, [x3, x0, lsl #1]
               	strh	w1, [x2, #0x8]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x840
               	add	x2, x1, x0, lsl #4
               	ldrh	w1, [x3, x0, lsl #1]
               	strh	w1, [x2, #0xa]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x840
               	add	x2, x1, x0, lsl #4
               	ldrh	w1, [x3, x0, lsl #1]
               	strh	w1, [x2, #0xc]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x840
               	add	x2, x1, x0, lsl #4
               	ldrh	w1, [x3, x0, lsl #1]
               	strh	w1, [x2, #0xe]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	ldr	q0, [sp, #0x2840]
               	ldr	q1, [sp, #0x2850]
               	ldr	q2, [sp, #0x2860]
               	ldr	q3, [sp, #0x2870]
               	str	q0, [sp, #0xeb0]
               	str	q1, [sp, #0xec0]
               	str	q2, [sp, #0xed0]
               	str	q3, [sp, #0xee0]
               	add	x1, sp, #0x950
               	add	x0, sp, #0xef0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x3, x4, #0xa
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0xef0
               	add	x2, x0, x1, lsl #4
               	ldrh	w0, [x3, x1, lsl #1]
               	strh	w0, [x2, #0xe]
               	add	x1, x1, #0x1
               	cmp	w1, #0x4
               	b.lt	<addr>
               	ldr	q1, [sp, #0xef0]
               	ldr	q3, [sp, #0xf00]
               	ldr	q0, [sp, #0xf10]
               	ldr	q2, [sp, #0xf20]
               	zip1	v4.8h, v1.8h, v0.8h
               	zip2	v5.8h, v1.8h, v0.8h
               	zip1	v1.8h, v3.8h, v2.8h
               	zip2	v2.8h, v3.8h, v2.8h
               	zip1	v0.8h, v4.8h, v1.8h
               	str	q0, [x5]
               	zip2	v0.8h, v4.8h, v1.8h
               	str	q0, [x5, #0x10]
               	zip1	v0.8h, v5.8h, v2.8h
               	str	q0, [x5, #0x20]
               	zip2	v0.8h, v5.8h, v2.8h
               	str	q0, [x5, #0x30]
               	add	x2, x5, #0x40
               	add	x1, sp, #0xeb0
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x880
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x880
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x2, #0x20]
               	ldp	x16, x17, [x0, #0x30]
               	stp	x16, x17, [x2, #0x30]
               	add	x1, sp, #0x990
               	add	x0, sp, #0xf30
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x2, x5, #0x80
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0xf30
               	add	x0, x0, x1, lsl #4
               	ldrh	w0, [x0]
               	strh	w0, [x2, x1, lsl #1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x4
               	b.lt	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	add	x0, sp, #0x950
               	mov	x1, #0x40               // =64
               	bl	<addr>
               	add	x0, sp, #0x990
               	mov	x1, #0x40               // =64
               	bl	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	ldr	d1, [x2]
               	ldr	d0, [x2, #0x8]
               	uzp1	v2.2s, v1.2s, v0.2s
               	uzp2	v1.2s, v1.2s, v0.2s
               	str	d2, [sp, #0x47b0]
               	str	d1, [sp, #0x47b8]
               	ldp	w0, w1, [x2, #0x4]
               	ldp	w3, w4, [x2, #0xc]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	w0, [x17, #0x7d0]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	w1, [x17, #0x7d4]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	w3, [x17, #0x7d8]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	w4, [x17, #0x7dc]
               	ldrsw	x1, [x2, #0xc]
               	ldr	x16, [sp, #0x33f0]
               	and	x0, x16, #0xffffffff00000000
               	orr	x0, x0, x1
               	mov	w0, w0
               	orr	x4, x0, x1, lsl #32
               	ldrsw	x1, [x2, #0x10]
               	ldr	x16, [sp, #0x33e8]
               	and	x0, x16, #0xffffffff00000000
               	orr	x0, x0, x1
               	mov	w0, w0
               	orr	x3, x0, x1, lsl #32
               	str	x4, [sp, #0x3670]
               	str	x3, [sp, #0x3678]
               	sub	x1, x29, #0x4d0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x690
               	str	x4, [sp, #0x33f0]
               	str	x3, [sp, #0x33e8]
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x3, x2, #0x14
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x690
               	add	x2, x0, x1, lsl #3
               	ldrsw	x0, [x3, x1, lsl #2]
               	str	w0, [x2, #0x4]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0x690
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x680
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0x680
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x8f0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	d1, [sp, #0x3680]
               	ldr	d0, [sp, #0x3688]
               	zip1	v0.2s, v1.2s, v0.2s
               	str	d0, [x5]
               	ldr	d1, [sp, #0x38f0]
               	ldr	d0, [sp, #0x38f8]
               	zip2	v0.2s, v1.2s, v0.2s
               	str	d0, [x5, #0x8]
               	add	x2, x5, #0x10
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0x670
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x900
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x900
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	sub	x1, x29, #0x4b0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x6a0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x2, x5, #0x20
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x6a0
               	add	x0, x0, x1, lsl #3
               	ldrsw	x0, [x0]
               	str	w0, [x2, x1, lsl #2]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	sub	x0, x29, #0x4d0
               	mov	x1, #0x10               // =16
               	bl	<addr>
               	sub	x0, x29, #0x4b0
               	mov	x1, #0x10               // =16
               	bl	<addr>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x7, <page>
               	add	x7, x7, <lo12>
               	ldrsw	x2, [x1]
               	ldr	x16, [sp, #0x3408]
               	and	x0, x16, #0xffffffff00000000
               	orr	x3, x0, x2
               	ldrsw	x2, [x1, #0x4]
               	ldr	x16, [sp, #0x3400]
               	and	x0, x16, #0xffffffff00000000
               	orr	x4, x0, x2
               	ldrsw	x2, [x1, #0x8]
               	ldr	x16, [sp, #0x33f8]
               	and	x0, x16, #0xffffffff00000000
               	orr	x5, x0, x2
               	ldrsw	x2, [x1, #0xc]
               	mov	w0, w3
               	orr	x10, x0, x2, lsl #32
               	ldrsw	x2, [x1, #0x10]
               	mov	w0, w4
               	orr	x9, x0, x2, lsl #32
               	ldrsw	x2, [x1, #0x14]
               	mov	w0, w5
               	orr	x8, x0, x2, lsl #32
               	str	x10, [sp, #0x47a8]
               	str	x9, [sp, #0x47b0]
               	str	x8, [sp, #0x47b8]
               	ldp	w0, w2, [x1, #0x4]
               	ldp	w3, w4, [x1, #0xc]
               	ldp	w5, w6, [x1, #0x14]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	w0, [x17, #0x7c8]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	w2, [x17, #0x7cc]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	w3, [x17, #0x7d0]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	w4, [x17, #0x7d4]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	w5, [x17, #0x7d8]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	w6, [x17, #0x7dc]
               	ldrsw	x2, [x1, #0xc]
               	ldr	x16, [sp, #0x3420]
               	and	x0, x16, #0xffffffff00000000
               	orr	x0, x0, x2
               	mov	w0, w0
               	orr	x5, x0, x2, lsl #32
               	ldrsw	x2, [x1, #0x10]
               	ldr	x16, [sp, #0x3418]
               	and	x0, x16, #0xffffffff00000000
               	orr	x0, x0, x2
               	mov	w0, w0
               	orr	x4, x0, x2, lsl #32
               	ldrsw	x2, [x1, #0x14]
               	ldr	x16, [sp, #0x3410]
               	and	x0, x16, #0xffffffff00000000
               	orr	x0, x0, x2
               	mov	w0, w0
               	orr	x3, x0, x2, lsl #32
               	str	x5, [sp, #0x3c68]
               	str	x4, [sp, #0x3c70]
               	str	x3, [sp, #0x3c78]
               	sub	x2, x29, #0x4d8
               	sub	x0, x29, #0x1, lsl #12  // =0x1000
               	str	x10, [sp, #0x3408]
               	str	x9, [sp, #0x3400]
               	str	x8, [sp, #0x33f8]
               	str	x5, [sp, #0x3420]
               	str	x4, [sp, #0x3418]
               	str	x3, [sp, #0x3410]
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldr	x16, [x2, #0x10]
               	str	x16, [x0, #0x10]
               	add	x3, x1, #0x14
               	mov	x1, #0x0                // =0
               	sub	x0, x29, #0x1, lsl #12  // =0x1000
               	add	x2, x0, x1, lsl #3
               	ldrsw	x0, [x3, x1, lsl #2]
               	str	w0, [x2, #0x4]
               	add	x1, x1, #0x1
               	cmp	w1, #0x3
               	b.lt	<addr>
               	ldr	w0, [sp, #0x3c80]
               	ldr	w3, [sp, #0x3c84]
               	ldr	w1, [sp, #0x3c88]
               	ldr	w4, [sp, #0x3c8c]
               	ldr	w2, [sp, #0x3c90]
               	ldr	w5, [sp, #0x3c94]
               	stp	w0, w1, [x7]
               	stp	w2, w3, [x7, #0x8]
               	stp	w4, w5, [x7, #0x10]
               	add	x2, x7, #0x18
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0xc68
               	sub	x0, x29, #0xc88
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	sub	x0, x29, #0xc88
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldr	x16, [x0, #0x10]
               	str	x16, [x2, #0x10]
               	sub	x1, x29, #0x4b8
               	sub	x0, x29, #0xfe8
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	add	x2, x7, #0x30
               	mov	x1, #0x0                // =0
               	sub	x0, x29, #0xfe8
               	add	x0, x0, x1, lsl #3
               	ldrsw	x0, [x0]
               	str	w0, [x2, x1, lsl #2]
               	add	x1, x1, #0x1
               	cmp	w1, #0x3
               	b.lt	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	sub	x0, x29, #0x4d8
               	mov	x1, #0x18               // =24
               	bl	<addr>
               	sub	x0, x29, #0x4b8
               	mov	x1, #0x18               // =24
               	bl	<addr>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x9, <page>
               	add	x9, x9, <lo12>
               	ldr	d2, [x1]
               	ldr	d0, [x1, #0x8]
               	ldr	d3, [x1, #0x10]
               	ldr	d1, [x1, #0x18]
               	uzp1	v4.2s, v2.2s, v0.2s
               	uzp2	v2.2s, v2.2s, v0.2s
               	uzp1	v0.2s, v3.2s, v1.2s
               	uzp2	v1.2s, v3.2s, v1.2s
               	uzp1	v6.2s, v4.2s, v0.2s
               	uzp1	v5.2s, v2.2s, v1.2s
               	uzp2	v3.2s, v4.2s, v0.2s
               	uzp2	v1.2s, v2.2s, v1.2s
               	str	d6, [sp, #0x47a0]
               	str	d5, [sp, #0x47a8]
               	str	d3, [sp, #0x47b0]
               	str	d1, [sp, #0x47b8]
               	ldp	w0, w2, [x1, #0x4]
               	ldp	w3, w4, [x1, #0xc]
               	ldp	w5, w6, [x1, #0x14]
               	ldp	w7, w8, [x1, #0x1c]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	w0, [x17, #0x7c0]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	w2, [x17, #0x7c4]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	w3, [x17, #0x7c8]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	w4, [x17, #0x7cc]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	w5, [x17, #0x7d0]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	w6, [x17, #0x7d4]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	w7, [x17, #0x7d8]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	w8, [x17, #0x7dc]
               	ldrsw	x2, [x1, #0xc]
               	ldr	x16, [sp, #0x3440]
               	and	x0, x16, #0xffffffff00000000
               	orr	x0, x0, x2
               	mov	w0, w0
               	orr	x6, x0, x2, lsl #32
               	ldrsw	x2, [x1, #0x10]
               	ldr	x16, [sp, #0x3438]
               	and	x0, x16, #0xffffffff00000000
               	orr	x0, x0, x2
               	mov	w0, w0
               	orr	x5, x0, x2, lsl #32
               	ldrsw	x2, [x1, #0x14]
               	ldr	x16, [sp, #0x3430]
               	and	x0, x16, #0xffffffff00000000
               	orr	x0, x0, x2
               	mov	w0, w0
               	orr	x4, x0, x2, lsl #32
               	ldrsw	x2, [x1, #0x18]
               	ldr	x16, [sp, #0x3428]
               	and	x0, x16, #0xffffffff00000000
               	orr	x0, x0, x2
               	mov	w0, w0
               	orr	x3, x0, x2, lsl #32
               	str	x6, [sp, #0x4500]
               	str	x5, [sp, #0x4508]
               	str	x4, [sp, #0x4510]
               	str	x3, [sp, #0x4518]
               	sub	x2, x29, #0x4e0
               	sub	x0, x29, #0x740
               	str	x6, [sp, #0x3440]
               	str	x5, [sp, #0x3438]
               	str	x4, [sp, #0x3430]
               	str	x3, [sp, #0x3428]
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x3, x1, #0x14
               	mov	x1, #0x0                // =0
               	sub	x0, x29, #0x740
               	add	x2, x0, x1, lsl #3
               	ldrsw	x0, [x3, x1, lsl #2]
               	str	w0, [x2, #0x4]
               	add	x1, x1, #0x1
               	cmp	w1, #0x4
               	b.lt	<addr>
               	sub	x1, x29, #0x740
               	sub	x0, x29, #0x760
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	sub	x1, x29, #0x760
               	sub	x0, x29, #0x180
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldr	d1, [sp, #0x4520]
               	ldr	d0, [sp, #0x4530]
               	zip1	v3.2s, v1.2s, v0.2s
               	ldr	d1, [sp, #0x4b00]
               	ldr	d0, [sp, #0x4b10]
               	zip2	v4.2s, v1.2s, v0.2s
               	ldr	d1, [sp, #0x4b08]
               	ldr	d0, [sp, #0x4b18]
               	zip1	v2.2s, v1.2s, v0.2s
               	zip2	v1.2s, v1.2s, v0.2s
               	zip1	v0.2s, v3.2s, v2.2s
               	str	d0, [x9]
               	zip2	v0.2s, v3.2s, v2.2s
               	str	d0, [x9, #0x8]
               	zip1	v0.2s, v4.2s, v1.2s
               	str	d0, [x9, #0x10]
               	zip2	v0.2s, v4.2s, v1.2s
               	str	d0, [x9, #0x18]
               	add	x2, x9, #0x20
               	sub	x1, x29, #0x780
               	sub	x0, x29, #0x160
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	sub	x0, x29, #0x160
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	sub	x1, x29, #0x4c0
               	sub	x0, x29, #0x720
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x2, x9, #0x40
               	mov	x1, #0x0                // =0
               	sub	x0, x29, #0x720
               	add	x0, x0, x1, lsl #3
               	ldrsw	x0, [x0]
               	str	w0, [x2, x1, lsl #2]
               	add	x1, x1, #0x1
               	cmp	w1, #0x4
               	b.lt	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	sub	x0, x29, #0x4e0
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	sub	x0, x29, #0x4c0
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x9, <page>
               	add	x9, x9, <lo12>
               	ldr	q1, [x1]
               	ldr	q0, [x1, #0x10]
               	uzp1	v2.4s, v1.4s, v0.4s
               	uzp2	v1.4s, v1.4s, v0.4s
               	str	q2, [sp, #0x950]
               	str	q1, [sp, #0x960]
               	ldp	w0, w2, [x1, #0x4]
               	ldp	w3, w4, [x1, #0xc]
               	ldp	w5, w6, [x1, #0x14]
               	ldp	w7, w8, [x1, #0x1c]
               	str	w0, [sp, #0x990]
               	str	w2, [sp, #0x994]
               	str	w3, [sp, #0x998]
               	str	w4, [sp, #0x99c]
               	str	w5, [sp, #0x9a0]
               	str	w6, [sp, #0x9a4]
               	str	w7, [sp, #0x9a8]
               	str	w8, [sp, #0x9ac]
               	ldrsw	x0, [x1, #0xc]
               	str	w0, [sp, #0x28c0]
               	ldrsw	x0, [x1, #0xc]
               	str	w0, [sp, #0x28c4]
               	ldrsw	x0, [x1, #0xc]
               	str	w0, [sp, #0x28c8]
               	ldrsw	x0, [x1, #0xc]
               	str	w0, [sp, #0x28cc]
               	ldrsw	x0, [x1, #0x10]
               	str	w0, [sp, #0x28d0]
               	ldrsw	x0, [x1, #0x10]
               	str	w0, [sp, #0x28d4]
               	ldrsw	x0, [x1, #0x10]
               	str	w0, [sp, #0x28d8]
               	ldrsw	x0, [x1, #0x10]
               	str	w0, [sp, #0x28dc]
               	ldr	q0, [sp, #0x28c0]
               	ldr	q1, [sp, #0x28d0]
               	str	q0, [sp, #0xf70]
               	str	q1, [sp, #0xf80]
               	add	x2, sp, #0x950
               	add	x0, sp, #0xf90
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x3, x1, #0x14
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0xf90
               	add	x2, x0, x1, lsl #4
               	ldrsw	x0, [x3, x1, lsl #2]
               	str	w0, [x2, #0xc]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	ldr	q2, [sp, #0xf90]
               	ldr	q1, [sp, #0xfa0]
               	zip1	v0.4s, v2.4s, v1.4s
               	str	q0, [x9]
               	zip2	v0.4s, v2.4s, v1.4s
               	str	q0, [x9, #0x10]
               	add	x2, x9, #0x20
               	add	x1, sp, #0xf70
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x8e0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x8e0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	add	x1, sp, #0x990
               	add	x0, sp, #0xfb0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x2, x9, #0x40
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0xfb0
               	add	x0, x0, x1, lsl #4
               	ldrsw	x0, [x0]
               	str	w0, [x2, x1, lsl #2]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	add	x0, sp, #0x950
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	add	x0, sp, #0x990
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	ldrsw	x1, [x0]
               	str	w1, [sp, #0x2900]
               	ldrsw	x1, [x0, #0x4]
               	str	w1, [sp, #0x2910]
               	ldrsw	x1, [x0, #0x8]
               	str	w1, [sp, #0x2920]
               	ldrsw	x1, [x0, #0xc]
               	str	w1, [sp, #0x2904]
               	ldrsw	x1, [x0, #0x10]
               	str	w1, [sp, #0x2914]
               	ldrsw	x1, [x0, #0x14]
               	str	w1, [sp, #0x2924]
               	ldrsw	x1, [x0, #0x18]
               	str	w1, [sp, #0x2908]
               	ldrsw	x1, [x0, #0x1c]
               	str	w1, [sp, #0x2918]
               	ldrsw	x1, [x0, #0x20]
               	str	w1, [sp, #0x2928]
               	ldrsw	x1, [x0, #0x24]
               	str	w1, [sp, #0x290c]
               	ldrsw	x1, [x0, #0x28]
               	str	w1, [sp, #0x291c]
               	ldrsw	x1, [x0, #0x2c]
               	str	w1, [sp, #0x292c]
               	ldr	q0, [sp, #0x2900]
               	ldr	q1, [sp, #0x2910]
               	ldr	q2, [sp, #0x2920]
               	str	q0, [sp, #0x950]
               	str	q1, [sp, #0x960]
               	str	q2, [sp, #0x970]
               	ldp	w1, w2, [x0, #0x4]
               	ldp	w3, w5, [x0, #0xc]
               	ldp	w6, w7, [x0, #0x14]
               	ldp	w8, w9, [x0, #0x1c]
               	ldp	w10, w11, [x0, #0x24]
               	ldp	w12, w13, [x0, #0x2c]
               	str	w1, [sp, #0x990]
               	str	w2, [sp, #0x994]
               	str	w3, [sp, #0x998]
               	str	w5, [sp, #0x99c]
               	str	w6, [sp, #0x9a0]
               	str	w7, [sp, #0x9a4]
               	str	w8, [sp, #0x9a8]
               	str	w9, [sp, #0x9ac]
               	str	w10, [sp, #0x9b0]
               	str	w11, [sp, #0x9b4]
               	str	w12, [sp, #0x9b8]
               	str	w13, [sp, #0x9bc]
               	ldrsw	x1, [x0, #0xc]
               	str	w1, [sp, #0x2930]
               	ldrsw	x1, [x0, #0xc]
               	str	w1, [sp, #0x2934]
               	ldrsw	x1, [x0, #0xc]
               	str	w1, [sp, #0x2938]
               	ldrsw	x1, [x0, #0xc]
               	str	w1, [sp, #0x293c]
               	ldrsw	x1, [x0, #0x10]
               	str	w1, [sp, #0x2940]
               	ldrsw	x1, [x0, #0x10]
               	str	w1, [sp, #0x2944]
               	ldrsw	x1, [x0, #0x10]
               	str	w1, [sp, #0x2948]
               	ldrsw	x1, [x0, #0x10]
               	str	w1, [sp, #0x294c]
               	ldrsw	x1, [x0, #0x14]
               	str	w1, [sp, #0x2950]
               	ldrsw	x1, [x0, #0x14]
               	str	w1, [sp, #0x2954]
               	ldrsw	x1, [x0, #0x14]
               	str	w1, [sp, #0x2958]
               	ldrsw	x1, [x0, #0x14]
               	str	w1, [sp, #0x295c]
               	ldr	q0, [sp, #0x2930]
               	ldr	q1, [sp, #0x2940]
               	ldr	q2, [sp, #0x2950]
               	str	q0, [sp, #0xfd0]
               	str	q1, [sp, #0xfe0]
               	str	q2, [sp, #0xff0]
               	add	x2, sp, #0x950
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x2, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	add	x3, x0, #0x14
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x2, x0, x1, lsl #4
               	ldrsw	x0, [x3, x1, lsl #2]
               	str	w0, [x2, #0xc]
               	add	x1, x1, #0x1
               	cmp	w1, #0x3
               	b.lt	<addr>
               	ldr	w0, [sp, #0x1000]
               	ldr	w6, [sp, #0x1004]
               	ldr	w9, [sp, #0x1008]
               	ldr	w12, [sp, #0x100c]
               	ldr	w2, [sp, #0x1010]
               	ldr	w5, [sp, #0x1014]
               	ldr	w8, [sp, #0x1018]
               	ldr	w11, [sp, #0x101c]
               	ldr	w1, [sp, #0x1020]
               	ldr	w3, [sp, #0x1024]
               	ldr	w7, [sp, #0x1028]
               	ldr	w10, [sp, #0x102c]
               	stp	w0, w2, [x4]
               	stp	w1, w6, [x4, #0x8]
               	stp	w5, w3, [x4, #0x10]
               	stp	w9, w8, [x4, #0x18]
               	stp	w7, w12, [x4, #0x20]
               	stp	w11, w10, [x4, #0x28]
               	add	x2, x4, #0x30
               	add	x1, sp, #0xfd0
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x960
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x960
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x2, #0x20]
               	add	x1, sp, #0x990
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x30
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x2, x4, #0x60
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x30
               	add	x0, x0, x1, lsl #4
               	ldrsw	x0, [x0]
               	str	w0, [x2, x1, lsl #2]
               	add	x1, x1, #0x1
               	cmp	w1, #0x3
               	b.lt	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	add	x0, sp, #0x950
               	mov	x1, #0x30               // =48
               	bl	<addr>
               	add	x0, sp, #0x990
               	mov	x1, #0x30               // =48
               	bl	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	ldr	q2, [x2]
               	ldr	q0, [x2, #0x10]
               	ldr	q3, [x2, #0x20]
               	ldr	q1, [x2, #0x30]
               	uzp1	v4.4s, v2.4s, v0.4s
               	uzp2	v2.4s, v2.4s, v0.4s
               	uzp1	v0.4s, v3.4s, v1.4s
               	uzp2	v1.4s, v3.4s, v1.4s
               	uzp1	v6.4s, v4.4s, v0.4s
               	uzp1	v5.4s, v2.4s, v1.4s
               	uzp2	v3.4s, v4.4s, v0.4s
               	uzp2	v1.4s, v2.4s, v1.4s
               	str	q6, [sp, #0x950]
               	str	q5, [sp, #0x960]
               	str	q3, [sp, #0x970]
               	str	q1, [sp, #0x980]
               	add	x1, x2, #0x4
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xf00
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0xf00
               	add	x0, sp, #0x990
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	ldrsw	x0, [x2, #0xc]
               	str	w0, [sp, #0x2990]
               	ldrsw	x0, [x2, #0xc]
               	str	w0, [sp, #0x2994]
               	ldrsw	x0, [x2, #0xc]
               	str	w0, [sp, #0x2998]
               	ldrsw	x0, [x2, #0xc]
               	str	w0, [sp, #0x299c]
               	ldrsw	x0, [x2, #0x10]
               	str	w0, [sp, #0x29a0]
               	ldrsw	x0, [x2, #0x10]
               	str	w0, [sp, #0x29a4]
               	ldrsw	x0, [x2, #0x10]
               	str	w0, [sp, #0x29a8]
               	ldrsw	x0, [x2, #0x10]
               	str	w0, [sp, #0x29ac]
               	ldrsw	x0, [x2, #0x14]
               	str	w0, [sp, #0x29b0]
               	ldrsw	x0, [x2, #0x14]
               	str	w0, [sp, #0x29b4]
               	ldrsw	x0, [x2, #0x14]
               	str	w0, [sp, #0x29b8]
               	ldrsw	x0, [x2, #0x14]
               	str	w0, [sp, #0x29bc]
               	ldrsw	x0, [x2, #0x18]
               	str	w0, [sp, #0x29c0]
               	ldrsw	x0, [x2, #0x18]
               	str	w0, [sp, #0x29c4]
               	ldrsw	x0, [x2, #0x18]
               	str	w0, [sp, #0x29c8]
               	ldrsw	x0, [x2, #0x18]
               	str	w0, [sp, #0x29cc]
               	ldr	q0, [sp, #0x2990]
               	ldr	q1, [sp, #0x29a0]
               	ldr	q2, [sp, #0x29b0]
               	ldr	q3, [sp, #0x29c0]
               	str	q0, [sp, #0x1060]
               	str	q1, [sp, #0x1070]
               	str	q2, [sp, #0x1080]
               	str	q3, [sp, #0x1090]
               	add	x1, sp, #0x950
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xa0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x3, x2, #0x14
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xa0
               	add	x2, x0, x1, lsl #4
               	ldrsw	x0, [x3, x1, lsl #2]
               	str	w0, [x2, #0xc]
               	add	x1, x1, #0x1
               	cmp	w1, #0x4
               	b.lt	<addr>
               	ldr	q1, [sp, #0x10a0]
               	ldr	q3, [sp, #0x10b0]
               	ldr	q0, [sp, #0x10c0]
               	ldr	q2, [sp, #0x10d0]
               	zip1	v4.4s, v1.4s, v0.4s
               	zip2	v5.4s, v1.4s, v0.4s
               	zip1	v1.4s, v3.4s, v2.4s
               	zip2	v2.4s, v3.4s, v2.4s
               	zip1	v0.4s, v4.4s, v1.4s
               	str	q0, [x4]
               	zip2	v0.4s, v4.4s, v1.4s
               	str	q0, [x4, #0x10]
               	zip1	v0.4s, v5.4s, v2.4s
               	str	q0, [x4, #0x20]
               	zip2	v0.4s, v5.4s, v2.4s
               	str	q0, [x4, #0x30]
               	add	x2, x4, #0x40
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x60
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x9d0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x9d0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x2, #0x20]
               	ldp	x16, x17, [x0, #0x30]
               	stp	x16, x17, [x2, #0x30]
               	add	x1, sp, #0x990
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xe0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x2, x4, #0x80
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xe0
               	add	x0, x0, x1, lsl #4
               	ldrsw	x0, [x0]
               	str	w0, [x2, x1, lsl #2]
               	add	x1, x1, #0x1
               	cmp	w1, #0x4
               	b.lt	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	add	x0, sp, #0x950
               	mov	x1, #0x40               // =64
               	bl	<addr>
               	add	x0, sp, #0x990
               	mov	x1, #0x40               // =64
               	bl	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	ldr	d1, [x2]
               	ldr	d0, [x2, #0x8]
               	uzp1	v2.2s, v1.2s, v0.2s
               	uzp2	v1.2s, v1.2s, v0.2s
               	str	d2, [sp, #0x47b0]
               	str	d1, [sp, #0x47b8]
               	ldp	w0, w1, [x2, #0x4]
               	ldp	w3, w4, [x2, #0xc]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	w0, [x17, #0x7d0]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	w1, [x17, #0x7d4]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	w3, [x17, #0x7d8]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	w4, [x17, #0x7dc]
               	ldr	w1, [x2, #0xc]
               	ldr	x16, [sp, #0x3450]
               	and	x0, x16, #0xffffffff00000000
               	orr	x0, x0, x1
               	mov	w0, w0
               	orr	x4, x0, x1, lsl #32
               	ldr	w1, [x2, #0x10]
               	ldr	x16, [sp, #0x3448]
               	and	x0, x16, #0xffffffff00000000
               	orr	x0, x0, x1
               	mov	w0, w0
               	orr	x3, x0, x1, lsl #32
               	str	x4, [sp, #0x36b0]
               	str	x3, [sp, #0x36b8]
               	sub	x1, x29, #0x4d0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x6d0
               	str	x4, [sp, #0x3450]
               	str	x3, [sp, #0x3448]
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x3, x2, #0x14
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x6d0
               	add	x2, x0, x1, lsl #3
               	ldr	w0, [x3, x1, lsl #2]
               	str	w0, [x2, #0x4]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0x6d0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x6c0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0x6c0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x910
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	d1, [sp, #0x36c0]
               	ldr	d0, [sp, #0x36c8]
               	zip1	v0.2s, v1.2s, v0.2s
               	str	d0, [x5]
               	ldr	d1, [sp, #0x3910]
               	ldr	d0, [sp, #0x3918]
               	zip2	v0.2s, v1.2s, v0.2s
               	str	d0, [x5, #0x8]
               	add	x2, x5, #0x10
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0x6b0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x920
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x920
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	sub	x1, x29, #0x4b0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x6e0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x2, x5, #0x20
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x6e0
               	add	x0, x0, x1, lsl #3
               	ldr	w0, [x0]
               	str	w0, [x2, x1, lsl #2]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	sub	x0, x29, #0x4d0
               	mov	x1, #0x10               // =16
               	bl	<addr>
               	sub	x0, x29, #0x4b0
               	mov	x1, #0x10               // =16
               	bl	<addr>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x7, <page>
               	add	x7, x7, <lo12>
               	ldr	w2, [x1]
               	ldr	x16, [sp, #0x3468]
               	and	x0, x16, #0xffffffff00000000
               	orr	x3, x0, x2
               	ldr	w2, [x1, #0x4]
               	ldr	x16, [sp, #0x3460]
               	and	x0, x16, #0xffffffff00000000
               	orr	x4, x0, x2
               	ldr	w2, [x1, #0x8]
               	ldr	x16, [sp, #0x3458]
               	and	x0, x16, #0xffffffff00000000
               	orr	x5, x0, x2
               	ldr	w2, [x1, #0xc]
               	mov	w0, w3
               	orr	x16, x0, x2, lsl #32
               	str	x16, [sp, #0x3468]
               	ldr	w2, [x1, #0x10]
               	mov	w0, w4
               	orr	x9, x0, x2, lsl #32
               	ldr	w2, [x1, #0x14]
               	mov	w0, w5
               	orr	x8, x0, x2, lsl #32
               	ldr	x16, [sp, #0x3468]
               	str	x16, [sp, #0x47a8]
               	str	x9, [sp, #0x47b0]
               	str	x8, [sp, #0x47b8]
               	ldp	w0, w2, [x1, #0x4]
               	ldp	w3, w4, [x1, #0xc]
               	ldp	w5, w6, [x1, #0x14]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	w0, [x17, #0x7c8]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	w2, [x17, #0x7cc]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	w3, [x17, #0x7d0]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	w4, [x17, #0x7d4]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	w5, [x17, #0x7d8]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	w6, [x17, #0x7dc]
               	ldr	w2, [x1, #0xc]
               	and	x0, x26, #0xffffffff00000000
               	orr	x0, x0, x2
               	mov	w0, w0
               	orr	x26, x0, x2, lsl #32
               	ldr	w2, [x1, #0x10]
               	and	x0, x27, #0xffffffff00000000
               	orr	x0, x0, x2
               	mov	w0, w0
               	orr	x27, x0, x2, lsl #32
               	ldr	w2, [x1, #0x14]
               	and	x0, x28, #0xffffffff00000000
               	orr	x0, x0, x2
               	mov	w0, w0
               	orr	x28, x0, x2, lsl #32
               	str	x26, [sp, #0x3cb0]
               	str	x27, [sp, #0x3cb8]
               	str	x28, [sp, #0x3cc0]
               	sub	x2, x29, #0x4d8
               	sub	x0, x29, #0xfb8
               	str	x9, [sp, #0x3460]
               	str	x8, [sp, #0x3458]
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldr	x16, [x2, #0x10]
               	str	x16, [x0, #0x10]
               	add	x3, x1, #0x14
               	mov	x1, #0x0                // =0
               	sub	x0, x29, #0xfb8
               	add	x2, x0, x1, lsl #3
               	ldr	w0, [x3, x1, lsl #2]
               	str	w0, [x2, #0x4]
               	add	x1, x1, #0x1
               	cmp	w1, #0x3
               	b.lt	<addr>
               	ldr	w0, [sp, #0x3cc8]
               	ldr	w3, [sp, #0x3ccc]
               	ldr	w1, [sp, #0x3cd0]
               	ldr	w4, [sp, #0x3cd4]
               	ldr	w2, [sp, #0x3cd8]
               	ldr	w5, [sp, #0x3cdc]
               	stp	w0, w1, [x7]
               	stp	w2, w3, [x7, #0x8]
               	stp	w4, w5, [x7, #0x10]
               	add	x2, x7, #0x18
               	sub	x1, x29, #0xfd0
               	sub	x0, x29, #0xc70
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	sub	x0, x29, #0xc70
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldr	x16, [x0, #0x10]
               	str	x16, [x2, #0x10]
               	sub	x1, x29, #0x4b8
               	sub	x0, x29, #0xfa0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	add	x2, x7, #0x30
               	mov	x1, #0x0                // =0
               	sub	x0, x29, #0xfa0
               	add	x0, x0, x1, lsl #3
               	ldr	w0, [x0]
               	str	w0, [x2, x1, lsl #2]
               	add	x1, x1, #0x1
               	cmp	w1, #0x3
               	b.lt	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	sub	x0, x29, #0x4d8
               	mov	x1, #0x18               // =24
               	bl	<addr>
               	sub	x0, x29, #0x4b8
               	mov	x1, #0x18               // =24
               	bl	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x9, <page>
               	add	x9, x9, <lo12>
               	ldr	d2, [x2]
               	ldr	d0, [x2, #0x8]
               	ldr	d3, [x2, #0x10]
               	ldr	d1, [x2, #0x18]
               	uzp1	v4.2s, v2.2s, v0.2s
               	uzp2	v2.2s, v2.2s, v0.2s
               	uzp1	v0.2s, v3.2s, v1.2s
               	uzp2	v1.2s, v3.2s, v1.2s
               	uzp1	v6.2s, v4.2s, v0.2s
               	uzp1	v5.2s, v2.2s, v1.2s
               	uzp2	v3.2s, v4.2s, v0.2s
               	uzp2	v1.2s, v2.2s, v1.2s
               	str	d6, [sp, #0x47a0]
               	str	d5, [sp, #0x47a8]
               	str	d3, [sp, #0x47b0]
               	str	d1, [sp, #0x47b8]
               	ldp	w0, w1, [x2, #0x4]
               	ldp	w3, w4, [x2, #0xc]
               	ldp	w5, w6, [x2, #0x14]
               	ldp	w7, w8, [x2, #0x1c]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	w0, [x17, #0x7c0]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	w1, [x17, #0x7c4]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	w3, [x17, #0x7c8]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	w4, [x17, #0x7cc]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	w5, [x17, #0x7d0]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	w6, [x17, #0x7d4]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	w7, [x17, #0x7d8]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	w8, [x17, #0x7dc]
               	ldr	w1, [x2, #0xc]
               	and	x0, x20, #0xffffffff00000000
               	orr	x0, x0, x1
               	mov	w0, w0
               	orr	x20, x0, x1, lsl #32
               	ldr	w1, [x2, #0x10]
               	and	x0, x23, #0xffffffff00000000
               	orr	x0, x0, x1
               	mov	w0, w0
               	orr	x23, x0, x1, lsl #32
               	ldr	w1, [x2, #0x14]
               	and	x0, x24, #0xffffffff00000000
               	orr	x0, x0, x1
               	mov	w0, w0
               	orr	x24, x0, x1, lsl #32
               	ldr	w1, [x2, #0x18]
               	and	x0, x25, #0xffffffff00000000
               	orr	x0, x0, x1
               	mov	w0, w0
               	orr	x25, x0, x1, lsl #32
               	str	x20, [sp, #0x4580]
               	str	x23, [sp, #0x4588]
               	str	x24, [sp, #0x4590]
               	str	x25, [sp, #0x4598]
               	sub	x1, x29, #0x4e0
               	sub	x0, x29, #0x6c0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x3, x2, #0x14
               	mov	x1, #0x0                // =0
               	sub	x0, x29, #0x6c0
               	add	x2, x0, x1, lsl #3
               	ldr	w0, [x3, x1, lsl #2]
               	str	w0, [x2, #0x4]
               	add	x1, x1, #0x1
               	cmp	w1, #0x4
               	b.lt	<addr>
               	sub	x1, x29, #0x6c0
               	sub	x0, x29, #0x6e0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	sub	x1, x29, #0x6e0
               	sub	x0, x29, #0x140
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldr	d1, [sp, #0x45a0]
               	ldr	d0, [sp, #0x45b0]
               	zip1	v3.2s, v1.2s, v0.2s
               	ldr	d1, [sp, #0x4b40]
               	ldr	d0, [sp, #0x4b50]
               	zip2	v4.2s, v1.2s, v0.2s
               	ldr	d1, [sp, #0x4b48]
               	ldr	d0, [sp, #0x4b58]
               	zip1	v2.2s, v1.2s, v0.2s
               	zip2	v1.2s, v1.2s, v0.2s
               	zip1	v0.2s, v3.2s, v2.2s
               	str	d0, [x9]
               	zip2	v0.2s, v3.2s, v2.2s
               	str	d0, [x9, #0x8]
               	zip1	v0.2s, v4.2s, v1.2s
               	str	d0, [x9, #0x10]
               	zip2	v0.2s, v4.2s, v1.2s
               	str	d0, [x9, #0x18]
               	add	x2, x9, #0x20
               	sub	x1, x29, #0x700
               	sub	x0, x29, #0x120
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	sub	x0, x29, #0x120
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	sub	x1, x29, #0x4c0
               	sub	x0, x29, #0x6a0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x2, x9, #0x40
               	mov	x1, #0x0                // =0
               	sub	x0, x29, #0x6a0
               	add	x0, x0, x1, lsl #3
               	ldr	w0, [x0]
               	str	w0, [x2, x1, lsl #2]
               	add	x1, x1, #0x1
               	cmp	w1, #0x4
               	b.lt	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	sub	x0, x29, #0x4e0
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	sub	x0, x29, #0x4c0
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x9, <page>
               	add	x9, x9, <lo12>
               	ldr	q1, [x1]
               	ldr	q0, [x1, #0x10]
               	uzp1	v2.4s, v1.4s, v0.4s
               	uzp2	v1.4s, v1.4s, v0.4s
               	str	q2, [sp, #0x950]
               	str	q1, [sp, #0x960]
               	ldp	w0, w2, [x1, #0x4]
               	ldp	w3, w4, [x1, #0xc]
               	ldp	w5, w6, [x1, #0x14]
               	ldp	w7, w8, [x1, #0x1c]
               	str	w0, [sp, #0x990]
               	str	w2, [sp, #0x994]
               	str	w3, [sp, #0x998]
               	str	w4, [sp, #0x99c]
               	str	w5, [sp, #0x9a0]
               	str	w6, [sp, #0x9a4]
               	str	w7, [sp, #0x9a8]
               	str	w8, [sp, #0x9ac]
               	ldr	w0, [x1, #0xc]
               	str	w0, [sp, #0x2a10]
               	ldr	w0, [x1, #0xc]
               	str	w0, [sp, #0x2a14]
               	ldr	w0, [x1, #0xc]
               	str	w0, [sp, #0x2a18]
               	ldr	w0, [x1, #0xc]
               	str	w0, [sp, #0x2a1c]
               	ldr	w0, [x1, #0x10]
               	str	w0, [sp, #0x2a20]
               	ldr	w0, [x1, #0x10]
               	str	w0, [sp, #0x2a24]
               	ldr	w0, [x1, #0x10]
               	str	w0, [sp, #0x2a28]
               	ldr	w0, [x1, #0x10]
               	str	w0, [sp, #0x2a2c]
               	ldr	q0, [sp, #0x2a10]
               	ldr	q1, [sp, #0x2a20]
               	str	q0, [sp, #0x1120]
               	str	q1, [sp, #0x1130]
               	add	x2, sp, #0x950
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x140
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x3, x1, #0x14
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x140
               	add	x2, x0, x1, lsl #4
               	ldr	w0, [x3, x1, lsl #2]
               	str	w0, [x2, #0xc]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	ldr	q2, [sp, #0x1140]
               	ldr	q1, [sp, #0x1150]
               	zip1	v0.4s, v2.4s, v1.4s
               	str	q0, [x9]
               	zip2	v0.4s, v2.4s, v1.4s
               	str	q0, [x9, #0x10]
               	add	x2, x9, #0x20
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x120
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xa30
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xa30
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	add	x1, sp, #0x990
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x160
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x2, x9, #0x40
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x160
               	add	x0, x0, x1, lsl #4
               	ldr	w0, [x0]
               	str	w0, [x2, x1, lsl #2]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	add	x0, sp, #0x950
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	add	x0, sp, #0x990
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	ldr	w1, [x0]
               	str	w1, [sp, #0x2a50]
               	ldr	w1, [x0, #0x4]
               	str	w1, [sp, #0x2a60]
               	ldr	w1, [x0, #0x8]
               	str	w1, [sp, #0x2a70]
               	ldr	w1, [x0, #0xc]
               	str	w1, [sp, #0x2a54]
               	ldr	w1, [x0, #0x10]
               	str	w1, [sp, #0x2a64]
               	ldr	w1, [x0, #0x14]
               	str	w1, [sp, #0x2a74]
               	ldr	w1, [x0, #0x18]
               	str	w1, [sp, #0x2a58]
               	ldr	w1, [x0, #0x1c]
               	str	w1, [sp, #0x2a68]
               	ldr	w1, [x0, #0x20]
               	str	w1, [sp, #0x2a78]
               	ldr	w1, [x0, #0x24]
               	str	w1, [sp, #0x2a5c]
               	ldr	w1, [x0, #0x28]
               	str	w1, [sp, #0x2a6c]
               	ldr	w1, [x0, #0x2c]
               	str	w1, [sp, #0x2a7c]
               	ldr	q0, [sp, #0x2a50]
               	ldr	q1, [sp, #0x2a60]
               	ldr	q2, [sp, #0x2a70]
               	str	q0, [sp, #0x950]
               	str	q1, [sp, #0x960]
               	str	q2, [sp, #0x970]
               	ldp	w1, w2, [x0, #0x4]
               	ldp	w3, w5, [x0, #0xc]
               	ldp	w6, w7, [x0, #0x14]
               	ldp	w8, w9, [x0, #0x1c]
               	ldp	w10, w11, [x0, #0x24]
               	ldp	w12, w13, [x0, #0x2c]
               	str	w1, [sp, #0x990]
               	str	w2, [sp, #0x994]
               	str	w3, [sp, #0x998]
               	str	w5, [sp, #0x99c]
               	str	w6, [sp, #0x9a0]
               	str	w7, [sp, #0x9a4]
               	str	w8, [sp, #0x9a8]
               	str	w9, [sp, #0x9ac]
               	str	w10, [sp, #0x9b0]
               	str	w11, [sp, #0x9b4]
               	str	w12, [sp, #0x9b8]
               	str	w13, [sp, #0x9bc]
               	ldr	w1, [x0, #0xc]
               	str	w1, [sp, #0x2a80]
               	ldr	w1, [x0, #0xc]
               	str	w1, [sp, #0x2a84]
               	ldr	w1, [x0, #0xc]
               	str	w1, [sp, #0x2a88]
               	ldr	w1, [x0, #0xc]
               	str	w1, [sp, #0x2a8c]
               	ldr	w1, [x0, #0x10]
               	str	w1, [sp, #0x2a90]
               	ldr	w1, [x0, #0x10]
               	str	w1, [sp, #0x2a94]
               	ldr	w1, [x0, #0x10]
               	str	w1, [sp, #0x2a98]
               	ldr	w1, [x0, #0x10]
               	str	w1, [sp, #0x2a9c]
               	ldr	w1, [x0, #0x14]
               	str	w1, [sp, #0x2aa0]
               	ldr	w1, [x0, #0x14]
               	str	w1, [sp, #0x2aa4]
               	ldr	w1, [x0, #0x14]
               	str	w1, [sp, #0x2aa8]
               	ldr	w1, [x0, #0x14]
               	str	w1, [sp, #0x2aac]
               	ldr	q0, [sp, #0x2a80]
               	ldr	q1, [sp, #0x2a90]
               	ldr	q2, [sp, #0x2aa0]
               	str	q0, [sp, #0x1180]
               	str	q1, [sp, #0x1190]
               	str	q2, [sp, #0x11a0]
               	add	x2, sp, #0x950
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x1b0
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x2, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	add	x3, x0, #0x14
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x1b0
               	add	x2, x0, x1, lsl #4
               	ldr	w0, [x3, x1, lsl #2]
               	str	w0, [x2, #0xc]
               	add	x1, x1, #0x1
               	cmp	w1, #0x3
               	b.lt	<addr>
               	ldr	w0, [sp, #0x11b0]
               	ldr	w6, [sp, #0x11b4]
               	ldr	w9, [sp, #0x11b8]
               	ldr	w12, [sp, #0x11bc]
               	ldr	w2, [sp, #0x11c0]
               	ldr	w5, [sp, #0x11c4]
               	ldr	w8, [sp, #0x11c8]
               	ldr	w11, [sp, #0x11cc]
               	ldr	w1, [sp, #0x11d0]
               	ldr	w3, [sp, #0x11d4]
               	ldr	w7, [sp, #0x11d8]
               	ldr	w10, [sp, #0x11dc]
               	stp	w0, w2, [x4]
               	stp	w1, w6, [x4, #0x8]
               	stp	w5, w3, [x4, #0x10]
               	stp	w9, w8, [x4, #0x18]
               	stp	w7, w12, [x4, #0x20]
               	stp	w11, w10, [x4, #0x28]
               	add	x2, x4, #0x30
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x180
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xab0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xab0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x2, #0x20]
               	add	x1, sp, #0x990
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x1e0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x2, x4, #0x60
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x1e0
               	add	x0, x0, x1, lsl #4
               	ldr	w0, [x0]
               	str	w0, [x2, x1, lsl #2]
               	add	x1, x1, #0x1
               	cmp	w1, #0x3
               	b.lt	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	add	x0, sp, #0x950
               	mov	x1, #0x30               // =48
               	bl	<addr>
               	add	x0, sp, #0x990
               	mov	x1, #0x30               // =48
               	bl	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	ldr	q2, [x2]
               	ldr	q0, [x2, #0x10]
               	ldr	q3, [x2, #0x20]
               	ldr	q1, [x2, #0x30]
               	uzp1	v4.4s, v2.4s, v0.4s
               	uzp2	v2.4s, v2.4s, v0.4s
               	uzp1	v0.4s, v3.4s, v1.4s
               	uzp2	v1.4s, v3.4s, v1.4s
               	uzp1	v6.4s, v4.4s, v0.4s
               	uzp1	v5.4s, v2.4s, v1.4s
               	uzp2	v3.4s, v4.4s, v0.4s
               	uzp2	v1.4s, v2.4s, v1.4s
               	str	q6, [sp, #0x950]
               	str	q5, [sp, #0x960]
               	str	q3, [sp, #0x970]
               	str	q1, [sp, #0x980]
               	add	x1, x2, #0x4
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xf40
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0xf40
               	add	x0, sp, #0x990
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	ldr	w0, [x2, #0xc]
               	str	w0, [sp, #0x2ae0]
               	ldr	w0, [x2, #0xc]
               	str	w0, [sp, #0x2ae4]
               	ldr	w0, [x2, #0xc]
               	str	w0, [sp, #0x2ae8]
               	ldr	w0, [x2, #0xc]
               	str	w0, [sp, #0x2aec]
               	ldr	w0, [x2, #0x10]
               	str	w0, [sp, #0x2af0]
               	ldr	w0, [x2, #0x10]
               	str	w0, [sp, #0x2af4]
               	ldr	w0, [x2, #0x10]
               	str	w0, [sp, #0x2af8]
               	ldr	w0, [x2, #0x10]
               	str	w0, [sp, #0x2afc]
               	ldr	w0, [x2, #0x14]
               	str	w0, [sp, #0x2b00]
               	ldr	w0, [x2, #0x14]
               	str	w0, [sp, #0x2b04]
               	ldr	w0, [x2, #0x14]
               	str	w0, [sp, #0x2b08]
               	ldr	w0, [x2, #0x14]
               	str	w0, [sp, #0x2b0c]
               	ldr	w0, [x2, #0x18]
               	str	w0, [sp, #0x2b10]
               	ldr	w0, [x2, #0x18]
               	str	w0, [sp, #0x2b14]
               	ldr	w0, [x2, #0x18]
               	str	w0, [sp, #0x2b18]
               	ldr	w0, [x2, #0x18]
               	str	w0, [sp, #0x2b1c]
               	ldr	q0, [sp, #0x2ae0]
               	ldr	q1, [sp, #0x2af0]
               	ldr	q2, [sp, #0x2b00]
               	ldr	q3, [sp, #0x2b10]
               	str	q0, [sp, #0x1210]
               	str	q1, [sp, #0x1220]
               	str	q2, [sp, #0x1230]
               	str	q3, [sp, #0x1240]
               	add	x1, sp, #0x950
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x250
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x3, x2, #0x14
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x250
               	add	x2, x0, x1, lsl #4
               	ldr	w0, [x3, x1, lsl #2]
               	str	w0, [x2, #0xc]
               	add	x1, x1, #0x1
               	cmp	w1, #0x4
               	b.lt	<addr>
               	ldr	q1, [sp, #0x1250]
               	ldr	q3, [sp, #0x1260]
               	ldr	q0, [sp, #0x1270]
               	ldr	q2, [sp, #0x1280]
               	zip1	v4.4s, v1.4s, v0.4s
               	zip2	v5.4s, v1.4s, v0.4s
               	zip1	v1.4s, v3.4s, v2.4s
               	zip2	v2.4s, v3.4s, v2.4s
               	zip1	v0.4s, v4.4s, v1.4s
               	str	q0, [x4]
               	zip2	v0.4s, v4.4s, v1.4s
               	str	q0, [x4, #0x10]
               	zip1	v0.4s, v5.4s, v2.4s
               	str	q0, [x4, #0x20]
               	zip2	v0.4s, v5.4s, v2.4s
               	str	q0, [x4, #0x30]
               	add	x2, x4, #0x40
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x210
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xb20
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xb20
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x2, #0x20]
               	ldp	x16, x17, [x0, #0x30]
               	stp	x16, x17, [x2, #0x30]
               	add	x1, sp, #0x990
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x290
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x2, x4, #0x80
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x290
               	add	x0, x0, x1, lsl #4
               	ldr	w0, [x0]
               	str	w0, [x2, x1, lsl #2]
               	add	x1, x1, #0x1
               	cmp	w1, #0x4
               	b.lt	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	add	x0, sp, #0x950
               	mov	x1, #0x40               // =64
               	bl	<addr>
               	add	x0, sp, #0x990
               	mov	x1, #0x40               // =64
               	bl	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	ldr	d1, [x2]
               	ldr	d0, [x2, #0x8]
               	uzp1	v2.2s, v1.2s, v0.2s
               	uzp2	v1.2s, v1.2s, v0.2s
               	str	d2, [sp, #0x47b0]
               	str	d1, [sp, #0x47b8]
               	ldp	w0, w1, [x2, #0x4]
               	ldp	w3, w4, [x2, #0xc]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	w0, [x17, #0x7d0]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	w1, [x17, #0x7d4]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	w3, [x17, #0x7d8]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	w4, [x17, #0x7dc]
               	ldr	s0, [x2, #0xc]
               	str	s0, [sp, #0x3930]
               	ldr	s0, [x2, #0xc]
               	str	s0, [sp, #0x3934]
               	ldr	s0, [x2, #0x10]
               	str	s0, [sp, #0x3938]
               	ldr	s0, [x2, #0x10]
               	str	s0, [sp, #0x393c]
               	ldr	x0, [sp, #0x3930]
               	ldr	x1, [sp, #0x3938]
               	str	x0, [sp, #0x36f0]
               	str	x1, [sp, #0x36f8]
               	sub	x1, x29, #0x4d0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x710
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x2, x2, #0x14
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x710
               	add	x0, x0, x1, lsl #3
               	ldr	s0, [x2, x1, lsl #2]
               	str	s0, [x0, #0x4]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0x710
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x700
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0x700
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x940
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	d1, [sp, #0x3700]
               	ldr	d0, [sp, #0x3708]
               	zip1	v0.2s, v1.2s, v0.2s
               	str	d0, [x5]
               	ldr	d1, [sp, #0x3940]
               	ldr	d0, [sp, #0x3948]
               	zip2	v0.2s, v1.2s, v0.2s
               	str	d0, [x5, #0x8]
               	add	x2, x5, #0x10
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0x6f0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x950
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x950
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	sub	x1, x29, #0x4b0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x720
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x2, x5, #0x20
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x720
               	add	x0, x0, x1, lsl #3
               	ldr	s0, [x0]
               	str	s0, [x2, x1, lsl #2]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	sub	x0, x29, #0x4d0
               	mov	x1, #0x10               // =16
               	bl	<addr>
               	sub	x0, x29, #0x4b0
               	mov	x1, #0x10               // =16
               	bl	<addr>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x7, <page>
               	add	x7, x7, <lo12>
               	ldr	s0, [x1]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	s0, [x17, #0x28]
               	ldr	s0, [x1, #0x4]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	s0, [x17, #0x30]
               	ldr	s0, [x1, #0x8]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	s0, [x17, #0x38]
               	ldr	s0, [x1, #0xc]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	s0, [x17, #0x2c]
               	ldr	s0, [x1, #0x10]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	s0, [x17, #0x34]
               	ldr	s0, [x1, #0x14]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	s0, [x17, #0x3c]
               	ldr	x0, [sp, #0x4028]
               	ldr	x2, [sp, #0x4030]
               	ldr	x3, [sp, #0x4038]
               	str	x0, [sp, #0x47a8]
               	str	x2, [sp, #0x47b0]
               	str	x3, [sp, #0x47b8]
               	ldp	w0, w2, [x1, #0x4]
               	ldp	w3, w4, [x1, #0xc]
               	ldp	w5, w6, [x1, #0x14]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	w0, [x17, #0x7c8]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	w2, [x17, #0x7cc]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	w3, [x17, #0x7d0]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	w4, [x17, #0x7d4]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	w5, [x17, #0x7d8]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	w6, [x17, #0x7dc]
               	ldr	s0, [x1, #0xc]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	s0, [x17, #0x40]
               	ldr	s0, [x1, #0xc]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	s0, [x17, #0x44]
               	ldr	s0, [x1, #0x10]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	s0, [x17, #0x48]
               	ldr	s0, [x1, #0x10]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	s0, [x17, #0x4c]
               	ldr	s0, [x1, #0x14]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	s0, [x17, #0x50]
               	ldr	s0, [x1, #0x14]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	s0, [x17, #0x54]
               	ldr	x0, [sp, #0x4040]
               	ldr	x2, [sp, #0x4048]
               	ldr	x3, [sp, #0x4050]
               	str	x0, [sp, #0x3cf8]
               	str	x2, [sp, #0x3d00]
               	str	x3, [sp, #0x3d08]
               	sub	x2, x29, #0x4d8
               	sub	x0, x29, #0xf58
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldr	x16, [x2, #0x10]
               	str	x16, [x0, #0x10]
               	add	x2, x1, #0x14
               	mov	x1, #0x0                // =0
               	sub	x0, x29, #0xf58
               	add	x0, x0, x1, lsl #3
               	ldr	s0, [x2, x1, lsl #2]
               	str	s0, [x0, #0x4]
               	add	x1, x1, #0x1
               	cmp	w1, #0x3
               	b.lt	<addr>
               	sub	x1, x29, #0xf58
               	sub	x0, x29, #0xf70
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	sub	x1, x29, #0xf70
               	sub	x0, x29, #0xc28
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	ldr	s0, [sp, #0x3d10]
               	str	s0, [x7]
               	add	x16, sp, #0x4, lsl #12  // =0x4000
               	ldr	s0, [x16, #0x60]
               	str	s0, [x7, #0x4]
               	add	x16, sp, #0x4, lsl #12  // =0x4000
               	ldr	s0, [x16, #0x68]
               	str	s0, [x7, #0x8]
               	add	x16, sp, #0x4, lsl #12  // =0x4000
               	ldr	s0, [x16, #0x5c]
               	str	s0, [x7, #0xc]
               	add	x16, sp, #0x4, lsl #12  // =0x4000
               	ldr	s0, [x16, #0x64]
               	str	s0, [x7, #0x10]
               	add	x16, sp, #0x4, lsl #12  // =0x4000
               	ldr	s0, [x16, #0x6c]
               	str	s0, [x7, #0x14]
               	add	x2, x7, #0x18
               	sub	x1, x29, #0xf88
               	sub	x0, x29, #0xc10
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	sub	x0, x29, #0xc10
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldr	x16, [x0, #0x10]
               	str	x16, [x2, #0x10]
               	sub	x1, x29, #0x4b8
               	sub	x0, x29, #0xf40
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	add	x2, x7, #0x30
               	mov	x1, #0x0                // =0
               	sub	x0, x29, #0xf40
               	add	x0, x0, x1, lsl #3
               	ldr	s0, [x0]
               	str	s0, [x2, x1, lsl #2]
               	add	x1, x1, #0x1
               	cmp	w1, #0x3
               	b.lt	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	sub	x0, x29, #0x4d8
               	mov	x1, #0x18               // =24
               	bl	<addr>
               	sub	x0, x29, #0x4b8
               	mov	x1, #0x18               // =24
               	bl	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x9, <page>
               	add	x9, x9, <lo12>
               	ldr	d2, [x2]
               	ldr	d0, [x2, #0x8]
               	ldr	d3, [x2, #0x10]
               	ldr	d1, [x2, #0x18]
               	uzp1	v4.2s, v2.2s, v0.2s
               	uzp2	v2.2s, v2.2s, v0.2s
               	uzp1	v0.2s, v3.2s, v1.2s
               	uzp2	v1.2s, v3.2s, v1.2s
               	uzp1	v6.2s, v4.2s, v0.2s
               	uzp1	v5.2s, v2.2s, v1.2s
               	uzp2	v3.2s, v4.2s, v0.2s
               	uzp2	v1.2s, v2.2s, v1.2s
               	str	d6, [sp, #0x47a0]
               	str	d5, [sp, #0x47a8]
               	str	d3, [sp, #0x47b0]
               	str	d1, [sp, #0x47b8]
               	ldp	w0, w1, [x2, #0x4]
               	ldp	w3, w4, [x2, #0xc]
               	ldp	w5, w6, [x2, #0x14]
               	ldp	w7, w8, [x2, #0x1c]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	w0, [x17, #0x7c0]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	w1, [x17, #0x7c4]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	w3, [x17, #0x7c8]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	w4, [x17, #0x7cc]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	w5, [x17, #0x7d0]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	w6, [x17, #0x7d4]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	w7, [x17, #0x7d8]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	w8, [x17, #0x7dc]
               	ldr	s0, [x2, #0xc]
               	stur	s0, [x29, #-0x100]
               	ldr	s0, [x2, #0xc]
               	stur	s0, [x29, #-0xfc]
               	ldr	s0, [x2, #0x10]
               	stur	s0, [x29, #-0xf8]
               	ldr	s0, [x2, #0x10]
               	stur	s0, [x29, #-0xf4]
               	ldr	s0, [x2, #0x14]
               	stur	s0, [x29, #-0xf0]
               	ldr	s0, [x2, #0x14]
               	stur	s0, [x29, #-0xec]
               	ldr	s0, [x2, #0x18]
               	stur	s0, [x29, #-0xe8]
               	ldr	s0, [x2, #0x18]
               	stur	s0, [x29, #-0xe4]
               	ldp	x0, x1, [x29, #-0x100]
               	ldp	x3, x4, [x29, #-0xf0]
               	str	x0, [sp, #0x4600]
               	str	x1, [sp, #0x4608]
               	str	x3, [sp, #0x4610]
               	str	x4, [sp, #0x4618]
               	sub	x1, x29, #0x4e0
               	sub	x0, x29, #0x640
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x2, x2, #0x14
               	mov	x1, #0x0                // =0
               	sub	x0, x29, #0x640
               	add	x0, x0, x1, lsl #3
               	ldr	s0, [x2, x1, lsl #2]
               	str	s0, [x0, #0x4]
               	add	x1, x1, #0x1
               	cmp	w1, #0x4
               	b.lt	<addr>
               	sub	x1, x29, #0x640
               	sub	x0, x29, #0x660
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	sub	x1, x29, #0x660
               	sub	x0, x29, #0xe0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldr	d1, [sp, #0x4620]
               	ldr	d0, [sp, #0x4630]
               	zip1	v3.2s, v1.2s, v0.2s
               	ldr	d1, [sp, #0x4ba0]
               	ldr	d0, [sp, #0x4bb0]
               	zip2	v4.2s, v1.2s, v0.2s
               	ldr	d1, [sp, #0x4ba8]
               	ldr	d0, [sp, #0x4bb8]
               	zip1	v2.2s, v1.2s, v0.2s
               	zip2	v1.2s, v1.2s, v0.2s
               	zip1	v0.2s, v3.2s, v2.2s
               	str	d0, [x9]
               	zip2	v0.2s, v3.2s, v2.2s
               	str	d0, [x9, #0x8]
               	zip1	v0.2s, v4.2s, v1.2s
               	str	d0, [x9, #0x10]
               	zip2	v0.2s, v4.2s, v1.2s
               	str	d0, [x9, #0x18]
               	add	x2, x9, #0x20
               	sub	x1, x29, #0x680
               	sub	x0, x29, #0xc0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	sub	x0, x29, #0xc0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	sub	x1, x29, #0x4c0
               	sub	x0, x29, #0x620
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x2, x9, #0x40
               	mov	x1, #0x0                // =0
               	sub	x0, x29, #0x620
               	add	x0, x0, x1, lsl #3
               	ldr	s0, [x0]
               	str	s0, [x2, x1, lsl #2]
               	add	x1, x1, #0x1
               	cmp	w1, #0x4
               	b.lt	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	sub	x0, x29, #0x4e0
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	sub	x0, x29, #0x4c0
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x9, <page>
               	add	x9, x9, <lo12>
               	ldr	q1, [x1]
               	ldr	q0, [x1, #0x10]
               	uzp1	v2.4s, v1.4s, v0.4s
               	uzp2	v1.4s, v1.4s, v0.4s
               	str	q2, [sp, #0x950]
               	str	q1, [sp, #0x960]
               	ldp	w0, w2, [x1, #0x4]
               	ldp	w3, w4, [x1, #0xc]
               	ldp	w5, w6, [x1, #0x14]
               	ldp	w7, w8, [x1, #0x1c]
               	str	w0, [sp, #0x990]
               	str	w2, [sp, #0x994]
               	str	w3, [sp, #0x998]
               	str	w4, [sp, #0x99c]
               	str	w5, [sp, #0x9a0]
               	str	w6, [sp, #0x9a4]
               	str	w7, [sp, #0x9a8]
               	str	w8, [sp, #0x9ac]
               	ldr	s0, [x1, #0xc]
               	str	s0, [sp, #0x2b60]
               	ldr	s0, [x1, #0xc]
               	str	s0, [sp, #0x2b64]
               	ldr	s0, [x1, #0xc]
               	str	s0, [sp, #0x2b68]
               	ldr	s0, [x1, #0xc]
               	str	s0, [sp, #0x2b6c]
               	ldr	s0, [x1, #0x10]
               	str	s0, [sp, #0x2b70]
               	ldr	s0, [x1, #0x10]
               	str	s0, [sp, #0x2b74]
               	ldr	s0, [x1, #0x10]
               	str	s0, [sp, #0x2b78]
               	ldr	s0, [x1, #0x10]
               	str	s0, [sp, #0x2b7c]
               	ldr	q0, [sp, #0x2b60]
               	ldr	q1, [sp, #0x2b70]
               	str	q0, [sp, #0x12d0]
               	str	q1, [sp, #0x12e0]
               	add	x2, sp, #0x950
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x2f0
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x2, x1, #0x14
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x2f0
               	add	x0, x0, x1, lsl #4
               	ldr	s0, [x2, x1, lsl #2]
               	str	s0, [x0, #0xc]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	ldr	q2, [sp, #0x12f0]
               	ldr	q1, [sp, #0x1300]
               	zip1	v0.4s, v2.4s, v1.4s
               	str	q0, [x9]
               	zip2	v0.4s, v2.4s, v1.4s
               	str	q0, [x9, #0x10]
               	add	x2, x9, #0x20
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x2d0
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xb80
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xb80
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	add	x1, sp, #0x990
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x310
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x2, x9, #0x40
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x310
               	add	x0, x0, x1, lsl #4
               	ldr	s0, [x0]
               	str	s0, [x2, x1, lsl #2]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	add	x0, sp, #0x950
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	add	x0, sp, #0x990
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	ldr	s0, [x0]
               	str	s0, [sp, #0x2ba0]
               	ldr	s0, [x0, #0x4]
               	str	s0, [sp, #0x2bb0]
               	ldr	s0, [x0, #0x8]
               	str	s0, [sp, #0x2bc0]
               	ldr	s0, [x0, #0xc]
               	str	s0, [sp, #0x2ba4]
               	ldr	s0, [x0, #0x10]
               	str	s0, [sp, #0x2bb4]
               	ldr	s0, [x0, #0x14]
               	str	s0, [sp, #0x2bc4]
               	ldr	s0, [x0, #0x18]
               	str	s0, [sp, #0x2ba8]
               	ldr	s0, [x0, #0x1c]
               	str	s0, [sp, #0x2bb8]
               	ldr	s0, [x0, #0x20]
               	str	s0, [sp, #0x2bc8]
               	ldr	s0, [x0, #0x24]
               	str	s0, [sp, #0x2bac]
               	ldr	s0, [x0, #0x28]
               	str	s0, [sp, #0x2bbc]
               	ldr	s0, [x0, #0x2c]
               	str	s0, [sp, #0x2bcc]
               	ldr	q0, [sp, #0x2ba0]
               	ldr	q1, [sp, #0x2bb0]
               	ldr	q2, [sp, #0x2bc0]
               	str	q0, [sp, #0x950]
               	str	q1, [sp, #0x960]
               	str	q2, [sp, #0x970]
               	ldp	w1, w2, [x0, #0x4]
               	ldp	w4, w5, [x0, #0xc]
               	ldp	w6, w7, [x0, #0x14]
               	ldp	w8, w9, [x0, #0x1c]
               	ldp	w10, w11, [x0, #0x24]
               	ldp	w12, w13, [x0, #0x2c]
               	str	w1, [sp, #0x990]
               	str	w2, [sp, #0x994]
               	str	w4, [sp, #0x998]
               	str	w5, [sp, #0x99c]
               	str	w6, [sp, #0x9a0]
               	str	w7, [sp, #0x9a4]
               	str	w8, [sp, #0x9a8]
               	str	w9, [sp, #0x9ac]
               	str	w10, [sp, #0x9b0]
               	str	w11, [sp, #0x9b4]
               	str	w12, [sp, #0x9b8]
               	str	w13, [sp, #0x9bc]
               	ldr	s0, [x0, #0xc]
               	str	s0, [sp, #0x2bd0]
               	ldr	s0, [x0, #0xc]
               	str	s0, [sp, #0x2bd4]
               	ldr	s0, [x0, #0xc]
               	str	s0, [sp, #0x2bd8]
               	ldr	s0, [x0, #0xc]
               	str	s0, [sp, #0x2bdc]
               	ldr	s0, [x0, #0x10]
               	str	s0, [sp, #0x2be0]
               	ldr	s0, [x0, #0x10]
               	str	s0, [sp, #0x2be4]
               	ldr	s0, [x0, #0x10]
               	str	s0, [sp, #0x2be8]
               	ldr	s0, [x0, #0x10]
               	str	s0, [sp, #0x2bec]
               	ldr	s0, [x0, #0x14]
               	str	s0, [sp, #0x2bf0]
               	ldr	s0, [x0, #0x14]
               	str	s0, [sp, #0x2bf4]
               	ldr	s0, [x0, #0x14]
               	str	s0, [sp, #0x2bf8]
               	ldr	s0, [x0, #0x14]
               	str	s0, [sp, #0x2bfc]
               	ldr	q0, [sp, #0x2bd0]
               	ldr	q1, [sp, #0x2be0]
               	ldr	q2, [sp, #0x2bf0]
               	str	q0, [sp, #0x1330]
               	str	q1, [sp, #0x1340]
               	str	q2, [sp, #0x1350]
               	add	x2, sp, #0x950
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x360
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x2, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	add	x2, x0, #0x14
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x360
               	add	x0, x0, x1, lsl #4
               	ldr	s0, [x2, x1, lsl #2]
               	str	s0, [x0, #0xc]
               	add	x1, x1, #0x1
               	cmp	w1, #0x3
               	b.lt	<addr>
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x360
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x390
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x390
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xc00
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldr	s0, [sp, #0x1390]
               	str	s0, [x3]
               	ldr	s0, [sp, #0x2c10]
               	str	s0, [x3, #0x4]
               	ldr	s0, [sp, #0x2c20]
               	str	s0, [x3, #0x8]
               	ldr	s0, [sp, #0x2c04]
               	str	s0, [x3, #0xc]
               	ldr	s0, [sp, #0x2c14]
               	str	s0, [x3, #0x10]
               	ldr	s0, [sp, #0x2c24]
               	str	s0, [x3, #0x14]
               	ldr	s0, [sp, #0x2c08]
               	str	s0, [x3, #0x18]
               	ldr	s0, [sp, #0x2c18]
               	str	s0, [x3, #0x1c]
               	ldr	s0, [sp, #0x2c28]
               	str	s0, [x3, #0x20]
               	ldr	s0, [sp, #0x2c0c]
               	str	s0, [x3, #0x24]
               	ldr	s0, [sp, #0x2c1c]
               	str	s0, [x3, #0x28]
               	ldr	s0, [sp, #0x2c2c]
               	str	s0, [x3, #0x2c]
               	add	x2, x3, #0x30
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x330
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xc30
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xc30
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x2, #0x20]
               	add	x1, sp, #0x990
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x3c0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x2, x3, #0x60
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x3c0
               	add	x0, x0, x1, lsl #4
               	ldr	s0, [x0]
               	str	s0, [x2, x1, lsl #2]
               	add	x1, x1, #0x1
               	cmp	w1, #0x3
               	b.lt	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	add	x0, sp, #0x950
               	mov	x1, #0x30               // =48
               	bl	<addr>
               	add	x0, sp, #0x990
               	mov	x1, #0x30               // =48
               	bl	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	ldr	q2, [x2]
               	ldr	q0, [x2, #0x10]
               	ldr	q3, [x2, #0x20]
               	ldr	q1, [x2, #0x30]
               	uzp1	v4.4s, v2.4s, v0.4s
               	uzp2	v2.4s, v2.4s, v0.4s
               	uzp1	v0.4s, v3.4s, v1.4s
               	uzp2	v1.4s, v3.4s, v1.4s
               	uzp1	v6.4s, v4.4s, v0.4s
               	uzp1	v5.4s, v2.4s, v1.4s
               	uzp2	v3.4s, v4.4s, v0.4s
               	uzp2	v1.4s, v2.4s, v1.4s
               	str	q6, [sp, #0x950]
               	str	q5, [sp, #0x960]
               	str	q3, [sp, #0x970]
               	str	q1, [sp, #0x980]
               	add	x1, x2, #0x4
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xf80
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0xf80
               	add	x0, sp, #0x990
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	ldr	s0, [x2, #0xc]
               	str	s0, [sp, #0x2c60]
               	ldr	s0, [x2, #0xc]
               	str	s0, [sp, #0x2c64]
               	ldr	s0, [x2, #0xc]
               	str	s0, [sp, #0x2c68]
               	ldr	s0, [x2, #0xc]
               	str	s0, [sp, #0x2c6c]
               	ldr	s0, [x2, #0x10]
               	str	s0, [sp, #0x2c70]
               	ldr	s0, [x2, #0x10]
               	str	s0, [sp, #0x2c74]
               	ldr	s0, [x2, #0x10]
               	str	s0, [sp, #0x2c78]
               	ldr	s0, [x2, #0x10]
               	str	s0, [sp, #0x2c7c]
               	ldr	s0, [x2, #0x14]
               	str	s0, [sp, #0x2c80]
               	ldr	s0, [x2, #0x14]
               	str	s0, [sp, #0x2c84]
               	ldr	s0, [x2, #0x14]
               	str	s0, [sp, #0x2c88]
               	ldr	s0, [x2, #0x14]
               	str	s0, [sp, #0x2c8c]
               	ldr	s0, [x2, #0x18]
               	str	s0, [sp, #0x2c90]
               	ldr	s0, [x2, #0x18]
               	str	s0, [sp, #0x2c94]
               	ldr	s0, [x2, #0x18]
               	str	s0, [sp, #0x2c98]
               	ldr	s0, [x2, #0x18]
               	str	s0, [sp, #0x2c9c]
               	ldr	q0, [sp, #0x2c60]
               	ldr	q1, [sp, #0x2c70]
               	ldr	q2, [sp, #0x2c80]
               	ldr	q3, [sp, #0x2c90]
               	str	q0, [sp, #0x13f0]
               	str	q1, [sp, #0x1400]
               	str	q2, [sp, #0x1410]
               	str	q3, [sp, #0x1420]
               	add	x1, sp, #0x950
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x430
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x2, x2, #0x14
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x430
               	add	x0, x0, x1, lsl #4
               	ldr	s0, [x2, x1, lsl #2]
               	str	s0, [x0, #0xc]
               	add	x1, x1, #0x1
               	cmp	w1, #0x4
               	b.lt	<addr>
               	ldr	q1, [sp, #0x1430]
               	ldr	q3, [sp, #0x1440]
               	ldr	q0, [sp, #0x1450]
               	ldr	q2, [sp, #0x1460]
               	zip1	v4.4s, v1.4s, v0.4s
               	zip2	v5.4s, v1.4s, v0.4s
               	zip1	v1.4s, v3.4s, v2.4s
               	zip2	v2.4s, v3.4s, v2.4s
               	zip1	v0.4s, v4.4s, v1.4s
               	str	q0, [x3]
               	zip2	v0.4s, v4.4s, v1.4s
               	str	q0, [x3, #0x10]
               	zip1	v0.4s, v5.4s, v2.4s
               	str	q0, [x3, #0x20]
               	zip2	v0.4s, v5.4s, v2.4s
               	str	q0, [x3, #0x30]
               	add	x2, x3, #0x40
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x3f0
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xca0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xca0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x2, #0x20]
               	ldp	x16, x17, [x0, #0x30]
               	stp	x16, x17, [x2, #0x30]
               	add	x1, sp, #0x990
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x470
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x2, x3, #0x80
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x470
               	add	x0, x0, x1, lsl #4
               	ldr	s0, [x0]
               	str	s0, [x2, x1, lsl #2]
               	add	x1, x1, #0x1
               	cmp	w1, #0x4
               	b.lt	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	add	x0, sp, #0x950
               	mov	x1, #0x40               // =64
               	bl	<addr>
               	add	x0, sp, #0x990
               	mov	x1, #0x40               // =64
               	bl	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	ldp	x0, x1, [x2]
               	str	x0, [sp, #0x47b0]
               	str	x1, [sp, #0x47b8]
               	ldp	x0, x1, [x2, #0x8]
               	str	x0, [sp, #0x47d0]
               	str	x1, [sp, #0x47d8]
               	ldp	x0, x1, [x2, #0x18]
               	str	x0, [sp, #0x3730]
               	str	x1, [sp, #0x3738]
               	sub	x1, x29, #0x4d0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x740
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x3, x2, #0x28
               	mov	x1, #0x0                // =0
               	add	x2, sp, #0x3, lsl #12   // =0x3000
               	add	x2, x2, #0x740
               	ldr	x0, [x3, x1, lsl #3]
               	str	x0, [x2, x1, lsl #3]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	ldr	x0, [sp, #0x3740]
               	ldr	x1, [sp, #0x3748]
               	stp	x0, x1, [x4]
               	add	x2, x4, #0x10
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0x730
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x960
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x960
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	sub	x1, x29, #0x4b0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x750
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x2, x4, #0x20
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x750
               	ldr	x0, [x0, x1, lsl #3]
               	str	x0, [x2, x1, lsl #3]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	sub	x0, x29, #0x4d0
               	mov	x1, #0x10               // =16
               	bl	<addr>
               	sub	x0, x29, #0x4b0
               	mov	x1, #0x10               // =16
               	bl	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	ldp	x0, x3, [x2]
               	ldr	x1, [x2, #0x10]
               	str	x0, [sp, #0x47a8]
               	str	x3, [sp, #0x47b0]
               	str	x1, [sp, #0x47b8]
               	ldp	x0, x1, [x2, #0x8]
               	ldr	x3, [x2, #0x18]
               	str	x0, [sp, #0x47c8]
               	str	x1, [sp, #0x47d0]
               	str	x3, [sp, #0x47d8]
               	ldp	x0, x3, [x2, #0x18]
               	ldr	x1, [x2, #0x28]
               	str	x0, [sp, #0x3d58]
               	str	x3, [sp, #0x3d60]
               	str	x1, [sp, #0x3d68]
               	sub	x1, x29, #0x4d8
               	sub	x0, x29, #0xf10
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	add	x3, x2, #0x28
               	mov	x1, #0x0                // =0
               	sub	x2, x29, #0xf10
               	ldr	x0, [x3, x1, lsl #3]
               	str	x0, [x2, x1, lsl #3]
               	add	x1, x1, #0x1
               	cmp	w1, #0x3
               	b.lt	<addr>
               	ldr	x0, [sp, #0x3d70]
               	ldr	x1, [sp, #0x3d78]
               	ldr	x2, [sp, #0x3d80]
               	stp	x0, x1, [x4]
               	str	x2, [x4, #0x10]
               	add	x2, x4, #0x18
               	sub	x1, x29, #0xf28
               	sub	x0, x29, #0xbf8
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	sub	x0, x29, #0xbf8
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldr	x16, [x0, #0x10]
               	str	x16, [x2, #0x10]
               	sub	x1, x29, #0x4b8
               	sub	x0, x29, #0xef8
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	add	x2, x4, #0x30
               	mov	x1, #0x0                // =0
               	sub	x0, x29, #0xef8
               	ldr	x0, [x0, x1, lsl #3]
               	str	x0, [x2, x1, lsl #3]
               	add	x1, x1, #0x1
               	cmp	w1, #0x3
               	b.lt	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	sub	x0, x29, #0x4d8
               	mov	x1, #0x18               // =24
               	bl	<addr>
               	sub	x0, x29, #0x4b8
               	mov	x1, #0x18               // =24
               	bl	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	ldp	x0, x4, [x2]
               	ldp	x3, x1, [x2, #0x10]
               	str	x0, [sp, #0x47a0]
               	str	x4, [sp, #0x47a8]
               	str	x3, [sp, #0x47b0]
               	str	x1, [sp, #0x47b8]
               	ldp	x0, x1, [x2, #0x8]
               	ldp	x3, x4, [x2, #0x18]
               	str	x0, [sp, #0x47c0]
               	str	x1, [sp, #0x47c8]
               	str	x3, [sp, #0x47d0]
               	str	x4, [sp, #0x47d8]
               	ldp	x0, x4, [x2, #0x18]
               	ldp	x3, x1, [x2, #0x28]
               	str	x0, [sp, #0x4680]
               	str	x4, [sp, #0x4688]
               	str	x3, [sp, #0x4690]
               	str	x1, [sp, #0x4698]
               	sub	x1, x29, #0x4e0
               	sub	x0, x29, #0x5e0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x3, x2, #0x28
               	mov	x1, #0x0                // =0
               	sub	x2, x29, #0x5e0
               	ldr	x0, [x3, x1, lsl #3]
               	str	x0, [x2, x1, lsl #3]
               	add	x1, x1, #0x1
               	cmp	w1, #0x4
               	b.lt	<addr>
               	ldr	x0, [sp, #0x46a0]
               	ldr	x1, [sp, #0x46a8]
               	ldr	x2, [sp, #0x46b0]
               	ldr	x3, [sp, #0x46b8]
               	stp	x0, x1, [x5]
               	stp	x2, x3, [x5, #0x10]
               	add	x2, x5, #0x20
               	sub	x1, x29, #0x600
               	sub	x0, x29, #0xa0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	sub	x0, x29, #0xa0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	sub	x1, x29, #0x4c0
               	sub	x0, x29, #0x5c0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x2, x5, #0x40
               	mov	x1, #0x0                // =0
               	sub	x0, x29, #0x5c0
               	ldr	x0, [x0, x1, lsl #3]
               	str	x0, [x2, x1, lsl #3]
               	add	x1, x1, #0x1
               	cmp	w1, #0x4
               	b.lt	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	sub	x0, x29, #0x4e0
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	sub	x0, x29, #0x4c0
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	ldr	q1, [x2]
               	ldr	q0, [x2, #0x10]
               	uzp1	v2.2d, v1.2d, v0.2d
               	uzp2	v1.2d, v1.2d, v0.2d
               	str	q2, [sp, #0x950]
               	str	q1, [sp, #0x960]
               	ldp	x0, x1, [x2, #0x8]
               	ldp	x3, x4, [x2, #0x18]
               	str	x0, [sp, #0x990]
               	str	x1, [sp, #0x998]
               	str	x3, [sp, #0x9a0]
               	str	x4, [sp, #0x9a8]
               	ldr	x0, [x2, #0x18]
               	str	x0, [sp, #0x2ce0]
               	ldr	x0, [x2, #0x18]
               	str	x0, [sp, #0x2ce8]
               	ldr	x0, [x2, #0x20]
               	str	x0, [sp, #0x2cf0]
               	ldr	x0, [x2, #0x20]
               	str	x0, [sp, #0x2cf8]
               	ldr	q0, [sp, #0x2ce0]
               	ldr	q1, [sp, #0x2cf0]
               	str	q0, [sp, #0x14b0]
               	str	q1, [sp, #0x14c0]
               	add	x1, sp, #0x950
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x4d0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x3, x2, #0x28
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x4d0
               	add	x2, x0, x1, lsl #4
               	ldr	x0, [x3, x1, lsl #3]
               	str	x0, [x2, #0x8]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	ldr	q2, [sp, #0x14d0]
               	ldr	q1, [sp, #0x14e0]
               	zip1	v0.2d, v2.2d, v1.2d
               	str	q0, [x5]
               	zip2	v0.2d, v2.2d, v1.2d
               	str	q0, [x5, #0x10]
               	add	x2, x5, #0x20
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x4b0
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xd00
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xd00
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	add	x1, sp, #0x990
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x4f0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x2, x5, #0x40
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x4f0
               	add	x0, x0, x1, lsl #4
               	ldr	x0, [x0]
               	str	x0, [x2, x1, lsl #3]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	add	x0, sp, #0x950
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	add	x0, sp, #0x990
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x7, <page>
               	add	x7, x7, <lo12>
               	ldr	x0, [x1]
               	str	x0, [sp, #0x2d20]
               	ldr	x0, [x1, #0x8]
               	str	x0, [sp, #0x2d30]
               	ldr	x0, [x1, #0x10]
               	str	x0, [sp, #0x2d40]
               	ldr	x0, [x1, #0x18]
               	str	x0, [sp, #0x2d28]
               	ldr	x0, [x1, #0x20]
               	str	x0, [sp, #0x2d38]
               	ldr	x0, [x1, #0x28]
               	str	x0, [sp, #0x2d48]
               	ldr	q0, [sp, #0x2d20]
               	ldr	q1, [sp, #0x2d30]
               	ldr	q2, [sp, #0x2d40]
               	str	q0, [sp, #0x950]
               	str	q1, [sp, #0x960]
               	str	q2, [sp, #0x970]
               	ldp	x0, x2, [x1, #0x8]
               	ldp	x3, x4, [x1, #0x18]
               	ldp	x5, x6, [x1, #0x28]
               	str	x0, [sp, #0x990]
               	str	x2, [sp, #0x998]
               	str	x3, [sp, #0x9a0]
               	str	x4, [sp, #0x9a8]
               	str	x5, [sp, #0x9b0]
               	str	x6, [sp, #0x9b8]
               	ldr	x0, [x1, #0x18]
               	str	x0, [sp, #0x2d50]
               	ldr	x0, [x1, #0x18]
               	str	x0, [sp, #0x2d58]
               	ldr	x0, [x1, #0x20]
               	str	x0, [sp, #0x2d60]
               	ldr	x0, [x1, #0x20]
               	str	x0, [sp, #0x2d68]
               	ldr	x0, [x1, #0x28]
               	str	x0, [sp, #0x2d70]
               	ldr	x0, [x1, #0x28]
               	str	x0, [sp, #0x2d78]
               	ldr	q0, [sp, #0x2d50]
               	ldr	q1, [sp, #0x2d60]
               	ldr	q2, [sp, #0x2d70]
               	str	q0, [sp, #0x1510]
               	str	q1, [sp, #0x1520]
               	str	q2, [sp, #0x1530]
               	add	x2, sp, #0x950
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x540
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x2, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x3, x1, #0x28
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x540
               	add	x2, x0, x1, lsl #4
               	ldr	x0, [x3, x1, lsl #3]
               	str	x0, [x2, #0x8]
               	add	x1, x1, #0x1
               	cmp	w1, #0x3
               	b.lt	<addr>
               	ldr	x0, [sp, #0x1540]
               	ldr	x3, [sp, #0x1548]
               	ldr	x1, [sp, #0x1550]
               	ldr	x4, [sp, #0x1558]
               	ldr	x2, [sp, #0x1560]
               	ldr	x5, [sp, #0x1568]
               	stp	x0, x1, [x7]
               	stp	x2, x3, [x7, #0x10]
               	stp	x4, x5, [x7, #0x20]
               	add	x2, x7, #0x30
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x510
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xd80
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xd80
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x2, #0x20]
               	add	x1, sp, #0x990
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x570
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x2, x7, #0x60
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x570
               	add	x0, x0, x1, lsl #4
               	ldr	x0, [x0]
               	str	x0, [x2, x1, lsl #3]
               	add	x1, x1, #0x1
               	cmp	w1, #0x3
               	b.lt	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	add	x0, sp, #0x950
               	mov	x1, #0x30               // =48
               	bl	<addr>
               	add	x0, sp, #0x990
               	mov	x1, #0x30               // =48
               	bl	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x9, <page>
               	add	x9, x9, <lo12>
               	ldr	q2, [x2]
               	ldr	q0, [x2, #0x10]
               	ldr	q3, [x2, #0x20]
               	ldr	q1, [x2, #0x30]
               	uzp1	v4.2d, v2.2d, v0.2d
               	uzp2	v2.2d, v2.2d, v0.2d
               	uzp1	v0.2d, v3.2d, v1.2d
               	uzp2	v1.2d, v3.2d, v1.2d
               	uzp1	v6.2d, v4.2d, v0.2d
               	uzp1	v5.2d, v2.2d, v1.2d
               	uzp2	v3.2d, v4.2d, v0.2d
               	uzp2	v1.2d, v2.2d, v1.2d
               	str	q6, [sp, #0x950]
               	str	q5, [sp, #0x960]
               	str	q3, [sp, #0x970]
               	str	q1, [sp, #0x980]
               	ldp	x0, x1, [x2, #0x8]
               	ldp	x3, x4, [x2, #0x18]
               	ldp	x5, x6, [x2, #0x28]
               	ldp	x7, x8, [x2, #0x38]
               	str	x0, [sp, #0x990]
               	str	x1, [sp, #0x998]
               	str	x3, [sp, #0x9a0]
               	str	x4, [sp, #0x9a8]
               	str	x5, [sp, #0x9b0]
               	str	x6, [sp, #0x9b8]
               	str	x7, [sp, #0x9c0]
               	str	x8, [sp, #0x9c8]
               	ldr	x0, [x2, #0x18]
               	str	x0, [sp, #0x2db0]
               	ldr	x0, [x2, #0x18]
               	str	x0, [sp, #0x2db8]
               	ldr	x0, [x2, #0x20]
               	str	x0, [sp, #0x2dc0]
               	ldr	x0, [x2, #0x20]
               	str	x0, [sp, #0x2dc8]
               	ldr	x0, [x2, #0x28]
               	str	x0, [sp, #0x2dd0]
               	ldr	x0, [x2, #0x28]
               	str	x0, [sp, #0x2dd8]
               	ldr	x0, [x2, #0x30]
               	str	x0, [sp, #0x2de0]
               	ldr	x0, [x2, #0x30]
               	str	x0, [sp, #0x2de8]
               	ldr	q0, [sp, #0x2db0]
               	ldr	q1, [sp, #0x2dc0]
               	ldr	q2, [sp, #0x2dd0]
               	ldr	q3, [sp, #0x2de0]
               	str	q0, [sp, #0x15a0]
               	str	q1, [sp, #0x15b0]
               	str	q2, [sp, #0x15c0]
               	str	q3, [sp, #0x15d0]
               	add	x1, sp, #0x950
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x5e0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x3, x2, #0x28
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x5e0
               	add	x2, x0, x1, lsl #4
               	ldr	x0, [x3, x1, lsl #3]
               	str	x0, [x2, #0x8]
               	add	x1, x1, #0x1
               	cmp	w1, #0x4
               	b.lt	<addr>
               	ldr	q1, [sp, #0x15e0]
               	ldr	q3, [sp, #0x15f0]
               	ldr	q0, [sp, #0x1600]
               	ldr	q2, [sp, #0x1610]
               	zip1	v4.2d, v1.2d, v0.2d
               	zip2	v5.2d, v1.2d, v0.2d
               	zip1	v1.2d, v3.2d, v2.2d
               	zip2	v2.2d, v3.2d, v2.2d
               	zip1	v0.2d, v4.2d, v1.2d
               	str	q0, [x9]
               	zip2	v0.2d, v4.2d, v1.2d
               	str	q0, [x9, #0x10]
               	zip1	v0.2d, v5.2d, v2.2d
               	str	q0, [x9, #0x20]
               	zip2	v0.2d, v5.2d, v2.2d
               	str	q0, [x9, #0x30]
               	add	x2, x9, #0x40
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x5a0
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xdf0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xdf0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x2, #0x20]
               	ldp	x16, x17, [x0, #0x30]
               	stp	x16, x17, [x2, #0x30]
               	add	x1, sp, #0x990
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x620
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x2, x9, #0x80
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x620
               	add	x0, x0, x1, lsl #4
               	ldr	x0, [x0]
               	str	x0, [x2, x1, lsl #3]
               	add	x1, x1, #0x1
               	cmp	w1, #0x4
               	b.lt	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	add	x0, sp, #0x950
               	mov	x1, #0x40               // =64
               	bl	<addr>
               	add	x0, sp, #0x990
               	mov	x1, #0x40               // =64
               	bl	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	ldp	x0, x1, [x2]
               	str	x0, [sp, #0x47b0]
               	str	x1, [sp, #0x47b8]
               	ldp	x0, x1, [x2, #0x8]
               	str	x0, [sp, #0x47d0]
               	str	x1, [sp, #0x47d8]
               	ldp	x0, x1, [x2, #0x18]
               	str	x0, [sp, #0x3760]
               	str	x1, [sp, #0x3768]
               	sub	x1, x29, #0x4d0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x770
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x3, x2, #0x28
               	mov	x1, #0x0                // =0
               	add	x2, sp, #0x3, lsl #12   // =0x3000
               	add	x2, x2, #0x770
               	ldr	x0, [x3, x1, lsl #3]
               	str	x0, [x2, x1, lsl #3]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	ldr	x0, [sp, #0x3770]
               	ldr	x1, [sp, #0x3778]
               	stp	x0, x1, [x4]
               	add	x2, x4, #0x10
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0x760
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x970
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x970
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	sub	x1, x29, #0x4b0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x780
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x2, x4, #0x20
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x780
               	ldr	x0, [x0, x1, lsl #3]
               	str	x0, [x2, x1, lsl #3]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	sub	x0, x29, #0x4d0
               	mov	x1, #0x10               // =16
               	bl	<addr>
               	sub	x0, x29, #0x4b0
               	mov	x1, #0x10               // =16
               	bl	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	ldp	x0, x3, [x2]
               	ldr	x1, [x2, #0x10]
               	str	x0, [sp, #0x47a8]
               	str	x3, [sp, #0x47b0]
               	str	x1, [sp, #0x47b8]
               	ldp	x0, x1, [x2, #0x8]
               	ldr	x3, [x2, #0x18]
               	str	x0, [sp, #0x47c8]
               	str	x1, [sp, #0x47d0]
               	str	x3, [sp, #0x47d8]
               	ldp	x0, x3, [x2, #0x18]
               	ldr	x1, [x2, #0x28]
               	str	x0, [sp, #0x3da0]
               	str	x3, [sp, #0x3da8]
               	str	x1, [sp, #0x3db0]
               	sub	x1, x29, #0x4d8
               	sub	x0, x29, #0xec8
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	add	x3, x2, #0x28
               	mov	x1, #0x0                // =0
               	sub	x2, x29, #0xec8
               	ldr	x0, [x3, x1, lsl #3]
               	str	x0, [x2, x1, lsl #3]
               	add	x1, x1, #0x1
               	cmp	w1, #0x3
               	b.lt	<addr>
               	ldr	x0, [sp, #0x3db8]
               	ldr	x1, [sp, #0x3dc0]
               	ldr	x2, [sp, #0x3dc8]
               	stp	x0, x1, [x4]
               	str	x2, [x4, #0x10]
               	add	x2, x4, #0x18
               	sub	x1, x29, #0xee0
               	sub	x0, x29, #0xbe0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	sub	x0, x29, #0xbe0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldr	x16, [x0, #0x10]
               	str	x16, [x2, #0x10]
               	sub	x1, x29, #0x4b8
               	sub	x0, x29, #0xeb0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	add	x2, x4, #0x30
               	mov	x1, #0x0                // =0
               	sub	x0, x29, #0xeb0
               	ldr	x0, [x0, x1, lsl #3]
               	str	x0, [x2, x1, lsl #3]
               	add	x1, x1, #0x1
               	cmp	w1, #0x3
               	b.lt	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	sub	x0, x29, #0x4d8
               	mov	x1, #0x18               // =24
               	bl	<addr>
               	sub	x0, x29, #0x4b8
               	mov	x1, #0x18               // =24
               	bl	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	ldp	x0, x4, [x2]
               	ldp	x3, x1, [x2, #0x10]
               	str	x0, [sp, #0x47a0]
               	str	x4, [sp, #0x47a8]
               	str	x3, [sp, #0x47b0]
               	str	x1, [sp, #0x47b8]
               	ldp	x0, x1, [x2, #0x8]
               	ldp	x3, x4, [x2, #0x18]
               	str	x0, [sp, #0x47c0]
               	str	x1, [sp, #0x47c8]
               	str	x3, [sp, #0x47d0]
               	str	x4, [sp, #0x47d8]
               	ldp	x0, x4, [x2, #0x18]
               	ldp	x3, x1, [x2, #0x28]
               	str	x0, [sp, #0x46e0]
               	str	x4, [sp, #0x46e8]
               	str	x3, [sp, #0x46f0]
               	str	x1, [sp, #0x46f8]
               	sub	x1, x29, #0x4e0
               	sub	x0, x29, #0x580
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x3, x2, #0x28
               	mov	x1, #0x0                // =0
               	sub	x2, x29, #0x580
               	ldr	x0, [x3, x1, lsl #3]
               	str	x0, [x2, x1, lsl #3]
               	add	x1, x1, #0x1
               	cmp	w1, #0x4
               	b.lt	<addr>
               	ldr	x0, [sp, #0x4700]
               	ldr	x1, [sp, #0x4708]
               	ldr	x2, [sp, #0x4710]
               	ldr	x3, [sp, #0x4718]
               	stp	x0, x1, [x5]
               	stp	x2, x3, [x5, #0x10]
               	add	x2, x5, #0x20
               	sub	x1, x29, #0x5a0
               	sub	x0, x29, #0x80
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	sub	x0, x29, #0x80
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	sub	x1, x29, #0x4c0
               	sub	x0, x29, #0x560
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x2, x5, #0x40
               	mov	x1, #0x0                // =0
               	sub	x0, x29, #0x560
               	ldr	x0, [x0, x1, lsl #3]
               	str	x0, [x2, x1, lsl #3]
               	add	x1, x1, #0x1
               	cmp	w1, #0x4
               	b.lt	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	sub	x0, x29, #0x4e0
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	sub	x0, x29, #0x4c0
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	ldr	q1, [x2]
               	ldr	q0, [x2, #0x10]
               	uzp1	v2.2d, v1.2d, v0.2d
               	uzp2	v1.2d, v1.2d, v0.2d
               	str	q2, [sp, #0x950]
               	str	q1, [sp, #0x960]
               	ldp	x0, x1, [x2, #0x8]
               	ldp	x3, x4, [x2, #0x18]
               	str	x0, [sp, #0x990]
               	str	x1, [sp, #0x998]
               	str	x3, [sp, #0x9a0]
               	str	x4, [sp, #0x9a8]
               	ldr	x0, [x2, #0x18]
               	str	x0, [sp, #0x2e30]
               	ldr	x0, [x2, #0x18]
               	str	x0, [sp, #0x2e38]
               	ldr	x0, [x2, #0x20]
               	str	x0, [sp, #0x2e40]
               	ldr	x0, [x2, #0x20]
               	str	x0, [sp, #0x2e48]
               	ldr	q0, [sp, #0x2e30]
               	ldr	q1, [sp, #0x2e40]
               	str	q0, [sp, #0x1660]
               	str	q1, [sp, #0x1670]
               	add	x1, sp, #0x950
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x680
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x3, x2, #0x28
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x680
               	add	x2, x0, x1, lsl #4
               	ldr	x0, [x3, x1, lsl #3]
               	str	x0, [x2, #0x8]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	ldr	q2, [sp, #0x1680]
               	ldr	q1, [sp, #0x1690]
               	zip1	v0.2d, v2.2d, v1.2d
               	str	q0, [x5]
               	zip2	v0.2d, v2.2d, v1.2d
               	str	q0, [x5, #0x10]
               	add	x2, x5, #0x20
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x660
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xe50
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xe50
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	add	x1, sp, #0x990
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x6a0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x2, x5, #0x40
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x6a0
               	add	x0, x0, x1, lsl #4
               	ldr	x0, [x0]
               	str	x0, [x2, x1, lsl #3]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	add	x0, sp, #0x950
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	add	x0, sp, #0x990
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x7, <page>
               	add	x7, x7, <lo12>
               	ldr	x0, [x1]
               	str	x0, [sp, #0x2e70]
               	ldr	x0, [x1, #0x8]
               	str	x0, [sp, #0x2e80]
               	ldr	x0, [x1, #0x10]
               	str	x0, [sp, #0x2e90]
               	ldr	x0, [x1, #0x18]
               	str	x0, [sp, #0x2e78]
               	ldr	x0, [x1, #0x20]
               	str	x0, [sp, #0x2e88]
               	ldr	x0, [x1, #0x28]
               	str	x0, [sp, #0x2e98]
               	ldr	q0, [sp, #0x2e70]
               	ldr	q1, [sp, #0x2e80]
               	ldr	q2, [sp, #0x2e90]
               	str	q0, [sp, #0x950]
               	str	q1, [sp, #0x960]
               	str	q2, [sp, #0x970]
               	ldp	x0, x2, [x1, #0x8]
               	ldp	x3, x4, [x1, #0x18]
               	ldp	x5, x6, [x1, #0x28]
               	str	x0, [sp, #0x990]
               	str	x2, [sp, #0x998]
               	str	x3, [sp, #0x9a0]
               	str	x4, [sp, #0x9a8]
               	str	x5, [sp, #0x9b0]
               	str	x6, [sp, #0x9b8]
               	ldr	x0, [x1, #0x18]
               	str	x0, [sp, #0x2ea0]
               	ldr	x0, [x1, #0x18]
               	str	x0, [sp, #0x2ea8]
               	ldr	x0, [x1, #0x20]
               	str	x0, [sp, #0x2eb0]
               	ldr	x0, [x1, #0x20]
               	str	x0, [sp, #0x2eb8]
               	ldr	x0, [x1, #0x28]
               	str	x0, [sp, #0x2ec0]
               	ldr	x0, [x1, #0x28]
               	str	x0, [sp, #0x2ec8]
               	ldr	q0, [sp, #0x2ea0]
               	ldr	q1, [sp, #0x2eb0]
               	ldr	q2, [sp, #0x2ec0]
               	str	q0, [sp, #0x16c0]
               	str	q1, [sp, #0x16d0]
               	str	q2, [sp, #0x16e0]
               	add	x2, sp, #0x950
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x6f0
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x2, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x3, x1, #0x28
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x6f0
               	add	x2, x0, x1, lsl #4
               	ldr	x0, [x3, x1, lsl #3]
               	str	x0, [x2, #0x8]
               	add	x1, x1, #0x1
               	cmp	w1, #0x3
               	b.lt	<addr>
               	ldr	x0, [sp, #0x16f0]
               	ldr	x3, [sp, #0x16f8]
               	ldr	x1, [sp, #0x1700]
               	ldr	x4, [sp, #0x1708]
               	ldr	x2, [sp, #0x1710]
               	ldr	x5, [sp, #0x1718]
               	stp	x0, x1, [x7]
               	stp	x2, x3, [x7, #0x10]
               	stp	x4, x5, [x7, #0x20]
               	add	x2, x7, #0x30
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x6c0
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xed0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xed0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x2, #0x20]
               	add	x1, sp, #0x990
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x720
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x2, x7, #0x60
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x720
               	add	x0, x0, x1, lsl #4
               	ldr	x0, [x0]
               	str	x0, [x2, x1, lsl #3]
               	add	x1, x1, #0x1
               	cmp	w1, #0x3
               	b.lt	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	add	x0, sp, #0x950
               	mov	x1, #0x30               // =48
               	bl	<addr>
               	add	x0, sp, #0x990
               	mov	x1, #0x30               // =48
               	bl	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x9, <page>
               	add	x9, x9, <lo12>
               	ldr	q2, [x2]
               	ldr	q0, [x2, #0x10]
               	ldr	q3, [x2, #0x20]
               	ldr	q1, [x2, #0x30]
               	uzp1	v4.2d, v2.2d, v0.2d
               	uzp2	v2.2d, v2.2d, v0.2d
               	uzp1	v0.2d, v3.2d, v1.2d
               	uzp2	v1.2d, v3.2d, v1.2d
               	uzp1	v6.2d, v4.2d, v0.2d
               	uzp1	v5.2d, v2.2d, v1.2d
               	uzp2	v3.2d, v4.2d, v0.2d
               	uzp2	v1.2d, v2.2d, v1.2d
               	str	q6, [sp, #0x950]
               	str	q5, [sp, #0x960]
               	str	q3, [sp, #0x970]
               	str	q1, [sp, #0x980]
               	ldp	x0, x1, [x2, #0x8]
               	ldp	x3, x4, [x2, #0x18]
               	ldp	x5, x6, [x2, #0x28]
               	ldp	x7, x8, [x2, #0x38]
               	str	x0, [sp, #0x990]
               	str	x1, [sp, #0x998]
               	str	x3, [sp, #0x9a0]
               	str	x4, [sp, #0x9a8]
               	str	x5, [sp, #0x9b0]
               	str	x6, [sp, #0x9b8]
               	str	x7, [sp, #0x9c0]
               	str	x8, [sp, #0x9c8]
               	ldr	x0, [x2, #0x18]
               	str	x0, [sp, #0x2f00]
               	ldr	x0, [x2, #0x18]
               	str	x0, [sp, #0x2f08]
               	ldr	x0, [x2, #0x20]
               	str	x0, [sp, #0x2f10]
               	ldr	x0, [x2, #0x20]
               	str	x0, [sp, #0x2f18]
               	ldr	x0, [x2, #0x28]
               	str	x0, [sp, #0x2f20]
               	ldr	x0, [x2, #0x28]
               	str	x0, [sp, #0x2f28]
               	ldr	x0, [x2, #0x30]
               	str	x0, [sp, #0x2f30]
               	ldr	x0, [x2, #0x30]
               	str	x0, [sp, #0x2f38]
               	ldr	q0, [sp, #0x2f00]
               	ldr	q1, [sp, #0x2f10]
               	ldr	q2, [sp, #0x2f20]
               	ldr	q3, [sp, #0x2f30]
               	str	q0, [sp, #0x1750]
               	str	q1, [sp, #0x1760]
               	str	q2, [sp, #0x1770]
               	str	q3, [sp, #0x1780]
               	add	x1, sp, #0x950
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x790
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x3, x2, #0x28
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x790
               	add	x2, x0, x1, lsl #4
               	ldr	x0, [x3, x1, lsl #3]
               	str	x0, [x2, #0x8]
               	add	x1, x1, #0x1
               	cmp	w1, #0x4
               	b.lt	<addr>
               	ldr	q1, [sp, #0x1790]
               	ldr	q3, [sp, #0x17a0]
               	ldr	q0, [sp, #0x17b0]
               	ldr	q2, [sp, #0x17c0]
               	zip1	v4.2d, v1.2d, v0.2d
               	zip2	v5.2d, v1.2d, v0.2d
               	zip1	v1.2d, v3.2d, v2.2d
               	zip2	v2.2d, v3.2d, v2.2d
               	zip1	v0.2d, v4.2d, v1.2d
               	str	q0, [x9]
               	zip2	v0.2d, v4.2d, v1.2d
               	str	q0, [x9, #0x10]
               	zip1	v0.2d, v5.2d, v2.2d
               	str	q0, [x9, #0x20]
               	zip2	v0.2d, v5.2d, v2.2d
               	str	q0, [x9, #0x30]
               	add	x2, x9, #0x40
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x750
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xf40
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xf40
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x2, #0x20]
               	ldp	x16, x17, [x0, #0x30]
               	stp	x16, x17, [x2, #0x30]
               	add	x1, sp, #0x990
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x7d0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x2, x9, #0x80
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x7d0
               	add	x0, x0, x1, lsl #4
               	ldr	x0, [x0]
               	str	x0, [x2, x1, lsl #3]
               	add	x1, x1, #0x1
               	cmp	w1, #0x4
               	b.lt	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	add	x0, sp, #0x950
               	mov	x1, #0x40               // =64
               	bl	<addr>
               	add	x0, sp, #0x990
               	mov	x1, #0x40               // =64
               	bl	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	ldp	x0, x1, [x2]
               	str	x0, [sp, #0x47b0]
               	str	x1, [sp, #0x47b8]
               	ldp	x0, x1, [x2, #0x8]
               	str	x0, [sp, #0x47d0]
               	str	x1, [sp, #0x47d8]
               	ldp	x0, x1, [x2, #0x18]
               	str	x0, [sp, #0x3790]
               	str	x1, [sp, #0x3798]
               	sub	x1, x29, #0x4d0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x7a0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x3, x2, #0x28
               	mov	x1, #0x0                // =0
               	add	x2, sp, #0x3, lsl #12   // =0x3000
               	add	x2, x2, #0x7a0
               	ldr	x0, [x3, x1, lsl #3]
               	str	x0, [x2, x1, lsl #3]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	ldr	x0, [sp, #0x37a0]
               	ldr	x1, [sp, #0x37a8]
               	stp	x0, x1, [x4]
               	add	x2, x4, #0x10
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0x790
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x980
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x980
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	sub	x1, x29, #0x4b0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x7b0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x2, x4, #0x20
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x7b0
               	ldr	x0, [x0, x1, lsl #3]
               	str	x0, [x2, x1, lsl #3]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	sub	x0, x29, #0x4d0
               	mov	x1, #0x10               // =16
               	bl	<addr>
               	sub	x0, x29, #0x4b0
               	mov	x1, #0x10               // =16
               	bl	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	ldp	x0, x3, [x2]
               	ldr	x1, [x2, #0x10]
               	str	x0, [sp, #0x47a8]
               	str	x3, [sp, #0x47b0]
               	str	x1, [sp, #0x47b8]
               	ldp	x0, x1, [x2, #0x8]
               	ldr	x3, [x2, #0x18]
               	str	x0, [sp, #0x47c8]
               	str	x1, [sp, #0x47d0]
               	str	x3, [sp, #0x47d8]
               	ldp	x0, x3, [x2, #0x18]
               	ldr	x1, [x2, #0x28]
               	str	x0, [sp, #0x3de8]
               	str	x3, [sp, #0x3df0]
               	str	x1, [sp, #0x3df8]
               	sub	x1, x29, #0x4d8
               	sub	x0, x29, #0xe80
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	add	x3, x2, #0x28
               	mov	x1, #0x0                // =0
               	sub	x2, x29, #0xe80
               	ldr	x0, [x3, x1, lsl #3]
               	str	x0, [x2, x1, lsl #3]
               	add	x1, x1, #0x1
               	cmp	w1, #0x3
               	b.lt	<addr>
               	ldr	x0, [sp, #0x3e00]
               	ldr	x1, [sp, #0x3e08]
               	ldr	x2, [sp, #0x3e10]
               	stp	x0, x1, [x4]
               	str	x2, [x4, #0x10]
               	add	x2, x4, #0x18
               	sub	x1, x29, #0xe98
               	sub	x0, x29, #0xbc8
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	sub	x0, x29, #0xbc8
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldr	x16, [x0, #0x10]
               	str	x16, [x2, #0x10]
               	sub	x1, x29, #0x4b8
               	sub	x0, x29, #0xe68
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	add	x2, x4, #0x30
               	mov	x1, #0x0                // =0
               	sub	x0, x29, #0xe68
               	ldr	x0, [x0, x1, lsl #3]
               	str	x0, [x2, x1, lsl #3]
               	add	x1, x1, #0x1
               	cmp	w1, #0x3
               	b.lt	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	sub	x0, x29, #0x4d8
               	mov	x1, #0x18               // =24
               	bl	<addr>
               	sub	x0, x29, #0x4b8
               	mov	x1, #0x18               // =24
               	bl	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	ldp	x0, x4, [x2]
               	ldp	x3, x1, [x2, #0x10]
               	str	x0, [sp, #0x47a0]
               	str	x4, [sp, #0x47a8]
               	str	x3, [sp, #0x47b0]
               	str	x1, [sp, #0x47b8]
               	ldp	x0, x1, [x2, #0x8]
               	ldp	x3, x4, [x2, #0x18]
               	str	x0, [sp, #0x47c0]
               	str	x1, [sp, #0x47c8]
               	str	x3, [sp, #0x47d0]
               	str	x4, [sp, #0x47d8]
               	ldp	x0, x4, [x2, #0x18]
               	ldp	x3, x1, [x2, #0x28]
               	str	x0, [sp, #0x4740]
               	str	x4, [sp, #0x4748]
               	str	x3, [sp, #0x4750]
               	str	x1, [sp, #0x4758]
               	sub	x1, x29, #0x4e0
               	sub	x0, x29, #0x520
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x3, x2, #0x28
               	mov	x1, #0x0                // =0
               	sub	x2, x29, #0x520
               	ldr	x0, [x3, x1, lsl #3]
               	str	x0, [x2, x1, lsl #3]
               	add	x1, x1, #0x1
               	cmp	w1, #0x4
               	b.lt	<addr>
               	ldr	x0, [sp, #0x4760]
               	ldr	x1, [sp, #0x4768]
               	ldr	x2, [sp, #0x4770]
               	ldr	x3, [sp, #0x4778]
               	stp	x0, x1, [x5]
               	stp	x2, x3, [x5, #0x10]
               	add	x2, x5, #0x20
               	sub	x1, x29, #0x540
               	sub	x0, x29, #0x60
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	sub	x0, x29, #0x60
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	sub	x1, x29, #0x4c0
               	sub	x0, x29, #0x500
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x2, x5, #0x40
               	mov	x1, #0x0                // =0
               	sub	x0, x29, #0x500
               	ldr	x0, [x0, x1, lsl #3]
               	str	x0, [x2, x1, lsl #3]
               	add	x1, x1, #0x1
               	cmp	w1, #0x4
               	b.lt	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	sub	x0, x29, #0x4e0
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	sub	x0, x29, #0x4c0
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	ldr	q1, [x2]
               	ldr	q0, [x2, #0x10]
               	uzp1	v2.2d, v1.2d, v0.2d
               	uzp2	v1.2d, v1.2d, v0.2d
               	str	q2, [sp, #0x950]
               	str	q1, [sp, #0x960]
               	ldp	x0, x1, [x2, #0x8]
               	ldp	x3, x4, [x2, #0x18]
               	str	x0, [sp, #0x990]
               	str	x1, [sp, #0x998]
               	str	x3, [sp, #0x9a0]
               	str	x4, [sp, #0x9a8]
               	ldr	x0, [x2, #0x18]
               	str	x0, [sp, #0x2f80]
               	ldr	x0, [x2, #0x18]
               	str	x0, [sp, #0x2f88]
               	ldr	x0, [x2, #0x20]
               	str	x0, [sp, #0x2f90]
               	ldr	x0, [x2, #0x20]
               	str	x0, [sp, #0x2f98]
               	ldr	q0, [sp, #0x2f80]
               	ldr	q1, [sp, #0x2f90]
               	str	q0, [sp, #0x1810]
               	str	q1, [sp, #0x1820]
               	add	x1, sp, #0x950
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x830
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x3, x2, #0x28
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x830
               	add	x2, x0, x1, lsl #4
               	ldr	x0, [x3, x1, lsl #3]
               	str	x0, [x2, #0x8]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	ldr	q2, [sp, #0x1830]
               	ldr	q1, [sp, #0x1840]
               	zip1	v0.2d, v2.2d, v1.2d
               	str	q0, [x5]
               	zip2	v0.2d, v2.2d, v1.2d
               	str	q0, [x5, #0x10]
               	add	x2, x5, #0x20
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x810
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xfa0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xfa0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	add	x1, sp, #0x990
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x850
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x2, x5, #0x40
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x850
               	add	x0, x0, x1, lsl #4
               	ldr	x0, [x0]
               	str	x0, [x2, x1, lsl #3]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	add	x0, sp, #0x950
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	add	x0, sp, #0x990
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x7, <page>
               	add	x7, x7, <lo12>
               	ldr	x0, [x1]
               	str	x0, [sp, #0x2fc0]
               	ldr	x0, [x1, #0x8]
               	str	x0, [sp, #0x2fd0]
               	ldr	x0, [x1, #0x10]
               	str	x0, [sp, #0x2fe0]
               	ldr	x0, [x1, #0x18]
               	str	x0, [sp, #0x2fc8]
               	ldr	x0, [x1, #0x20]
               	str	x0, [sp, #0x2fd8]
               	ldr	x0, [x1, #0x28]
               	str	x0, [sp, #0x2fe8]
               	ldr	q0, [sp, #0x2fc0]
               	ldr	q1, [sp, #0x2fd0]
               	ldr	q2, [sp, #0x2fe0]
               	str	q0, [sp, #0x950]
               	str	q1, [sp, #0x960]
               	str	q2, [sp, #0x970]
               	ldp	x0, x2, [x1, #0x8]
               	ldp	x3, x4, [x1, #0x18]
               	ldp	x5, x6, [x1, #0x28]
               	str	x0, [sp, #0x990]
               	str	x2, [sp, #0x998]
               	str	x3, [sp, #0x9a0]
               	str	x4, [sp, #0x9a8]
               	str	x5, [sp, #0x9b0]
               	str	x6, [sp, #0x9b8]
               	ldr	x0, [x1, #0x18]
               	str	x0, [sp, #0x2ff0]
               	ldr	x0, [x1, #0x18]
               	str	x0, [sp, #0x2ff8]
               	ldr	x0, [x1, #0x20]
               	str	x0, [sp, #0x3000]
               	ldr	x0, [x1, #0x20]
               	str	x0, [sp, #0x3008]
               	ldr	x0, [x1, #0x28]
               	str	x0, [sp, #0x3010]
               	ldr	x0, [x1, #0x28]
               	str	x0, [sp, #0x3018]
               	ldr	q0, [sp, #0x2ff0]
               	ldr	q1, [sp, #0x3000]
               	ldr	q2, [sp, #0x3010]
               	str	q0, [sp, #0x1870]
               	str	q1, [sp, #0x1880]
               	str	q2, [sp, #0x1890]
               	add	x2, sp, #0x950
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x8a0
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x2, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x3, x1, #0x28
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x8a0
               	add	x2, x0, x1, lsl #4
               	ldr	x0, [x3, x1, lsl #3]
               	str	x0, [x2, #0x8]
               	add	x1, x1, #0x1
               	cmp	w1, #0x3
               	b.lt	<addr>
               	ldr	x0, [sp, #0x18a0]
               	ldr	x3, [sp, #0x18a8]
               	ldr	x1, [sp, #0x18b0]
               	ldr	x4, [sp, #0x18b8]
               	ldr	x2, [sp, #0x18c0]
               	ldr	x5, [sp, #0x18c8]
               	stp	x0, x1, [x7]
               	stp	x2, x3, [x7, #0x10]
               	stp	x4, x5, [x7, #0x20]
               	add	x2, x7, #0x30
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x870
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x20
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x20
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x2, #0x20]
               	add	x1, sp, #0x990
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x8d0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x2, x7, #0x60
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x8d0
               	add	x0, x0, x1, lsl #4
               	ldr	x0, [x0]
               	str	x0, [x2, x1, lsl #3]
               	add	x1, x1, #0x1
               	cmp	w1, #0x3
               	b.lt	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	add	x0, sp, #0x950
               	mov	x1, #0x30               // =48
               	bl	<addr>
               	add	x0, sp, #0x990
               	mov	x1, #0x30               // =48
               	bl	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x9, <page>
               	add	x9, x9, <lo12>
               	ldr	q2, [x2]
               	ldr	q0, [x2, #0x10]
               	ldr	q3, [x2, #0x20]
               	ldr	q1, [x2, #0x30]
               	uzp1	v4.2d, v2.2d, v0.2d
               	uzp2	v2.2d, v2.2d, v0.2d
               	uzp1	v0.2d, v3.2d, v1.2d
               	uzp2	v1.2d, v3.2d, v1.2d
               	uzp1	v6.2d, v4.2d, v0.2d
               	uzp1	v5.2d, v2.2d, v1.2d
               	uzp2	v3.2d, v4.2d, v0.2d
               	uzp2	v1.2d, v2.2d, v1.2d
               	str	q6, [sp, #0x950]
               	str	q5, [sp, #0x960]
               	str	q3, [sp, #0x970]
               	str	q1, [sp, #0x980]
               	ldp	x0, x1, [x2, #0x8]
               	ldp	x3, x4, [x2, #0x18]
               	ldp	x5, x6, [x2, #0x28]
               	ldp	x7, x8, [x2, #0x38]
               	str	x0, [sp, #0x990]
               	str	x1, [sp, #0x998]
               	str	x3, [sp, #0x9a0]
               	str	x4, [sp, #0x9a8]
               	str	x5, [sp, #0x9b0]
               	str	x6, [sp, #0x9b8]
               	str	x7, [sp, #0x9c0]
               	str	x8, [sp, #0x9c8]
               	ldr	x0, [x2, #0x18]
               	str	x0, [sp, #0x3050]
               	ldr	x0, [x2, #0x18]
               	str	x0, [sp, #0x3058]
               	ldr	x0, [x2, #0x20]
               	str	x0, [sp, #0x3060]
               	ldr	x0, [x2, #0x20]
               	str	x0, [sp, #0x3068]
               	ldr	x0, [x2, #0x28]
               	str	x0, [sp, #0x3070]
               	ldr	x0, [x2, #0x28]
               	str	x0, [sp, #0x3078]
               	ldr	x0, [x2, #0x30]
               	str	x0, [sp, #0x3080]
               	ldr	x0, [x2, #0x30]
               	str	x0, [sp, #0x3088]
               	ldr	q0, [sp, #0x3050]
               	ldr	q1, [sp, #0x3060]
               	ldr	q2, [sp, #0x3070]
               	ldr	q3, [sp, #0x3080]
               	str	q0, [sp, #0x1900]
               	str	q1, [sp, #0x1910]
               	str	q2, [sp, #0x1920]
               	str	q3, [sp, #0x1930]
               	add	x1, sp, #0x950
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x940
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x3, x2, #0x28
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x940
               	add	x2, x0, x1, lsl #4
               	ldr	x0, [x3, x1, lsl #3]
               	str	x0, [x2, #0x8]
               	add	x1, x1, #0x1
               	cmp	w1, #0x4
               	b.lt	<addr>
               	ldr	q1, [sp, #0x1940]
               	ldr	q3, [sp, #0x1950]
               	ldr	q0, [sp, #0x1960]
               	ldr	q2, [sp, #0x1970]
               	zip1	v4.2d, v1.2d, v0.2d
               	zip2	v5.2d, v1.2d, v0.2d
               	zip1	v1.2d, v3.2d, v2.2d
               	zip2	v2.2d, v3.2d, v2.2d
               	zip1	v0.2d, v4.2d, v1.2d
               	str	q0, [x9]
               	zip2	v0.2d, v4.2d, v1.2d
               	str	q0, [x9, #0x10]
               	zip1	v0.2d, v5.2d, v2.2d
               	str	q0, [x9, #0x20]
               	zip2	v0.2d, v5.2d, v2.2d
               	str	q0, [x9, #0x30]
               	add	x2, x9, #0x40
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x900
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x90
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x90
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x2, #0x20]
               	ldp	x16, x17, [x0, #0x30]
               	stp	x16, x17, [x2, #0x30]
               	add	x1, sp, #0x990
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x980
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x2, x9, #0x80
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x980
               	add	x0, x0, x1, lsl #4
               	ldr	x0, [x0]
               	str	x0, [x2, x1, lsl #3]
               	add	x1, x1, #0x1
               	cmp	w1, #0x4
               	b.lt	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	add	x0, sp, #0x950
               	mov	x1, #0x40               // =64
               	bl	<addr>
               	add	x0, sp, #0x990
               	mov	x1, #0x40               // =64
               	bl	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	ldp	d0, d1, [x2]
               	str	d0, [sp, #0x47b0]
               	str	d1, [sp, #0x47b8]
               	ldp	x0, x1, [x2, #0x8]
               	str	x0, [sp, #0x47d0]
               	str	x1, [sp, #0x47d8]
               	ldp	d0, d1, [x2, #0x18]
               	str	d0, [sp, #0x37c0]
               	str	d1, [sp, #0x37c8]
               	sub	x1, x29, #0x4d0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x7e0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x2, x2, #0x28
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x7e0
               	ldr	d0, [x2, x1, lsl #3]
               	str	d0, [x0, x1, lsl #3]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0x7e0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x7d0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0x7d0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x990
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	d0, [sp, #0x37d0]
               	str	d0, [x3]
               	ldr	d0, [sp, #0x3998]
               	str	d0, [x3, #0x8]
               	add	x2, x3, #0x10
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0x7c0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x9a0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x9a0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	sub	x1, x29, #0x4b0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x7f0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x2, x3, #0x20
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x7f0
               	ldr	d0, [x0, x1, lsl #3]
               	str	d0, [x2, x1, lsl #3]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	sub	x0, x29, #0x4d0
               	mov	x1, #0x10               // =16
               	bl	<addr>
               	sub	x0, x29, #0x4b0
               	mov	x1, #0x10               // =16
               	bl	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	ldp	d0, d2, [x2]
               	ldr	d1, [x2, #0x10]
               	str	d0, [sp, #0x47a8]
               	str	d2, [sp, #0x47b0]
               	str	d1, [sp, #0x47b8]
               	ldp	x0, x1, [x2, #0x8]
               	ldr	x3, [x2, #0x18]
               	str	x0, [sp, #0x47c8]
               	str	x1, [sp, #0x47d0]
               	str	x3, [sp, #0x47d8]
               	ldp	d0, d2, [x2, #0x18]
               	ldr	d1, [x2, #0x28]
               	str	d0, [sp, #0x3e30]
               	str	d2, [sp, #0x3e38]
               	str	d1, [sp, #0x3e40]
               	sub	x1, x29, #0x4d8
               	sub	x0, x29, #0xe20
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	add	x2, x2, #0x28
               	mov	x1, #0x0                // =0
               	sub	x0, x29, #0xe20
               	ldr	d0, [x2, x1, lsl #3]
               	str	d0, [x0, x1, lsl #3]
               	add	x1, x1, #0x1
               	cmp	w1, #0x3
               	b.lt	<addr>
               	sub	x1, x29, #0xe20
               	sub	x0, x29, #0xe38
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	sub	x1, x29, #0xe38
               	sub	x0, x29, #0xbb0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	ldr	d0, [sp, #0x3e48]
               	str	d0, [x4]
               	ldr	d0, [sp, #0x40d8]
               	str	d0, [x4, #0x8]
               	ldr	d0, [sp, #0x40e0]
               	str	d0, [x4, #0x10]
               	add	x2, x4, #0x18
               	sub	x1, x29, #0xe50
               	sub	x0, x29, #0xb98
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	sub	x0, x29, #0xb98
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldr	x16, [x0, #0x10]
               	str	x16, [x2, #0x10]
               	sub	x1, x29, #0x4b8
               	sub	x0, x29, #0xe08
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	add	x2, x4, #0x30
               	mov	x1, #0x0                // =0
               	sub	x0, x29, #0xe08
               	ldr	d0, [x0, x1, lsl #3]
               	str	d0, [x2, x1, lsl #3]
               	add	x1, x1, #0x1
               	cmp	w1, #0x3
               	b.lt	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	sub	x0, x29, #0x4d8
               	mov	x1, #0x18               // =24
               	bl	<addr>
               	sub	x0, x29, #0x4b8
               	mov	x1, #0x18               // =24
               	bl	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	ldp	d0, d3, [x2]
               	ldp	d2, d1, [x2, #0x10]
               	str	d0, [sp, #0x47a0]
               	str	d3, [sp, #0x47a8]
               	str	d2, [sp, #0x47b0]
               	str	d1, [sp, #0x47b8]
               	ldp	x0, x1, [x2, #0x8]
               	ldp	x3, x4, [x2, #0x18]
               	str	x0, [sp, #0x47c0]
               	str	x1, [sp, #0x47c8]
               	str	x3, [sp, #0x47d0]
               	str	x4, [sp, #0x47d8]
               	ldp	d0, d3, [x2, #0x18]
               	ldp	d2, d1, [x2, #0x28]
               	str	d0, [sp, #0x47e0]
               	str	d3, [sp, #0x47e8]
               	str	d2, [sp, #0x47f0]
               	str	d1, [sp, #0x47f8]
               	sub	x1, x29, #0x4e0
               	sub	x0, x29, #0x460
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x2, x2, #0x28
               	mov	x1, #0x0                // =0
               	sub	x0, x29, #0x460
               	ldr	d0, [x2, x1, lsl #3]
               	str	d0, [x0, x1, lsl #3]
               	add	x1, x1, #0x1
               	cmp	w1, #0x4
               	b.lt	<addr>
               	sub	x1, x29, #0x460
               	sub	x0, x29, #0x480
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	sub	x1, x29, #0x480
               	sub	x0, x29, #0x40
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldr	d0, [sp, #0x4800]
               	str	d0, [x5]
               	ldr	d0, [sp, #0x4c48]
               	str	d0, [x5, #0x8]
               	ldr	d0, [sp, #0x4c50]
               	str	d0, [x5, #0x10]
               	ldr	d0, [sp, #0x4c58]
               	str	d0, [x5, #0x18]
               	add	x2, x5, #0x20
               	sub	x1, x29, #0x4a0
               	sub	x0, x29, #0x20
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	sub	x0, x29, #0x20
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	sub	x1, x29, #0x4c0
               	sub	x0, x29, #0x440
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x2, x5, #0x40
               	mov	x1, #0x0                // =0
               	sub	x0, x29, #0x440
               	ldr	d0, [x0, x1, lsl #3]
               	str	d0, [x2, x1, lsl #3]
               	add	x1, x1, #0x1
               	cmp	w1, #0x4
               	b.lt	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	sub	x0, x29, #0x4e0
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	sub	x0, x29, #0x4c0
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	ldr	q1, [x2]
               	ldr	q0, [x2, #0x10]
               	uzp1	v2.2d, v1.2d, v0.2d
               	uzp2	v1.2d, v1.2d, v0.2d
               	str	q2, [sp, #0x950]
               	str	q1, [sp, #0x960]
               	ldp	x0, x1, [x2, #0x8]
               	ldp	x3, x4, [x2, #0x18]
               	str	x0, [sp, #0x990]
               	str	x1, [sp, #0x998]
               	str	x3, [sp, #0x9a0]
               	str	x4, [sp, #0x9a8]
               	ldr	d4, [x2, #0x18]
               	str	d4, [sp, #0x30d0]
               	ldr	d3, [x2, #0x18]
               	str	d3, [sp, #0x30d8]
               	ldr	d2, [x2, #0x20]
               	str	d2, [sp, #0x30e0]
               	ldr	d0, [x2, #0x20]
               	str	d0, [sp, #0x30e8]
               	zip1	v1.2d, v4.2d, v3.2d
               	mov	v2.d[1], v0.d[0]
               	str	q1, [sp, #0x19c0]
               	str	q2, [sp, #0x19d0]
               	add	x1, sp, #0x950
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x9e0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x2, x2, #0x28
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x9e0
               	add	x0, x0, x1, lsl #4
               	ldr	d0, [x2, x1, lsl #3]
               	str	d0, [x0, #0x8]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	ldr	q2, [sp, #0x19e0]
               	ldr	q1, [sp, #0x19f0]
               	zip1	v0.2d, v2.2d, v1.2d
               	str	q0, [x5]
               	zip2	v0.2d, v2.2d, v1.2d
               	str	q0, [x5, #0x10]
               	add	x2, x5, #0x20
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x9c0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0xf0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0xf0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	add	x1, sp, #0x990
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xa00
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x2, x5, #0x40
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xa00
               	add	x0, x0, x1, lsl #4
               	ldr	d0, [x0]
               	str	d0, [x2, x1, lsl #3]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	add	x0, sp, #0x950
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	add	x0, sp, #0x990
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x7, <page>
               	add	x7, x7, <lo12>
               	ldr	d0, [x1]
               	str	d0, [sp, #0x3110]
               	ldr	d4, [x1, #0x8]
               	str	d4, [sp, #0x3120]
               	ldr	d3, [x1, #0x10]
               	str	d3, [sp, #0x3130]
               	ldr	d0, [x1, #0x18]
               	str	d0, [sp, #0x3118]
               	ldr	d2, [x1, #0x20]
               	str	d2, [sp, #0x3128]
               	ldr	d0, [x1, #0x28]
               	str	d0, [sp, #0x3138]
               	ldr	q1, [sp, #0x3110]
               	zip1	v2.2d, v4.2d, v2.2d
               	mov	v3.d[1], v0.d[0]
               	str	q1, [sp, #0x950]
               	str	q2, [sp, #0x960]
               	str	q3, [sp, #0x970]
               	ldp	x0, x2, [x1, #0x8]
               	ldp	x3, x4, [x1, #0x18]
               	ldp	x5, x6, [x1, #0x28]
               	str	x0, [sp, #0x990]
               	str	x2, [sp, #0x998]
               	str	x3, [sp, #0x9a0]
               	str	x4, [sp, #0x9a8]
               	str	x5, [sp, #0x9b0]
               	str	x6, [sp, #0x9b8]
               	ldr	d0, [x1, #0x18]
               	str	d0, [sp, #0x3140]
               	ldr	d0, [x1, #0x18]
               	str	d0, [sp, #0x3148]
               	ldr	d4, [x1, #0x20]
               	str	d4, [sp, #0x3150]
               	ldr	d3, [x1, #0x20]
               	str	d3, [sp, #0x3158]
               	ldr	d2, [x1, #0x28]
               	str	d2, [sp, #0x3160]
               	ldr	d0, [x1, #0x28]
               	str	d0, [sp, #0x3168]
               	ldr	q1, [sp, #0x3140]
               	zip1	v3.2d, v4.2d, v3.2d
               	mov	v2.d[1], v0.d[0]
               	str	q1, [sp, #0x1a20]
               	str	q3, [sp, #0x1a30]
               	str	q2, [sp, #0x1a40]
               	add	x2, sp, #0x950
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xa50
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x2, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x2, x1, #0x28
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xa50
               	add	x0, x0, x1, lsl #4
               	ldr	d0, [x2, x1, lsl #3]
               	str	d0, [x0, #0x8]
               	add	x1, x1, #0x1
               	cmp	w1, #0x3
               	b.lt	<addr>
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0xa50
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xa80
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0xa80
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x170
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldr	d0, [sp, #0x1a80]
               	str	d0, [x7]
               	ldr	d0, [sp, #0x3180]
               	str	d0, [x7, #0x8]
               	ldr	d0, [sp, #0x3190]
               	str	d0, [x7, #0x10]
               	ldr	d0, [sp, #0x3178]
               	str	d0, [x7, #0x18]
               	ldr	d0, [sp, #0x3188]
               	str	d0, [x7, #0x20]
               	ldr	d0, [sp, #0x3198]
               	str	d0, [x7, #0x28]
               	add	x2, x7, #0x30
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0xa20
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x1a0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x1a0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x2, #0x20]
               	add	x1, sp, #0x990
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xab0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x2, x7, #0x60
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xab0
               	add	x0, x0, x1, lsl #4
               	ldr	d0, [x0]
               	str	d0, [x2, x1, lsl #3]
               	add	x1, x1, #0x1
               	cmp	w1, #0x3
               	b.lt	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	add	x0, sp, #0x950
               	mov	x1, #0x30               // =48
               	bl	<addr>
               	add	x0, sp, #0x990
               	mov	x1, #0x30               // =48
               	bl	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x9, <page>
               	add	x9, x9, <lo12>
               	ldr	q2, [x2]
               	ldr	q0, [x2, #0x10]
               	ldr	q3, [x2, #0x20]
               	ldr	q1, [x2, #0x30]
               	uzp1	v4.2d, v2.2d, v0.2d
               	uzp2	v2.2d, v2.2d, v0.2d
               	uzp1	v0.2d, v3.2d, v1.2d
               	uzp2	v1.2d, v3.2d, v1.2d
               	uzp1	v6.2d, v4.2d, v0.2d
               	uzp1	v5.2d, v2.2d, v1.2d
               	uzp2	v3.2d, v4.2d, v0.2d
               	uzp2	v1.2d, v2.2d, v1.2d
               	str	q6, [sp, #0x950]
               	str	q5, [sp, #0x960]
               	str	q3, [sp, #0x970]
               	str	q1, [sp, #0x980]
               	ldp	x0, x1, [x2, #0x8]
               	ldp	x3, x4, [x2, #0x18]
               	ldp	x5, x6, [x2, #0x28]
               	ldp	x7, x8, [x2, #0x38]
               	str	x0, [sp, #0x990]
               	str	x1, [sp, #0x998]
               	str	x3, [sp, #0x9a0]
               	str	x4, [sp, #0x9a8]
               	str	x5, [sp, #0x9b0]
               	str	x6, [sp, #0x9b8]
               	str	x7, [sp, #0x9c0]
               	str	x8, [sp, #0x9c8]
               	ldr	d0, [x2, #0x18]
               	str	d0, [sp, #0x31d0]
               	ldr	d0, [x2, #0x18]
               	str	d0, [sp, #0x31d8]
               	ldr	d0, [x2, #0x20]
               	str	d0, [sp, #0x31e0]
               	ldr	d0, [x2, #0x20]
               	str	d0, [sp, #0x31e8]
               	ldr	d4, [x2, #0x28]
               	str	d4, [sp, #0x31f0]
               	ldr	d3, [x2, #0x28]
               	str	d3, [sp, #0x31f8]
               	ldr	d2, [x2, #0x30]
               	str	d2, [sp, #0x3200]
               	ldr	d0, [x2, #0x30]
               	str	d0, [sp, #0x3208]
               	ldr	q1, [sp, #0x31d0]
               	ldr	q5, [sp, #0x31e0]
               	zip1	v3.2d, v4.2d, v3.2d
               	mov	v2.d[1], v0.d[0]
               	str	q1, [sp, #0x1ae0]
               	str	q5, [sp, #0x1af0]
               	str	q3, [sp, #0x1b00]
               	str	q2, [sp, #0x1b10]
               	add	x1, sp, #0x950
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xb20
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x2, x2, #0x28
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xb20
               	add	x0, x0, x1, lsl #4
               	ldr	d0, [x2, x1, lsl #3]
               	str	d0, [x0, #0x8]
               	add	x1, x1, #0x1
               	cmp	w1, #0x4
               	b.lt	<addr>
               	ldr	q1, [sp, #0x1b20]
               	ldr	q3, [sp, #0x1b30]
               	ldr	q0, [sp, #0x1b40]
               	ldr	q2, [sp, #0x1b50]
               	zip1	v4.2d, v1.2d, v0.2d
               	zip2	v5.2d, v1.2d, v0.2d
               	zip1	v1.2d, v3.2d, v2.2d
               	zip2	v2.2d, v3.2d, v2.2d
               	zip1	v0.2d, v4.2d, v1.2d
               	str	q0, [x9]
               	zip2	v0.2d, v4.2d, v1.2d
               	str	q0, [x9, #0x10]
               	zip1	v0.2d, v5.2d, v2.2d
               	str	q0, [x9, #0x20]
               	zip2	v0.2d, v5.2d, v2.2d
               	str	q0, [x9, #0x30]
               	add	x2, x9, #0x40
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0xae0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x210
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x210
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x2, #0x20]
               	ldp	x16, x17, [x0, #0x30]
               	stp	x16, x17, [x2, #0x30]
               	add	x1, sp, #0x990
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xb60
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x2, x9, #0x80
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xb60
               	add	x0, x0, x1, lsl #4
               	ldr	d0, [x0]
               	str	d0, [x2, x1, lsl #3]
               	add	x1, x1, #0x1
               	cmp	w1, #0x4
               	b.lt	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	add	x0, sp, #0x950
               	mov	x1, #0x40               // =64
               	bl	<addr>
               	add	x0, sp, #0x990
               	mov	x1, #0x40               // =64
               	bl	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x64
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	mov	x17, #0x6be0            // =27616
               	movk	x17, #0x6974, lsl #16
               	movk	x17, #0x4a86, lsl #32
               	movk	x17, #0x175c, lsl #48
               	cmp	x0, x17
               	mov	x17, #0x1               // =1
               	csel	x0, xzr, x17, eq
               	ldr	x28, [sp, #0x40]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x4, lsl #12   // =0x4000
               	add	sp, sp, #0xc80
               	ldp	x29, x30, [sp], #0x10
               	ret
