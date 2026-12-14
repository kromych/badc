
arm_neon_structure_loads_and_stores_on_seeded_bytes.aarch64:	file format elf64-littleaarch64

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
               	mov	x16, #0x5               // =5
               	sub	sp, sp, #0x1, lsl #12   // =0x1000
               	str	xzr, [sp]
               	subs	x16, x16, #0x1
               	b.ne	<addr>
               	sub	sp, sp, #0xb20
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
               	and	x0, x0, #0xff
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
               	str	d2, [sp, #0x4310]
               	str	d1, [sp, #0x4318]
               	add	x1, x3, #0x1
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x6a0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x1, sp, #0x4, lsl #12   // =0x4000
               	add	x1, x1, #0x6a0
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x320
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldrsb	x2, [x3, #0x3]
               	ldr	x16, [sp, #0x40f8]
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
               	ldr	x16, [sp, #0x40f0]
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
               	str	x4, [sp, #0x4330]
               	str	x2, [sp, #0x4338]
               	add	x1, sp, #0x4, lsl #12   // =0x4000
               	add	x1, x1, #0x310
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x350
               	str	x4, [sp, #0x40f8]
               	str	x2, [sp, #0x40f0]
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x3, x3, #0x5
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x350
               	add	x2, x0, x1, lsl #3
               	ldrsb	x0, [x3, x1]
               	strb	w0, [x2, #0x7]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	add	x1, sp, #0x4, lsl #12   // =0x4000
               	add	x1, x1, #0x350
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x340
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x1, sp, #0x4, lsl #12   // =0x4000
               	add	x1, x1, #0x340
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x6d0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	d1, [sp, #0x4340]
               	ldr	d0, [sp, #0x4348]
               	zip1	v0.8b, v1.8b, v0.8b
               	str	d0, [x5]
               	ldr	d1, [sp, #0x46d0]
               	ldr	d0, [sp, #0x46d8]
               	zip2	v0.8b, v1.8b, v0.8b
               	str	d0, [x5, #0x8]
               	add	x2, x5, #0x10
               	add	x1, sp, #0x4, lsl #12   // =0x4000
               	add	x1, x1, #0x330
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x6e0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x6e0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	add	x1, sp, #0x4, lsl #12   // =0x4000
               	add	x1, x1, #0x320
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x360
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x3, x5, #0x20
               	mov	x1, #0x0                // =0
               	add	x2, sp, #0x4, lsl #12   // =0x4000
               	add	x2, x2, #0x360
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
               	add	x4, sp, #0x4, lsl #12   // =0x4000
               	add	x4, x4, #0x310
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
               	add	x4, sp, #0x4, lsl #12   // =0x4000
               	add	x4, x4, #0x320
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
               	ldr	x0, [sp, #0x4d78]
               	ldr	x1, [sp, #0x4d80]
               	ldr	x2, [sp, #0x4d88]
               	str	x0, [sp, #0x4850]
               	str	x1, [sp, #0x4858]
               	str	x2, [sp, #0x4860]
               	add	x1, x3, #0x1
               	sub	x0, x29, #0xdf0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	sub	x1, x29, #0xdf0
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x868
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	ldrsb	x2, [x3, #0x3]
               	ldr	x16, [sp, #0x4110]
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
               	ldr	x16, [sp, #0x4108]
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
               	ldr	x16, [sp, #0x4100]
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
               	str	x6, [sp, #0x4880]
               	str	x5, [sp, #0x4888]
               	str	x2, [sp, #0x4890]
               	add	x1, sp, #0x4, lsl #12   // =0x4000
               	add	x1, x1, #0x850
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x8b0
               	str	x6, [sp, #0x4110]
               	str	x5, [sp, #0x4108]
               	str	x2, [sp, #0x4100]
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	add	x3, x3, #0x5
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x8b0
               	add	x2, x0, x1, lsl #3
               	ldrsb	x0, [x3, x1]
               	strb	w0, [x2, #0x7]
               	add	x1, x1, #0x1
               	cmp	w1, #0x3
               	b.lt	<addr>
               	add	x1, sp, #0x4, lsl #12   // =0x4000
               	add	x1, x1, #0x8b0
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x898
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	add	x1, sp, #0x4, lsl #12   // =0x4000
               	add	x1, x1, #0x898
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
               	add	x1, sp, #0x4, lsl #12   // =0x4000
               	add	x1, x1, #0x880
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
               	add	x1, sp, #0x4, lsl #12   // =0x4000
               	add	x1, x1, #0x868
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x8c8
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	add	x3, x4, #0x30
               	mov	x1, #0x0                // =0
               	add	x2, sp, #0x4, lsl #12   // =0x4000
               	add	x2, x2, #0x8c8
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
               	add	x4, sp, #0x4, lsl #12   // =0x4000
               	add	x4, x4, #0x850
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
               	add	x4, sp, #0x4, lsl #12   // =0x4000
               	add	x4, x4, #0x868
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
               	str	d6, [sp, #0x4fa0]
               	str	d5, [sp, #0x4fa8]
               	str	d3, [sp, #0x4fb0]
               	str	d1, [sp, #0x4fb8]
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
               	ldr	x0, [sp, #0x57c0]
               	ldr	x1, [sp, #0x57c8]
               	ldr	x2, [sp, #0x57d0]
               	ldr	x3, [sp, #0x57d8]
               	str	x0, [sp, #0x4fe0]
               	str	x1, [sp, #0x4fe8]
               	str	x2, [sp, #0x4ff0]
               	str	x3, [sp, #0x4ff8]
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
               	add	x0, sp, #0x5, lsl #12   // =0x5000
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x1, sp, #0x5, lsl #12   // =0x5000
               	sub	x0, x29, #0x340
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldr	d1, [sp, #0x5000]
               	ldr	d0, [sp, #0x5010]
               	zip1	v3.8b, v1.8b, v0.8b
               	ldr	d1, [sp, #0x57e0]
               	ldr	d0, [sp, #0x57f0]
               	zip2	v4.8b, v1.8b, v0.8b
               	ldr	d1, [sp, #0x57e8]
               	ldr	d0, [sp, #0x57f8]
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
               	ldr	q3, [x5]
               	ldr	q1, [x5, #0x10]
               	uzp1	v2.16b, v3.16b, v1.16b
               	str	q2, [sp, #0x24a0]
               	uzp2	v1.16b, v3.16b, v1.16b
               	str	q1, [sp, #0x24b0]
               	str	q2, [sp, #0x50]
               	str	q1, [sp, #0x60]
               	add	x1, x5, #0x1
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x80
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x80
               	add	x0, sp, #0x70
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x2, x5, #0x3
               	mov	x0, #0x0                // =0
               	add	x4, sp, #0x2, lsl #12   // =0x2000
               	add	x4, x4, #0x4c0
               	lsl	x3, x0, #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x4, x3]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x4c0
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0x1]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x4c0
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0x2]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x4c0
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0x3]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x4c0
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0x4]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x4c0
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0x5]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x4c0
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0x6]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x4c0
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0x7]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x4c0
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0x8]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x4c0
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0x9]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x4c0
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0xa]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x4c0
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0xb]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x4c0
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0xc]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x4c0
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0xd]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x4c0
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0xe]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x4c0
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0xf]
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	ldr	q0, [sp, #0x24c0]
               	ldr	q1, [sp, #0x24d0]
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
               	add	x1, sp, #0xb0
               	add	x0, sp, #0xd0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x1, sp, #0xd0
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x4e0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldr	q1, [sp, #0xd0]
               	ldr	q0, [sp, #0xe0]
               	zip1	v0.16b, v1.16b, v0.16b
               	str	q0, [x6]
               	ldr	q1, [sp, #0x24e0]
               	ldr	q0, [sp, #0x24f0]
               	zip2	v0.16b, v1.16b, v0.16b
               	str	q0, [x6, #0x10]
               	add	x2, x6, #0x20
               	add	x1, sp, #0x90
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x500
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x500
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	add	x1, sp, #0x70
               	add	x0, sp, #0xf0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x3, x6, #0x40
               	mov	x1, #0x0                // =0
               	add	x2, sp, #0xf0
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
               	add	x2, x2, #0x520
               	add	x0, x1, x1, lsl #1
               	ldrsb	x0, [x5, x0]
               	strb	w0, [x2, x1]
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x520
               	add	x2, x0, #0x10
               	add	x0, x1, x1, lsl #1
               	add	x0, x0, #0x1
               	ldrsb	x0, [x5, x0]
               	strb	w0, [x2, x1]
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x520
               	add	x2, x0, #0x20
               	add	x0, x1, x1, lsl #1
               	add	x0, x0, #0x2
               	ldrsb	x0, [x5, x0]
               	strb	w0, [x2, x1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x10
               	b.lt	<addr>
               	ldr	q0, [sp, #0x2520]
               	ldr	q1, [sp, #0x2530]
               	ldr	q2, [sp, #0x2540]
               	str	q0, [sp, #0x110]
               	str	q1, [sp, #0x120]
               	str	q2, [sp, #0x130]
               	add	x1, x5, #0x1
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xa0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0xa0
               	add	x0, sp, #0x140
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x2, x5, #0x3
               	mov	x0, #0x0                // =0
               	add	x4, sp, #0x2, lsl #12   // =0x2000
               	add	x4, x4, #0x550
               	lsl	x3, x0, #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x4, x3]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x550
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0x1]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x550
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0x2]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x550
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0x3]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x550
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0x4]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x550
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0x5]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x550
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0x6]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x550
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0x7]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x550
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0x8]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x550
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0x9]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x550
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0xa]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x550
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0xb]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x550
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0xc]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x550
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0xd]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x550
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0xe]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x550
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0xf]
               	add	x0, x0, #0x1
               	cmp	w0, #0x3
               	b.lt	<addr>
               	ldr	q0, [sp, #0x2550]
               	ldr	q1, [sp, #0x2560]
               	ldr	q2, [sp, #0x2570]
               	str	q0, [sp, #0x170]
               	str	q1, [sp, #0x180]
               	str	q2, [sp, #0x190]
               	add	x1, sp, #0x110
               	add	x0, sp, #0x1a0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x3, x5, #0x5
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x1a0
               	add	x2, x0, x1, lsl #4
               	ldrsb	x0, [x3, x1]
               	strb	w0, [x2, #0xf]
               	add	x1, x1, #0x1
               	cmp	w1, #0x3
               	b.lt	<addr>
               	add	x1, sp, #0x1a0
               	add	x0, sp, #0x1d0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x1, sp, #0x1d0
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x580
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	mov	x1, #0x0                // =0
               	add	x2, x1, x1, lsl #1
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x580
               	ldrsb	x0, [x0, x1]
               	strb	w0, [x6, x2]
               	add	x0, x1, x1, lsl #1
               	add	x2, x0, #0x1
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x580
               	add	x0, x0, #0x10
               	ldrsb	x0, [x0, x1]
               	strb	w0, [x6, x2]
               	add	x0, x1, x1, lsl #1
               	add	x2, x0, #0x2
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x580
               	add	x0, x0, #0x20
               	ldrsb	x0, [x0, x1]
               	strb	w0, [x6, x2]
               	add	x1, x1, #0x1
               	cmp	w1, #0x10
               	b.lt	<addr>
               	add	x2, x6, #0x30
               	add	x1, sp, #0x170
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x5b0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x5b0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x2, #0x20]
               	add	x1, sp, #0x140
               	add	x0, sp, #0x200
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x3, x6, #0x60
               	mov	x1, #0x0                // =0
               	add	x2, sp, #0x200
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
               	add	x4, sp, #0x110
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
               	add	x4, sp, #0x140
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
               	ldr	q1, [x5]
               	ldr	q0, [x5, #0x10]
               	ldr	q3, [x5, #0x20]
               	ldr	q2, [x5, #0x30]
               	uzp1	v6.16b, v1.16b, v0.16b
               	uzp2	v7.16b, v1.16b, v0.16b
               	uzp1	v1.16b, v3.16b, v2.16b
               	uzp2	v4.16b, v3.16b, v2.16b
               	uzp1	v5.16b, v6.16b, v1.16b
               	str	q5, [sp, #0x25e0]
               	uzp1	v3.16b, v7.16b, v4.16b
               	str	q3, [sp, #0x25f0]
               	uzp2	v2.16b, v6.16b, v1.16b
               	str	q2, [sp, #0x2600]
               	uzp2	v1.16b, v7.16b, v4.16b
               	str	q1, [sp, #0x2610]
               	str	q5, [sp, #0x230]
               	str	q3, [sp, #0x240]
               	str	q2, [sp, #0x250]
               	str	q1, [sp, #0x260]
               	add	x1, x5, #0x1
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xd0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0xd0
               	add	x0, sp, #0x270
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
               	add	x4, x4, #0x620
               	lsl	x3, x0, #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x4, x3]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x620
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0x1]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x620
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0x2]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x620
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0x3]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x620
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0x4]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x620
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0x5]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x620
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0x6]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x620
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0x7]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x620
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0x8]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x620
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0x9]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x620
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0xa]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x620
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0xb]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x620
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0xc]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x620
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0xd]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x620
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0xe]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x620
               	add	x3, x1, x0, lsl #4
               	ldrsb	x1, [x2, x0]
               	strb	w1, [x3, #0xf]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	ldr	q0, [sp, #0x2620]
               	ldr	q1, [sp, #0x2630]
               	ldr	q2, [sp, #0x2640]
               	ldr	q3, [sp, #0x2650]
               	str	q0, [sp, #0x2b0]
               	str	q1, [sp, #0x2c0]
               	str	q2, [sp, #0x2d0]
               	str	q3, [sp, #0x2e0]
               	add	x1, sp, #0x230
               	add	x0, sp, #0x2f0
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
               	add	x0, sp, #0x2f0
               	add	x2, x0, x1, lsl #4
               	ldrsb	x0, [x3, x1]
               	strb	w0, [x2, #0xf]
               	add	x1, x1, #0x1
               	cmp	w1, #0x4
               	b.lt	<addr>
               	add	x1, sp, #0x2f0
               	add	x0, sp, #0x330
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x1, sp, #0x330
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x660
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	ldr	q1, [sp, #0x330]
               	ldr	q0, [sp, #0x350]
               	zip1	v3.16b, v1.16b, v0.16b
               	ldr	q1, [sp, #0x2660]
               	ldr	q0, [sp, #0x2680]
               	zip2	v4.16b, v1.16b, v0.16b
               	ldr	q1, [sp, #0x2670]
               	ldr	q0, [sp, #0x2690]
               	zip1	v2.16b, v1.16b, v0.16b
               	zip2	v1.16b, v1.16b, v0.16b
               	zip1	v0.16b, v3.16b, v2.16b
               	str	q0, [x6]
               	zip2	v0.16b, v3.16b, v2.16b
               	str	q0, [x6, #0x10]
               	zip1	v0.16b, v4.16b, v1.16b
               	str	q0, [x6, #0x20]
               	zip2	v0.16b, v4.16b, v1.16b
               	str	q0, [x6, #0x30]
               	add	x2, x6, #0x40
               	add	x1, sp, #0x2b0
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x6a0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x6a0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x2, #0x20]
               	ldp	x16, x17, [x0, #0x30]
               	stp	x16, x17, [x2, #0x30]
               	add	x1, sp, #0x270
               	add	x0, sp, #0x370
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
               	add	x2, sp, #0x370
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
               	add	x4, sp, #0x230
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
               	add	x4, sp, #0x270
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
               	str	d2, [sp, #0x4370]
               	str	d1, [sp, #0x4378]
               	add	x1, x3, #0x1
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x6b0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x1, sp, #0x4, lsl #12   // =0x4000
               	add	x1, x1, #0x6b0
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x380
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldrb	w1, [x3, #0x3]
               	ldr	x16, [sp, #0x4120]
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
               	ldr	x16, [sp, #0x4118]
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
               	str	x4, [sp, #0x4390]
               	str	x2, [sp, #0x4398]
               	add	x1, sp, #0x4, lsl #12   // =0x4000
               	add	x1, x1, #0x370
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x3b0
               	str	x4, [sp, #0x4120]
               	str	x2, [sp, #0x4118]
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x3, x3, #0x5
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x3b0
               	add	x2, x0, x1, lsl #3
               	ldrb	w0, [x3, x1]
               	strb	w0, [x2, #0x7]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	add	x1, sp, #0x4, lsl #12   // =0x4000
               	add	x1, x1, #0x3b0
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x3a0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x1, sp, #0x4, lsl #12   // =0x4000
               	add	x1, x1, #0x3a0
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x6f0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	d1, [sp, #0x43a0]
               	ldr	d0, [sp, #0x43a8]
               	zip1	v0.8b, v1.8b, v0.8b
               	str	d0, [x5]
               	ldr	d1, [sp, #0x46f0]
               	ldr	d0, [sp, #0x46f8]
               	zip2	v0.8b, v1.8b, v0.8b
               	str	d0, [x5, #0x8]
               	add	x2, x5, #0x10
               	add	x1, sp, #0x4, lsl #12   // =0x4000
               	add	x1, x1, #0x390
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x700
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x700
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	add	x1, sp, #0x4, lsl #12   // =0x4000
               	add	x1, x1, #0x380
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x3c0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x3, x5, #0x20
               	mov	x1, #0x0                // =0
               	add	x2, sp, #0x4, lsl #12   // =0x4000
               	add	x2, x2, #0x3c0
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
               	add	x4, sp, #0x4, lsl #12   // =0x4000
               	add	x4, x4, #0x370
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
               	add	x4, sp, #0x4, lsl #12   // =0x4000
               	add	x4, x4, #0x380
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
               	ldr	x0, [sp, #0x4dc0]
               	ldr	x1, [sp, #0x4dc8]
               	ldr	x2, [sp, #0x4dd0]
               	str	x0, [sp, #0x48e0]
               	str	x1, [sp, #0x48e8]
               	str	x2, [sp, #0x48f0]
               	add	x1, x3, #0x1
               	sub	x0, x29, #0xdd8
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	sub	x1, x29, #0xdd8
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x8f8
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	ldrb	w1, [x3, #0x3]
               	ldr	x16, [sp, #0x4138]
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
               	ldr	x16, [sp, #0x4130]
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
               	ldr	x16, [sp, #0x4128]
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
               	str	x6, [sp, #0x4910]
               	str	x5, [sp, #0x4918]
               	str	x2, [sp, #0x4920]
               	add	x1, sp, #0x4, lsl #12   // =0x4000
               	add	x1, x1, #0x8e0
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x940
               	str	x6, [sp, #0x4138]
               	str	x5, [sp, #0x4130]
               	str	x2, [sp, #0x4128]
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	add	x3, x3, #0x5
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x940
               	add	x2, x0, x1, lsl #3
               	ldrb	w0, [x3, x1]
               	strb	w0, [x2, #0x7]
               	add	x1, x1, #0x1
               	cmp	w1, #0x3
               	b.lt	<addr>
               	add	x1, sp, #0x4, lsl #12   // =0x4000
               	add	x1, x1, #0x940
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x928
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	add	x1, sp, #0x4, lsl #12   // =0x4000
               	add	x1, x1, #0x928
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
               	add	x1, sp, #0x4, lsl #12   // =0x4000
               	add	x1, x1, #0x910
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
               	add	x1, sp, #0x4, lsl #12   // =0x4000
               	add	x1, x1, #0x8f8
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x958
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	add	x3, x4, #0x30
               	mov	x1, #0x0                // =0
               	add	x2, sp, #0x4, lsl #12   // =0x4000
               	add	x2, x2, #0x958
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
               	add	x4, sp, #0x4, lsl #12   // =0x4000
               	add	x4, x4, #0x8e0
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
               	add	x4, sp, #0x4, lsl #12   // =0x4000
               	add	x4, x4, #0x8f8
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
               	str	d6, [sp, #0x5060]
               	str	d5, [sp, #0x5068]
               	str	d3, [sp, #0x5070]
               	str	d1, [sp, #0x5078]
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
               	ldr	x0, [sp, #0x5820]
               	ldr	x1, [sp, #0x5828]
               	ldr	x2, [sp, #0x5830]
               	ldr	x3, [sp, #0x5838]
               	str	x0, [sp, #0x50a0]
               	str	x1, [sp, #0x50a8]
               	str	x2, [sp, #0x50b0]
               	str	x3, [sp, #0x50b8]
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
               	ldr	d1, [sp, #0x50c0]
               	ldr	d0, [sp, #0x50d0]
               	zip1	v3.8b, v1.8b, v0.8b
               	ldr	d1, [sp, #0x5840]
               	ldr	d0, [sp, #0x5850]
               	zip2	v4.8b, v1.8b, v0.8b
               	ldr	d1, [sp, #0x5848]
               	ldr	d0, [sp, #0x5858]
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
               	ldr	q3, [x5]
               	ldr	q1, [x5, #0x10]
               	uzp1	v2.16b, v3.16b, v1.16b
               	str	q2, [sp, #0x26e0]
               	uzp2	v1.16b, v3.16b, v1.16b
               	str	q1, [sp, #0x26f0]
               	str	q2, [sp, #0x3b0]
               	str	q1, [sp, #0x3c0]
               	add	x1, x5, #0x1
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x110
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x110
               	add	x0, sp, #0x3d0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x2, x5, #0x3
               	mov	x0, #0x0                // =0
               	add	x4, sp, #0x2, lsl #12   // =0x2000
               	add	x4, x4, #0x700
               	lsl	x3, x0, #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x4, x3]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x700
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x1]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x700
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x2]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x700
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x3]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x700
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x4]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x700
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x5]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x700
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x6]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x700
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x7]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x700
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x8]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x700
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x9]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x700
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0xa]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x700
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0xb]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x700
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0xc]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x700
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0xd]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x700
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0xe]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x700
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0xf]
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	ldr	q0, [sp, #0x2700]
               	ldr	q1, [sp, #0x2710]
               	str	q0, [sp, #0x3f0]
               	str	q1, [sp, #0x400]
               	add	x1, sp, #0x3b0
               	add	x0, sp, #0x410
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x3, x5, #0x5
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x410
               	add	x2, x0, x1, lsl #4
               	ldrb	w0, [x3, x1]
               	strb	w0, [x2, #0xf]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	add	x1, sp, #0x410
               	add	x0, sp, #0x430
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x1, sp, #0x430
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x720
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldr	q1, [sp, #0x430]
               	ldr	q0, [sp, #0x440]
               	zip1	v0.16b, v1.16b, v0.16b
               	str	q0, [x6]
               	ldr	q1, [sp, #0x2720]
               	ldr	q0, [sp, #0x2730]
               	zip2	v0.16b, v1.16b, v0.16b
               	str	q0, [x6, #0x10]
               	add	x2, x6, #0x20
               	add	x1, sp, #0x3f0
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x740
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x740
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	add	x1, sp, #0x3d0
               	add	x0, sp, #0x450
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x3, x6, #0x40
               	mov	x1, #0x0                // =0
               	add	x2, sp, #0x450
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
               	add	x4, sp, #0x3b0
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
               	add	x4, sp, #0x3d0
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
               	add	x2, x2, #0x760
               	add	x0, x1, x1, lsl #1
               	ldrb	w0, [x5, x0]
               	strb	w0, [x2, x1]
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x760
               	add	x2, x0, #0x10
               	add	x0, x1, x1, lsl #1
               	add	x0, x0, #0x1
               	ldrb	w0, [x5, x0]
               	strb	w0, [x2, x1]
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x760
               	add	x2, x0, #0x20
               	add	x0, x1, x1, lsl #1
               	add	x0, x0, #0x2
               	ldrb	w0, [x5, x0]
               	strb	w0, [x2, x1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x10
               	b.lt	<addr>
               	ldr	q0, [sp, #0x2760]
               	ldr	q1, [sp, #0x2770]
               	ldr	q2, [sp, #0x2780]
               	str	q0, [sp, #0x470]
               	str	q1, [sp, #0x480]
               	str	q2, [sp, #0x490]
               	add	x1, x5, #0x1
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x130
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x130
               	add	x0, sp, #0x4a0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x2, x5, #0x3
               	mov	x0, #0x0                // =0
               	add	x4, sp, #0x2, lsl #12   // =0x2000
               	add	x4, x4, #0x790
               	lsl	x3, x0, #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x4, x3]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x790
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x1]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x790
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x2]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x790
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x3]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x790
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x4]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x790
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x5]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x790
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x6]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x790
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x7]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x790
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x8]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x790
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x9]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x790
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0xa]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x790
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0xb]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x790
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0xc]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x790
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0xd]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x790
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0xe]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x790
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0xf]
               	add	x0, x0, #0x1
               	cmp	w0, #0x3
               	b.lt	<addr>
               	ldr	q0, [sp, #0x2790]
               	ldr	q1, [sp, #0x27a0]
               	ldr	q2, [sp, #0x27b0]
               	str	q0, [sp, #0x4d0]
               	str	q1, [sp, #0x4e0]
               	str	q2, [sp, #0x4f0]
               	add	x1, sp, #0x470
               	add	x0, sp, #0x500
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x3, x5, #0x5
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x500
               	add	x2, x0, x1, lsl #4
               	ldrb	w0, [x3, x1]
               	strb	w0, [x2, #0xf]
               	add	x1, x1, #0x1
               	cmp	w1, #0x3
               	b.lt	<addr>
               	add	x1, sp, #0x500
               	add	x0, sp, #0x530
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x1, sp, #0x530
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x7c0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	mov	x1, #0x0                // =0
               	add	x2, x1, x1, lsl #1
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x7c0
               	ldrb	w0, [x0, x1]
               	strb	w0, [x6, x2]
               	add	x0, x1, x1, lsl #1
               	add	x2, x0, #0x1
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x7c0
               	add	x0, x0, #0x10
               	ldrb	w0, [x0, x1]
               	strb	w0, [x6, x2]
               	add	x0, x1, x1, lsl #1
               	add	x2, x0, #0x2
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x7c0
               	add	x0, x0, #0x20
               	ldrb	w0, [x0, x1]
               	strb	w0, [x6, x2]
               	add	x1, x1, #0x1
               	cmp	w1, #0x10
               	b.lt	<addr>
               	add	x2, x6, #0x30
               	add	x1, sp, #0x4d0
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x7f0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x7f0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x2, #0x20]
               	add	x1, sp, #0x4a0
               	add	x0, sp, #0x560
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x3, x6, #0x60
               	mov	x1, #0x0                // =0
               	add	x2, sp, #0x560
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
               	add	x4, sp, #0x470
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
               	add	x4, sp, #0x4a0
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
               	ldr	q1, [x5]
               	ldr	q0, [x5, #0x10]
               	ldr	q3, [x5, #0x20]
               	ldr	q2, [x5, #0x30]
               	uzp1	v6.16b, v1.16b, v0.16b
               	uzp2	v7.16b, v1.16b, v0.16b
               	uzp1	v1.16b, v3.16b, v2.16b
               	uzp2	v4.16b, v3.16b, v2.16b
               	uzp1	v5.16b, v6.16b, v1.16b
               	str	q5, [sp, #0x2820]
               	uzp1	v3.16b, v7.16b, v4.16b
               	str	q3, [sp, #0x2830]
               	uzp2	v2.16b, v6.16b, v1.16b
               	str	q2, [sp, #0x2840]
               	uzp2	v1.16b, v7.16b, v4.16b
               	str	q1, [sp, #0x2850]
               	str	q5, [sp, #0x590]
               	str	q3, [sp, #0x5a0]
               	str	q2, [sp, #0x5b0]
               	str	q1, [sp, #0x5c0]
               	add	x1, x5, #0x1
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x160
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x160
               	add	x0, sp, #0x5d0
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
               	add	x4, x4, #0x860
               	lsl	x3, x0, #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x4, x3]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x860
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x1]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x860
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x2]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x860
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x3]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x860
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x4]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x860
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x5]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x860
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x6]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x860
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x7]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x860
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x8]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x860
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x9]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x860
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0xa]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x860
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0xb]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x860
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0xc]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x860
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0xd]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x860
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0xe]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x860
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0xf]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	ldr	q0, [sp, #0x2860]
               	ldr	q1, [sp, #0x2870]
               	ldr	q2, [sp, #0x2880]
               	ldr	q3, [sp, #0x2890]
               	str	q0, [sp, #0x610]
               	str	q1, [sp, #0x620]
               	str	q2, [sp, #0x630]
               	str	q3, [sp, #0x640]
               	add	x1, sp, #0x590
               	add	x0, sp, #0x650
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
               	add	x0, sp, #0x650
               	add	x2, x0, x1, lsl #4
               	ldrb	w0, [x3, x1]
               	strb	w0, [x2, #0xf]
               	add	x1, x1, #0x1
               	cmp	w1, #0x4
               	b.lt	<addr>
               	add	x1, sp, #0x650
               	add	x0, sp, #0x690
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x1, sp, #0x690
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x8a0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	ldr	q1, [sp, #0x690]
               	ldr	q0, [sp, #0x6b0]
               	zip1	v3.16b, v1.16b, v0.16b
               	ldr	q1, [sp, #0x28a0]
               	ldr	q0, [sp, #0x28c0]
               	zip2	v4.16b, v1.16b, v0.16b
               	ldr	q1, [sp, #0x28b0]
               	ldr	q0, [sp, #0x28d0]
               	zip1	v2.16b, v1.16b, v0.16b
               	zip2	v1.16b, v1.16b, v0.16b
               	zip1	v0.16b, v3.16b, v2.16b
               	str	q0, [x6]
               	zip2	v0.16b, v3.16b, v2.16b
               	str	q0, [x6, #0x10]
               	zip1	v0.16b, v4.16b, v1.16b
               	str	q0, [x6, #0x20]
               	zip2	v0.16b, v4.16b, v1.16b
               	str	q0, [x6, #0x30]
               	add	x2, x6, #0x40
               	add	x1, sp, #0x610
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x8e0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x8e0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x2, #0x20]
               	ldp	x16, x17, [x0, #0x30]
               	stp	x16, x17, [x2, #0x30]
               	add	x1, sp, #0x5d0
               	add	x0, sp, #0x6d0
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
               	add	x2, sp, #0x6d0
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
               	add	x4, sp, #0x590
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
               	add	x4, sp, #0x5d0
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
               	str	d2, [sp, #0x43d0]
               	str	d1, [sp, #0x43d8]
               	add	x1, x3, #0x1
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x6c0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x1, sp, #0x4, lsl #12   // =0x4000
               	add	x1, x1, #0x6c0
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x3e0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldrb	w1, [x3, #0x3]
               	ldr	x16, [sp, #0x4148]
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
               	ldr	x16, [sp, #0x4140]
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
               	str	x4, [sp, #0x43f0]
               	str	x2, [sp, #0x43f8]
               	add	x1, sp, #0x4, lsl #12   // =0x4000
               	add	x1, x1, #0x3d0
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x410
               	str	x4, [sp, #0x4148]
               	str	x2, [sp, #0x4140]
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x3, x3, #0x5
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x410
               	add	x2, x0, x1, lsl #3
               	ldrb	w0, [x3, x1]
               	strb	w0, [x2, #0x7]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	add	x1, sp, #0x4, lsl #12   // =0x4000
               	add	x1, x1, #0x410
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x400
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x1, sp, #0x4, lsl #12   // =0x4000
               	add	x1, x1, #0x400
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x710
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	d1, [sp, #0x4400]
               	ldr	d0, [sp, #0x4408]
               	zip1	v0.8b, v1.8b, v0.8b
               	str	d0, [x5]
               	ldr	d1, [sp, #0x4710]
               	ldr	d0, [sp, #0x4718]
               	zip2	v0.8b, v1.8b, v0.8b
               	str	d0, [x5, #0x8]
               	add	x2, x5, #0x10
               	add	x1, sp, #0x4, lsl #12   // =0x4000
               	add	x1, x1, #0x3f0
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x720
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x720
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	add	x1, sp, #0x4, lsl #12   // =0x4000
               	add	x1, x1, #0x3e0
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x420
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x3, x5, #0x20
               	mov	x1, #0x0                // =0
               	add	x2, sp, #0x4, lsl #12   // =0x4000
               	add	x2, x2, #0x420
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
               	add	x4, sp, #0x4, lsl #12   // =0x4000
               	add	x4, x4, #0x3d0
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
               	add	x4, sp, #0x4, lsl #12   // =0x4000
               	add	x4, x4, #0x3e0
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
               	ldr	x0, [sp, #0x4e08]
               	ldr	x1, [sp, #0x4e10]
               	ldr	x2, [sp, #0x4e18]
               	str	x0, [sp, #0x4970]
               	str	x1, [sp, #0x4978]
               	str	x2, [sp, #0x4980]
               	add	x1, x3, #0x1
               	sub	x0, x29, #0xdc0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	sub	x1, x29, #0xdc0
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x988
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	ldrb	w1, [x3, #0x3]
               	ldr	x16, [sp, #0x4160]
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
               	ldr	x16, [sp, #0x4158]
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
               	ldr	x16, [sp, #0x4150]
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
               	str	x6, [sp, #0x49a0]
               	str	x5, [sp, #0x49a8]
               	str	x2, [sp, #0x49b0]
               	add	x1, sp, #0x4, lsl #12   // =0x4000
               	add	x1, x1, #0x970
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x9d0
               	str	x6, [sp, #0x4160]
               	str	x5, [sp, #0x4158]
               	str	x2, [sp, #0x4150]
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	add	x3, x3, #0x5
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x9d0
               	add	x2, x0, x1, lsl #3
               	ldrb	w0, [x3, x1]
               	strb	w0, [x2, #0x7]
               	add	x1, x1, #0x1
               	cmp	w1, #0x3
               	b.lt	<addr>
               	add	x1, sp, #0x4, lsl #12   // =0x4000
               	add	x1, x1, #0x9d0
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x9b8
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	add	x1, sp, #0x4, lsl #12   // =0x4000
               	add	x1, x1, #0x9b8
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
               	add	x1, sp, #0x4, lsl #12   // =0x4000
               	add	x1, x1, #0x9a0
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
               	add	x1, sp, #0x4, lsl #12   // =0x4000
               	add	x1, x1, #0x988
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x9e8
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	add	x3, x4, #0x30
               	mov	x1, #0x0                // =0
               	add	x2, sp, #0x4, lsl #12   // =0x4000
               	add	x2, x2, #0x9e8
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
               	add	x4, sp, #0x4, lsl #12   // =0x4000
               	add	x4, x4, #0x970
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
               	add	x4, sp, #0x4, lsl #12   // =0x4000
               	add	x4, x4, #0x988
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
               	str	d6, [sp, #0x5120]
               	str	d5, [sp, #0x5128]
               	str	d3, [sp, #0x5130]
               	str	d1, [sp, #0x5138]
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
               	ldr	x0, [sp, #0x5880]
               	ldr	x1, [sp, #0x5888]
               	ldr	x2, [sp, #0x5890]
               	ldr	x3, [sp, #0x5898]
               	str	x0, [sp, #0x5160]
               	str	x1, [sp, #0x5168]
               	str	x2, [sp, #0x5170]
               	str	x3, [sp, #0x5178]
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
               	ldr	d1, [sp, #0x5180]
               	ldr	d0, [sp, #0x5190]
               	zip1	v3.8b, v1.8b, v0.8b
               	ldr	d1, [sp, #0x58a0]
               	ldr	d0, [sp, #0x58b0]
               	zip2	v4.8b, v1.8b, v0.8b
               	ldr	d1, [sp, #0x58a8]
               	ldr	d0, [sp, #0x58b8]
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
               	ldr	q3, [x5]
               	ldr	q1, [x5, #0x10]
               	uzp1	v2.16b, v3.16b, v1.16b
               	str	q2, [sp, #0x2920]
               	uzp2	v1.16b, v3.16b, v1.16b
               	str	q1, [sp, #0x2930]
               	str	q2, [sp, #0x710]
               	str	q1, [sp, #0x720]
               	add	x1, x5, #0x1
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x1a0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x1a0
               	add	x0, sp, #0x730
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x2, x5, #0x3
               	mov	x0, #0x0                // =0
               	add	x4, sp, #0x2, lsl #12   // =0x2000
               	add	x4, x4, #0x940
               	lsl	x3, x0, #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x4, x3]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x940
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x1]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x940
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x2]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x940
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x3]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x940
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x4]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x940
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x5]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x940
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x6]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x940
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x7]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x940
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x8]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x940
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x9]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x940
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0xa]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x940
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0xb]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x940
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0xc]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x940
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0xd]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x940
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0xe]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x940
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0xf]
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	ldr	q0, [sp, #0x2940]
               	ldr	q1, [sp, #0x2950]
               	str	q0, [sp, #0x750]
               	str	q1, [sp, #0x760]
               	add	x1, sp, #0x710
               	add	x0, sp, #0x770
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x3, x5, #0x5
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x770
               	add	x2, x0, x1, lsl #4
               	ldrb	w0, [x3, x1]
               	strb	w0, [x2, #0xf]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	add	x1, sp, #0x770
               	add	x0, sp, #0x790
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x1, sp, #0x790
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x960
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldr	q1, [sp, #0x790]
               	ldr	q0, [sp, #0x7a0]
               	zip1	v0.16b, v1.16b, v0.16b
               	str	q0, [x6]
               	ldr	q1, [sp, #0x2960]
               	ldr	q0, [sp, #0x2970]
               	zip2	v0.16b, v1.16b, v0.16b
               	str	q0, [x6, #0x10]
               	add	x2, x6, #0x20
               	add	x1, sp, #0x750
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x980
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x980
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	add	x1, sp, #0x730
               	add	x0, sp, #0x7b0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x3, x6, #0x40
               	mov	x1, #0x0                // =0
               	add	x2, sp, #0x7b0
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
               	add	x4, sp, #0x710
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
               	add	x4, sp, #0x730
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
               	add	x2, x2, #0x9a0
               	add	x0, x1, x1, lsl #1
               	ldrb	w0, [x5, x0]
               	strb	w0, [x2, x1]
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x9a0
               	add	x2, x0, #0x10
               	add	x0, x1, x1, lsl #1
               	add	x0, x0, #0x1
               	ldrb	w0, [x5, x0]
               	strb	w0, [x2, x1]
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x9a0
               	add	x2, x0, #0x20
               	add	x0, x1, x1, lsl #1
               	add	x0, x0, #0x2
               	ldrb	w0, [x5, x0]
               	strb	w0, [x2, x1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x10
               	b.lt	<addr>
               	ldr	q0, [sp, #0x29a0]
               	ldr	q1, [sp, #0x29b0]
               	ldr	q2, [sp, #0x29c0]
               	str	q0, [sp, #0x7d0]
               	str	q1, [sp, #0x7e0]
               	str	q2, [sp, #0x7f0]
               	add	x1, x5, #0x1
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x1c0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x1c0
               	add	x0, sp, #0x800
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x2, x5, #0x3
               	mov	x0, #0x0                // =0
               	add	x4, sp, #0x2, lsl #12   // =0x2000
               	add	x4, x4, #0x9d0
               	lsl	x3, x0, #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x4, x3]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x9d0
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x1]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x9d0
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x2]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x9d0
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x3]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x9d0
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x4]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x9d0
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x5]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x9d0
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x6]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x9d0
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x7]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x9d0
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x8]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x9d0
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x9]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x9d0
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0xa]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x9d0
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0xb]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x9d0
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0xc]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x9d0
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0xd]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x9d0
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0xe]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x9d0
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0xf]
               	add	x0, x0, #0x1
               	cmp	w0, #0x3
               	b.lt	<addr>
               	ldr	q0, [sp, #0x29d0]
               	ldr	q1, [sp, #0x29e0]
               	ldr	q2, [sp, #0x29f0]
               	str	q0, [sp, #0x830]
               	str	q1, [sp, #0x840]
               	str	q2, [sp, #0x850]
               	add	x1, sp, #0x7d0
               	add	x0, sp, #0x860
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x3, x5, #0x5
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x860
               	add	x2, x0, x1, lsl #4
               	ldrb	w0, [x3, x1]
               	strb	w0, [x2, #0xf]
               	add	x1, x1, #0x1
               	cmp	w1, #0x3
               	b.lt	<addr>
               	add	x1, sp, #0x860
               	add	x0, sp, #0x890
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x1, sp, #0x890
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xa00
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	mov	x1, #0x0                // =0
               	add	x2, x1, x1, lsl #1
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xa00
               	ldrb	w0, [x0, x1]
               	strb	w0, [x6, x2]
               	add	x0, x1, x1, lsl #1
               	add	x2, x0, #0x1
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xa00
               	add	x0, x0, #0x10
               	ldrb	w0, [x0, x1]
               	strb	w0, [x6, x2]
               	add	x0, x1, x1, lsl #1
               	add	x2, x0, #0x2
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xa00
               	add	x0, x0, #0x20
               	ldrb	w0, [x0, x1]
               	strb	w0, [x6, x2]
               	add	x1, x1, #0x1
               	cmp	w1, #0x10
               	b.lt	<addr>
               	add	x2, x6, #0x30
               	add	x1, sp, #0x830
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xa30
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xa30
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x2, #0x20]
               	add	x1, sp, #0x800
               	add	x0, sp, #0x8c0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x3, x6, #0x60
               	mov	x1, #0x0                // =0
               	add	x2, sp, #0x8c0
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
               	add	x4, sp, #0x7d0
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
               	add	x4, sp, #0x800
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
               	ldr	q1, [x5]
               	ldr	q0, [x5, #0x10]
               	ldr	q3, [x5, #0x20]
               	ldr	q2, [x5, #0x30]
               	uzp1	v6.16b, v1.16b, v0.16b
               	uzp2	v7.16b, v1.16b, v0.16b
               	uzp1	v1.16b, v3.16b, v2.16b
               	uzp2	v4.16b, v3.16b, v2.16b
               	uzp1	v5.16b, v6.16b, v1.16b
               	str	q5, [sp, #0x2a60]
               	uzp1	v3.16b, v7.16b, v4.16b
               	str	q3, [sp, #0x2a70]
               	uzp2	v2.16b, v6.16b, v1.16b
               	str	q2, [sp, #0x2a80]
               	uzp2	v1.16b, v7.16b, v4.16b
               	str	q1, [sp, #0x2a90]
               	str	q5, [sp, #0x8f0]
               	str	q3, [sp, #0x900]
               	str	q2, [sp, #0x910]
               	str	q1, [sp, #0x920]
               	add	x1, x5, #0x1
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x1f0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x1f0
               	add	x0, sp, #0x930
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
               	add	x4, x4, #0xaa0
               	lsl	x3, x0, #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x4, x3]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0xaa0
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x1]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0xaa0
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x2]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0xaa0
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x3]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0xaa0
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x4]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0xaa0
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x5]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0xaa0
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x6]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0xaa0
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x7]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0xaa0
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x8]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0xaa0
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0x9]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0xaa0
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0xa]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0xaa0
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0xb]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0xaa0
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0xc]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0xaa0
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0xd]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0xaa0
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0xe]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0xaa0
               	add	x3, x1, x0, lsl #4
               	ldrb	w1, [x2, x0]
               	strb	w1, [x3, #0xf]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	ldr	q0, [sp, #0x2aa0]
               	ldr	q1, [sp, #0x2ab0]
               	ldr	q2, [sp, #0x2ac0]
               	ldr	q3, [sp, #0x2ad0]
               	str	q0, [sp, #0x970]
               	str	q1, [sp, #0x980]
               	str	q2, [sp, #0x990]
               	str	q3, [sp, #0x9a0]
               	add	x1, sp, #0x8f0
               	add	x0, sp, #0x9b0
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
               	add	x0, sp, #0x9b0
               	add	x2, x0, x1, lsl #4
               	ldrb	w0, [x3, x1]
               	strb	w0, [x2, #0xf]
               	add	x1, x1, #0x1
               	cmp	w1, #0x4
               	b.lt	<addr>
               	add	x1, sp, #0x9b0
               	add	x0, sp, #0x9f0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x1, sp, #0x9f0
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xae0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	ldr	q1, [sp, #0x9f0]
               	ldr	q0, [sp, #0xa10]
               	zip1	v3.16b, v1.16b, v0.16b
               	ldr	q1, [sp, #0x2ae0]
               	ldr	q0, [sp, #0x2b00]
               	zip2	v4.16b, v1.16b, v0.16b
               	ldr	q1, [sp, #0x2af0]
               	ldr	q0, [sp, #0x2b10]
               	zip1	v2.16b, v1.16b, v0.16b
               	zip2	v1.16b, v1.16b, v0.16b
               	zip1	v0.16b, v3.16b, v2.16b
               	str	q0, [x6]
               	zip2	v0.16b, v3.16b, v2.16b
               	str	q0, [x6, #0x10]
               	zip1	v0.16b, v4.16b, v1.16b
               	str	q0, [x6, #0x20]
               	zip2	v0.16b, v4.16b, v1.16b
               	str	q0, [x6, #0x30]
               	add	x2, x6, #0x40
               	add	x1, sp, #0x970
               	sub	x0, x29, #0x3, lsl #12  // =0x3000
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	sub	x0, x29, #0x3, lsl #12  // =0x3000
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x2, #0x20]
               	ldp	x16, x17, [x0, #0x30]
               	stp	x16, x17, [x2, #0x30]
               	add	x1, sp, #0x930
               	add	x0, sp, #0xa30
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
               	add	x2, sp, #0xa30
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
               	add	x4, sp, #0x8f0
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
               	add	x4, sp, #0x930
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
               	str	d2, [sp, #0x4430]
               	str	d1, [sp, #0x4438]
               	ldrh	w0, [x2, #0x2]
               	ldrh	w1, [x2, #0x4]
               	ldrh	w3, [x2, #0x6]
               	ldrh	w4, [x2, #0x8]
               	ldrh	w5, [x2, #0xa]
               	ldrh	w6, [x2, #0xc]
               	ldrh	w7, [x2, #0xe]
               	ldrh	w8, [x2, #0x10]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	strh	w0, [x17, #0x440]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	strh	w1, [x17, #0x442]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	strh	w3, [x17, #0x444]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	strh	w4, [x17, #0x446]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	strh	w5, [x17, #0x448]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	strh	w6, [x17, #0x44a]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	strh	w7, [x17, #0x44c]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	strh	w8, [x17, #0x44e]
               	ldrsh	x3, [x2, #0x6]
               	ldr	x16, [sp, #0x4170]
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
               	ldr	x16, [sp, #0x4168]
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
               	str	x4, [sp, #0x4450]
               	str	x3, [sp, #0x4458]
               	add	x1, sp, #0x4, lsl #12   // =0x4000
               	add	x1, x1, #0x430
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x470
               	str	x4, [sp, #0x4170]
               	str	x3, [sp, #0x4168]
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x3, x2, #0xa
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x470
               	add	x2, x0, x1, lsl #3
               	ldrsh	x0, [x3, x1, lsl #1]
               	strh	w0, [x2, #0x6]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	add	x1, sp, #0x4, lsl #12   // =0x4000
               	add	x1, x1, #0x470
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x460
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x1, sp, #0x4, lsl #12   // =0x4000
               	add	x1, x1, #0x460
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x730
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	d1, [sp, #0x4460]
               	ldr	d0, [sp, #0x4468]
               	zip1	v0.4h, v1.4h, v0.4h
               	str	d0, [x9]
               	ldr	d1, [sp, #0x4730]
               	ldr	d0, [sp, #0x4738]
               	zip2	v0.4h, v1.4h, v0.4h
               	str	d0, [x9, #0x8]
               	add	x2, x9, #0x10
               	add	x1, sp, #0x4, lsl #12   // =0x4000
               	add	x1, x1, #0x450
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x740
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x740
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	add	x1, sp, #0x4, lsl #12   // =0x4000
               	add	x1, x1, #0x440
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x480
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x2, x9, #0x20
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x480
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
               	add	x4, sp, #0x4, lsl #12   // =0x4000
               	add	x4, x4, #0x430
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
               	add	x4, sp, #0x4, lsl #12   // =0x4000
               	add	x4, x4, #0x440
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
               	ldr	x16, [sp, #0x4188]
               	and	x2, x16, #0xffffffffffff0000
               	and	x0, x0, #0xffff
               	orr	x3, x2, x0
               	ldrsh	x0, [x1, #0x2]
               	ldr	x16, [sp, #0x4180]
               	and	x2, x16, #0xffffffffffff0000
               	and	x0, x0, #0xffff
               	orr	x5, x2, x0
               	ldrsh	x0, [x1, #0x4]
               	ldr	x16, [sp, #0x4178]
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
               	str	x21, [sp, #0x4a00]
               	str	x15, [sp, #0x4a08]
               	str	x14, [sp, #0x4a10]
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
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	strh	w0, [x17, #0xa18]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	strh	w2, [x17, #0xa1a]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	strh	w3, [x17, #0xa1c]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	strh	w5, [x17, #0xa1e]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	strh	w6, [x17, #0xa20]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	strh	w7, [x17, #0xa22]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	strh	w8, [x17, #0xa24]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	strh	w9, [x17, #0xa26]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	strh	w10, [x17, #0xa28]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	strh	w11, [x17, #0xa2a]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	strh	w12, [x17, #0xa2c]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	strh	w13, [x17, #0xa2e]
               	ldrsh	x3, [x1, #0x6]
               	ldr	x16, [sp, #0x41a0]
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
               	ldr	x16, [sp, #0x4198]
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
               	ldr	x16, [sp, #0x4190]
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
               	str	x6, [sp, #0x4a30]
               	str	x5, [sp, #0x4a38]
               	str	x3, [sp, #0x4a40]
               	add	x2, sp, #0x4, lsl #12   // =0x4000
               	add	x2, x2, #0xa00
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0xa48
               	str	x21, [sp, #0x4188]
               	str	x15, [sp, #0x4180]
               	str	x14, [sp, #0x4178]
               	str	x6, [sp, #0x41a0]
               	str	x5, [sp, #0x4198]
               	str	x3, [sp, #0x4190]
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldr	x16, [x2, #0x10]
               	str	x16, [x0, #0x10]
               	add	x3, x1, #0xa
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0xa48
               	add	x2, x0, x1, lsl #3
               	ldrsh	x0, [x3, x1, lsl #1]
               	strh	w0, [x2, #0x6]
               	add	x1, x1, #0x1
               	cmp	w1, #0x3
               	b.lt	<addr>
               	add	x16, sp, #0x4, lsl #12  // =0x4000
               	ldrh	w0, [x16, #0xa48]
               	add	x16, sp, #0x4, lsl #12  // =0x4000
               	ldrh	w6, [x16, #0xa4a]
               	add	x16, sp, #0x4, lsl #12  // =0x4000
               	ldrh	w9, [x16, #0xa4c]
               	add	x16, sp, #0x4, lsl #12  // =0x4000
               	ldrh	w12, [x16, #0xa4e]
               	add	x16, sp, #0x4, lsl #12  // =0x4000
               	ldrh	w2, [x16, #0xa50]
               	add	x16, sp, #0x4, lsl #12  // =0x4000
               	ldrh	w5, [x16, #0xa52]
               	add	x16, sp, #0x4, lsl #12  // =0x4000
               	ldrh	w8, [x16, #0xa54]
               	add	x16, sp, #0x4, lsl #12  // =0x4000
               	ldrh	w11, [x16, #0xa56]
               	add	x16, sp, #0x4, lsl #12  // =0x4000
               	ldrh	w1, [x16, #0xa58]
               	add	x16, sp, #0x4, lsl #12  // =0x4000
               	ldrh	w3, [x16, #0xa5a]
               	add	x16, sp, #0x4, lsl #12  // =0x4000
               	ldrh	w7, [x16, #0xa5c]
               	add	x16, sp, #0x4, lsl #12  // =0x4000
               	ldrh	w10, [x16, #0xa5e]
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
               	add	x1, sp, #0x4, lsl #12   // =0x4000
               	add	x1, x1, #0xa30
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
               	add	x1, sp, #0x4, lsl #12   // =0x4000
               	add	x1, x1, #0xa18
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0xa60
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	add	x2, x4, #0x30
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0xa60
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
               	add	x4, sp, #0x4, lsl #12   // =0x4000
               	add	x4, x4, #0xa00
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
               	add	x4, sp, #0x4, lsl #12   // =0x4000
               	add	x4, x4, #0xa18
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
               	str	d6, [sp, #0x51e0]
               	str	d5, [sp, #0x51e8]
               	str	d3, [sp, #0x51f0]
               	str	d1, [sp, #0x51f8]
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
               	ldr	x16, [sp, #0x41c0]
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
               	ldr	x16, [sp, #0x41b8]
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
               	ldr	x16, [sp, #0x41b0]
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
               	ldr	x16, [sp, #0x41a8]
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
               	str	x7, [sp, #0x5220]
               	str	x5, [sp, #0x5228]
               	str	x4, [sp, #0x5230]
               	str	x2, [sp, #0x5238]
               	sub	x1, x29, #0x940
               	sub	x0, x29, #0x8c0
               	str	x7, [sp, #0x41c0]
               	str	x5, [sp, #0x41b8]
               	str	x4, [sp, #0x41b0]
               	str	x2, [sp, #0x41a8]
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
               	ldr	d1, [sp, #0x5240]
               	ldr	d0, [sp, #0x5250]
               	zip1	v3.4h, v1.4h, v0.4h
               	ldr	d1, [sp, #0x58e0]
               	ldr	d0, [sp, #0x58f0]
               	zip2	v4.4h, v1.4h, v0.4h
               	ldr	d1, [sp, #0x58e8]
               	ldr	d0, [sp, #0x58f8]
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
               	ldr	q3, [x1]
               	ldr	q1, [x1, #0x10]
               	uzp1	v2.8h, v3.8h, v1.8h
               	str	q2, [sp, #0x2b60]
               	uzp2	v1.8h, v3.8h, v1.8h
               	str	q1, [sp, #0x2b70]
               	str	q2, [sp, #0xa70]
               	str	q1, [sp, #0xa80]
               	add	x2, x1, #0x2
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x230
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x2, sp, #0x2, lsl #12   // =0x2000
               	add	x2, x2, #0x230
               	add	x0, sp, #0xab0
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldrsh	x0, [x1, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xb80]
               	ldrsh	x0, [x1, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xb82]
               	ldrsh	x0, [x1, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xb84]
               	ldrsh	x0, [x1, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xb86]
               	ldrsh	x0, [x1, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xb88]
               	ldrsh	x0, [x1, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xb8a]
               	ldrsh	x0, [x1, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xb8c]
               	ldrsh	x0, [x1, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xb8e]
               	ldrsh	x0, [x1, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xb90]
               	ldrsh	x0, [x1, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xb92]
               	ldrsh	x0, [x1, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xb94]
               	ldrsh	x0, [x1, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xb96]
               	ldrsh	x0, [x1, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xb98]
               	ldrsh	x0, [x1, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xb9a]
               	ldrsh	x0, [x1, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xb9c]
               	ldrsh	x0, [x1, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xb9e]
               	ldr	q0, [sp, #0x2b80]
               	ldr	q1, [sp, #0x2b90]
               	str	q0, [sp, #0xaf0]
               	str	q1, [sp, #0xb00]
               	add	x2, sp, #0xa70
               	add	x0, sp, #0xb10
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x3, x1, #0xa
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0xb10
               	add	x2, x0, x1, lsl #4
               	ldrsh	x0, [x3, x1, lsl #1]
               	strh	w0, [x2, #0xe]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	add	x1, sp, #0xb10
               	add	x0, sp, #0xb30
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x1, sp, #0xb30
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xba0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldr	q1, [sp, #0xb30]
               	ldr	q0, [sp, #0xb40]
               	zip1	v0.8h, v1.8h, v0.8h
               	str	q0, [x4]
               	ldr	q1, [sp, #0x2ba0]
               	ldr	q0, [sp, #0x2bb0]
               	zip2	v0.8h, v1.8h, v0.8h
               	str	q0, [x4, #0x10]
               	add	x2, x4, #0x20
               	add	x1, sp, #0xaf0
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xbc0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xbc0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	add	x1, sp, #0xab0
               	add	x0, sp, #0xb50
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x2, x4, #0x40
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0xb50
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
               	add	x0, sp, #0xa70
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	add	x0, sp, #0xab0
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x1, #0x0                // =0
               	add	x3, sp, #0x2, lsl #12   // =0x2000
               	add	x3, x3, #0xbe0
               	add	x0, x1, x1, lsl #1
               	ldrsh	x0, [x2, x0, lsl #1]
               	strh	w0, [x3, x1, lsl #1]
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xbe0
               	add	x3, x0, #0x10
               	add	x0, x1, x1, lsl #1
               	add	x0, x0, #0x1
               	ldrsh	x0, [x2, x0, lsl #1]
               	strh	w0, [x3, x1, lsl #1]
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xbe0
               	add	x3, x0, #0x20
               	add	x0, x1, x1, lsl #1
               	add	x0, x0, #0x2
               	ldrsh	x0, [x2, x0, lsl #1]
               	strh	w0, [x3, x1, lsl #1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x8
               	b.lt	<addr>
               	ldr	q0, [sp, #0x2be0]
               	ldr	q1, [sp, #0x2bf0]
               	ldr	q2, [sp, #0x2c00]
               	str	q0, [sp, #0xa70]
               	str	q1, [sp, #0xa80]
               	str	q2, [sp, #0xa90]
               	add	x1, x2, #0x2
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x250
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x250
               	add	x0, sp, #0xab0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldrsh	x0, [x2, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xc10]
               	ldrsh	x0, [x2, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xc12]
               	ldrsh	x0, [x2, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xc14]
               	ldrsh	x0, [x2, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xc16]
               	ldrsh	x0, [x2, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xc18]
               	ldrsh	x0, [x2, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xc1a]
               	ldrsh	x0, [x2, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xc1c]
               	ldrsh	x0, [x2, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xc1e]
               	ldrsh	x0, [x2, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xc20]
               	ldrsh	x0, [x2, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xc22]
               	ldrsh	x0, [x2, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xc24]
               	ldrsh	x0, [x2, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xc26]
               	ldrsh	x0, [x2, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xc28]
               	ldrsh	x0, [x2, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xc2a]
               	ldrsh	x0, [x2, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xc2c]
               	ldrsh	x0, [x2, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xc2e]
               	ldrsh	x0, [x2, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xc30]
               	ldrsh	x0, [x2, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xc32]
               	ldrsh	x0, [x2, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xc34]
               	ldrsh	x0, [x2, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xc36]
               	ldrsh	x0, [x2, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xc38]
               	ldrsh	x0, [x2, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xc3a]
               	ldrsh	x0, [x2, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xc3c]
               	ldrsh	x0, [x2, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xc3e]
               	ldr	q0, [sp, #0x2c10]
               	ldr	q1, [sp, #0x2c20]
               	ldr	q2, [sp, #0x2c30]
               	str	q0, [sp, #0xb70]
               	str	q1, [sp, #0xb80]
               	str	q2, [sp, #0xb90]
               	add	x1, sp, #0xa70
               	add	x0, sp, #0xba0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x3, x2, #0xa
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0xba0
               	add	x2, x0, x1, lsl #4
               	ldrsh	x0, [x3, x1, lsl #1]
               	strh	w0, [x2, #0xe]
               	add	x1, x1, #0x1
               	cmp	w1, #0x3
               	b.lt	<addr>
               	add	x1, sp, #0xba0
               	add	x0, sp, #0xbd0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x1, sp, #0xbd0
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xc40
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	mov	x1, #0x0                // =0
               	add	x2, x1, x1, lsl #1
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xc40
               	ldrsh	x0, [x0, x1, lsl #1]
               	strh	w0, [x4, x2, lsl #1]
               	add	x0, x1, x1, lsl #1
               	add	x2, x0, #0x1
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xc40
               	add	x0, x0, #0x10
               	ldrsh	x0, [x0, x1, lsl #1]
               	strh	w0, [x4, x2, lsl #1]
               	add	x0, x1, x1, lsl #1
               	add	x2, x0, #0x2
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xc40
               	add	x0, x0, #0x20
               	ldrsh	x0, [x0, x1, lsl #1]
               	strh	w0, [x4, x2, lsl #1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x8
               	b.lt	<addr>
               	add	x2, x4, #0x30
               	add	x1, sp, #0xb70
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xc70
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xc70
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x2, #0x20]
               	add	x1, sp, #0xab0
               	add	x0, sp, #0xc00
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x2, x4, #0x60
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0xc00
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
               	add	x0, sp, #0xa70
               	mov	x1, #0x30               // =48
               	bl	<addr>
               	add	x0, sp, #0xab0
               	mov	x1, #0x30               // =48
               	bl	<addr>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	ldr	q1, [x4]
               	ldr	q0, [x4, #0x10]
               	ldr	q3, [x4, #0x20]
               	ldr	q2, [x4, #0x30]
               	uzp1	v6.8h, v1.8h, v0.8h
               	uzp2	v7.8h, v1.8h, v0.8h
               	uzp1	v1.8h, v3.8h, v2.8h
               	uzp2	v4.8h, v3.8h, v2.8h
               	uzp1	v5.8h, v6.8h, v1.8h
               	str	q5, [sp, #0x2ca0]
               	uzp1	v3.8h, v7.8h, v4.8h
               	str	q3, [sp, #0x2cb0]
               	uzp2	v2.8h, v6.8h, v1.8h
               	str	q2, [sp, #0x2cc0]
               	uzp2	v1.8h, v7.8h, v4.8h
               	str	q1, [sp, #0x2cd0]
               	str	q5, [sp, #0xa70]
               	str	q3, [sp, #0xa80]
               	str	q2, [sp, #0xa90]
               	str	q1, [sp, #0xaa0]
               	add	x1, x4, #0x2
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
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x280
               	add	x0, sp, #0xab0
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
               	add	x1, x1, #0xce0
               	add	x2, x1, x0, lsl #4
               	ldrsh	x1, [x3, x0, lsl #1]
               	strh	w1, [x2]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0xce0
               	add	x2, x1, x0, lsl #4
               	ldrsh	x1, [x3, x0, lsl #1]
               	strh	w1, [x2, #0x2]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0xce0
               	add	x2, x1, x0, lsl #4
               	ldrsh	x1, [x3, x0, lsl #1]
               	strh	w1, [x2, #0x4]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0xce0
               	add	x2, x1, x0, lsl #4
               	ldrsh	x1, [x3, x0, lsl #1]
               	strh	w1, [x2, #0x6]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0xce0
               	add	x2, x1, x0, lsl #4
               	ldrsh	x1, [x3, x0, lsl #1]
               	strh	w1, [x2, #0x8]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0xce0
               	add	x2, x1, x0, lsl #4
               	ldrsh	x1, [x3, x0, lsl #1]
               	strh	w1, [x2, #0xa]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0xce0
               	add	x2, x1, x0, lsl #4
               	ldrsh	x1, [x3, x0, lsl #1]
               	strh	w1, [x2, #0xc]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0xce0
               	add	x2, x1, x0, lsl #4
               	ldrsh	x1, [x3, x0, lsl #1]
               	strh	w1, [x2, #0xe]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	ldr	q0, [sp, #0x2ce0]
               	ldr	q1, [sp, #0x2cf0]
               	ldr	q2, [sp, #0x2d00]
               	ldr	q3, [sp, #0x2d10]
               	str	q0, [sp, #0xc30]
               	str	q1, [sp, #0xc40]
               	str	q2, [sp, #0xc50]
               	str	q3, [sp, #0xc60]
               	add	x1, sp, #0xa70
               	add	x0, sp, #0xc70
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
               	add	x0, sp, #0xc70
               	add	x2, x0, x1, lsl #4
               	ldrsh	x0, [x3, x1, lsl #1]
               	strh	w0, [x2, #0xe]
               	add	x1, x1, #0x1
               	cmp	w1, #0x4
               	b.lt	<addr>
               	add	x1, sp, #0xc70
               	add	x0, sp, #0xcb0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x1, sp, #0xcb0
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xd20
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	ldr	q1, [sp, #0xcb0]
               	ldr	q0, [sp, #0xcd0]
               	zip1	v3.8h, v1.8h, v0.8h
               	ldr	q1, [sp, #0x2d20]
               	ldr	q0, [sp, #0x2d40]
               	zip2	v4.8h, v1.8h, v0.8h
               	ldr	q1, [sp, #0x2d30]
               	ldr	q0, [sp, #0x2d50]
               	zip1	v2.8h, v1.8h, v0.8h
               	zip2	v1.8h, v1.8h, v0.8h
               	zip1	v0.8h, v3.8h, v2.8h
               	str	q0, [x5]
               	zip2	v0.8h, v3.8h, v2.8h
               	str	q0, [x5, #0x10]
               	zip1	v0.8h, v4.8h, v1.8h
               	str	q0, [x5, #0x20]
               	zip2	v0.8h, v4.8h, v1.8h
               	str	q0, [x5, #0x30]
               	add	x2, x5, #0x40
               	add	x1, sp, #0xc30
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xd60
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xd60
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x2, #0x20]
               	ldp	x16, x17, [x0, #0x30]
               	stp	x16, x17, [x2, #0x30]
               	add	x1, sp, #0xab0
               	add	x0, sp, #0xcf0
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
               	add	x0, sp, #0xcf0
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
               	add	x0, sp, #0xa70
               	mov	x1, #0x40               // =64
               	bl	<addr>
               	add	x0, sp, #0xab0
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
               	str	d2, [sp, #0x5650]
               	str	d1, [sp, #0x5658]
               	ldrh	w0, [x2, #0x2]
               	ldrh	w1, [x2, #0x4]
               	ldrh	w3, [x2, #0x6]
               	ldrh	w4, [x2, #0x8]
               	ldrh	w5, [x2, #0xa]
               	ldrh	w6, [x2, #0xc]
               	ldrh	w7, [x2, #0xe]
               	ldrh	w8, [x2, #0x10]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	strh	w0, [x17, #0x670]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	strh	w1, [x17, #0x672]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	strh	w3, [x17, #0x674]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	strh	w4, [x17, #0x676]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	strh	w5, [x17, #0x678]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	strh	w6, [x17, #0x67a]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	strh	w7, [x17, #0x67c]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	strh	w8, [x17, #0x67e]
               	ldrh	w1, [x2, #0x6]
               	ldr	x16, [sp, #0x41d0]
               	and	x0, x16, #0xffffffffffff0000
               	orr	x0, x0, x1
               	and	x0, x0, #0xffffffff0000ffff
               	orr	x0, x0, x1, lsl #16
               	and	x0, x0, #0xffff0000ffffffff
               	orr	x0, x0, x1, lsl #32
               	and	x0, x0, #0xffffffffffff
               	orr	x4, x0, x1, lsl #48
               	ldrh	w1, [x2, #0x8]
               	ldr	x16, [sp, #0x41c8]
               	and	x0, x16, #0xffffffffffff0000
               	orr	x0, x0, x1
               	and	x0, x0, #0xffffffff0000ffff
               	orr	x0, x0, x1, lsl #16
               	and	x0, x0, #0xffff0000ffffffff
               	orr	x0, x0, x1, lsl #32
               	and	x0, x0, #0xffffffffffff
               	orr	x3, x0, x1, lsl #48
               	str	x4, [sp, #0x4490]
               	str	x3, [sp, #0x4498]
               	sub	x1, x29, #0x4d0
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x4b0
               	str	x4, [sp, #0x41d0]
               	str	x3, [sp, #0x41c8]
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x3, x2, #0xa
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x4b0
               	add	x2, x0, x1, lsl #3
               	ldrh	w0, [x3, x1, lsl #1]
               	strh	w0, [x2, #0x6]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	add	x1, sp, #0x4, lsl #12   // =0x4000
               	add	x1, x1, #0x4b0
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x4a0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x1, sp, #0x4, lsl #12   // =0x4000
               	add	x1, x1, #0x4a0
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x750
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	d1, [sp, #0x44a0]
               	ldr	d0, [sp, #0x44a8]
               	zip1	v0.4h, v1.4h, v0.4h
               	str	d0, [x9]
               	ldr	d1, [sp, #0x4750]
               	ldr	d0, [sp, #0x4758]
               	zip2	v0.4h, v1.4h, v0.4h
               	str	d0, [x9, #0x8]
               	add	x2, x9, #0x10
               	add	x1, sp, #0x4, lsl #12   // =0x4000
               	add	x1, x1, #0x490
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x760
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x760
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	sub	x1, x29, #0x4b0
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x4c0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x2, x9, #0x20
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x4c0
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
               	ldr	x16, [sp, #0x41e8]
               	and	x1, x16, #0xffffffffffff0000
               	orr	x3, x1, x2
               	ldrh	w2, [x0, #0x2]
               	ldr	x16, [sp, #0x41e0]
               	and	x1, x16, #0xffffffffffff0000
               	orr	x5, x1, x2
               	ldrh	w2, [x0, #0x4]
               	ldr	x16, [sp, #0x41d8]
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
               	str	x21, [sp, #0x5648]
               	str	x15, [sp, #0x5650]
               	str	x14, [sp, #0x5658]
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
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	strh	w1, [x17, #0x668]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	strh	w2, [x17, #0x66a]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	strh	w3, [x17, #0x66c]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	strh	w5, [x17, #0x66e]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	strh	w6, [x17, #0x670]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	strh	w7, [x17, #0x672]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	strh	w8, [x17, #0x674]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	strh	w9, [x17, #0x676]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	strh	w10, [x17, #0x678]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	strh	w11, [x17, #0x67a]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	strh	w12, [x17, #0x67c]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	strh	w13, [x17, #0x67e]
               	ldrh	w2, [x0, #0x6]
               	ldr	x16, [sp, #0x4200]
               	and	x1, x16, #0xffffffffffff0000
               	orr	x1, x1, x2
               	and	x1, x1, #0xffffffff0000ffff
               	orr	x1, x1, x2, lsl #16
               	and	x1, x1, #0xffff0000ffffffff
               	orr	x1, x1, x2, lsl #32
               	and	x1, x1, #0xffffffffffff
               	orr	x6, x1, x2, lsl #48
               	ldrh	w2, [x0, #0x8]
               	ldr	x16, [sp, #0x41f8]
               	and	x1, x16, #0xffffffffffff0000
               	orr	x1, x1, x2
               	and	x1, x1, #0xffffffff0000ffff
               	orr	x1, x1, x2, lsl #16
               	and	x1, x1, #0xffff0000ffffffff
               	orr	x1, x1, x2, lsl #32
               	and	x1, x1, #0xffffffffffff
               	orr	x5, x1, x2, lsl #48
               	ldrh	w2, [x0, #0xa]
               	ldr	x16, [sp, #0x41f0]
               	and	x1, x16, #0xffffffffffff0000
               	orr	x1, x1, x2
               	and	x1, x1, #0xffffffff0000ffff
               	orr	x1, x1, x2, lsl #16
               	and	x1, x1, #0xffff0000ffffffff
               	orr	x1, x1, x2, lsl #32
               	and	x1, x1, #0xffffffffffff
               	orr	x3, x1, x2, lsl #48
               	str	x6, [sp, #0x4a78]
               	str	x5, [sp, #0x4a80]
               	str	x3, [sp, #0x4a88]
               	sub	x2, x29, #0x4d8
               	add	x1, sp, #0x4, lsl #12   // =0x4000
               	add	x1, x1, #0xa90
               	str	x21, [sp, #0x41e8]
               	str	x15, [sp, #0x41e0]
               	str	x14, [sp, #0x41d8]
               	str	x6, [sp, #0x4200]
               	str	x5, [sp, #0x41f8]
               	str	x3, [sp, #0x41f0]
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldr	x16, [x2, #0x10]
               	str	x16, [x1, #0x10]
               	add	x3, x0, #0xa
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0xa90
               	add	x2, x0, x1, lsl #3
               	ldrh	w0, [x3, x1, lsl #1]
               	strh	w0, [x2, #0x6]
               	add	x1, x1, #0x1
               	cmp	w1, #0x3
               	b.lt	<addr>
               	add	x16, sp, #0x4, lsl #12  // =0x4000
               	ldrh	w0, [x16, #0xa90]
               	add	x16, sp, #0x4, lsl #12  // =0x4000
               	ldrh	w6, [x16, #0xa92]
               	add	x16, sp, #0x4, lsl #12  // =0x4000
               	ldrh	w9, [x16, #0xa94]
               	add	x16, sp, #0x4, lsl #12  // =0x4000
               	ldrh	w12, [x16, #0xa96]
               	add	x16, sp, #0x4, lsl #12  // =0x4000
               	ldrh	w2, [x16, #0xa98]
               	add	x16, sp, #0x4, lsl #12  // =0x4000
               	ldrh	w5, [x16, #0xa9a]
               	add	x16, sp, #0x4, lsl #12  // =0x4000
               	ldrh	w8, [x16, #0xa9c]
               	add	x16, sp, #0x4, lsl #12  // =0x4000
               	ldrh	w11, [x16, #0xa9e]
               	add	x16, sp, #0x4, lsl #12  // =0x4000
               	ldrh	w1, [x16, #0xaa0]
               	add	x16, sp, #0x4, lsl #12  // =0x4000
               	ldrh	w3, [x16, #0xaa2]
               	add	x16, sp, #0x4, lsl #12  // =0x4000
               	ldrh	w7, [x16, #0xaa4]
               	add	x16, sp, #0x4, lsl #12  // =0x4000
               	ldrh	w10, [x16, #0xaa6]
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
               	add	x1, sp, #0x4, lsl #12   // =0x4000
               	add	x1, x1, #0xa78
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
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0xaa8
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	add	x2, x4, #0x30
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0xaa8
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
               	str	d6, [sp, #0x5640]
               	str	d5, [sp, #0x5648]
               	str	d3, [sp, #0x5650]
               	str	d1, [sp, #0x5658]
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
               	ldr	x16, [sp, #0x4220]
               	and	x0, x16, #0xffffffffffff0000
               	orr	x0, x0, x1
               	and	x0, x0, #0xffffffff0000ffff
               	orr	x0, x0, x1, lsl #16
               	and	x0, x0, #0xffff0000ffffffff
               	orr	x0, x0, x1, lsl #32
               	and	x0, x0, #0xffffffffffff
               	orr	x7, x0, x1, lsl #48
               	ldrh	w1, [x2, #0x8]
               	ldr	x16, [sp, #0x4218]
               	and	x0, x16, #0xffffffffffff0000
               	orr	x0, x0, x1
               	and	x0, x0, #0xffffffff0000ffff
               	orr	x0, x0, x1, lsl #16
               	and	x0, x0, #0xffff0000ffffffff
               	orr	x0, x0, x1, lsl #32
               	and	x0, x0, #0xffffffffffff
               	orr	x5, x0, x1, lsl #48
               	ldrh	w1, [x2, #0xa]
               	ldr	x16, [sp, #0x4210]
               	and	x0, x16, #0xffffffffffff0000
               	orr	x0, x0, x1
               	and	x0, x0, #0xffffffff0000ffff
               	orr	x0, x0, x1, lsl #16
               	and	x0, x0, #0xffff0000ffffffff
               	orr	x0, x0, x1, lsl #32
               	and	x0, x0, #0xffffffffffff
               	orr	x4, x0, x1, lsl #48
               	ldrh	w1, [x2, #0xc]
               	ldr	x16, [sp, #0x4208]
               	and	x0, x16, #0xffffffffffff0000
               	orr	x0, x0, x1
               	and	x0, x0, #0xffffffff0000ffff
               	orr	x0, x0, x1, lsl #16
               	and	x0, x0, #0xffff0000ffffffff
               	orr	x0, x0, x1, lsl #32
               	and	x0, x0, #0xffffffffffff
               	orr	x3, x0, x1, lsl #48
               	str	x7, [sp, #0x52a0]
               	str	x5, [sp, #0x52a8]
               	str	x4, [sp, #0x52b0]
               	str	x3, [sp, #0x52b8]
               	sub	x1, x29, #0x4e0
               	sub	x0, x29, #0x840
               	str	x7, [sp, #0x4220]
               	str	x5, [sp, #0x4218]
               	str	x4, [sp, #0x4210]
               	str	x3, [sp, #0x4208]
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
               	ldr	d1, [sp, #0x52c0]
               	ldr	d0, [sp, #0x52d0]
               	zip1	v3.4h, v1.4h, v0.4h
               	ldr	d1, [sp, #0x5920]
               	ldr	d0, [sp, #0x5930]
               	zip2	v4.4h, v1.4h, v0.4h
               	ldr	d1, [sp, #0x5928]
               	ldr	d0, [sp, #0x5938]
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
               	ldr	q3, [x1]
               	ldr	q1, [x1, #0x10]
               	uzp1	v2.8h, v3.8h, v1.8h
               	str	q2, [sp, #0x2da0]
               	uzp2	v1.8h, v3.8h, v1.8h
               	str	q1, [sp, #0x2db0]
               	str	q2, [sp, #0xa70]
               	str	q1, [sp, #0xa80]
               	add	x2, x1, #0x2
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x2c0
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x2, sp, #0x2, lsl #12   // =0x2000
               	add	x2, x2, #0x2c0
               	add	x0, sp, #0xab0
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldrh	w0, [x1, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xdc0]
               	ldrh	w0, [x1, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xdc2]
               	ldrh	w0, [x1, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xdc4]
               	ldrh	w0, [x1, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xdc6]
               	ldrh	w0, [x1, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xdc8]
               	ldrh	w0, [x1, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xdca]
               	ldrh	w0, [x1, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xdcc]
               	ldrh	w0, [x1, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xdce]
               	ldrh	w0, [x1, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xdd0]
               	ldrh	w0, [x1, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xdd2]
               	ldrh	w0, [x1, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xdd4]
               	ldrh	w0, [x1, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xdd6]
               	ldrh	w0, [x1, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xdd8]
               	ldrh	w0, [x1, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xdda]
               	ldrh	w0, [x1, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xddc]
               	ldrh	w0, [x1, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xdde]
               	ldr	q0, [sp, #0x2dc0]
               	ldr	q1, [sp, #0x2dd0]
               	str	q0, [sp, #0xd30]
               	str	q1, [sp, #0xd40]
               	add	x2, sp, #0xa70
               	add	x0, sp, #0xd50
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x3, x1, #0xa
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0xd50
               	add	x2, x0, x1, lsl #4
               	ldrh	w0, [x3, x1, lsl #1]
               	strh	w0, [x2, #0xe]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	add	x1, sp, #0xd50
               	add	x0, sp, #0xd70
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x1, sp, #0xd70
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xde0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldr	q1, [sp, #0xd70]
               	ldr	q0, [sp, #0xd80]
               	zip1	v0.8h, v1.8h, v0.8h
               	str	q0, [x4]
               	ldr	q1, [sp, #0x2de0]
               	ldr	q0, [sp, #0x2df0]
               	zip2	v0.8h, v1.8h, v0.8h
               	str	q0, [x4, #0x10]
               	add	x2, x4, #0x20
               	add	x1, sp, #0xd30
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xe00
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xe00
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	add	x1, sp, #0xab0
               	add	x0, sp, #0xd90
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x2, x4, #0x40
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0xd90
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
               	add	x0, sp, #0xa70
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	add	x0, sp, #0xab0
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x1, #0x0                // =0
               	add	x3, sp, #0x2, lsl #12   // =0x2000
               	add	x3, x3, #0xe20
               	add	x0, x1, x1, lsl #1
               	ldrh	w0, [x2, x0, lsl #1]
               	strh	w0, [x3, x1, lsl #1]
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xe20
               	add	x3, x0, #0x10
               	add	x0, x1, x1, lsl #1
               	add	x0, x0, #0x1
               	ldrh	w0, [x2, x0, lsl #1]
               	strh	w0, [x3, x1, lsl #1]
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xe20
               	add	x3, x0, #0x20
               	add	x0, x1, x1, lsl #1
               	add	x0, x0, #0x2
               	ldrh	w0, [x2, x0, lsl #1]
               	strh	w0, [x3, x1, lsl #1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x8
               	b.lt	<addr>
               	ldr	q0, [sp, #0x2e20]
               	ldr	q1, [sp, #0x2e30]
               	ldr	q2, [sp, #0x2e40]
               	str	q0, [sp, #0xa70]
               	str	q1, [sp, #0xa80]
               	str	q2, [sp, #0xa90]
               	add	x1, x2, #0x2
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x2e0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x2e0
               	add	x0, sp, #0xab0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldrh	w0, [x2, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xe50]
               	ldrh	w0, [x2, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xe52]
               	ldrh	w0, [x2, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xe54]
               	ldrh	w0, [x2, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xe56]
               	ldrh	w0, [x2, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xe58]
               	ldrh	w0, [x2, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xe5a]
               	ldrh	w0, [x2, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xe5c]
               	ldrh	w0, [x2, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xe5e]
               	ldrh	w0, [x2, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xe60]
               	ldrh	w0, [x2, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xe62]
               	ldrh	w0, [x2, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xe64]
               	ldrh	w0, [x2, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xe66]
               	ldrh	w0, [x2, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xe68]
               	ldrh	w0, [x2, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xe6a]
               	ldrh	w0, [x2, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xe6c]
               	ldrh	w0, [x2, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xe6e]
               	ldrh	w0, [x2, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xe70]
               	ldrh	w0, [x2, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xe72]
               	ldrh	w0, [x2, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xe74]
               	ldrh	w0, [x2, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xe76]
               	ldrh	w0, [x2, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xe78]
               	ldrh	w0, [x2, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xe7a]
               	ldrh	w0, [x2, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xe7c]
               	ldrh	w0, [x2, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w0, [x17, #0xe7e]
               	ldr	q0, [sp, #0x2e50]
               	ldr	q1, [sp, #0x2e60]
               	ldr	q2, [sp, #0x2e70]
               	str	q0, [sp, #0xdb0]
               	str	q1, [sp, #0xdc0]
               	str	q2, [sp, #0xdd0]
               	add	x1, sp, #0xa70
               	add	x0, sp, #0xde0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x3, x2, #0xa
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0xde0
               	add	x2, x0, x1, lsl #4
               	ldrh	w0, [x3, x1, lsl #1]
               	strh	w0, [x2, #0xe]
               	add	x1, x1, #0x1
               	cmp	w1, #0x3
               	b.lt	<addr>
               	add	x1, sp, #0xde0
               	add	x0, sp, #0xe10
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x1, sp, #0xe10
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xe80
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	mov	x1, #0x0                // =0
               	add	x2, x1, x1, lsl #1
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xe80
               	ldrh	w0, [x0, x1, lsl #1]
               	strh	w0, [x4, x2, lsl #1]
               	add	x0, x1, x1, lsl #1
               	add	x2, x0, #0x1
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xe80
               	add	x0, x0, #0x10
               	ldrh	w0, [x0, x1, lsl #1]
               	strh	w0, [x4, x2, lsl #1]
               	add	x0, x1, x1, lsl #1
               	add	x2, x0, #0x2
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xe80
               	add	x0, x0, #0x20
               	ldrh	w0, [x0, x1, lsl #1]
               	strh	w0, [x4, x2, lsl #1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x8
               	b.lt	<addr>
               	add	x2, x4, #0x30
               	add	x1, sp, #0xdb0
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xeb0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xeb0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x2, #0x20]
               	add	x1, sp, #0xab0
               	add	x0, sp, #0xe40
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x2, x4, #0x60
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0xe40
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
               	add	x0, sp, #0xa70
               	mov	x1, #0x30               // =48
               	bl	<addr>
               	add	x0, sp, #0xab0
               	mov	x1, #0x30               // =48
               	bl	<addr>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	ldr	q1, [x4]
               	ldr	q0, [x4, #0x10]
               	ldr	q3, [x4, #0x20]
               	ldr	q2, [x4, #0x30]
               	uzp1	v6.8h, v1.8h, v0.8h
               	uzp2	v7.8h, v1.8h, v0.8h
               	uzp1	v1.8h, v3.8h, v2.8h
               	uzp2	v4.8h, v3.8h, v2.8h
               	uzp1	v5.8h, v6.8h, v1.8h
               	str	q5, [sp, #0x2ee0]
               	uzp1	v3.8h, v7.8h, v4.8h
               	str	q3, [sp, #0x2ef0]
               	uzp2	v2.8h, v6.8h, v1.8h
               	str	q2, [sp, #0x2f00]
               	uzp2	v1.8h, v7.8h, v4.8h
               	str	q1, [sp, #0x2f10]
               	str	q5, [sp, #0xa70]
               	str	q3, [sp, #0xa80]
               	str	q2, [sp, #0xa90]
               	str	q1, [sp, #0xaa0]
               	add	x1, x4, #0x2
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x310
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x310
               	add	x0, sp, #0xab0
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
               	add	x1, x1, #0xf20
               	add	x2, x1, x0, lsl #4
               	ldrh	w1, [x3, x0, lsl #1]
               	strh	w1, [x2]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0xf20
               	add	x2, x1, x0, lsl #4
               	ldrh	w1, [x3, x0, lsl #1]
               	strh	w1, [x2, #0x2]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0xf20
               	add	x2, x1, x0, lsl #4
               	ldrh	w1, [x3, x0, lsl #1]
               	strh	w1, [x2, #0x4]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0xf20
               	add	x2, x1, x0, lsl #4
               	ldrh	w1, [x3, x0, lsl #1]
               	strh	w1, [x2, #0x6]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0xf20
               	add	x2, x1, x0, lsl #4
               	ldrh	w1, [x3, x0, lsl #1]
               	strh	w1, [x2, #0x8]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0xf20
               	add	x2, x1, x0, lsl #4
               	ldrh	w1, [x3, x0, lsl #1]
               	strh	w1, [x2, #0xa]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0xf20
               	add	x2, x1, x0, lsl #4
               	ldrh	w1, [x3, x0, lsl #1]
               	strh	w1, [x2, #0xc]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0xf20
               	add	x2, x1, x0, lsl #4
               	ldrh	w1, [x3, x0, lsl #1]
               	strh	w1, [x2, #0xe]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	ldr	q0, [sp, #0x2f20]
               	ldr	q1, [sp, #0x2f30]
               	ldr	q2, [sp, #0x2f40]
               	ldr	q3, [sp, #0x2f50]
               	str	q0, [sp, #0xe70]
               	str	q1, [sp, #0xe80]
               	str	q2, [sp, #0xe90]
               	str	q3, [sp, #0xea0]
               	add	x1, sp, #0xa70
               	add	x0, sp, #0xeb0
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
               	add	x0, sp, #0xeb0
               	add	x2, x0, x1, lsl #4
               	ldrh	w0, [x3, x1, lsl #1]
               	strh	w0, [x2, #0xe]
               	add	x1, x1, #0x1
               	cmp	w1, #0x4
               	b.lt	<addr>
               	add	x1, sp, #0xeb0
               	add	x0, sp, #0xef0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x1, sp, #0xef0
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xf60
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	ldr	q1, [sp, #0xef0]
               	ldr	q0, [sp, #0xf10]
               	zip1	v3.8h, v1.8h, v0.8h
               	ldr	q1, [sp, #0x2f60]
               	ldr	q0, [sp, #0x2f80]
               	zip2	v4.8h, v1.8h, v0.8h
               	ldr	q1, [sp, #0x2f70]
               	ldr	q0, [sp, #0x2f90]
               	zip1	v2.8h, v1.8h, v0.8h
               	zip2	v1.8h, v1.8h, v0.8h
               	zip1	v0.8h, v3.8h, v2.8h
               	str	q0, [x5]
               	zip2	v0.8h, v3.8h, v2.8h
               	str	q0, [x5, #0x10]
               	zip1	v0.8h, v4.8h, v1.8h
               	str	q0, [x5, #0x20]
               	zip2	v0.8h, v4.8h, v1.8h
               	str	q0, [x5, #0x30]
               	add	x2, x5, #0x40
               	add	x1, sp, #0xe70
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xfa0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xfa0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x2, #0x20]
               	ldp	x16, x17, [x0, #0x30]
               	stp	x16, x17, [x2, #0x30]
               	add	x1, sp, #0xab0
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
               	add	x0, sp, #0xa70
               	mov	x1, #0x40               // =64
               	bl	<addr>
               	add	x0, sp, #0xab0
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
               	str	d2, [sp, #0x5650]
               	str	d1, [sp, #0x5658]
               	ldrh	w0, [x2, #0x2]
               	ldrh	w1, [x2, #0x4]
               	ldrh	w3, [x2, #0x6]
               	ldrh	w4, [x2, #0x8]
               	ldrh	w5, [x2, #0xa]
               	ldrh	w6, [x2, #0xc]
               	ldrh	w7, [x2, #0xe]
               	ldrh	w8, [x2, #0x10]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	strh	w0, [x17, #0x670]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	strh	w1, [x17, #0x672]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	strh	w3, [x17, #0x674]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	strh	w4, [x17, #0x676]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	strh	w5, [x17, #0x678]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	strh	w6, [x17, #0x67a]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	strh	w7, [x17, #0x67c]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	strh	w8, [x17, #0x67e]
               	ldrh	w1, [x2, #0x6]
               	ldr	x16, [sp, #0x4230]
               	and	x0, x16, #0xffffffffffff0000
               	orr	x0, x0, x1
               	and	x0, x0, #0xffffffff0000ffff
               	orr	x0, x0, x1, lsl #16
               	and	x0, x0, #0xffff0000ffffffff
               	orr	x0, x0, x1, lsl #32
               	and	x0, x0, #0xffffffffffff
               	orr	x4, x0, x1, lsl #48
               	ldrh	w1, [x2, #0x8]
               	ldr	x16, [sp, #0x4228]
               	and	x0, x16, #0xffffffffffff0000
               	orr	x0, x0, x1
               	and	x0, x0, #0xffffffff0000ffff
               	orr	x0, x0, x1, lsl #16
               	and	x0, x0, #0xffff0000ffffffff
               	orr	x0, x0, x1, lsl #32
               	and	x0, x0, #0xffffffffffff
               	orr	x3, x0, x1, lsl #48
               	str	x4, [sp, #0x44d0]
               	str	x3, [sp, #0x44d8]
               	sub	x1, x29, #0x4d0
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x4f0
               	str	x4, [sp, #0x4230]
               	str	x3, [sp, #0x4228]
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x3, x2, #0xa
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x4f0
               	add	x2, x0, x1, lsl #3
               	ldrh	w0, [x3, x1, lsl #1]
               	strh	w0, [x2, #0x6]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	add	x1, sp, #0x4, lsl #12   // =0x4000
               	add	x1, x1, #0x4f0
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x4e0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x1, sp, #0x4, lsl #12   // =0x4000
               	add	x1, x1, #0x4e0
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x770
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	d1, [sp, #0x44e0]
               	ldr	d0, [sp, #0x44e8]
               	zip1	v0.4h, v1.4h, v0.4h
               	str	d0, [x9]
               	ldr	d1, [sp, #0x4770]
               	ldr	d0, [sp, #0x4778]
               	zip2	v0.4h, v1.4h, v0.4h
               	str	d0, [x9, #0x8]
               	add	x2, x9, #0x10
               	add	x1, sp, #0x4, lsl #12   // =0x4000
               	add	x1, x1, #0x4d0
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x780
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x780
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	sub	x1, x29, #0x4b0
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x500
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x2, x9, #0x20
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x500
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
               	ldr	x16, [sp, #0x4248]
               	and	x1, x16, #0xffffffffffff0000
               	orr	x3, x1, x2
               	ldrh	w2, [x0, #0x2]
               	ldr	x16, [sp, #0x4240]
               	and	x1, x16, #0xffffffffffff0000
               	orr	x5, x1, x2
               	ldrh	w2, [x0, #0x4]
               	ldr	x16, [sp, #0x4238]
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
               	str	x21, [sp, #0x5648]
               	str	x15, [sp, #0x5650]
               	str	x14, [sp, #0x5658]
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
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	strh	w1, [x17, #0x668]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	strh	w2, [x17, #0x66a]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	strh	w3, [x17, #0x66c]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	strh	w5, [x17, #0x66e]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	strh	w6, [x17, #0x670]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	strh	w7, [x17, #0x672]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	strh	w8, [x17, #0x674]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	strh	w9, [x17, #0x676]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	strh	w10, [x17, #0x678]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	strh	w11, [x17, #0x67a]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	strh	w12, [x17, #0x67c]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	strh	w13, [x17, #0x67e]
               	ldrh	w2, [x0, #0x6]
               	ldr	x16, [sp, #0x4260]
               	and	x1, x16, #0xffffffffffff0000
               	orr	x1, x1, x2
               	and	x1, x1, #0xffffffff0000ffff
               	orr	x1, x1, x2, lsl #16
               	and	x1, x1, #0xffff0000ffffffff
               	orr	x1, x1, x2, lsl #32
               	and	x1, x1, #0xffffffffffff
               	orr	x6, x1, x2, lsl #48
               	ldrh	w2, [x0, #0x8]
               	ldr	x16, [sp, #0x4258]
               	and	x1, x16, #0xffffffffffff0000
               	orr	x1, x1, x2
               	and	x1, x1, #0xffffffff0000ffff
               	orr	x1, x1, x2, lsl #16
               	and	x1, x1, #0xffff0000ffffffff
               	orr	x1, x1, x2, lsl #32
               	and	x1, x1, #0xffffffffffff
               	orr	x5, x1, x2, lsl #48
               	ldrh	w2, [x0, #0xa]
               	ldr	x16, [sp, #0x4250]
               	and	x1, x16, #0xffffffffffff0000
               	orr	x1, x1, x2
               	and	x1, x1, #0xffffffff0000ffff
               	orr	x1, x1, x2, lsl #16
               	and	x1, x1, #0xffff0000ffffffff
               	orr	x1, x1, x2, lsl #32
               	and	x1, x1, #0xffffffffffff
               	orr	x3, x1, x2, lsl #48
               	str	x6, [sp, #0x4ac0]
               	str	x5, [sp, #0x4ac8]
               	str	x3, [sp, #0x4ad0]
               	sub	x2, x29, #0x4d8
               	add	x1, sp, #0x4, lsl #12   // =0x4000
               	add	x1, x1, #0xad8
               	str	x21, [sp, #0x4248]
               	str	x15, [sp, #0x4240]
               	str	x14, [sp, #0x4238]
               	str	x6, [sp, #0x4260]
               	str	x5, [sp, #0x4258]
               	str	x3, [sp, #0x4250]
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldr	x16, [x2, #0x10]
               	str	x16, [x1, #0x10]
               	add	x3, x0, #0xa
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0xad8
               	add	x2, x0, x1, lsl #3
               	ldrh	w0, [x3, x1, lsl #1]
               	strh	w0, [x2, #0x6]
               	add	x1, x1, #0x1
               	cmp	w1, #0x3
               	b.lt	<addr>
               	add	x16, sp, #0x4, lsl #12  // =0x4000
               	ldrh	w0, [x16, #0xad8]
               	add	x16, sp, #0x4, lsl #12  // =0x4000
               	ldrh	w6, [x16, #0xada]
               	add	x16, sp, #0x4, lsl #12  // =0x4000
               	ldrh	w9, [x16, #0xadc]
               	add	x16, sp, #0x4, lsl #12  // =0x4000
               	ldrh	w12, [x16, #0xade]
               	add	x16, sp, #0x4, lsl #12  // =0x4000
               	ldrh	w2, [x16, #0xae0]
               	add	x16, sp, #0x4, lsl #12  // =0x4000
               	ldrh	w5, [x16, #0xae2]
               	add	x16, sp, #0x4, lsl #12  // =0x4000
               	ldrh	w8, [x16, #0xae4]
               	add	x16, sp, #0x4, lsl #12  // =0x4000
               	ldrh	w11, [x16, #0xae6]
               	add	x16, sp, #0x4, lsl #12  // =0x4000
               	ldrh	w1, [x16, #0xae8]
               	add	x16, sp, #0x4, lsl #12  // =0x4000
               	ldrh	w3, [x16, #0xaea]
               	add	x16, sp, #0x4, lsl #12  // =0x4000
               	ldrh	w7, [x16, #0xaec]
               	add	x16, sp, #0x4, lsl #12  // =0x4000
               	ldrh	w10, [x16, #0xaee]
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
               	add	x1, sp, #0x4, lsl #12   // =0x4000
               	add	x1, x1, #0xac0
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
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0xaf0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	add	x2, x4, #0x30
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0xaf0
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
               	str	d6, [sp, #0x5640]
               	str	d5, [sp, #0x5648]
               	str	d3, [sp, #0x5650]
               	str	d1, [sp, #0x5658]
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
               	ldr	x16, [sp, #0x4280]
               	and	x0, x16, #0xffffffffffff0000
               	orr	x0, x0, x1
               	and	x0, x0, #0xffffffff0000ffff
               	orr	x0, x0, x1, lsl #16
               	and	x0, x0, #0xffff0000ffffffff
               	orr	x0, x0, x1, lsl #32
               	and	x0, x0, #0xffffffffffff
               	orr	x7, x0, x1, lsl #48
               	ldrh	w1, [x2, #0x8]
               	ldr	x16, [sp, #0x4278]
               	and	x0, x16, #0xffffffffffff0000
               	orr	x0, x0, x1
               	and	x0, x0, #0xffffffff0000ffff
               	orr	x0, x0, x1, lsl #16
               	and	x0, x0, #0xffff0000ffffffff
               	orr	x0, x0, x1, lsl #32
               	and	x0, x0, #0xffffffffffff
               	orr	x5, x0, x1, lsl #48
               	ldrh	w1, [x2, #0xa]
               	ldr	x16, [sp, #0x4270]
               	and	x0, x16, #0xffffffffffff0000
               	orr	x0, x0, x1
               	and	x0, x0, #0xffffffff0000ffff
               	orr	x0, x0, x1, lsl #16
               	and	x0, x0, #0xffff0000ffffffff
               	orr	x0, x0, x1, lsl #32
               	and	x0, x0, #0xffffffffffff
               	orr	x4, x0, x1, lsl #48
               	ldrh	w1, [x2, #0xc]
               	ldr	x16, [sp, #0x4268]
               	and	x0, x16, #0xffffffffffff0000
               	orr	x0, x0, x1
               	and	x0, x0, #0xffffffff0000ffff
               	orr	x0, x0, x1, lsl #16
               	and	x0, x0, #0xffff0000ffffffff
               	orr	x0, x0, x1, lsl #32
               	and	x0, x0, #0xffffffffffff
               	orr	x3, x0, x1, lsl #48
               	str	x7, [sp, #0x5320]
               	str	x5, [sp, #0x5328]
               	str	x4, [sp, #0x5330]
               	str	x3, [sp, #0x5338]
               	sub	x1, x29, #0x4e0
               	sub	x0, x29, #0x7c0
               	str	x7, [sp, #0x4280]
               	str	x5, [sp, #0x4278]
               	str	x4, [sp, #0x4270]
               	str	x3, [sp, #0x4268]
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
               	ldr	d1, [sp, #0x5340]
               	ldr	d0, [sp, #0x5350]
               	zip1	v3.4h, v1.4h, v0.4h
               	ldr	d1, [sp, #0x5960]
               	ldr	d0, [sp, #0x5970]
               	zip2	v4.4h, v1.4h, v0.4h
               	ldr	d1, [sp, #0x5968]
               	ldr	d0, [sp, #0x5978]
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
               	ldr	q3, [x1]
               	ldr	q1, [x1, #0x10]
               	uzp1	v2.8h, v3.8h, v1.8h
               	str	q2, [sp, #0x2fe0]
               	uzp2	v1.8h, v3.8h, v1.8h
               	str	q1, [sp, #0x2ff0]
               	str	q2, [sp, #0xa70]
               	str	q1, [sp, #0xa80]
               	add	x2, x1, #0x2
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x350
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x2, sp, #0x2, lsl #12   // =0x2000
               	add	x2, x2, #0x350
               	add	x0, sp, #0xab0
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldrh	w0, [x1, #0x6]
               	add	x17, sp, #0x3, lsl #12  // =0x3000
               	strh	w0, [x17]
               	ldrh	w0, [x1, #0x6]
               	add	x17, sp, #0x3, lsl #12  // =0x3000
               	strh	w0, [x17, #0x2]
               	ldrh	w0, [x1, #0x6]
               	add	x17, sp, #0x3, lsl #12  // =0x3000
               	strh	w0, [x17, #0x4]
               	ldrh	w0, [x1, #0x6]
               	add	x17, sp, #0x3, lsl #12  // =0x3000
               	strh	w0, [x17, #0x6]
               	ldrh	w0, [x1, #0x6]
               	add	x17, sp, #0x3, lsl #12  // =0x3000
               	strh	w0, [x17, #0x8]
               	ldrh	w0, [x1, #0x6]
               	add	x17, sp, #0x3, lsl #12  // =0x3000
               	strh	w0, [x17, #0xa]
               	ldrh	w0, [x1, #0x6]
               	add	x17, sp, #0x3, lsl #12  // =0x3000
               	strh	w0, [x17, #0xc]
               	ldrh	w0, [x1, #0x6]
               	add	x17, sp, #0x3, lsl #12  // =0x3000
               	strh	w0, [x17, #0xe]
               	ldrh	w0, [x1, #0x8]
               	add	x17, sp, #0x3, lsl #12  // =0x3000
               	strh	w0, [x17, #0x10]
               	ldrh	w0, [x1, #0x8]
               	add	x17, sp, #0x3, lsl #12  // =0x3000
               	strh	w0, [x17, #0x12]
               	ldrh	w0, [x1, #0x8]
               	add	x17, sp, #0x3, lsl #12  // =0x3000
               	strh	w0, [x17, #0x14]
               	ldrh	w0, [x1, #0x8]
               	add	x17, sp, #0x3, lsl #12  // =0x3000
               	strh	w0, [x17, #0x16]
               	ldrh	w0, [x1, #0x8]
               	add	x17, sp, #0x3, lsl #12  // =0x3000
               	strh	w0, [x17, #0x18]
               	ldrh	w0, [x1, #0x8]
               	add	x17, sp, #0x3, lsl #12  // =0x3000
               	strh	w0, [x17, #0x1a]
               	ldrh	w0, [x1, #0x8]
               	add	x17, sp, #0x3, lsl #12  // =0x3000
               	strh	w0, [x17, #0x1c]
               	ldrh	w0, [x1, #0x8]
               	add	x17, sp, #0x3, lsl #12  // =0x3000
               	strh	w0, [x17, #0x1e]
               	ldr	q0, [sp, #0x3000]
               	ldr	q1, [sp, #0x3010]
               	str	q0, [sp, #0xf70]
               	str	q1, [sp, #0xf80]
               	add	x2, sp, #0xa70
               	add	x0, sp, #0xf90
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x3, x1, #0xa
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0xf90
               	add	x2, x0, x1, lsl #4
               	ldrh	w0, [x3, x1, lsl #1]
               	strh	w0, [x2, #0xe]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	add	x1, sp, #0xf90
               	add	x0, sp, #0xfb0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x1, sp, #0xfb0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x20
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldr	q1, [sp, #0xfb0]
               	ldr	q0, [sp, #0xfc0]
               	zip1	v0.8h, v1.8h, v0.8h
               	str	q0, [x4]
               	ldr	q1, [sp, #0x3020]
               	ldr	q0, [sp, #0x3030]
               	zip2	v0.8h, v1.8h, v0.8h
               	str	q0, [x4, #0x10]
               	add	x2, x4, #0x20
               	add	x1, sp, #0xf70
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x40
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x40
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	add	x1, sp, #0xab0
               	add	x0, sp, #0xfd0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x2, x4, #0x40
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0xfd0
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
               	add	x0, sp, #0xa70
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	add	x0, sp, #0xab0
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x1, #0x0                // =0
               	add	x3, sp, #0x3, lsl #12   // =0x3000
               	add	x3, x3, #0x60
               	add	x0, x1, x1, lsl #1
               	ldrh	w0, [x2, x0, lsl #1]
               	strh	w0, [x3, x1, lsl #1]
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x60
               	add	x3, x0, #0x10
               	add	x0, x1, x1, lsl #1
               	add	x0, x0, #0x1
               	ldrh	w0, [x2, x0, lsl #1]
               	strh	w0, [x3, x1, lsl #1]
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x60
               	add	x3, x0, #0x20
               	add	x0, x1, x1, lsl #1
               	add	x0, x0, #0x2
               	ldrh	w0, [x2, x0, lsl #1]
               	strh	w0, [x3, x1, lsl #1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x8
               	b.lt	<addr>
               	ldr	q0, [sp, #0x3060]
               	ldr	q1, [sp, #0x3070]
               	ldr	q2, [sp, #0x3080]
               	str	q0, [sp, #0xa70]
               	str	q1, [sp, #0xa80]
               	str	q2, [sp, #0xa90]
               	add	x1, x2, #0x2
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x370
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x370
               	add	x0, sp, #0xab0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldrh	w0, [x2, #0x6]
               	add	x17, sp, #0x3, lsl #12  // =0x3000
               	strh	w0, [x17, #0x90]
               	ldrh	w0, [x2, #0x6]
               	add	x17, sp, #0x3, lsl #12  // =0x3000
               	strh	w0, [x17, #0x92]
               	ldrh	w0, [x2, #0x6]
               	add	x17, sp, #0x3, lsl #12  // =0x3000
               	strh	w0, [x17, #0x94]
               	ldrh	w0, [x2, #0x6]
               	add	x17, sp, #0x3, lsl #12  // =0x3000
               	strh	w0, [x17, #0x96]
               	ldrh	w0, [x2, #0x6]
               	add	x17, sp, #0x3, lsl #12  // =0x3000
               	strh	w0, [x17, #0x98]
               	ldrh	w0, [x2, #0x6]
               	add	x17, sp, #0x3, lsl #12  // =0x3000
               	strh	w0, [x17, #0x9a]
               	ldrh	w0, [x2, #0x6]
               	add	x17, sp, #0x3, lsl #12  // =0x3000
               	strh	w0, [x17, #0x9c]
               	ldrh	w0, [x2, #0x6]
               	add	x17, sp, #0x3, lsl #12  // =0x3000
               	strh	w0, [x17, #0x9e]
               	ldrh	w0, [x2, #0x8]
               	add	x17, sp, #0x3, lsl #12  // =0x3000
               	strh	w0, [x17, #0xa0]
               	ldrh	w0, [x2, #0x8]
               	add	x17, sp, #0x3, lsl #12  // =0x3000
               	strh	w0, [x17, #0xa2]
               	ldrh	w0, [x2, #0x8]
               	add	x17, sp, #0x3, lsl #12  // =0x3000
               	strh	w0, [x17, #0xa4]
               	ldrh	w0, [x2, #0x8]
               	add	x17, sp, #0x3, lsl #12  // =0x3000
               	strh	w0, [x17, #0xa6]
               	ldrh	w0, [x2, #0x8]
               	add	x17, sp, #0x3, lsl #12  // =0x3000
               	strh	w0, [x17, #0xa8]
               	ldrh	w0, [x2, #0x8]
               	add	x17, sp, #0x3, lsl #12  // =0x3000
               	strh	w0, [x17, #0xaa]
               	ldrh	w0, [x2, #0x8]
               	add	x17, sp, #0x3, lsl #12  // =0x3000
               	strh	w0, [x17, #0xac]
               	ldrh	w0, [x2, #0x8]
               	add	x17, sp, #0x3, lsl #12  // =0x3000
               	strh	w0, [x17, #0xae]
               	ldrh	w0, [x2, #0xa]
               	add	x17, sp, #0x3, lsl #12  // =0x3000
               	strh	w0, [x17, #0xb0]
               	ldrh	w0, [x2, #0xa]
               	add	x17, sp, #0x3, lsl #12  // =0x3000
               	strh	w0, [x17, #0xb2]
               	ldrh	w0, [x2, #0xa]
               	add	x17, sp, #0x3, lsl #12  // =0x3000
               	strh	w0, [x17, #0xb4]
               	ldrh	w0, [x2, #0xa]
               	add	x17, sp, #0x3, lsl #12  // =0x3000
               	strh	w0, [x17, #0xb6]
               	ldrh	w0, [x2, #0xa]
               	add	x17, sp, #0x3, lsl #12  // =0x3000
               	strh	w0, [x17, #0xb8]
               	ldrh	w0, [x2, #0xa]
               	add	x17, sp, #0x3, lsl #12  // =0x3000
               	strh	w0, [x17, #0xba]
               	ldrh	w0, [x2, #0xa]
               	add	x17, sp, #0x3, lsl #12  // =0x3000
               	strh	w0, [x17, #0xbc]
               	ldrh	w0, [x2, #0xa]
               	add	x17, sp, #0x3, lsl #12  // =0x3000
               	strh	w0, [x17, #0xbe]
               	ldr	q0, [sp, #0x3090]
               	ldr	q1, [sp, #0x30a0]
               	ldr	q2, [sp, #0x30b0]
               	str	q0, [sp, #0xff0]
               	str	q1, [sp, #0x1000]
               	str	q2, [sp, #0x1010]
               	add	x1, sp, #0xa70
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x20
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x3, x2, #0xa
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x20
               	add	x2, x0, x1, lsl #4
               	ldrh	w0, [x3, x1, lsl #1]
               	strh	w0, [x2, #0xe]
               	add	x1, x1, #0x1
               	cmp	w1, #0x3
               	b.lt	<addr>
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x20
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x50
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x50
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0xc0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	mov	x1, #0x0                // =0
               	add	x2, x1, x1, lsl #1
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0xc0
               	ldrh	w0, [x0, x1, lsl #1]
               	strh	w0, [x4, x2, lsl #1]
               	add	x0, x1, x1, lsl #1
               	add	x2, x0, #0x1
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0xc0
               	add	x0, x0, #0x10
               	ldrh	w0, [x0, x1, lsl #1]
               	strh	w0, [x4, x2, lsl #1]
               	add	x0, x1, x1, lsl #1
               	add	x2, x0, #0x2
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0xc0
               	add	x0, x0, #0x20
               	ldrh	w0, [x0, x1, lsl #1]
               	strh	w0, [x4, x2, lsl #1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x8
               	b.lt	<addr>
               	add	x2, x4, #0x30
               	add	x1, sp, #0xff0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0xf0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0xf0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x2, #0x20]
               	add	x1, sp, #0xab0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x80
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x2, x4, #0x60
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x80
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
               	add	x0, sp, #0xa70
               	mov	x1, #0x30               // =48
               	bl	<addr>
               	add	x0, sp, #0xab0
               	mov	x1, #0x30               // =48
               	bl	<addr>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	ldr	q1, [x4]
               	ldr	q0, [x4, #0x10]
               	ldr	q3, [x4, #0x20]
               	ldr	q2, [x4, #0x30]
               	uzp1	v6.8h, v1.8h, v0.8h
               	uzp2	v7.8h, v1.8h, v0.8h
               	uzp1	v1.8h, v3.8h, v2.8h
               	uzp2	v4.8h, v3.8h, v2.8h
               	uzp1	v5.8h, v6.8h, v1.8h
               	str	q5, [sp, #0x3120]
               	uzp1	v3.8h, v7.8h, v4.8h
               	str	q3, [sp, #0x3130]
               	uzp2	v2.8h, v6.8h, v1.8h
               	str	q2, [sp, #0x3140]
               	uzp2	v1.8h, v7.8h, v4.8h
               	str	q1, [sp, #0x3150]
               	str	q5, [sp, #0xa70]
               	str	q3, [sp, #0xa80]
               	str	q2, [sp, #0xa90]
               	str	q1, [sp, #0xaa0]
               	add	x1, x4, #0x2
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x3a0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x3a0
               	add	x0, sp, #0xab0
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
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0x160
               	add	x2, x1, x0, lsl #4
               	ldrh	w1, [x3, x0, lsl #1]
               	strh	w1, [x2]
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0x160
               	add	x2, x1, x0, lsl #4
               	ldrh	w1, [x3, x0, lsl #1]
               	strh	w1, [x2, #0x2]
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0x160
               	add	x2, x1, x0, lsl #4
               	ldrh	w1, [x3, x0, lsl #1]
               	strh	w1, [x2, #0x4]
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0x160
               	add	x2, x1, x0, lsl #4
               	ldrh	w1, [x3, x0, lsl #1]
               	strh	w1, [x2, #0x6]
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0x160
               	add	x2, x1, x0, lsl #4
               	ldrh	w1, [x3, x0, lsl #1]
               	strh	w1, [x2, #0x8]
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0x160
               	add	x2, x1, x0, lsl #4
               	ldrh	w1, [x3, x0, lsl #1]
               	strh	w1, [x2, #0xa]
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0x160
               	add	x2, x1, x0, lsl #4
               	ldrh	w1, [x3, x0, lsl #1]
               	strh	w1, [x2, #0xc]
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0x160
               	add	x2, x1, x0, lsl #4
               	ldrh	w1, [x3, x0, lsl #1]
               	strh	w1, [x2, #0xe]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	ldr	q0, [sp, #0x3160]
               	ldr	q1, [sp, #0x3170]
               	ldr	q2, [sp, #0x3180]
               	ldr	q3, [sp, #0x3190]
               	str	q0, [sp, #0x10b0]
               	str	q1, [sp, #0x10c0]
               	str	q2, [sp, #0x10d0]
               	str	q3, [sp, #0x10e0]
               	add	x1, sp, #0xa70
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xf0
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
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xf0
               	add	x2, x0, x1, lsl #4
               	ldrh	w0, [x3, x1, lsl #1]
               	strh	w0, [x2, #0xe]
               	add	x1, x1, #0x1
               	cmp	w1, #0x4
               	b.lt	<addr>
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0xf0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x130
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x130
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x1a0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	ldr	q1, [sp, #0x1130]
               	ldr	q0, [sp, #0x1150]
               	zip1	v3.8h, v1.8h, v0.8h
               	ldr	q1, [sp, #0x31a0]
               	ldr	q0, [sp, #0x31c0]
               	zip2	v4.8h, v1.8h, v0.8h
               	ldr	q1, [sp, #0x31b0]
               	ldr	q0, [sp, #0x31d0]
               	zip1	v2.8h, v1.8h, v0.8h
               	zip2	v1.8h, v1.8h, v0.8h
               	zip1	v0.8h, v3.8h, v2.8h
               	str	q0, [x5]
               	zip2	v0.8h, v3.8h, v2.8h
               	str	q0, [x5, #0x10]
               	zip1	v0.8h, v4.8h, v1.8h
               	str	q0, [x5, #0x20]
               	zip2	v0.8h, v4.8h, v1.8h
               	str	q0, [x5, #0x30]
               	add	x2, x5, #0x40
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0xb0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x1e0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x1e0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x2, #0x20]
               	ldp	x16, x17, [x0, #0x30]
               	stp	x16, x17, [x2, #0x30]
               	add	x1, sp, #0xab0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x170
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
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x170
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
               	add	x0, sp, #0xa70
               	mov	x1, #0x40               // =64
               	bl	<addr>
               	add	x0, sp, #0xab0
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
               	str	d2, [sp, #0x5650]
               	str	d1, [sp, #0x5658]
               	ldp	w0, w1, [x2, #0x4]
               	ldp	w3, w4, [x2, #0xc]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	str	w0, [x17, #0x670]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	str	w1, [x17, #0x674]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	str	w3, [x17, #0x678]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	str	w4, [x17, #0x67c]
               	ldrsw	x1, [x2, #0xc]
               	ldr	x16, [sp, #0x4290]
               	and	x0, x16, #0xffffffff00000000
               	orr	x0, x0, x1
               	mov	w0, w0
               	orr	x4, x0, x1, lsl #32
               	ldrsw	x1, [x2, #0x10]
               	ldr	x16, [sp, #0x4288]
               	and	x0, x16, #0xffffffff00000000
               	orr	x0, x0, x1
               	mov	w0, w0
               	orr	x3, x0, x1, lsl #32
               	str	x4, [sp, #0x4510]
               	str	x3, [sp, #0x4518]
               	sub	x1, x29, #0x4d0
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x530
               	str	x4, [sp, #0x4290]
               	str	x3, [sp, #0x4288]
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x3, x2, #0x14
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x530
               	add	x2, x0, x1, lsl #3
               	ldrsw	x0, [x3, x1, lsl #2]
               	str	w0, [x2, #0x4]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	add	x1, sp, #0x4, lsl #12   // =0x4000
               	add	x1, x1, #0x530
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x520
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x1, sp, #0x4, lsl #12   // =0x4000
               	add	x1, x1, #0x520
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x790
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	d1, [sp, #0x4520]
               	ldr	d0, [sp, #0x4528]
               	zip1	v0.2s, v1.2s, v0.2s
               	str	d0, [x5]
               	ldr	d1, [sp, #0x4790]
               	ldr	d0, [sp, #0x4798]
               	zip2	v0.2s, v1.2s, v0.2s
               	str	d0, [x5, #0x8]
               	add	x2, x5, #0x10
               	add	x1, sp, #0x4, lsl #12   // =0x4000
               	add	x1, x1, #0x510
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x7a0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x7a0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	sub	x1, x29, #0x4b0
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x540
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x2, x5, #0x20
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x540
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
               	ldr	x16, [sp, #0x42a8]
               	and	x0, x16, #0xffffffff00000000
               	orr	x3, x0, x2
               	ldrsw	x2, [x1, #0x4]
               	ldr	x16, [sp, #0x42a0]
               	and	x0, x16, #0xffffffff00000000
               	orr	x4, x0, x2
               	ldrsw	x2, [x1, #0x8]
               	ldr	x16, [sp, #0x4298]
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
               	str	x10, [sp, #0x5648]
               	str	x9, [sp, #0x5650]
               	str	x8, [sp, #0x5658]
               	ldp	w0, w2, [x1, #0x4]
               	ldp	w3, w4, [x1, #0xc]
               	ldp	w5, w6, [x1, #0x14]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	str	w0, [x17, #0x668]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	str	w2, [x17, #0x66c]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	str	w3, [x17, #0x670]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	str	w4, [x17, #0x674]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	str	w5, [x17, #0x678]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	str	w6, [x17, #0x67c]
               	ldrsw	x2, [x1, #0xc]
               	ldr	x16, [sp, #0x42c0]
               	and	x0, x16, #0xffffffff00000000
               	orr	x0, x0, x2
               	mov	w0, w0
               	orr	x5, x0, x2, lsl #32
               	ldrsw	x2, [x1, #0x10]
               	ldr	x16, [sp, #0x42b8]
               	and	x0, x16, #0xffffffff00000000
               	orr	x0, x0, x2
               	mov	w0, w0
               	orr	x4, x0, x2, lsl #32
               	ldrsw	x2, [x1, #0x14]
               	ldr	x16, [sp, #0x42b0]
               	and	x0, x16, #0xffffffff00000000
               	orr	x0, x0, x2
               	mov	w0, w0
               	orr	x3, x0, x2, lsl #32
               	str	x5, [sp, #0x4b08]
               	str	x4, [sp, #0x4b10]
               	str	x3, [sp, #0x4b18]
               	sub	x2, x29, #0x4d8
               	sub	x0, x29, #0x1, lsl #12  // =0x1000
               	str	x10, [sp, #0x42a8]
               	str	x9, [sp, #0x42a0]
               	str	x8, [sp, #0x4298]
               	str	x5, [sp, #0x42c0]
               	str	x4, [sp, #0x42b8]
               	str	x3, [sp, #0x42b0]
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
               	add	x16, sp, #0x4, lsl #12  // =0x4000
               	ldr	w0, [x16, #0xb20]
               	add	x16, sp, #0x4, lsl #12  // =0x4000
               	ldr	w3, [x16, #0xb24]
               	add	x16, sp, #0x4, lsl #12  // =0x4000
               	ldr	w1, [x16, #0xb28]
               	add	x16, sp, #0x4, lsl #12  // =0x4000
               	ldr	w4, [x16, #0xb2c]
               	add	x16, sp, #0x4, lsl #12  // =0x4000
               	ldr	w2, [x16, #0xb30]
               	add	x16, sp, #0x4, lsl #12  // =0x4000
               	ldr	w5, [x16, #0xb34]
               	stp	w0, w1, [x7]
               	stp	w2, w3, [x7, #0x8]
               	stp	w4, w5, [x7, #0x10]
               	add	x2, x7, #0x18
               	add	x1, sp, #0x4, lsl #12   // =0x4000
               	add	x1, x1, #0xb08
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
               	str	d6, [sp, #0x5640]
               	str	d5, [sp, #0x5648]
               	str	d3, [sp, #0x5650]
               	str	d1, [sp, #0x5658]
               	ldp	w0, w2, [x1, #0x4]
               	ldp	w3, w4, [x1, #0xc]
               	ldp	w5, w6, [x1, #0x14]
               	ldp	w7, w8, [x1, #0x1c]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	str	w0, [x17, #0x660]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	str	w2, [x17, #0x664]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	str	w3, [x17, #0x668]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	str	w4, [x17, #0x66c]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	str	w5, [x17, #0x670]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	str	w6, [x17, #0x674]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	str	w7, [x17, #0x678]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	str	w8, [x17, #0x67c]
               	ldrsw	x2, [x1, #0xc]
               	ldr	x16, [sp, #0x42e0]
               	and	x0, x16, #0xffffffff00000000
               	orr	x0, x0, x2
               	mov	w0, w0
               	orr	x6, x0, x2, lsl #32
               	ldrsw	x2, [x1, #0x10]
               	ldr	x16, [sp, #0x42d8]
               	and	x0, x16, #0xffffffff00000000
               	orr	x0, x0, x2
               	mov	w0, w0
               	orr	x5, x0, x2, lsl #32
               	ldrsw	x2, [x1, #0x14]
               	ldr	x16, [sp, #0x42d0]
               	and	x0, x16, #0xffffffff00000000
               	orr	x0, x0, x2
               	mov	w0, w0
               	orr	x4, x0, x2, lsl #32
               	ldrsw	x2, [x1, #0x18]
               	ldr	x16, [sp, #0x42c8]
               	and	x0, x16, #0xffffffff00000000
               	orr	x0, x0, x2
               	mov	w0, w0
               	orr	x3, x0, x2, lsl #32
               	str	x6, [sp, #0x53a0]
               	str	x5, [sp, #0x53a8]
               	str	x4, [sp, #0x53b0]
               	str	x3, [sp, #0x53b8]
               	sub	x2, x29, #0x4e0
               	sub	x0, x29, #0x740
               	str	x6, [sp, #0x42e0]
               	str	x5, [sp, #0x42d8]
               	str	x4, [sp, #0x42d0]
               	str	x3, [sp, #0x42c8]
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
               	ldr	d1, [sp, #0x53c0]
               	ldr	d0, [sp, #0x53d0]
               	zip1	v3.2s, v1.2s, v0.2s
               	ldr	d1, [sp, #0x59a0]
               	ldr	d0, [sp, #0x59b0]
               	zip2	v4.2s, v1.2s, v0.2s
               	ldr	d1, [sp, #0x59a8]
               	ldr	d0, [sp, #0x59b8]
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
               	ldr	q3, [x1]
               	ldr	q1, [x1, #0x10]
               	uzp1	v2.4s, v3.4s, v1.4s
               	str	q2, [sp, #0x3220]
               	uzp2	v1.4s, v3.4s, v1.4s
               	str	q1, [sp, #0x3230]
               	str	q2, [sp, #0xa70]
               	str	q1, [sp, #0xa80]
               	ldp	w0, w2, [x1, #0x4]
               	ldp	w3, w4, [x1, #0xc]
               	ldp	w5, w6, [x1, #0x14]
               	ldp	w7, w8, [x1, #0x1c]
               	str	w0, [sp, #0xab0]
               	str	w2, [sp, #0xab4]
               	str	w3, [sp, #0xab8]
               	str	w4, [sp, #0xabc]
               	str	w5, [sp, #0xac0]
               	str	w6, [sp, #0xac4]
               	str	w7, [sp, #0xac8]
               	str	w8, [sp, #0xacc]
               	ldrsw	x0, [x1, #0xc]
               	str	w0, [sp, #0x3240]
               	ldrsw	x0, [x1, #0xc]
               	str	w0, [sp, #0x3244]
               	ldrsw	x0, [x1, #0xc]
               	str	w0, [sp, #0x3248]
               	ldrsw	x0, [x1, #0xc]
               	str	w0, [sp, #0x324c]
               	ldrsw	x0, [x1, #0x10]
               	str	w0, [sp, #0x3250]
               	ldrsw	x0, [x1, #0x10]
               	str	w0, [sp, #0x3254]
               	ldrsw	x0, [x1, #0x10]
               	str	w0, [sp, #0x3258]
               	ldrsw	x0, [x1, #0x10]
               	str	w0, [sp, #0x325c]
               	ldr	q0, [sp, #0x3240]
               	ldr	q1, [sp, #0x3250]
               	str	q0, [sp, #0x11b0]
               	str	q1, [sp, #0x11c0]
               	add	x2, sp, #0xa70
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x1d0
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x3, x1, #0x14
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x1d0
               	add	x2, x0, x1, lsl #4
               	ldrsw	x0, [x3, x1, lsl #2]
               	str	w0, [x2, #0xc]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x1d0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x1f0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x1f0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x260
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldr	q1, [sp, #0x11f0]
               	ldr	q0, [sp, #0x1200]
               	zip1	v0.4s, v1.4s, v0.4s
               	str	q0, [x9]
               	ldr	q1, [sp, #0x3260]
               	ldr	q0, [sp, #0x3270]
               	zip2	v0.4s, v1.4s, v0.4s
               	str	q0, [x9, #0x10]
               	add	x2, x9, #0x20
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x1b0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x280
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x280
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	add	x1, sp, #0xab0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x210
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x2, x9, #0x40
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x210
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
               	add	x0, sp, #0xa70
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	add	x0, sp, #0xab0
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	ldrsw	x1, [x0]
               	str	w1, [sp, #0x32a0]
               	ldrsw	x1, [x0, #0x4]
               	str	w1, [sp, #0x32b0]
               	ldrsw	x1, [x0, #0x8]
               	str	w1, [sp, #0x32c0]
               	ldrsw	x1, [x0, #0xc]
               	str	w1, [sp, #0x32a4]
               	ldrsw	x1, [x0, #0x10]
               	str	w1, [sp, #0x32b4]
               	ldrsw	x1, [x0, #0x14]
               	str	w1, [sp, #0x32c4]
               	ldrsw	x1, [x0, #0x18]
               	str	w1, [sp, #0x32a8]
               	ldrsw	x1, [x0, #0x1c]
               	str	w1, [sp, #0x32b8]
               	ldrsw	x1, [x0, #0x20]
               	str	w1, [sp, #0x32c8]
               	ldrsw	x1, [x0, #0x24]
               	str	w1, [sp, #0x32ac]
               	ldrsw	x1, [x0, #0x28]
               	str	w1, [sp, #0x32bc]
               	ldrsw	x1, [x0, #0x2c]
               	str	w1, [sp, #0x32cc]
               	ldr	q0, [sp, #0x32a0]
               	ldr	q1, [sp, #0x32b0]
               	ldr	q2, [sp, #0x32c0]
               	str	q0, [sp, #0xa70]
               	str	q1, [sp, #0xa80]
               	str	q2, [sp, #0xa90]
               	ldp	w1, w2, [x0, #0x4]
               	ldp	w3, w5, [x0, #0xc]
               	ldp	w6, w7, [x0, #0x14]
               	ldp	w8, w9, [x0, #0x1c]
               	ldp	w10, w11, [x0, #0x24]
               	ldp	w12, w13, [x0, #0x2c]
               	str	w1, [sp, #0xab0]
               	str	w2, [sp, #0xab4]
               	str	w3, [sp, #0xab8]
               	str	w5, [sp, #0xabc]
               	str	w6, [sp, #0xac0]
               	str	w7, [sp, #0xac4]
               	str	w8, [sp, #0xac8]
               	str	w9, [sp, #0xacc]
               	str	w10, [sp, #0xad0]
               	str	w11, [sp, #0xad4]
               	str	w12, [sp, #0xad8]
               	str	w13, [sp, #0xadc]
               	ldrsw	x1, [x0, #0xc]
               	str	w1, [sp, #0x32d0]
               	ldrsw	x1, [x0, #0xc]
               	str	w1, [sp, #0x32d4]
               	ldrsw	x1, [x0, #0xc]
               	str	w1, [sp, #0x32d8]
               	ldrsw	x1, [x0, #0xc]
               	str	w1, [sp, #0x32dc]
               	ldrsw	x1, [x0, #0x10]
               	str	w1, [sp, #0x32e0]
               	ldrsw	x1, [x0, #0x10]
               	str	w1, [sp, #0x32e4]
               	ldrsw	x1, [x0, #0x10]
               	str	w1, [sp, #0x32e8]
               	ldrsw	x1, [x0, #0x10]
               	str	w1, [sp, #0x32ec]
               	ldrsw	x1, [x0, #0x14]
               	str	w1, [sp, #0x32f0]
               	ldrsw	x1, [x0, #0x14]
               	str	w1, [sp, #0x32f4]
               	ldrsw	x1, [x0, #0x14]
               	str	w1, [sp, #0x32f8]
               	ldrsw	x1, [x0, #0x14]
               	str	w1, [sp, #0x32fc]
               	ldr	q0, [sp, #0x32d0]
               	ldr	q1, [sp, #0x32e0]
               	ldr	q2, [sp, #0x32f0]
               	str	q0, [sp, #0x1230]
               	str	q1, [sp, #0x1240]
               	str	q2, [sp, #0x1250]
               	add	x2, sp, #0xa70
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x260
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x2, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	add	x3, x0, #0x14
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x260
               	add	x2, x0, x1, lsl #4
               	ldrsw	x0, [x3, x1, lsl #2]
               	str	w0, [x2, #0xc]
               	add	x1, x1, #0x1
               	cmp	w1, #0x3
               	b.lt	<addr>
               	ldr	w0, [sp, #0x1260]
               	ldr	w6, [sp, #0x1264]
               	ldr	w9, [sp, #0x1268]
               	ldr	w12, [sp, #0x126c]
               	ldr	w2, [sp, #0x1270]
               	ldr	w5, [sp, #0x1274]
               	ldr	w8, [sp, #0x1278]
               	ldr	w11, [sp, #0x127c]
               	ldr	w1, [sp, #0x1280]
               	ldr	w3, [sp, #0x1284]
               	ldr	w7, [sp, #0x1288]
               	ldr	w10, [sp, #0x128c]
               	stp	w0, w2, [x4]
               	stp	w1, w6, [x4, #0x8]
               	stp	w5, w3, [x4, #0x10]
               	stp	w9, w8, [x4, #0x18]
               	stp	w7, w12, [x4, #0x20]
               	stp	w11, w10, [x4, #0x28]
               	add	x2, x4, #0x30
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x230
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x300
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x300
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x2, #0x20]
               	add	x1, sp, #0xab0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x290
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x2, x4, #0x60
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x290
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
               	add	x0, sp, #0xa70
               	mov	x1, #0x30               // =48
               	bl	<addr>
               	add	x0, sp, #0xab0
               	mov	x1, #0x30               // =48
               	bl	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	ldr	q1, [x2]
               	ldr	q0, [x2, #0x10]
               	ldr	q3, [x2, #0x20]
               	ldr	q2, [x2, #0x30]
               	uzp1	v6.4s, v1.4s, v0.4s
               	uzp2	v7.4s, v1.4s, v0.4s
               	uzp1	v1.4s, v3.4s, v2.4s
               	uzp2	v4.4s, v3.4s, v2.4s
               	uzp1	v5.4s, v6.4s, v1.4s
               	str	q5, [sp, #0x3330]
               	uzp1	v3.4s, v7.4s, v4.4s
               	str	q3, [sp, #0x3340]
               	uzp2	v2.4s, v6.4s, v1.4s
               	str	q2, [sp, #0x3350]
               	uzp2	v1.4s, v7.4s, v4.4s
               	str	q1, [sp, #0x3360]
               	str	q5, [sp, #0xa70]
               	str	q3, [sp, #0xa80]
               	str	q2, [sp, #0xa90]
               	str	q1, [sp, #0xaa0]
               	add	x1, x2, #0x4
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x3e0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x3e0
               	add	x0, sp, #0xab0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	ldrsw	x0, [x2, #0xc]
               	str	w0, [sp, #0x3370]
               	ldrsw	x0, [x2, #0xc]
               	str	w0, [sp, #0x3374]
               	ldrsw	x0, [x2, #0xc]
               	str	w0, [sp, #0x3378]
               	ldrsw	x0, [x2, #0xc]
               	str	w0, [sp, #0x337c]
               	ldrsw	x0, [x2, #0x10]
               	str	w0, [sp, #0x3380]
               	ldrsw	x0, [x2, #0x10]
               	str	w0, [sp, #0x3384]
               	ldrsw	x0, [x2, #0x10]
               	str	w0, [sp, #0x3388]
               	ldrsw	x0, [x2, #0x10]
               	str	w0, [sp, #0x338c]
               	ldrsw	x0, [x2, #0x14]
               	str	w0, [sp, #0x3390]
               	ldrsw	x0, [x2, #0x14]
               	str	w0, [sp, #0x3394]
               	ldrsw	x0, [x2, #0x14]
               	str	w0, [sp, #0x3398]
               	ldrsw	x0, [x2, #0x14]
               	str	w0, [sp, #0x339c]
               	ldrsw	x0, [x2, #0x18]
               	str	w0, [sp, #0x33a0]
               	ldrsw	x0, [x2, #0x18]
               	str	w0, [sp, #0x33a4]
               	ldrsw	x0, [x2, #0x18]
               	str	w0, [sp, #0x33a8]
               	ldrsw	x0, [x2, #0x18]
               	str	w0, [sp, #0x33ac]
               	ldr	q0, [sp, #0x3370]
               	ldr	q1, [sp, #0x3380]
               	ldr	q2, [sp, #0x3390]
               	ldr	q3, [sp, #0x33a0]
               	str	q0, [sp, #0x12c0]
               	str	q1, [sp, #0x12d0]
               	str	q2, [sp, #0x12e0]
               	str	q3, [sp, #0x12f0]
               	add	x1, sp, #0xa70
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x300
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
               	add	x0, x0, #0x300
               	add	x2, x0, x1, lsl #4
               	ldrsw	x0, [x3, x1, lsl #2]
               	str	w0, [x2, #0xc]
               	add	x1, x1, #0x1
               	cmp	w1, #0x4
               	b.lt	<addr>
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x300
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x340
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x340
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x3b0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	ldr	q1, [sp, #0x1340]
               	ldr	q0, [sp, #0x1360]
               	zip1	v3.4s, v1.4s, v0.4s
               	ldr	q1, [sp, #0x33b0]
               	ldr	q0, [sp, #0x33d0]
               	zip2	v4.4s, v1.4s, v0.4s
               	ldr	q1, [sp, #0x33c0]
               	ldr	q0, [sp, #0x33e0]
               	zip1	v2.4s, v1.4s, v0.4s
               	zip2	v1.4s, v1.4s, v0.4s
               	zip1	v0.4s, v3.4s, v2.4s
               	str	q0, [x4]
               	zip2	v0.4s, v3.4s, v2.4s
               	str	q0, [x4, #0x10]
               	zip1	v0.4s, v4.4s, v1.4s
               	str	q0, [x4, #0x20]
               	zip2	v0.4s, v4.4s, v1.4s
               	str	q0, [x4, #0x30]
               	add	x2, x4, #0x40
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x2c0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x3f0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x3f0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x2, #0x20]
               	ldp	x16, x17, [x0, #0x30]
               	stp	x16, x17, [x2, #0x30]
               	add	x1, sp, #0xab0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x380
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
               	add	x0, x0, #0x380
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
               	add	x0, sp, #0xa70
               	mov	x1, #0x40               // =64
               	bl	<addr>
               	add	x0, sp, #0xab0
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
               	str	d2, [sp, #0x5650]
               	str	d1, [sp, #0x5658]
               	ldp	w0, w1, [x2, #0x4]
               	ldp	w3, w4, [x2, #0xc]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	str	w0, [x17, #0x670]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	str	w1, [x17, #0x674]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	str	w3, [x17, #0x678]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	str	w4, [x17, #0x67c]
               	ldr	w1, [x2, #0xc]
               	ldr	x16, [sp, #0x42f0]
               	and	x0, x16, #0xffffffff00000000
               	orr	x0, x0, x1
               	mov	w0, w0
               	orr	x4, x0, x1, lsl #32
               	ldr	w1, [x2, #0x10]
               	ldr	x16, [sp, #0x42e8]
               	and	x0, x16, #0xffffffff00000000
               	orr	x0, x0, x1
               	mov	w0, w0
               	orr	x3, x0, x1, lsl #32
               	str	x4, [sp, #0x4550]
               	str	x3, [sp, #0x4558]
               	sub	x1, x29, #0x4d0
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x570
               	str	x4, [sp, #0x42f0]
               	str	x3, [sp, #0x42e8]
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x3, x2, #0x14
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x570
               	add	x2, x0, x1, lsl #3
               	ldr	w0, [x3, x1, lsl #2]
               	str	w0, [x2, #0x4]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	add	x1, sp, #0x4, lsl #12   // =0x4000
               	add	x1, x1, #0x570
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x560
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x1, sp, #0x4, lsl #12   // =0x4000
               	add	x1, x1, #0x560
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x7b0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	d1, [sp, #0x4560]
               	ldr	d0, [sp, #0x4568]
               	zip1	v0.2s, v1.2s, v0.2s
               	str	d0, [x5]
               	ldr	d1, [sp, #0x47b0]
               	ldr	d0, [sp, #0x47b8]
               	zip2	v0.2s, v1.2s, v0.2s
               	str	d0, [x5, #0x8]
               	add	x2, x5, #0x10
               	add	x1, sp, #0x4, lsl #12   // =0x4000
               	add	x1, x1, #0x550
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x7c0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x7c0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	sub	x1, x29, #0x4b0
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x580
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x2, x5, #0x20
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x580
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
               	ldr	x16, [sp, #0x4308]
               	and	x0, x16, #0xffffffff00000000
               	orr	x3, x0, x2
               	ldr	w2, [x1, #0x4]
               	ldr	x16, [sp, #0x4300]
               	and	x0, x16, #0xffffffff00000000
               	orr	x4, x0, x2
               	ldr	w2, [x1, #0x8]
               	ldr	x16, [sp, #0x42f8]
               	and	x0, x16, #0xffffffff00000000
               	orr	x5, x0, x2
               	ldr	w2, [x1, #0xc]
               	mov	w0, w3
               	orr	x16, x0, x2, lsl #32
               	str	x16, [sp, #0x4308]
               	ldr	w2, [x1, #0x10]
               	mov	w0, w4
               	orr	x9, x0, x2, lsl #32
               	ldr	w2, [x1, #0x14]
               	mov	w0, w5
               	orr	x8, x0, x2, lsl #32
               	ldr	x16, [sp, #0x4308]
               	str	x16, [sp, #0x5648]
               	str	x9, [sp, #0x5650]
               	str	x8, [sp, #0x5658]
               	ldp	w0, w2, [x1, #0x4]
               	ldp	w3, w4, [x1, #0xc]
               	ldp	w5, w6, [x1, #0x14]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	str	w0, [x17, #0x668]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	str	w2, [x17, #0x66c]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	str	w3, [x17, #0x670]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	str	w4, [x17, #0x674]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	str	w5, [x17, #0x678]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	str	w6, [x17, #0x67c]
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
               	str	x26, [sp, #0x4b50]
               	str	x27, [sp, #0x4b58]
               	str	x28, [sp, #0x4b60]
               	sub	x2, x29, #0x4d8
               	sub	x0, x29, #0xfb8
               	str	x9, [sp, #0x4300]
               	str	x8, [sp, #0x42f8]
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
               	add	x16, sp, #0x4, lsl #12  // =0x4000
               	ldr	w0, [x16, #0xb68]
               	add	x16, sp, #0x4, lsl #12  // =0x4000
               	ldr	w3, [x16, #0xb6c]
               	add	x16, sp, #0x4, lsl #12  // =0x4000
               	ldr	w1, [x16, #0xb70]
               	add	x16, sp, #0x4, lsl #12  // =0x4000
               	ldr	w4, [x16, #0xb74]
               	add	x16, sp, #0x4, lsl #12  // =0x4000
               	ldr	w2, [x16, #0xb78]
               	add	x16, sp, #0x4, lsl #12  // =0x4000
               	ldr	w5, [x16, #0xb7c]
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
               	str	d6, [sp, #0x5640]
               	str	d5, [sp, #0x5648]
               	str	d3, [sp, #0x5650]
               	str	d1, [sp, #0x5658]
               	ldp	w0, w1, [x2, #0x4]
               	ldp	w3, w4, [x2, #0xc]
               	ldp	w5, w6, [x2, #0x14]
               	ldp	w7, w8, [x2, #0x1c]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	str	w0, [x17, #0x660]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	str	w1, [x17, #0x664]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	str	w3, [x17, #0x668]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	str	w4, [x17, #0x66c]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	str	w5, [x17, #0x670]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	str	w6, [x17, #0x674]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	str	w7, [x17, #0x678]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	str	w8, [x17, #0x67c]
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
               	str	x20, [sp, #0x5420]
               	str	x23, [sp, #0x5428]
               	str	x24, [sp, #0x5430]
               	str	x25, [sp, #0x5438]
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
               	ldr	d1, [sp, #0x5440]
               	ldr	d0, [sp, #0x5450]
               	zip1	v3.2s, v1.2s, v0.2s
               	ldr	d1, [sp, #0x59e0]
               	ldr	d0, [sp, #0x59f0]
               	zip2	v4.2s, v1.2s, v0.2s
               	ldr	d1, [sp, #0x59e8]
               	ldr	d0, [sp, #0x59f8]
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
               	ldr	q3, [x1]
               	ldr	q1, [x1, #0x10]
               	uzp1	v2.4s, v3.4s, v1.4s
               	str	q2, [sp, #0x3430]
               	uzp2	v1.4s, v3.4s, v1.4s
               	str	q1, [sp, #0x3440]
               	str	q2, [sp, #0xa70]
               	str	q1, [sp, #0xa80]
               	ldp	w0, w2, [x1, #0x4]
               	ldp	w3, w4, [x1, #0xc]
               	ldp	w5, w6, [x1, #0x14]
               	ldp	w7, w8, [x1, #0x1c]
               	str	w0, [sp, #0xab0]
               	str	w2, [sp, #0xab4]
               	str	w3, [sp, #0xab8]
               	str	w4, [sp, #0xabc]
               	str	w5, [sp, #0xac0]
               	str	w6, [sp, #0xac4]
               	str	w7, [sp, #0xac8]
               	str	w8, [sp, #0xacc]
               	ldr	w0, [x1, #0xc]
               	str	w0, [sp, #0x3450]
               	ldr	w0, [x1, #0xc]
               	str	w0, [sp, #0x3454]
               	ldr	w0, [x1, #0xc]
               	str	w0, [sp, #0x3458]
               	ldr	w0, [x1, #0xc]
               	str	w0, [sp, #0x345c]
               	ldr	w0, [x1, #0x10]
               	str	w0, [sp, #0x3460]
               	ldr	w0, [x1, #0x10]
               	str	w0, [sp, #0x3464]
               	ldr	w0, [x1, #0x10]
               	str	w0, [sp, #0x3468]
               	ldr	w0, [x1, #0x10]
               	str	w0, [sp, #0x346c]
               	ldr	q0, [sp, #0x3450]
               	ldr	q1, [sp, #0x3460]
               	str	q0, [sp, #0x13c0]
               	str	q1, [sp, #0x13d0]
               	add	x2, sp, #0xa70
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x3e0
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x3, x1, #0x14
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x3e0
               	add	x2, x0, x1, lsl #4
               	ldr	w0, [x3, x1, lsl #2]
               	str	w0, [x2, #0xc]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x3e0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x400
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x400
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x470
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldr	q1, [sp, #0x1400]
               	ldr	q0, [sp, #0x1410]
               	zip1	v0.4s, v1.4s, v0.4s
               	str	q0, [x9]
               	ldr	q1, [sp, #0x3470]
               	ldr	q0, [sp, #0x3480]
               	zip2	v0.4s, v1.4s, v0.4s
               	str	q0, [x9, #0x10]
               	add	x2, x9, #0x20
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x3c0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x490
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x490
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	add	x1, sp, #0xab0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x420
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x2, x9, #0x40
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x420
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
               	add	x0, sp, #0xa70
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	add	x0, sp, #0xab0
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	ldr	w1, [x0]
               	str	w1, [sp, #0x34b0]
               	ldr	w1, [x0, #0x4]
               	str	w1, [sp, #0x34c0]
               	ldr	w1, [x0, #0x8]
               	str	w1, [sp, #0x34d0]
               	ldr	w1, [x0, #0xc]
               	str	w1, [sp, #0x34b4]
               	ldr	w1, [x0, #0x10]
               	str	w1, [sp, #0x34c4]
               	ldr	w1, [x0, #0x14]
               	str	w1, [sp, #0x34d4]
               	ldr	w1, [x0, #0x18]
               	str	w1, [sp, #0x34b8]
               	ldr	w1, [x0, #0x1c]
               	str	w1, [sp, #0x34c8]
               	ldr	w1, [x0, #0x20]
               	str	w1, [sp, #0x34d8]
               	ldr	w1, [x0, #0x24]
               	str	w1, [sp, #0x34bc]
               	ldr	w1, [x0, #0x28]
               	str	w1, [sp, #0x34cc]
               	ldr	w1, [x0, #0x2c]
               	str	w1, [sp, #0x34dc]
               	ldr	q0, [sp, #0x34b0]
               	ldr	q1, [sp, #0x34c0]
               	ldr	q2, [sp, #0x34d0]
               	str	q0, [sp, #0xa70]
               	str	q1, [sp, #0xa80]
               	str	q2, [sp, #0xa90]
               	ldp	w1, w2, [x0, #0x4]
               	ldp	w3, w5, [x0, #0xc]
               	ldp	w6, w7, [x0, #0x14]
               	ldp	w8, w9, [x0, #0x1c]
               	ldp	w10, w11, [x0, #0x24]
               	ldp	w12, w13, [x0, #0x2c]
               	str	w1, [sp, #0xab0]
               	str	w2, [sp, #0xab4]
               	str	w3, [sp, #0xab8]
               	str	w5, [sp, #0xabc]
               	str	w6, [sp, #0xac0]
               	str	w7, [sp, #0xac4]
               	str	w8, [sp, #0xac8]
               	str	w9, [sp, #0xacc]
               	str	w10, [sp, #0xad0]
               	str	w11, [sp, #0xad4]
               	str	w12, [sp, #0xad8]
               	str	w13, [sp, #0xadc]
               	ldr	w1, [x0, #0xc]
               	str	w1, [sp, #0x34e0]
               	ldr	w1, [x0, #0xc]
               	str	w1, [sp, #0x34e4]
               	ldr	w1, [x0, #0xc]
               	str	w1, [sp, #0x34e8]
               	ldr	w1, [x0, #0xc]
               	str	w1, [sp, #0x34ec]
               	ldr	w1, [x0, #0x10]
               	str	w1, [sp, #0x34f0]
               	ldr	w1, [x0, #0x10]
               	str	w1, [sp, #0x34f4]
               	ldr	w1, [x0, #0x10]
               	str	w1, [sp, #0x34f8]
               	ldr	w1, [x0, #0x10]
               	str	w1, [sp, #0x34fc]
               	ldr	w1, [x0, #0x14]
               	str	w1, [sp, #0x3500]
               	ldr	w1, [x0, #0x14]
               	str	w1, [sp, #0x3504]
               	ldr	w1, [x0, #0x14]
               	str	w1, [sp, #0x3508]
               	ldr	w1, [x0, #0x14]
               	str	w1, [sp, #0x350c]
               	ldr	q0, [sp, #0x34e0]
               	ldr	q1, [sp, #0x34f0]
               	ldr	q2, [sp, #0x3500]
               	str	q0, [sp, #0x1440]
               	str	q1, [sp, #0x1450]
               	str	q2, [sp, #0x1460]
               	add	x2, sp, #0xa70
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x470
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x2, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	add	x3, x0, #0x14
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x470
               	add	x2, x0, x1, lsl #4
               	ldr	w0, [x3, x1, lsl #2]
               	str	w0, [x2, #0xc]
               	add	x1, x1, #0x1
               	cmp	w1, #0x3
               	b.lt	<addr>
               	ldr	w0, [sp, #0x1470]
               	ldr	w6, [sp, #0x1474]
               	ldr	w9, [sp, #0x1478]
               	ldr	w12, [sp, #0x147c]
               	ldr	w2, [sp, #0x1480]
               	ldr	w5, [sp, #0x1484]
               	ldr	w8, [sp, #0x1488]
               	ldr	w11, [sp, #0x148c]
               	ldr	w1, [sp, #0x1490]
               	ldr	w3, [sp, #0x1494]
               	ldr	w7, [sp, #0x1498]
               	ldr	w10, [sp, #0x149c]
               	stp	w0, w2, [x4]
               	stp	w1, w6, [x4, #0x8]
               	stp	w5, w3, [x4, #0x10]
               	stp	w9, w8, [x4, #0x18]
               	stp	w7, w12, [x4, #0x20]
               	stp	w11, w10, [x4, #0x28]
               	add	x2, x4, #0x30
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x440
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x510
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x510
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x2, #0x20]
               	add	x1, sp, #0xab0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x4a0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x2, x4, #0x60
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x4a0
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
               	add	x0, sp, #0xa70
               	mov	x1, #0x30               // =48
               	bl	<addr>
               	add	x0, sp, #0xab0
               	mov	x1, #0x30               // =48
               	bl	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	ldr	q1, [x2]
               	ldr	q0, [x2, #0x10]
               	ldr	q3, [x2, #0x20]
               	ldr	q2, [x2, #0x30]
               	uzp1	v6.4s, v1.4s, v0.4s
               	uzp2	v7.4s, v1.4s, v0.4s
               	uzp1	v1.4s, v3.4s, v2.4s
               	uzp2	v4.4s, v3.4s, v2.4s
               	uzp1	v5.4s, v6.4s, v1.4s
               	str	q5, [sp, #0x3540]
               	uzp1	v3.4s, v7.4s, v4.4s
               	str	q3, [sp, #0x3550]
               	uzp2	v2.4s, v6.4s, v1.4s
               	str	q2, [sp, #0x3560]
               	uzp2	v1.4s, v7.4s, v4.4s
               	str	q1, [sp, #0x3570]
               	str	q5, [sp, #0xa70]
               	str	q3, [sp, #0xa80]
               	str	q2, [sp, #0xa90]
               	str	q1, [sp, #0xaa0]
               	add	x1, x2, #0x4
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x420
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x420
               	add	x0, sp, #0xab0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	ldr	w0, [x2, #0xc]
               	str	w0, [sp, #0x3580]
               	ldr	w0, [x2, #0xc]
               	str	w0, [sp, #0x3584]
               	ldr	w0, [x2, #0xc]
               	str	w0, [sp, #0x3588]
               	ldr	w0, [x2, #0xc]
               	str	w0, [sp, #0x358c]
               	ldr	w0, [x2, #0x10]
               	str	w0, [sp, #0x3590]
               	ldr	w0, [x2, #0x10]
               	str	w0, [sp, #0x3594]
               	ldr	w0, [x2, #0x10]
               	str	w0, [sp, #0x3598]
               	ldr	w0, [x2, #0x10]
               	str	w0, [sp, #0x359c]
               	ldr	w0, [x2, #0x14]
               	str	w0, [sp, #0x35a0]
               	ldr	w0, [x2, #0x14]
               	str	w0, [sp, #0x35a4]
               	ldr	w0, [x2, #0x14]
               	str	w0, [sp, #0x35a8]
               	ldr	w0, [x2, #0x14]
               	str	w0, [sp, #0x35ac]
               	ldr	w0, [x2, #0x18]
               	str	w0, [sp, #0x35b0]
               	ldr	w0, [x2, #0x18]
               	str	w0, [sp, #0x35b4]
               	ldr	w0, [x2, #0x18]
               	str	w0, [sp, #0x35b8]
               	ldr	w0, [x2, #0x18]
               	str	w0, [sp, #0x35bc]
               	ldr	q0, [sp, #0x3580]
               	ldr	q1, [sp, #0x3590]
               	ldr	q2, [sp, #0x35a0]
               	ldr	q3, [sp, #0x35b0]
               	str	q0, [sp, #0x14d0]
               	str	q1, [sp, #0x14e0]
               	str	q2, [sp, #0x14f0]
               	str	q3, [sp, #0x1500]
               	add	x1, sp, #0xa70
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x510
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
               	add	x0, x0, #0x510
               	add	x2, x0, x1, lsl #4
               	ldr	w0, [x3, x1, lsl #2]
               	str	w0, [x2, #0xc]
               	add	x1, x1, #0x1
               	cmp	w1, #0x4
               	b.lt	<addr>
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x510
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x550
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x550
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x5c0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	ldr	q1, [sp, #0x1550]
               	ldr	q0, [sp, #0x1570]
               	zip1	v3.4s, v1.4s, v0.4s
               	ldr	q1, [sp, #0x35c0]
               	ldr	q0, [sp, #0x35e0]
               	zip2	v4.4s, v1.4s, v0.4s
               	ldr	q1, [sp, #0x35d0]
               	ldr	q0, [sp, #0x35f0]
               	zip1	v2.4s, v1.4s, v0.4s
               	zip2	v1.4s, v1.4s, v0.4s
               	zip1	v0.4s, v3.4s, v2.4s
               	str	q0, [x4]
               	zip2	v0.4s, v3.4s, v2.4s
               	str	q0, [x4, #0x10]
               	zip1	v0.4s, v4.4s, v1.4s
               	str	q0, [x4, #0x20]
               	zip2	v0.4s, v4.4s, v1.4s
               	str	q0, [x4, #0x30]
               	add	x2, x4, #0x40
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x4d0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x600
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x600
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x2, #0x20]
               	ldp	x16, x17, [x0, #0x30]
               	stp	x16, x17, [x2, #0x30]
               	add	x1, sp, #0xab0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x590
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
               	add	x0, x0, #0x590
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
               	add	x0, sp, #0xa70
               	mov	x1, #0x40               // =64
               	bl	<addr>
               	add	x0, sp, #0xab0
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
               	str	d2, [sp, #0x5650]
               	str	d1, [sp, #0x5658]
               	ldp	w0, w1, [x2, #0x4]
               	ldp	w3, w4, [x2, #0xc]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	str	w0, [x17, #0x670]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	str	w1, [x17, #0x674]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	str	w3, [x17, #0x678]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	str	w4, [x17, #0x67c]
               	ldr	s0, [x2, #0xc]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	s0, [x17, #0x7d0]
               	ldr	s0, [x2, #0xc]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	s0, [x17, #0x7d4]
               	ldr	s0, [x2, #0x10]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	s0, [x17, #0x7d8]
               	ldr	s0, [x2, #0x10]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	s0, [x17, #0x7dc]
               	ldr	x0, [sp, #0x47d0]
               	ldr	x1, [sp, #0x47d8]
               	str	x0, [sp, #0x4590]
               	str	x1, [sp, #0x4598]
               	sub	x1, x29, #0x4d0
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x5b0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x2, x2, #0x14
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x5b0
               	add	x0, x0, x1, lsl #3
               	ldr	s0, [x2, x1, lsl #2]
               	str	s0, [x0, #0x4]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	add	x1, sp, #0x4, lsl #12   // =0x4000
               	add	x1, x1, #0x5b0
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x5a0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x1, sp, #0x4, lsl #12   // =0x4000
               	add	x1, x1, #0x5a0
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x7e0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	d1, [sp, #0x45a0]
               	ldr	d0, [sp, #0x45a8]
               	zip1	v0.2s, v1.2s, v0.2s
               	str	d0, [x5]
               	ldr	d1, [sp, #0x47e0]
               	ldr	d0, [sp, #0x47e8]
               	zip2	v0.2s, v1.2s, v0.2s
               	str	d0, [x5, #0x8]
               	add	x2, x5, #0x10
               	add	x1, sp, #0x4, lsl #12   // =0x4000
               	add	x1, x1, #0x590
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x7f0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x7f0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	sub	x1, x29, #0x4b0
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x5c0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x2, x5, #0x20
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x5c0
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
               	str	s0, [x17, #0xec8]
               	ldr	s0, [x1, #0x4]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	s0, [x17, #0xed0]
               	ldr	s0, [x1, #0x8]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	s0, [x17, #0xed8]
               	ldr	s0, [x1, #0xc]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	s0, [x17, #0xecc]
               	ldr	s0, [x1, #0x10]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	s0, [x17, #0xed4]
               	ldr	s0, [x1, #0x14]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	s0, [x17, #0xedc]
               	ldr	x0, [sp, #0x4ec8]
               	ldr	x2, [sp, #0x4ed0]
               	ldr	x3, [sp, #0x4ed8]
               	str	x0, [sp, #0x5648]
               	str	x2, [sp, #0x5650]
               	str	x3, [sp, #0x5658]
               	ldp	w0, w2, [x1, #0x4]
               	ldp	w3, w4, [x1, #0xc]
               	ldp	w5, w6, [x1, #0x14]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	str	w0, [x17, #0x668]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	str	w2, [x17, #0x66c]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	str	w3, [x17, #0x670]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	str	w4, [x17, #0x674]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	str	w5, [x17, #0x678]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	str	w6, [x17, #0x67c]
               	ldr	s0, [x1, #0xc]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	s0, [x17, #0xee0]
               	ldr	s0, [x1, #0xc]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	s0, [x17, #0xee4]
               	ldr	s0, [x1, #0x10]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	s0, [x17, #0xee8]
               	ldr	s0, [x1, #0x10]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	s0, [x17, #0xeec]
               	ldr	s0, [x1, #0x14]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	s0, [x17, #0xef0]
               	ldr	s0, [x1, #0x14]
               	add	x17, sp, #0x4, lsl #12  // =0x4000
               	str	s0, [x17, #0xef4]
               	ldr	x0, [sp, #0x4ee0]
               	ldr	x2, [sp, #0x4ee8]
               	ldr	x3, [sp, #0x4ef0]
               	str	x0, [sp, #0x4b98]
               	str	x2, [sp, #0x4ba0]
               	str	x3, [sp, #0x4ba8]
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
               	add	x16, sp, #0x4, lsl #12  // =0x4000
               	ldr	s0, [x16, #0xbb0]
               	str	s0, [x7]
               	add	x16, sp, #0x4, lsl #12  // =0x4000
               	ldr	s0, [x16, #0xf00]
               	str	s0, [x7, #0x4]
               	add	x16, sp, #0x4, lsl #12  // =0x4000
               	ldr	s0, [x16, #0xf08]
               	str	s0, [x7, #0x8]
               	add	x16, sp, #0x4, lsl #12  // =0x4000
               	ldr	s0, [x16, #0xefc]
               	str	s0, [x7, #0xc]
               	add	x16, sp, #0x4, lsl #12  // =0x4000
               	ldr	s0, [x16, #0xf04]
               	str	s0, [x7, #0x10]
               	add	x16, sp, #0x4, lsl #12  // =0x4000
               	ldr	s0, [x16, #0xf0c]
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
               	str	d6, [sp, #0x5640]
               	str	d5, [sp, #0x5648]
               	str	d3, [sp, #0x5650]
               	str	d1, [sp, #0x5658]
               	ldp	w0, w1, [x2, #0x4]
               	ldp	w3, w4, [x2, #0xc]
               	ldp	w5, w6, [x2, #0x14]
               	ldp	w7, w8, [x2, #0x1c]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	str	w0, [x17, #0x660]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	str	w1, [x17, #0x664]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	str	w3, [x17, #0x668]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	str	w4, [x17, #0x66c]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	str	w5, [x17, #0x670]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	str	w6, [x17, #0x674]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	str	w7, [x17, #0x678]
               	add	x17, sp, #0x5, lsl #12  // =0x5000
               	str	w8, [x17, #0x67c]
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
               	str	x0, [sp, #0x54a0]
               	str	x1, [sp, #0x54a8]
               	str	x3, [sp, #0x54b0]
               	str	x4, [sp, #0x54b8]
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
               	ldr	d1, [sp, #0x54c0]
               	ldr	d0, [sp, #0x54d0]
               	zip1	v3.2s, v1.2s, v0.2s
               	ldr	d1, [sp, #0x5a40]
               	ldr	d0, [sp, #0x5a50]
               	zip2	v4.2s, v1.2s, v0.2s
               	ldr	d1, [sp, #0x5a48]
               	ldr	d0, [sp, #0x5a58]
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
               	ldr	q3, [x1]
               	ldr	q1, [x1, #0x10]
               	uzp1	v2.4s, v3.4s, v1.4s
               	str	q2, [sp, #0x3640]
               	uzp2	v1.4s, v3.4s, v1.4s
               	str	q1, [sp, #0x3650]
               	str	q2, [sp, #0xa70]
               	str	q1, [sp, #0xa80]
               	ldp	w0, w2, [x1, #0x4]
               	ldp	w3, w4, [x1, #0xc]
               	ldp	w5, w6, [x1, #0x14]
               	ldp	w7, w8, [x1, #0x1c]
               	str	w0, [sp, #0xab0]
               	str	w2, [sp, #0xab4]
               	str	w3, [sp, #0xab8]
               	str	w4, [sp, #0xabc]
               	str	w5, [sp, #0xac0]
               	str	w6, [sp, #0xac4]
               	str	w7, [sp, #0xac8]
               	str	w8, [sp, #0xacc]
               	ldr	s0, [x1, #0xc]
               	str	s0, [sp, #0x3660]
               	ldr	s0, [x1, #0xc]
               	str	s0, [sp, #0x3664]
               	ldr	s0, [x1, #0xc]
               	str	s0, [sp, #0x3668]
               	ldr	s0, [x1, #0xc]
               	str	s0, [sp, #0x366c]
               	ldr	s0, [x1, #0x10]
               	str	s0, [sp, #0x3670]
               	ldr	s0, [x1, #0x10]
               	str	s0, [sp, #0x3674]
               	ldr	s0, [x1, #0x10]
               	str	s0, [sp, #0x3678]
               	ldr	s0, [x1, #0x10]
               	str	s0, [sp, #0x367c]
               	ldr	q0, [sp, #0x3660]
               	ldr	q1, [sp, #0x3670]
               	str	q0, [sp, #0x15d0]
               	str	q1, [sp, #0x15e0]
               	add	x2, sp, #0xa70
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x5f0
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x2, x1, #0x14
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x5f0
               	add	x0, x0, x1, lsl #4
               	ldr	s0, [x2, x1, lsl #2]
               	str	s0, [x0, #0xc]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x5f0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x610
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x610
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x680
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldr	q1, [sp, #0x1610]
               	ldr	q0, [sp, #0x1620]
               	zip1	v0.4s, v1.4s, v0.4s
               	str	q0, [x9]
               	ldr	q1, [sp, #0x3680]
               	ldr	q0, [sp, #0x3690]
               	zip2	v0.4s, v1.4s, v0.4s
               	str	q0, [x9, #0x10]
               	add	x2, x9, #0x20
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x5d0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x6a0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x6a0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	add	x1, sp, #0xab0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x630
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x2, x9, #0x40
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x630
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
               	add	x0, sp, #0xa70
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	add	x0, sp, #0xab0
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	ldr	s0, [x0]
               	str	s0, [sp, #0x36c0]
               	ldr	s0, [x0, #0x4]
               	str	s0, [sp, #0x36d0]
               	ldr	s0, [x0, #0x8]
               	str	s0, [sp, #0x36e0]
               	ldr	s0, [x0, #0xc]
               	str	s0, [sp, #0x36c4]
               	ldr	s0, [x0, #0x10]
               	str	s0, [sp, #0x36d4]
               	ldr	s0, [x0, #0x14]
               	str	s0, [sp, #0x36e4]
               	ldr	s0, [x0, #0x18]
               	str	s0, [sp, #0x36c8]
               	ldr	s0, [x0, #0x1c]
               	str	s0, [sp, #0x36d8]
               	ldr	s0, [x0, #0x20]
               	str	s0, [sp, #0x36e8]
               	ldr	s0, [x0, #0x24]
               	str	s0, [sp, #0x36cc]
               	ldr	s0, [x0, #0x28]
               	str	s0, [sp, #0x36dc]
               	ldr	s0, [x0, #0x2c]
               	str	s0, [sp, #0x36ec]
               	ldr	q0, [sp, #0x36c0]
               	ldr	q1, [sp, #0x36d0]
               	ldr	q2, [sp, #0x36e0]
               	str	q0, [sp, #0xa70]
               	str	q1, [sp, #0xa80]
               	str	q2, [sp, #0xa90]
               	ldp	w1, w2, [x0, #0x4]
               	ldp	w4, w5, [x0, #0xc]
               	ldp	w6, w7, [x0, #0x14]
               	ldp	w8, w9, [x0, #0x1c]
               	ldp	w10, w11, [x0, #0x24]
               	ldp	w12, w13, [x0, #0x2c]
               	str	w1, [sp, #0xab0]
               	str	w2, [sp, #0xab4]
               	str	w4, [sp, #0xab8]
               	str	w5, [sp, #0xabc]
               	str	w6, [sp, #0xac0]
               	str	w7, [sp, #0xac4]
               	str	w8, [sp, #0xac8]
               	str	w9, [sp, #0xacc]
               	str	w10, [sp, #0xad0]
               	str	w11, [sp, #0xad4]
               	str	w12, [sp, #0xad8]
               	str	w13, [sp, #0xadc]
               	ldr	s0, [x0, #0xc]
               	str	s0, [sp, #0x36f0]
               	ldr	s0, [x0, #0xc]
               	str	s0, [sp, #0x36f4]
               	ldr	s0, [x0, #0xc]
               	str	s0, [sp, #0x36f8]
               	ldr	s0, [x0, #0xc]
               	str	s0, [sp, #0x36fc]
               	ldr	s0, [x0, #0x10]
               	str	s0, [sp, #0x3700]
               	ldr	s0, [x0, #0x10]
               	str	s0, [sp, #0x3704]
               	ldr	s0, [x0, #0x10]
               	str	s0, [sp, #0x3708]
               	ldr	s0, [x0, #0x10]
               	str	s0, [sp, #0x370c]
               	ldr	s0, [x0, #0x14]
               	str	s0, [sp, #0x3710]
               	ldr	s0, [x0, #0x14]
               	str	s0, [sp, #0x3714]
               	ldr	s0, [x0, #0x14]
               	str	s0, [sp, #0x3718]
               	ldr	s0, [x0, #0x14]
               	str	s0, [sp, #0x371c]
               	ldr	q0, [sp, #0x36f0]
               	ldr	q1, [sp, #0x3700]
               	ldr	q2, [sp, #0x3710]
               	str	q0, [sp, #0x1650]
               	str	q1, [sp, #0x1660]
               	str	q2, [sp, #0x1670]
               	add	x2, sp, #0xa70
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x680
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x2, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	add	x2, x0, #0x14
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x680
               	add	x0, x0, x1, lsl #4
               	ldr	s0, [x2, x1, lsl #2]
               	str	s0, [x0, #0xc]
               	add	x1, x1, #0x1
               	cmp	w1, #0x3
               	b.lt	<addr>
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x680
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x6b0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x6b0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x720
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldr	s0, [sp, #0x16b0]
               	str	s0, [x3]
               	ldr	s0, [sp, #0x3730]
               	str	s0, [x3, #0x4]
               	ldr	s0, [sp, #0x3740]
               	str	s0, [x3, #0x8]
               	ldr	s0, [sp, #0x3724]
               	str	s0, [x3, #0xc]
               	ldr	s0, [sp, #0x3734]
               	str	s0, [x3, #0x10]
               	ldr	s0, [sp, #0x3744]
               	str	s0, [x3, #0x14]
               	ldr	s0, [sp, #0x3728]
               	str	s0, [x3, #0x18]
               	ldr	s0, [sp, #0x3738]
               	str	s0, [x3, #0x1c]
               	ldr	s0, [sp, #0x3748]
               	str	s0, [x3, #0x20]
               	ldr	s0, [sp, #0x372c]
               	str	s0, [x3, #0x24]
               	ldr	s0, [sp, #0x373c]
               	str	s0, [x3, #0x28]
               	ldr	s0, [sp, #0x374c]
               	str	s0, [x3, #0x2c]
               	add	x2, x3, #0x30
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x650
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x750
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x750
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x2, #0x20]
               	add	x1, sp, #0xab0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x6e0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x2, x3, #0x60
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x6e0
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
               	add	x0, sp, #0xa70
               	mov	x1, #0x30               // =48
               	bl	<addr>
               	add	x0, sp, #0xab0
               	mov	x1, #0x30               // =48
               	bl	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	ldr	q1, [x2]
               	ldr	q0, [x2, #0x10]
               	ldr	q3, [x2, #0x20]
               	ldr	q2, [x2, #0x30]
               	uzp1	v6.4s, v1.4s, v0.4s
               	uzp2	v7.4s, v1.4s, v0.4s
               	uzp1	v1.4s, v3.4s, v2.4s
               	uzp2	v4.4s, v3.4s, v2.4s
               	uzp1	v5.4s, v6.4s, v1.4s
               	str	q5, [sp, #0x3780]
               	uzp1	v3.4s, v7.4s, v4.4s
               	str	q3, [sp, #0x3790]
               	uzp2	v2.4s, v6.4s, v1.4s
               	str	q2, [sp, #0x37a0]
               	uzp2	v1.4s, v7.4s, v4.4s
               	str	q1, [sp, #0x37b0]
               	str	q5, [sp, #0xa70]
               	str	q3, [sp, #0xa80]
               	str	q2, [sp, #0xa90]
               	str	q1, [sp, #0xaa0]
               	add	x1, x2, #0x4
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x460
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x460
               	add	x0, sp, #0xab0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	ldr	s0, [x2, #0xc]
               	str	s0, [sp, #0x37c0]
               	ldr	s0, [x2, #0xc]
               	str	s0, [sp, #0x37c4]
               	ldr	s0, [x2, #0xc]
               	str	s0, [sp, #0x37c8]
               	ldr	s0, [x2, #0xc]
               	str	s0, [sp, #0x37cc]
               	ldr	s0, [x2, #0x10]
               	str	s0, [sp, #0x37d0]
               	ldr	s0, [x2, #0x10]
               	str	s0, [sp, #0x37d4]
               	ldr	s0, [x2, #0x10]
               	str	s0, [sp, #0x37d8]
               	ldr	s0, [x2, #0x10]
               	str	s0, [sp, #0x37dc]
               	ldr	s0, [x2, #0x14]
               	str	s0, [sp, #0x37e0]
               	ldr	s0, [x2, #0x14]
               	str	s0, [sp, #0x37e4]
               	ldr	s0, [x2, #0x14]
               	str	s0, [sp, #0x37e8]
               	ldr	s0, [x2, #0x14]
               	str	s0, [sp, #0x37ec]
               	ldr	s0, [x2, #0x18]
               	str	s0, [sp, #0x37f0]
               	ldr	s0, [x2, #0x18]
               	str	s0, [sp, #0x37f4]
               	ldr	s0, [x2, #0x18]
               	str	s0, [sp, #0x37f8]
               	ldr	s0, [x2, #0x18]
               	str	s0, [sp, #0x37fc]
               	ldr	q0, [sp, #0x37c0]
               	ldr	q1, [sp, #0x37d0]
               	ldr	q2, [sp, #0x37e0]
               	ldr	q3, [sp, #0x37f0]
               	str	q0, [sp, #0x1710]
               	str	q1, [sp, #0x1720]
               	str	q2, [sp, #0x1730]
               	str	q3, [sp, #0x1740]
               	add	x1, sp, #0xa70
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x750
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
               	add	x0, x0, #0x750
               	add	x0, x0, x1, lsl #4
               	ldr	s0, [x2, x1, lsl #2]
               	str	s0, [x0, #0xc]
               	add	x1, x1, #0x1
               	cmp	w1, #0x4
               	b.lt	<addr>
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x750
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
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x790
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x800
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	ldr	q1, [sp, #0x1790]
               	ldr	q0, [sp, #0x17b0]
               	zip1	v3.4s, v1.4s, v0.4s
               	ldr	q1, [sp, #0x3800]
               	ldr	q0, [sp, #0x3820]
               	zip2	v4.4s, v1.4s, v0.4s
               	ldr	q1, [sp, #0x3810]
               	ldr	q0, [sp, #0x3830]
               	zip1	v2.4s, v1.4s, v0.4s
               	zip2	v1.4s, v1.4s, v0.4s
               	zip1	v0.4s, v3.4s, v2.4s
               	str	q0, [x3]
               	zip2	v0.4s, v3.4s, v2.4s
               	str	q0, [x3, #0x10]
               	zip1	v0.4s, v4.4s, v1.4s
               	str	q0, [x3, #0x20]
               	zip2	v0.4s, v4.4s, v1.4s
               	str	q0, [x3, #0x30]
               	add	x2, x3, #0x40
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x710
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x840
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x840
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x2, #0x20]
               	ldp	x16, x17, [x0, #0x30]
               	stp	x16, x17, [x2, #0x30]
               	add	x1, sp, #0xab0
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
               	add	x2, x3, #0x80
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x7d0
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
               	add	x0, sp, #0xa70
               	mov	x1, #0x40               // =64
               	bl	<addr>
               	add	x0, sp, #0xab0
               	mov	x1, #0x40               // =64
               	bl	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	ldp	x0, x1, [x2]
               	str	x0, [sp, #0x5650]
               	str	x1, [sp, #0x5658]
               	ldp	x0, x1, [x2, #0x8]
               	str	x0, [sp, #0x5670]
               	str	x1, [sp, #0x5678]
               	ldp	x0, x1, [x2, #0x18]
               	str	x0, [sp, #0x45d0]
               	str	x1, [sp, #0x45d8]
               	sub	x1, x29, #0x4d0
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x5e0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x3, x2, #0x28
               	mov	x1, #0x0                // =0
               	add	x2, sp, #0x4, lsl #12   // =0x4000
               	add	x2, x2, #0x5e0
               	ldr	x0, [x3, x1, lsl #3]
               	str	x0, [x2, x1, lsl #3]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	ldr	x0, [sp, #0x45e0]
               	ldr	x1, [sp, #0x45e8]
               	stp	x0, x1, [x4]
               	add	x2, x4, #0x10
               	add	x1, sp, #0x4, lsl #12   // =0x4000
               	add	x1, x1, #0x5d0
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x800
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x800
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	sub	x1, x29, #0x4b0
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x5f0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x2, x4, #0x20
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x5f0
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
               	str	x0, [sp, #0x5648]
               	str	x3, [sp, #0x5650]
               	str	x1, [sp, #0x5658]
               	ldp	x0, x1, [x2, #0x8]
               	ldr	x3, [x2, #0x18]
               	str	x0, [sp, #0x5668]
               	str	x1, [sp, #0x5670]
               	str	x3, [sp, #0x5678]
               	ldp	x0, x3, [x2, #0x18]
               	ldr	x1, [x2, #0x28]
               	str	x0, [sp, #0x4bf8]
               	str	x3, [sp, #0x4c00]
               	str	x1, [sp, #0x4c08]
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
               	ldr	x0, [sp, #0x4c10]
               	ldr	x1, [sp, #0x4c18]
               	ldr	x2, [sp, #0x4c20]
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
               	str	x0, [sp, #0x5640]
               	str	x4, [sp, #0x5648]
               	str	x3, [sp, #0x5650]
               	str	x1, [sp, #0x5658]
               	ldp	x0, x1, [x2, #0x8]
               	ldp	x3, x4, [x2, #0x18]
               	str	x0, [sp, #0x5660]
               	str	x1, [sp, #0x5668]
               	str	x3, [sp, #0x5670]
               	str	x4, [sp, #0x5678]
               	ldp	x0, x4, [x2, #0x18]
               	ldp	x3, x1, [x2, #0x28]
               	str	x0, [sp, #0x5520]
               	str	x4, [sp, #0x5528]
               	str	x3, [sp, #0x5530]
               	str	x1, [sp, #0x5538]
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
               	ldr	x0, [sp, #0x5540]
               	ldr	x1, [sp, #0x5548]
               	ldr	x2, [sp, #0x5550]
               	ldr	x3, [sp, #0x5558]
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
               	ldr	q3, [x2]
               	ldr	q1, [x2, #0x10]
               	uzp1	v2.2d, v3.2d, v1.2d
               	str	q2, [sp, #0x3880]
               	uzp2	v1.2d, v3.2d, v1.2d
               	str	q1, [sp, #0x3890]
               	str	q2, [sp, #0xa70]
               	str	q1, [sp, #0xa80]
               	ldp	x0, x1, [x2, #0x8]
               	ldp	x3, x4, [x2, #0x18]
               	str	x0, [sp, #0xab0]
               	str	x1, [sp, #0xab8]
               	str	x3, [sp, #0xac0]
               	str	x4, [sp, #0xac8]
               	ldr	x0, [x2, #0x18]
               	str	x0, [sp, #0x38a0]
               	ldr	x0, [x2, #0x18]
               	str	x0, [sp, #0x38a8]
               	ldr	x0, [x2, #0x20]
               	str	x0, [sp, #0x38b0]
               	ldr	x0, [x2, #0x20]
               	str	x0, [sp, #0x38b8]
               	ldr	q0, [sp, #0x38a0]
               	ldr	q1, [sp, #0x38b0]
               	str	q0, [sp, #0x1810]
               	str	q1, [sp, #0x1820]
               	add	x1, sp, #0xa70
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
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x830
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x850
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x850
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x8c0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldr	q1, [sp, #0x1850]
               	ldr	q0, [sp, #0x1860]
               	zip1	v0.2d, v1.2d, v0.2d
               	str	q0, [x5]
               	ldr	q1, [sp, #0x38c0]
               	ldr	q0, [sp, #0x38d0]
               	zip2	v0.2d, v1.2d, v0.2d
               	str	q0, [x5, #0x10]
               	add	x2, x5, #0x20
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x810
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x8e0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x8e0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	add	x1, sp, #0xab0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x870
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x2, x5, #0x40
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x870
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
               	add	x0, sp, #0xa70
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	add	x0, sp, #0xab0
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x7, <page>
               	add	x7, x7, <lo12>
               	ldr	x0, [x1]
               	str	x0, [sp, #0x3900]
               	ldr	x0, [x1, #0x8]
               	str	x0, [sp, #0x3910]
               	ldr	x0, [x1, #0x10]
               	str	x0, [sp, #0x3920]
               	ldr	x0, [x1, #0x18]
               	str	x0, [sp, #0x3908]
               	ldr	x0, [x1, #0x20]
               	str	x0, [sp, #0x3918]
               	ldr	x0, [x1, #0x28]
               	str	x0, [sp, #0x3928]
               	ldr	q0, [sp, #0x3900]
               	ldr	q1, [sp, #0x3910]
               	ldr	q2, [sp, #0x3920]
               	str	q0, [sp, #0xa70]
               	str	q1, [sp, #0xa80]
               	str	q2, [sp, #0xa90]
               	ldp	x0, x2, [x1, #0x8]
               	ldp	x3, x4, [x1, #0x18]
               	ldp	x5, x6, [x1, #0x28]
               	str	x0, [sp, #0xab0]
               	str	x2, [sp, #0xab8]
               	str	x3, [sp, #0xac0]
               	str	x4, [sp, #0xac8]
               	str	x5, [sp, #0xad0]
               	str	x6, [sp, #0xad8]
               	ldr	x0, [x1, #0x18]
               	str	x0, [sp, #0x3930]
               	ldr	x0, [x1, #0x18]
               	str	x0, [sp, #0x3938]
               	ldr	x0, [x1, #0x20]
               	str	x0, [sp, #0x3940]
               	ldr	x0, [x1, #0x20]
               	str	x0, [sp, #0x3948]
               	ldr	x0, [x1, #0x28]
               	str	x0, [sp, #0x3950]
               	ldr	x0, [x1, #0x28]
               	str	x0, [sp, #0x3958]
               	ldr	q0, [sp, #0x3930]
               	ldr	q1, [sp, #0x3940]
               	ldr	q2, [sp, #0x3950]
               	str	q0, [sp, #0x1890]
               	str	q1, [sp, #0x18a0]
               	str	q2, [sp, #0x18b0]
               	add	x2, sp, #0xa70
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x8c0
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x2, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x3, x1, #0x28
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x8c0
               	add	x2, x0, x1, lsl #4
               	ldr	x0, [x3, x1, lsl #3]
               	str	x0, [x2, #0x8]
               	add	x1, x1, #0x1
               	cmp	w1, #0x3
               	b.lt	<addr>
               	ldr	x0, [sp, #0x18c0]
               	ldr	x3, [sp, #0x18c8]
               	ldr	x1, [sp, #0x18d0]
               	ldr	x4, [sp, #0x18d8]
               	ldr	x2, [sp, #0x18e0]
               	ldr	x5, [sp, #0x18e8]
               	stp	x0, x1, [x7]
               	stp	x2, x3, [x7, #0x10]
               	stp	x4, x5, [x7, #0x20]
               	add	x2, x7, #0x30
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x890
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x960
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x960
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x2, #0x20]
               	add	x1, sp, #0xab0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x8f0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x2, x7, #0x60
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x8f0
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
               	add	x0, sp, #0xa70
               	mov	x1, #0x30               // =48
               	bl	<addr>
               	add	x0, sp, #0xab0
               	mov	x1, #0x30               // =48
               	bl	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x9, <page>
               	add	x9, x9, <lo12>
               	ldr	q1, [x2]
               	ldr	q0, [x2, #0x10]
               	ldr	q3, [x2, #0x20]
               	ldr	q2, [x2, #0x30]
               	uzp1	v6.2d, v1.2d, v0.2d
               	uzp2	v7.2d, v1.2d, v0.2d
               	uzp1	v1.2d, v3.2d, v2.2d
               	uzp2	v4.2d, v3.2d, v2.2d
               	uzp1	v5.2d, v6.2d, v1.2d
               	str	q5, [sp, #0x3990]
               	uzp1	v3.2d, v7.2d, v4.2d
               	str	q3, [sp, #0x39a0]
               	uzp2	v2.2d, v6.2d, v1.2d
               	str	q2, [sp, #0x39b0]
               	uzp2	v1.2d, v7.2d, v4.2d
               	str	q1, [sp, #0x39c0]
               	str	q5, [sp, #0xa70]
               	str	q3, [sp, #0xa80]
               	str	q2, [sp, #0xa90]
               	str	q1, [sp, #0xaa0]
               	ldp	x0, x1, [x2, #0x8]
               	ldp	x3, x4, [x2, #0x18]
               	ldp	x5, x6, [x2, #0x28]
               	ldp	x7, x8, [x2, #0x38]
               	str	x0, [sp, #0xab0]
               	str	x1, [sp, #0xab8]
               	str	x3, [sp, #0xac0]
               	str	x4, [sp, #0xac8]
               	str	x5, [sp, #0xad0]
               	str	x6, [sp, #0xad8]
               	str	x7, [sp, #0xae0]
               	str	x8, [sp, #0xae8]
               	ldr	x0, [x2, #0x18]
               	str	x0, [sp, #0x39d0]
               	ldr	x0, [x2, #0x18]
               	str	x0, [sp, #0x39d8]
               	ldr	x0, [x2, #0x20]
               	str	x0, [sp, #0x39e0]
               	ldr	x0, [x2, #0x20]
               	str	x0, [sp, #0x39e8]
               	ldr	x0, [x2, #0x28]
               	str	x0, [sp, #0x39f0]
               	ldr	x0, [x2, #0x28]
               	str	x0, [sp, #0x39f8]
               	ldr	x0, [x2, #0x30]
               	str	x0, [sp, #0x3a00]
               	ldr	x0, [x2, #0x30]
               	str	x0, [sp, #0x3a08]
               	ldr	q0, [sp, #0x39d0]
               	ldr	q1, [sp, #0x39e0]
               	ldr	q2, [sp, #0x39f0]
               	ldr	q3, [sp, #0x3a00]
               	str	q0, [sp, #0x1920]
               	str	q1, [sp, #0x1930]
               	str	q2, [sp, #0x1940]
               	str	q3, [sp, #0x1950]
               	add	x1, sp, #0xa70
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x960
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
               	add	x0, x0, #0x960
               	add	x2, x0, x1, lsl #4
               	ldr	x0, [x3, x1, lsl #3]
               	str	x0, [x2, #0x8]
               	add	x1, x1, #0x1
               	cmp	w1, #0x4
               	b.lt	<addr>
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x960
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x9a0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x9a0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0xa10
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	ldr	q1, [sp, #0x19a0]
               	ldr	q0, [sp, #0x19c0]
               	zip1	v3.2d, v1.2d, v0.2d
               	ldr	q1, [sp, #0x3a10]
               	ldr	q0, [sp, #0x3a30]
               	zip2	v4.2d, v1.2d, v0.2d
               	ldr	q1, [sp, #0x3a20]
               	ldr	q0, [sp, #0x3a40]
               	zip1	v2.2d, v1.2d, v0.2d
               	zip2	v1.2d, v1.2d, v0.2d
               	zip1	v0.2d, v3.2d, v2.2d
               	str	q0, [x9]
               	zip2	v0.2d, v3.2d, v2.2d
               	str	q0, [x9, #0x10]
               	zip1	v0.2d, v4.2d, v1.2d
               	str	q0, [x9, #0x20]
               	zip2	v0.2d, v4.2d, v1.2d
               	str	q0, [x9, #0x30]
               	add	x2, x9, #0x40
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x920
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0xa50
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0xa50
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x2, #0x20]
               	ldp	x16, x17, [x0, #0x30]
               	stp	x16, x17, [x2, #0x30]
               	add	x1, sp, #0xab0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x9e0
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
               	add	x0, x0, #0x9e0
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
               	add	x0, sp, #0xa70
               	mov	x1, #0x40               // =64
               	bl	<addr>
               	add	x0, sp, #0xab0
               	mov	x1, #0x40               // =64
               	bl	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	ldp	x0, x1, [x2]
               	str	x0, [sp, #0x5650]
               	str	x1, [sp, #0x5658]
               	ldp	x0, x1, [x2, #0x8]
               	str	x0, [sp, #0x5670]
               	str	x1, [sp, #0x5678]
               	ldp	x0, x1, [x2, #0x18]
               	str	x0, [sp, #0x4600]
               	str	x1, [sp, #0x4608]
               	sub	x1, x29, #0x4d0
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x610
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x3, x2, #0x28
               	mov	x1, #0x0                // =0
               	add	x2, sp, #0x4, lsl #12   // =0x4000
               	add	x2, x2, #0x610
               	ldr	x0, [x3, x1, lsl #3]
               	str	x0, [x2, x1, lsl #3]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	ldr	x0, [sp, #0x4610]
               	ldr	x1, [sp, #0x4618]
               	stp	x0, x1, [x4]
               	add	x2, x4, #0x10
               	add	x1, sp, #0x4, lsl #12   // =0x4000
               	add	x1, x1, #0x600
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x810
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x810
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	sub	x1, x29, #0x4b0
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x620
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x2, x4, #0x20
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x620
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
               	str	x0, [sp, #0x5648]
               	str	x3, [sp, #0x5650]
               	str	x1, [sp, #0x5658]
               	ldp	x0, x1, [x2, #0x8]
               	ldr	x3, [x2, #0x18]
               	str	x0, [sp, #0x5668]
               	str	x1, [sp, #0x5670]
               	str	x3, [sp, #0x5678]
               	ldp	x0, x3, [x2, #0x18]
               	ldr	x1, [x2, #0x28]
               	str	x0, [sp, #0x4c40]
               	str	x3, [sp, #0x4c48]
               	str	x1, [sp, #0x4c50]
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
               	ldr	x0, [sp, #0x4c58]
               	ldr	x1, [sp, #0x4c60]
               	ldr	x2, [sp, #0x4c68]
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
               	str	x0, [sp, #0x5640]
               	str	x4, [sp, #0x5648]
               	str	x3, [sp, #0x5650]
               	str	x1, [sp, #0x5658]
               	ldp	x0, x1, [x2, #0x8]
               	ldp	x3, x4, [x2, #0x18]
               	str	x0, [sp, #0x5660]
               	str	x1, [sp, #0x5668]
               	str	x3, [sp, #0x5670]
               	str	x4, [sp, #0x5678]
               	ldp	x0, x4, [x2, #0x18]
               	ldp	x3, x1, [x2, #0x28]
               	str	x0, [sp, #0x5580]
               	str	x4, [sp, #0x5588]
               	str	x3, [sp, #0x5590]
               	str	x1, [sp, #0x5598]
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
               	ldr	x0, [sp, #0x55a0]
               	ldr	x1, [sp, #0x55a8]
               	ldr	x2, [sp, #0x55b0]
               	ldr	x3, [sp, #0x55b8]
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
               	ldr	q3, [x2]
               	ldr	q1, [x2, #0x10]
               	uzp1	v2.2d, v3.2d, v1.2d
               	str	q2, [sp, #0x3a90]
               	uzp2	v1.2d, v3.2d, v1.2d
               	str	q1, [sp, #0x3aa0]
               	str	q2, [sp, #0xa70]
               	str	q1, [sp, #0xa80]
               	ldp	x0, x1, [x2, #0x8]
               	ldp	x3, x4, [x2, #0x18]
               	str	x0, [sp, #0xab0]
               	str	x1, [sp, #0xab8]
               	str	x3, [sp, #0xac0]
               	str	x4, [sp, #0xac8]
               	ldr	x0, [x2, #0x18]
               	str	x0, [sp, #0x3ab0]
               	ldr	x0, [x2, #0x18]
               	str	x0, [sp, #0x3ab8]
               	ldr	x0, [x2, #0x20]
               	str	x0, [sp, #0x3ac0]
               	ldr	x0, [x2, #0x20]
               	str	x0, [sp, #0x3ac8]
               	ldr	q0, [sp, #0x3ab0]
               	ldr	q1, [sp, #0x3ac0]
               	str	q0, [sp, #0x1a20]
               	str	q1, [sp, #0x1a30]
               	add	x1, sp, #0xa70
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xa40
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x3, x2, #0x28
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xa40
               	add	x2, x0, x1, lsl #4
               	ldr	x0, [x3, x1, lsl #3]
               	str	x0, [x2, #0x8]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0xa40
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xa60
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0xa60
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0xad0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldr	q1, [sp, #0x1a60]
               	ldr	q0, [sp, #0x1a70]
               	zip1	v0.2d, v1.2d, v0.2d
               	str	q0, [x5]
               	ldr	q1, [sp, #0x3ad0]
               	ldr	q0, [sp, #0x3ae0]
               	zip2	v0.2d, v1.2d, v0.2d
               	str	q0, [x5, #0x10]
               	add	x2, x5, #0x20
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0xa20
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0xaf0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0xaf0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	add	x1, sp, #0xab0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xa80
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x2, x5, #0x40
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xa80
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
               	add	x0, sp, #0xa70
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	add	x0, sp, #0xab0
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x7, <page>
               	add	x7, x7, <lo12>
               	ldr	x0, [x1]
               	str	x0, [sp, #0x3b10]
               	ldr	x0, [x1, #0x8]
               	str	x0, [sp, #0x3b20]
               	ldr	x0, [x1, #0x10]
               	str	x0, [sp, #0x3b30]
               	ldr	x0, [x1, #0x18]
               	str	x0, [sp, #0x3b18]
               	ldr	x0, [x1, #0x20]
               	str	x0, [sp, #0x3b28]
               	ldr	x0, [x1, #0x28]
               	str	x0, [sp, #0x3b38]
               	ldr	q0, [sp, #0x3b10]
               	ldr	q1, [sp, #0x3b20]
               	ldr	q2, [sp, #0x3b30]
               	str	q0, [sp, #0xa70]
               	str	q1, [sp, #0xa80]
               	str	q2, [sp, #0xa90]
               	ldp	x0, x2, [x1, #0x8]
               	ldp	x3, x4, [x1, #0x18]
               	ldp	x5, x6, [x1, #0x28]
               	str	x0, [sp, #0xab0]
               	str	x2, [sp, #0xab8]
               	str	x3, [sp, #0xac0]
               	str	x4, [sp, #0xac8]
               	str	x5, [sp, #0xad0]
               	str	x6, [sp, #0xad8]
               	ldr	x0, [x1, #0x18]
               	str	x0, [sp, #0x3b40]
               	ldr	x0, [x1, #0x18]
               	str	x0, [sp, #0x3b48]
               	ldr	x0, [x1, #0x20]
               	str	x0, [sp, #0x3b50]
               	ldr	x0, [x1, #0x20]
               	str	x0, [sp, #0x3b58]
               	ldr	x0, [x1, #0x28]
               	str	x0, [sp, #0x3b60]
               	ldr	x0, [x1, #0x28]
               	str	x0, [sp, #0x3b68]
               	ldr	q0, [sp, #0x3b40]
               	ldr	q1, [sp, #0x3b50]
               	ldr	q2, [sp, #0x3b60]
               	str	q0, [sp, #0x1aa0]
               	str	q1, [sp, #0x1ab0]
               	str	q2, [sp, #0x1ac0]
               	add	x2, sp, #0xa70
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xad0
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x2, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x3, x1, #0x28
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xad0
               	add	x2, x0, x1, lsl #4
               	ldr	x0, [x3, x1, lsl #3]
               	str	x0, [x2, #0x8]
               	add	x1, x1, #0x1
               	cmp	w1, #0x3
               	b.lt	<addr>
               	ldr	x0, [sp, #0x1ad0]
               	ldr	x3, [sp, #0x1ad8]
               	ldr	x1, [sp, #0x1ae0]
               	ldr	x4, [sp, #0x1ae8]
               	ldr	x2, [sp, #0x1af0]
               	ldr	x5, [sp, #0x1af8]
               	stp	x0, x1, [x7]
               	stp	x2, x3, [x7, #0x10]
               	stp	x4, x5, [x7, #0x20]
               	add	x2, x7, #0x30
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0xaa0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0xb70
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0xb70
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x2, #0x20]
               	add	x1, sp, #0xab0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xb00
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x2, x7, #0x60
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xb00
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
               	add	x0, sp, #0xa70
               	mov	x1, #0x30               // =48
               	bl	<addr>
               	add	x0, sp, #0xab0
               	mov	x1, #0x30               // =48
               	bl	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x9, <page>
               	add	x9, x9, <lo12>
               	ldr	q1, [x2]
               	ldr	q0, [x2, #0x10]
               	ldr	q3, [x2, #0x20]
               	ldr	q2, [x2, #0x30]
               	uzp1	v6.2d, v1.2d, v0.2d
               	uzp2	v7.2d, v1.2d, v0.2d
               	uzp1	v1.2d, v3.2d, v2.2d
               	uzp2	v4.2d, v3.2d, v2.2d
               	uzp1	v5.2d, v6.2d, v1.2d
               	str	q5, [sp, #0x3ba0]
               	uzp1	v3.2d, v7.2d, v4.2d
               	str	q3, [sp, #0x3bb0]
               	uzp2	v2.2d, v6.2d, v1.2d
               	str	q2, [sp, #0x3bc0]
               	uzp2	v1.2d, v7.2d, v4.2d
               	str	q1, [sp, #0x3bd0]
               	str	q5, [sp, #0xa70]
               	str	q3, [sp, #0xa80]
               	str	q2, [sp, #0xa90]
               	str	q1, [sp, #0xaa0]
               	ldp	x0, x1, [x2, #0x8]
               	ldp	x3, x4, [x2, #0x18]
               	ldp	x5, x6, [x2, #0x28]
               	ldp	x7, x8, [x2, #0x38]
               	str	x0, [sp, #0xab0]
               	str	x1, [sp, #0xab8]
               	str	x3, [sp, #0xac0]
               	str	x4, [sp, #0xac8]
               	str	x5, [sp, #0xad0]
               	str	x6, [sp, #0xad8]
               	str	x7, [sp, #0xae0]
               	str	x8, [sp, #0xae8]
               	ldr	x0, [x2, #0x18]
               	str	x0, [sp, #0x3be0]
               	ldr	x0, [x2, #0x18]
               	str	x0, [sp, #0x3be8]
               	ldr	x0, [x2, #0x20]
               	str	x0, [sp, #0x3bf0]
               	ldr	x0, [x2, #0x20]
               	str	x0, [sp, #0x3bf8]
               	ldr	x0, [x2, #0x28]
               	str	x0, [sp, #0x3c00]
               	ldr	x0, [x2, #0x28]
               	str	x0, [sp, #0x3c08]
               	ldr	x0, [x2, #0x30]
               	str	x0, [sp, #0x3c10]
               	ldr	x0, [x2, #0x30]
               	str	x0, [sp, #0x3c18]
               	ldr	q0, [sp, #0x3be0]
               	ldr	q1, [sp, #0x3bf0]
               	ldr	q2, [sp, #0x3c00]
               	ldr	q3, [sp, #0x3c10]
               	str	q0, [sp, #0x1b30]
               	str	q1, [sp, #0x1b40]
               	str	q2, [sp, #0x1b50]
               	str	q3, [sp, #0x1b60]
               	add	x1, sp, #0xa70
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xb70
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
               	add	x0, x0, #0xb70
               	add	x2, x0, x1, lsl #4
               	ldr	x0, [x3, x1, lsl #3]
               	str	x0, [x2, #0x8]
               	add	x1, x1, #0x1
               	cmp	w1, #0x4
               	b.lt	<addr>
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0xb70
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xbb0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0xbb0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0xc20
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	ldr	q1, [sp, #0x1bb0]
               	ldr	q0, [sp, #0x1bd0]
               	zip1	v3.2d, v1.2d, v0.2d
               	ldr	q1, [sp, #0x3c20]
               	ldr	q0, [sp, #0x3c40]
               	zip2	v4.2d, v1.2d, v0.2d
               	ldr	q1, [sp, #0x3c30]
               	ldr	q0, [sp, #0x3c50]
               	zip1	v2.2d, v1.2d, v0.2d
               	zip2	v1.2d, v1.2d, v0.2d
               	zip1	v0.2d, v3.2d, v2.2d
               	str	q0, [x9]
               	zip2	v0.2d, v3.2d, v2.2d
               	str	q0, [x9, #0x10]
               	zip1	v0.2d, v4.2d, v1.2d
               	str	q0, [x9, #0x20]
               	zip2	v0.2d, v4.2d, v1.2d
               	str	q0, [x9, #0x30]
               	add	x2, x9, #0x40
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0xb30
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0xc60
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0xc60
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x2, #0x20]
               	ldp	x16, x17, [x0, #0x30]
               	stp	x16, x17, [x2, #0x30]
               	add	x1, sp, #0xab0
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
               	add	x2, x9, #0x80
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xbf0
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
               	add	x0, sp, #0xa70
               	mov	x1, #0x40               // =64
               	bl	<addr>
               	add	x0, sp, #0xab0
               	mov	x1, #0x40               // =64
               	bl	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	ldp	x0, x1, [x2]
               	str	x0, [sp, #0x5650]
               	str	x1, [sp, #0x5658]
               	ldp	x0, x1, [x2, #0x8]
               	str	x0, [sp, #0x5670]
               	str	x1, [sp, #0x5678]
               	ldp	x0, x1, [x2, #0x18]
               	str	x0, [sp, #0x4630]
               	str	x1, [sp, #0x4638]
               	sub	x1, x29, #0x4d0
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x640
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x3, x2, #0x28
               	mov	x1, #0x0                // =0
               	add	x2, sp, #0x4, lsl #12   // =0x4000
               	add	x2, x2, #0x640
               	ldr	x0, [x3, x1, lsl #3]
               	str	x0, [x2, x1, lsl #3]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	ldr	x0, [sp, #0x4640]
               	ldr	x1, [sp, #0x4648]
               	stp	x0, x1, [x4]
               	add	x2, x4, #0x10
               	add	x1, sp, #0x4, lsl #12   // =0x4000
               	add	x1, x1, #0x630
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x820
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x820
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	sub	x1, x29, #0x4b0
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x650
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x2, x4, #0x20
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x650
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
               	str	x0, [sp, #0x5648]
               	str	x3, [sp, #0x5650]
               	str	x1, [sp, #0x5658]
               	ldp	x0, x1, [x2, #0x8]
               	ldr	x3, [x2, #0x18]
               	str	x0, [sp, #0x5668]
               	str	x1, [sp, #0x5670]
               	str	x3, [sp, #0x5678]
               	ldp	x0, x3, [x2, #0x18]
               	ldr	x1, [x2, #0x28]
               	str	x0, [sp, #0x4c88]
               	str	x3, [sp, #0x4c90]
               	str	x1, [sp, #0x4c98]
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
               	ldr	x0, [sp, #0x4ca0]
               	ldr	x1, [sp, #0x4ca8]
               	ldr	x2, [sp, #0x4cb0]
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
               	str	x0, [sp, #0x5640]
               	str	x4, [sp, #0x5648]
               	str	x3, [sp, #0x5650]
               	str	x1, [sp, #0x5658]
               	ldp	x0, x1, [x2, #0x8]
               	ldp	x3, x4, [x2, #0x18]
               	str	x0, [sp, #0x5660]
               	str	x1, [sp, #0x5668]
               	str	x3, [sp, #0x5670]
               	str	x4, [sp, #0x5678]
               	ldp	x0, x4, [x2, #0x18]
               	ldp	x3, x1, [x2, #0x28]
               	str	x0, [sp, #0x55e0]
               	str	x4, [sp, #0x55e8]
               	str	x3, [sp, #0x55f0]
               	str	x1, [sp, #0x55f8]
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
               	ldr	x0, [sp, #0x5600]
               	ldr	x1, [sp, #0x5608]
               	ldr	x2, [sp, #0x5610]
               	ldr	x3, [sp, #0x5618]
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
               	ldr	q3, [x2]
               	ldr	q1, [x2, #0x10]
               	uzp1	v2.2d, v3.2d, v1.2d
               	str	q2, [sp, #0x3ca0]
               	uzp2	v1.2d, v3.2d, v1.2d
               	str	q1, [sp, #0x3cb0]
               	str	q2, [sp, #0xa70]
               	str	q1, [sp, #0xa80]
               	ldp	x0, x1, [x2, #0x8]
               	ldp	x3, x4, [x2, #0x18]
               	str	x0, [sp, #0xab0]
               	str	x1, [sp, #0xab8]
               	str	x3, [sp, #0xac0]
               	str	x4, [sp, #0xac8]
               	ldr	x0, [x2, #0x18]
               	str	x0, [sp, #0x3cc0]
               	ldr	x0, [x2, #0x18]
               	str	x0, [sp, #0x3cc8]
               	ldr	x0, [x2, #0x20]
               	str	x0, [sp, #0x3cd0]
               	ldr	x0, [x2, #0x20]
               	str	x0, [sp, #0x3cd8]
               	ldr	q0, [sp, #0x3cc0]
               	ldr	q1, [sp, #0x3cd0]
               	str	q0, [sp, #0x1c30]
               	str	q1, [sp, #0x1c40]
               	add	x1, sp, #0xa70
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xc50
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x3, x2, #0x28
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xc50
               	add	x2, x0, x1, lsl #4
               	ldr	x0, [x3, x1, lsl #3]
               	str	x0, [x2, #0x8]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0xc50
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xc70
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0xc70
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0xce0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldr	q1, [sp, #0x1c70]
               	ldr	q0, [sp, #0x1c80]
               	zip1	v0.2d, v1.2d, v0.2d
               	str	q0, [x5]
               	ldr	q1, [sp, #0x3ce0]
               	ldr	q0, [sp, #0x3cf0]
               	zip2	v0.2d, v1.2d, v0.2d
               	str	q0, [x5, #0x10]
               	add	x2, x5, #0x20
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0xc30
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0xd00
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0xd00
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	add	x1, sp, #0xab0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xc90
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x2, x5, #0x40
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xc90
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
               	add	x0, sp, #0xa70
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	add	x0, sp, #0xab0
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x7, <page>
               	add	x7, x7, <lo12>
               	ldr	x0, [x1]
               	str	x0, [sp, #0x3d20]
               	ldr	x0, [x1, #0x8]
               	str	x0, [sp, #0x3d30]
               	ldr	x0, [x1, #0x10]
               	str	x0, [sp, #0x3d40]
               	ldr	x0, [x1, #0x18]
               	str	x0, [sp, #0x3d28]
               	ldr	x0, [x1, #0x20]
               	str	x0, [sp, #0x3d38]
               	ldr	x0, [x1, #0x28]
               	str	x0, [sp, #0x3d48]
               	ldr	q0, [sp, #0x3d20]
               	ldr	q1, [sp, #0x3d30]
               	ldr	q2, [sp, #0x3d40]
               	str	q0, [sp, #0xa70]
               	str	q1, [sp, #0xa80]
               	str	q2, [sp, #0xa90]
               	ldp	x0, x2, [x1, #0x8]
               	ldp	x3, x4, [x1, #0x18]
               	ldp	x5, x6, [x1, #0x28]
               	str	x0, [sp, #0xab0]
               	str	x2, [sp, #0xab8]
               	str	x3, [sp, #0xac0]
               	str	x4, [sp, #0xac8]
               	str	x5, [sp, #0xad0]
               	str	x6, [sp, #0xad8]
               	ldr	x0, [x1, #0x18]
               	str	x0, [sp, #0x3d50]
               	ldr	x0, [x1, #0x18]
               	str	x0, [sp, #0x3d58]
               	ldr	x0, [x1, #0x20]
               	str	x0, [sp, #0x3d60]
               	ldr	x0, [x1, #0x20]
               	str	x0, [sp, #0x3d68]
               	ldr	x0, [x1, #0x28]
               	str	x0, [sp, #0x3d70]
               	ldr	x0, [x1, #0x28]
               	str	x0, [sp, #0x3d78]
               	ldr	q0, [sp, #0x3d50]
               	ldr	q1, [sp, #0x3d60]
               	ldr	q2, [sp, #0x3d70]
               	str	q0, [sp, #0x1cb0]
               	str	q1, [sp, #0x1cc0]
               	str	q2, [sp, #0x1cd0]
               	add	x2, sp, #0xa70
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xce0
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x2, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x3, x1, #0x28
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xce0
               	add	x2, x0, x1, lsl #4
               	ldr	x0, [x3, x1, lsl #3]
               	str	x0, [x2, #0x8]
               	add	x1, x1, #0x1
               	cmp	w1, #0x3
               	b.lt	<addr>
               	ldr	x0, [sp, #0x1ce0]
               	ldr	x3, [sp, #0x1ce8]
               	ldr	x1, [sp, #0x1cf0]
               	ldr	x4, [sp, #0x1cf8]
               	ldr	x2, [sp, #0x1d00]
               	ldr	x5, [sp, #0x1d08]
               	stp	x0, x1, [x7]
               	stp	x2, x3, [x7, #0x10]
               	stp	x4, x5, [x7, #0x20]
               	add	x2, x7, #0x30
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0xcb0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0xd80
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0xd80
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x2, #0x20]
               	add	x1, sp, #0xab0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xd10
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x2, x7, #0x60
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xd10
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
               	add	x0, sp, #0xa70
               	mov	x1, #0x30               // =48
               	bl	<addr>
               	add	x0, sp, #0xab0
               	mov	x1, #0x30               // =48
               	bl	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x9, <page>
               	add	x9, x9, <lo12>
               	ldr	q1, [x2]
               	ldr	q0, [x2, #0x10]
               	ldr	q3, [x2, #0x20]
               	ldr	q2, [x2, #0x30]
               	uzp1	v6.2d, v1.2d, v0.2d
               	uzp2	v7.2d, v1.2d, v0.2d
               	uzp1	v1.2d, v3.2d, v2.2d
               	uzp2	v4.2d, v3.2d, v2.2d
               	uzp1	v5.2d, v6.2d, v1.2d
               	str	q5, [sp, #0x3db0]
               	uzp1	v3.2d, v7.2d, v4.2d
               	str	q3, [sp, #0x3dc0]
               	uzp2	v2.2d, v6.2d, v1.2d
               	str	q2, [sp, #0x3dd0]
               	uzp2	v1.2d, v7.2d, v4.2d
               	str	q1, [sp, #0x3de0]
               	str	q5, [sp, #0xa70]
               	str	q3, [sp, #0xa80]
               	str	q2, [sp, #0xa90]
               	str	q1, [sp, #0xaa0]
               	ldp	x0, x1, [x2, #0x8]
               	ldp	x3, x4, [x2, #0x18]
               	ldp	x5, x6, [x2, #0x28]
               	ldp	x7, x8, [x2, #0x38]
               	str	x0, [sp, #0xab0]
               	str	x1, [sp, #0xab8]
               	str	x3, [sp, #0xac0]
               	str	x4, [sp, #0xac8]
               	str	x5, [sp, #0xad0]
               	str	x6, [sp, #0xad8]
               	str	x7, [sp, #0xae0]
               	str	x8, [sp, #0xae8]
               	ldr	x0, [x2, #0x18]
               	str	x0, [sp, #0x3df0]
               	ldr	x0, [x2, #0x18]
               	str	x0, [sp, #0x3df8]
               	ldr	x0, [x2, #0x20]
               	str	x0, [sp, #0x3e00]
               	ldr	x0, [x2, #0x20]
               	str	x0, [sp, #0x3e08]
               	ldr	x0, [x2, #0x28]
               	str	x0, [sp, #0x3e10]
               	ldr	x0, [x2, #0x28]
               	str	x0, [sp, #0x3e18]
               	ldr	x0, [x2, #0x30]
               	str	x0, [sp, #0x3e20]
               	ldr	x0, [x2, #0x30]
               	str	x0, [sp, #0x3e28]
               	ldr	q0, [sp, #0x3df0]
               	ldr	q1, [sp, #0x3e00]
               	ldr	q2, [sp, #0x3e10]
               	ldr	q3, [sp, #0x3e20]
               	str	q0, [sp, #0x1d40]
               	str	q1, [sp, #0x1d50]
               	str	q2, [sp, #0x1d60]
               	str	q3, [sp, #0x1d70]
               	add	x1, sp, #0xa70
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xd80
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
               	add	x0, x0, #0xd80
               	add	x2, x0, x1, lsl #4
               	ldr	x0, [x3, x1, lsl #3]
               	str	x0, [x2, #0x8]
               	add	x1, x1, #0x1
               	cmp	w1, #0x4
               	b.lt	<addr>
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0xd80
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xdc0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0xdc0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0xe30
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	ldr	q1, [sp, #0x1dc0]
               	ldr	q0, [sp, #0x1de0]
               	zip1	v3.2d, v1.2d, v0.2d
               	ldr	q1, [sp, #0x3e30]
               	ldr	q0, [sp, #0x3e50]
               	zip2	v4.2d, v1.2d, v0.2d
               	ldr	q1, [sp, #0x3e40]
               	ldr	q0, [sp, #0x3e60]
               	zip1	v2.2d, v1.2d, v0.2d
               	zip2	v1.2d, v1.2d, v0.2d
               	zip1	v0.2d, v3.2d, v2.2d
               	str	q0, [x9]
               	zip2	v0.2d, v3.2d, v2.2d
               	str	q0, [x9, #0x10]
               	zip1	v0.2d, v4.2d, v1.2d
               	str	q0, [x9, #0x20]
               	zip2	v0.2d, v4.2d, v1.2d
               	str	q0, [x9, #0x30]
               	add	x2, x9, #0x40
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0xd40
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0xe70
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0xe70
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x2, #0x20]
               	ldp	x16, x17, [x0, #0x30]
               	stp	x16, x17, [x2, #0x30]
               	add	x1, sp, #0xab0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xe00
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
               	add	x0, x0, #0xe00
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
               	add	x0, sp, #0xa70
               	mov	x1, #0x40               // =64
               	bl	<addr>
               	add	x0, sp, #0xab0
               	mov	x1, #0x40               // =64
               	bl	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	ldp	d0, d1, [x2]
               	str	d0, [sp, #0x5650]
               	str	d1, [sp, #0x5658]
               	ldp	x0, x1, [x2, #0x8]
               	str	x0, [sp, #0x5670]
               	str	x1, [sp, #0x5678]
               	ldp	d0, d1, [x2, #0x18]
               	str	d0, [sp, #0x4660]
               	str	d1, [sp, #0x4668]
               	sub	x1, x29, #0x4d0
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x680
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x2, x2, #0x28
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x680
               	ldr	d0, [x2, x1, lsl #3]
               	str	d0, [x0, x1, lsl #3]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	add	x1, sp, #0x4, lsl #12   // =0x4000
               	add	x1, x1, #0x680
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x670
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x1, sp, #0x4, lsl #12   // =0x4000
               	add	x1, x1, #0x670
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x830
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	d0, [sp, #0x4670]
               	str	d0, [x3]
               	ldr	d0, [sp, #0x4838]
               	str	d0, [x3, #0x8]
               	add	x2, x3, #0x10
               	add	x1, sp, #0x4, lsl #12   // =0x4000
               	add	x1, x1, #0x660
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x840
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x840
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	sub	x1, x29, #0x4b0
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x690
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x2, x3, #0x20
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x690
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
               	str	d0, [sp, #0x5648]
               	str	d2, [sp, #0x5650]
               	str	d1, [sp, #0x5658]
               	ldp	x0, x1, [x2, #0x8]
               	ldr	x3, [x2, #0x18]
               	str	x0, [sp, #0x5668]
               	str	x1, [sp, #0x5670]
               	str	x3, [sp, #0x5678]
               	ldp	d0, d2, [x2, #0x18]
               	ldr	d1, [x2, #0x28]
               	str	d0, [sp, #0x4cd0]
               	str	d2, [sp, #0x4cd8]
               	str	d1, [sp, #0x4ce0]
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
               	ldr	d0, [sp, #0x4ce8]
               	str	d0, [x4]
               	ldr	d0, [sp, #0x4f78]
               	str	d0, [x4, #0x8]
               	ldr	d0, [sp, #0x4f80]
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
               	str	d0, [sp, #0x5640]
               	str	d3, [sp, #0x5648]
               	str	d2, [sp, #0x5650]
               	str	d1, [sp, #0x5658]
               	ldp	x0, x1, [x2, #0x8]
               	ldp	x3, x4, [x2, #0x18]
               	str	x0, [sp, #0x5660]
               	str	x1, [sp, #0x5668]
               	str	x3, [sp, #0x5670]
               	str	x4, [sp, #0x5678]
               	ldp	d0, d3, [x2, #0x18]
               	ldp	d2, d1, [x2, #0x28]
               	str	d0, [sp, #0x5680]
               	str	d3, [sp, #0x5688]
               	str	d2, [sp, #0x5690]
               	str	d1, [sp, #0x5698]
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
               	ldr	d0, [sp, #0x56a0]
               	str	d0, [x5]
               	ldr	d0, [sp, #0x5ae8]
               	str	d0, [x5, #0x8]
               	ldr	d0, [sp, #0x5af0]
               	str	d0, [x5, #0x10]
               	ldr	d0, [sp, #0x5af8]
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
               	ldr	q3, [x2]
               	ldr	q1, [x2, #0x10]
               	uzp1	v2.2d, v3.2d, v1.2d
               	str	q2, [sp, #0x3eb0]
               	uzp2	v1.2d, v3.2d, v1.2d
               	str	q1, [sp, #0x3ec0]
               	str	q2, [sp, #0xa70]
               	str	q1, [sp, #0xa80]
               	ldp	x0, x1, [x2, #0x8]
               	ldp	x3, x4, [x2, #0x18]
               	str	x0, [sp, #0xab0]
               	str	x1, [sp, #0xab8]
               	str	x3, [sp, #0xac0]
               	str	x4, [sp, #0xac8]
               	ldr	d4, [x2, #0x18]
               	str	d4, [sp, #0x3ed0]
               	ldr	d3, [x2, #0x18]
               	str	d3, [sp, #0x3ed8]
               	ldr	d2, [x2, #0x20]
               	str	d2, [sp, #0x3ee0]
               	ldr	d1, [x2, #0x20]
               	str	d1, [sp, #0x3ee8]
               	zip1	v0.2d, v4.2d, v3.2d
               	zip1	v1.2d, v2.2d, v1.2d
               	str	q0, [sp, #0x1e40]
               	str	q1, [sp, #0x1e50]
               	add	x1, sp, #0xa70
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xe60
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x2, x2, #0x28
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xe60
               	add	x0, x0, x1, lsl #4
               	ldr	d0, [x2, x1, lsl #3]
               	str	d0, [x0, #0x8]
               	add	x1, x1, #0x1
               	cmp	w1, #0x2
               	b.lt	<addr>
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0xe60
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xe80
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0xe80
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0xef0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldr	q1, [sp, #0x1e80]
               	ldr	q0, [sp, #0x1e90]
               	zip1	v0.2d, v1.2d, v0.2d
               	str	q0, [x5]
               	ldr	q1, [sp, #0x3ef0]
               	ldr	q0, [sp, #0x3f00]
               	zip2	v0.2d, v1.2d, v0.2d
               	str	q0, [x5, #0x10]
               	add	x2, x5, #0x20
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0xe40
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0xf10
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0xf10
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	add	x1, sp, #0xab0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xea0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x2, x5, #0x40
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xea0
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
               	add	x0, sp, #0xa70
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	add	x0, sp, #0xab0
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x7, <page>
               	add	x7, x7, <lo12>
               	ldr	d0, [x1]
               	str	d0, [sp, #0x3f30]
               	ldr	d4, [x1, #0x8]
               	str	d4, [sp, #0x3f40]
               	ldr	d3, [x1, #0x10]
               	str	d3, [sp, #0x3f50]
               	ldr	d0, [x1, #0x18]
               	str	d0, [sp, #0x3f38]
               	ldr	d2, [x1, #0x20]
               	str	d2, [sp, #0x3f48]
               	ldr	d0, [x1, #0x28]
               	str	d0, [sp, #0x3f58]
               	ldr	q1, [sp, #0x3f30]
               	zip1	v2.2d, v4.2d, v2.2d
               	zip1	v0.2d, v3.2d, v0.2d
               	str	q1, [sp, #0xa70]
               	str	q2, [sp, #0xa80]
               	str	q0, [sp, #0xa90]
               	ldp	x0, x2, [x1, #0x8]
               	ldp	x3, x4, [x1, #0x18]
               	ldp	x5, x6, [x1, #0x28]
               	str	x0, [sp, #0xab0]
               	str	x2, [sp, #0xab8]
               	str	x3, [sp, #0xac0]
               	str	x4, [sp, #0xac8]
               	str	x5, [sp, #0xad0]
               	str	x6, [sp, #0xad8]
               	ldr	d0, [x1, #0x18]
               	str	d0, [sp, #0x3f60]
               	ldr	d0, [x1, #0x18]
               	str	d0, [sp, #0x3f68]
               	ldr	d4, [x1, #0x20]
               	str	d4, [sp, #0x3f70]
               	ldr	d2, [x1, #0x20]
               	str	d2, [sp, #0x3f78]
               	ldr	d3, [x1, #0x28]
               	str	d3, [sp, #0x3f80]
               	ldr	d0, [x1, #0x28]
               	str	d0, [sp, #0x3f88]
               	ldr	q1, [sp, #0x3f60]
               	zip1	v2.2d, v4.2d, v2.2d
               	zip1	v0.2d, v3.2d, v0.2d
               	str	q1, [sp, #0x1ec0]
               	str	q2, [sp, #0x1ed0]
               	str	q0, [sp, #0x1ee0]
               	add	x2, sp, #0xa70
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xef0
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x2, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x2, x1, #0x28
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xef0
               	add	x0, x0, x1, lsl #4
               	ldr	d0, [x2, x1, lsl #3]
               	str	d0, [x0, #0x8]
               	add	x1, x1, #0x1
               	cmp	w1, #0x3
               	b.lt	<addr>
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0xef0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xf20
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0xf20
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0xf90
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldr	d0, [sp, #0x1f20]
               	str	d0, [x7]
               	ldr	d0, [sp, #0x3fa0]
               	str	d0, [x7, #0x8]
               	ldr	d0, [sp, #0x3fb0]
               	str	d0, [x7, #0x10]
               	ldr	d0, [sp, #0x3f98]
               	str	d0, [x7, #0x18]
               	ldr	d0, [sp, #0x3fa8]
               	str	d0, [x7, #0x20]
               	ldr	d0, [sp, #0x3fb8]
               	str	d0, [x7, #0x28]
               	add	x2, x7, #0x30
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0xec0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0xfc0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0xfc0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x2, #0x20]
               	add	x1, sp, #0xab0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xf50
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x2, x7, #0x60
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xf50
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
               	add	x0, sp, #0xa70
               	mov	x1, #0x30               // =48
               	bl	<addr>
               	add	x0, sp, #0xab0
               	mov	x1, #0x30               // =48
               	bl	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x9, <page>
               	add	x9, x9, <lo12>
               	ldr	q1, [x2]
               	ldr	q0, [x2, #0x10]
               	ldr	q3, [x2, #0x20]
               	ldr	q2, [x2, #0x30]
               	uzp1	v6.2d, v1.2d, v0.2d
               	uzp2	v7.2d, v1.2d, v0.2d
               	uzp1	v1.2d, v3.2d, v2.2d
               	uzp2	v4.2d, v3.2d, v2.2d
               	uzp1	v5.2d, v6.2d, v1.2d
               	str	q5, [sp, #0x3ff0]
               	uzp1	v3.2d, v7.2d, v4.2d
               	str	q3, [sp, #0x4000]
               	uzp2	v2.2d, v6.2d, v1.2d
               	str	q2, [sp, #0x4010]
               	uzp2	v1.2d, v7.2d, v4.2d
               	str	q1, [sp, #0x4020]
               	str	q5, [sp, #0xa70]
               	str	q3, [sp, #0xa80]
               	str	q2, [sp, #0xa90]
               	str	q1, [sp, #0xaa0]
               	ldp	x0, x1, [x2, #0x8]
               	ldp	x3, x4, [x2, #0x18]
               	ldp	x5, x6, [x2, #0x28]
               	ldp	x7, x8, [x2, #0x38]
               	str	x0, [sp, #0xab0]
               	str	x1, [sp, #0xab8]
               	str	x3, [sp, #0xac0]
               	str	x4, [sp, #0xac8]
               	str	x5, [sp, #0xad0]
               	str	x6, [sp, #0xad8]
               	str	x7, [sp, #0xae0]
               	str	x8, [sp, #0xae8]
               	ldr	d0, [x2, #0x18]
               	str	d0, [sp, #0x4030]
               	ldr	d0, [x2, #0x18]
               	str	d0, [sp, #0x4038]
               	ldr	d0, [x2, #0x20]
               	str	d0, [sp, #0x4040]
               	ldr	d0, [x2, #0x20]
               	str	d0, [sp, #0x4048]
               	ldr	d5, [x2, #0x28]
               	str	d5, [sp, #0x4050]
               	ldr	d3, [x2, #0x28]
               	str	d3, [sp, #0x4058]
               	ldr	d4, [x2, #0x30]
               	str	d4, [sp, #0x4060]
               	ldr	d0, [x2, #0x30]
               	str	d0, [sp, #0x4068]
               	ldr	q1, [sp, #0x4030]
               	ldr	q2, [sp, #0x4040]
               	zip1	v3.2d, v5.2d, v3.2d
               	zip1	v0.2d, v4.2d, v0.2d
               	str	q1, [sp, #0x1f80]
               	str	q2, [sp, #0x1f90]
               	str	q3, [sp, #0x1fa0]
               	str	q0, [sp, #0x1fb0]
               	add	x1, sp, #0xa70
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xfc0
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
               	add	x0, x0, #0xfc0
               	add	x0, x0, x1, lsl #4
               	ldr	d0, [x2, x1, lsl #3]
               	str	d0, [x0, #0x8]
               	add	x1, x1, #0x1
               	cmp	w1, #0x4
               	b.lt	<addr>
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0xfc0
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0x70
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	ldr	q1, [sp, #0x2000]
               	ldr	q0, [sp, #0x2020]
               	zip1	v3.2d, v1.2d, v0.2d
               	ldr	q1, [sp, #0x4070]
               	ldr	q0, [sp, #0x4090]
               	zip2	v4.2d, v1.2d, v0.2d
               	ldr	q1, [sp, #0x4080]
               	ldr	q0, [sp, #0x40a0]
               	zip1	v2.2d, v1.2d, v0.2d
               	zip2	v1.2d, v1.2d, v0.2d
               	zip1	v0.2d, v3.2d, v2.2d
               	str	q0, [x9]
               	zip2	v0.2d, v3.2d, v2.2d
               	str	q0, [x9, #0x10]
               	zip1	v0.2d, v4.2d, v1.2d
               	str	q0, [x9, #0x20]
               	zip2	v0.2d, v4.2d, v1.2d
               	str	q0, [x9, #0x30]
               	add	x2, x9, #0x40
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0xf80
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0xb0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	add	x0, sp, #0x4, lsl #12   // =0x4000
               	add	x0, x0, #0xb0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x2, #0x20]
               	ldp	x16, x17, [x0, #0x30]
               	stp	x16, x17, [x2, #0x30]
               	add	x1, sp, #0xab0
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x40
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
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x40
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
               	add	x0, sp, #0xa70
               	mov	x1, #0x40               // =64
               	bl	<addr>
               	add	x0, sp, #0xab0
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
               	add	sp, sp, #0x5, lsl #12   // =0x5000
               	add	sp, sp, #0xb20
               	ldp	x29, x30, [sp], #0x10
               	ret
